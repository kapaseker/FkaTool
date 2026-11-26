use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::Duration,
};

use gpui_kit::base::{
    POPUP_PRIORITY, Positioner, TestTextExt,
    input::{InputEvent, InputState},
};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, Anchor, Animation, AnimationExt, AnyElement, ClickEvent, Context, Entity,
    InteractiveElement, IntoElement, MouseDownEvent, ParentElement, Pixels, Point, Render,
    ScrollWheelEvent, SharedString, StatefulInteractiveElement, Styled, Task, Window, anchored,
    canvas, deferred, ease_in_out, point, px,
};
use gpui_kit::{AppContext, TestSupportExt};

use crate::device::{
    DeviceBackend, DeviceFile, DeviceTask, PullSource, TransferCancel, TransferDirection,
    TransferFailure, TransferProgress, TransferReport, TransferReporter,
};
use crate::resource::{
    icons::Icon,
    text::{self, DeviceText},
};
use crate::ui::{button, input, metrics, panel, progress, scrollbar, table, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    Size,
    Modified,
}

struct Directory {
    path: String,
    entries: Vec<DeviceFile>,
    loaded: bool,
}

impl Default for Directory {
    fn default() -> Self {
        Self {
            path: "/".into(),
            entries: Vec::new(),
            loaded: false,
        }
    }
}

struct DirectoryFrame {
    directory: Directory,
    sort: (SortKey, bool),
    scroll: scrollbar::VerticalScroll,
}

struct DirectorySession {
    current: DirectoryFrame,
    ancestors: Vec<DirectoryFrame>,
}

/// 正在执行的传输（绑定发起时的设备与目录；切换 Tab / 设备不中断）。
struct ActiveTransfer {
    serial: String,
    direction: TransferDirection,
    done: usize,
    total: usize,
    current: String,
    fraction: Option<(u64, u64)>,
    cancel: TransferCancel,
}

/// 进度条比例：已完成项数叠加当前项占比（单文件为字节、目录为文件数）；
/// 拿不到占比时退化为纯项数。
fn transfer_ratio(done: usize, total: usize, fraction: Option<(u64, u64)>) -> f32 {
    if total == 0 {
        return 0.;
    }
    let frac = fraction
        .map(
            |(num, den)| {
                if den > 0 { num as f32 / den as f32 } else { 0. }
            },
        )
        .unwrap_or(0.)
        .clamp(0., 1.);
    ((done as f32 + frac) / total as f32).clamp(0., 1.)
}

/// 一次传输结束后的汇总结果，按设备记忆，切回后仍可查看。
#[derive(Clone)]
struct TransferOutcome {
    direction: TransferDirection,
    report: TransferReport,
}

/// 右键目标（拉取资格检查通过后才会渲染菜单）。
#[derive(Clone)]
struct MenuTarget {
    path: String,
    name: String,
    is_dir: bool,
}

pub struct FilesTab {
    backend: Arc<dyn DeviceBackend>,
    serial: Option<String>,
    directory: Directory,
    remembered: HashMap<String, DirectorySession>,
    ancestors: Vec<DirectoryFrame>,
    path_input: Entity<InputState>,
    input_value: Option<String>,
    error: Option<String>,
    loading: bool,
    generation: u64,
    task: Option<Task<()>>,
    sort: (SortKey, bool),
    scroll: scrollbar::VerticalScroll,
    active: Option<ActiveTransfer>,
    poll_task: Option<Task<()>>,
    outcomes: HashMap<String, TransferOutcome>,
    /// 全部成功的结果条自动消失倒计时：serial → 剩余秒数。
    result_countdowns: HashMap<String, u32>,
    /// 正在播放退出动画的结果条 serial。
    result_exiting: Option<String>,
    result_timer: Option<Task<()>>,
    menu: Option<MenuTarget>,
    /// 菜单左上角（窗口坐标）：x 取右键鼠标位置，y 取被右键行的下边缘。
    menu_pos: Option<Point<Pixels>>,
    /// 行列表容器顶边 y（canvas 每帧刷新，含滚动偏移），用于换算行底边。
    list_top: Rc<Cell<Pixels>>,
    menu_generation: u64,
}

/// 结果条自动消失倒计时秒数（仅全部成功的结果）。
const RESULT_DISMISS_SECS: u32 = 5;
/// 结果条退出动画时长，与 App 内所有过渡统一为 `metrics::ANIM_MS`。
const RESULT_EXIT: Duration = Duration::from_millis(metrics::ANIM_MS);

impl FilesTab {
    pub fn new(
        backend: Arc<dyn DeviceBackend>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path_input = cx.new(|cx| input::state(window, cx, text::text(DeviceText::FilePath)));
        input::style(&path_input, cx);
        cx.subscribe_in(
            &path_input,
            window,
            |this, _, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let path = this.path_input.read(cx).value().to_string();
                    this.navigate(path, cx);
                }
            },
        )
        .detach();
        Self {
            backend,
            serial: None,
            directory: Directory::default(),
            remembered: HashMap::new(),
            ancestors: Vec::new(),
            path_input,
            input_value: None,
            error: None,
            loading: false,
            generation: 0,
            task: None,
            sort: (SortKey::Name, true),
            scroll: scrollbar::VerticalScroll::default(),
            active: None,
            poll_task: None,
            outcomes: HashMap::new(),
            result_countdowns: HashMap::new(),
            result_exiting: None,
            result_timer: None,
            menu: None,
            menu_pos: None,
            list_top: Rc::new(Cell::new(px(0.))),
            menu_generation: 0,
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        if self.serial.is_some() {
            self.on_deactivate();
        }
        if let Some(session) = self.remembered.remove(&serial) {
            self.restore_frame(session.current);
            self.ancestors = session.ancestors;
        }
        self.serial = Some(serial);
        self.input_value = Some(self.directory.path.clone());
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        self.generation += 1;
        self.task = None;
        self.loading = false;
        if let Some(serial) = self.serial.take() {
            let current = self.take_frame();
            let ancestors = std::mem::take(&mut self.ancestors);
            self.remembered
                .insert(serial, DirectorySession { current, ancestors });
        }
    }

    fn take_frame(&mut self) -> DirectoryFrame {
        DirectoryFrame {
            directory: std::mem::take(&mut self.directory),
            sort: std::mem::replace(&mut self.sort, (SortKey::Name, true)),
            scroll: std::mem::take(&mut self.scroll),
        }
    }

    fn restore_frame(&mut self, frame: DirectoryFrame) {
        self.directory = frame.directory;
        self.sort = frame.sort;
        self.scroll = frame.scroll;
    }

    fn cancel_load(&mut self) {
        self.generation += 1;
        self.task = None;
        self.loading = false;
        self.error = None;
    }

    #[cfg(feature = "ui-test")]
    pub(super) fn show_loading_for_test(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.task = None;
        self.loading = true;
        self.error = None;
        cx.notify();
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.cancel_load();
        self.load_directory(self.directory.path.clone(), cx);
    }

    fn navigate(&mut self, path: String, cx: &mut Context<Self>) {
        if self.serial.is_none() {
            return;
        }
        self.cancel_load();
        let Some(path) = normalize_path(&self.directory.path, &path) else {
            self.error = Some(text::text(DeviceText::FilesInvalidPath).into());
            cx.notify();
            return;
        };
        if self.directory.loaded && path == self.directory.path {
            self.input_value = Some(path);
            cx.notify();
            return;
        }
        if let Some(index) = self
            .ancestors
            .iter()
            .position(|frame| frame.directory.path == path)
        {
            let frame = self.ancestors.remove(index);
            self.ancestors.truncate(index);
            self.restore_frame(frame);
            self.input_value = Some(path);
            cx.notify();
            return;
        }
        self.load_directory(path, cx);
    }

    fn load_directory(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let generation = self.generation;
        self.error = None;
        self.loading = true;
        cx.notify();
        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let requested = path.clone();
            let result = cx
                .background_spawn(async move { backend.files(&serial, &requested).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(entries) => {
                        if this.directory.path != path {
                            this.ancestors
                                .retain(|frame| is_ancestor(&frame.directory.path, &path));
                            if this.directory.loaded && is_ancestor(&this.directory.path, &path) {
                                let frame = this.take_frame();
                                this.sort = frame.sort;
                                this.ancestors.push(frame);
                            } else {
                                this.scroll = scrollbar::VerticalScroll::default();
                            }
                        }
                        this.directory = Directory {
                            path: path.clone(),
                            entries,
                            loaded: true,
                        };
                        this.input_value = Some(path);
                        this.error = None;
                    }
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            });
        }));
    }

    fn open_directory(&mut self, path: String, cx: &mut Context<Self>) {
        self.input_value = Some(path.clone());
        self.navigate(path, cx);
    }

    fn toggle_sort(&mut self, key: SortKey) {
        self.sort = (key, self.sort.0 != key || !self.sort.1);
    }

    fn sorted(&self) -> Vec<DeviceFile> {
        let mut entries = self.directory.entries.clone();
        let (key, ascending) = self.sort;
        entries.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| {
                let order = match key {
                    SortKey::Name => a.name.cmp(&b.name),
                    SortKey::Size if a.is_dir => std::cmp::Ordering::Equal,
                    SortKey::Size => a.size.cmp(&b.size),
                    SortKey::Modified => a.modified.cmp(&b.modified),
                }
                .then_with(|| a.name.cmp(&b.name));
                if ascending { order } else { order.reverse() }
            })
        });
        entries
    }

    fn transfer_busy(&self) -> bool {
        self.active.is_some()
    }

    /// 推送入口：`folders` 决定选择本地目录还是文件；关闭选择框不启动任务。
    fn push(&mut self, folders: bool, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        if self.transfer_busy() {
            return;
        }
        let remote_dir = self.directory.path.clone();
        self.close_menu();
        let backend = self.backend.clone();
        let picker = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let paths = cx
                .background_spawn(async move {
                    if folders {
                        picker.pick_local_folders()
                    } else {
                        picker.pick_local_files()
                    }
                })
                .await;
            if paths.is_empty() {
                return;
            }
            let total = paths.len();
            let (serial_for_task, dir_for_task) = (serial.clone(), remote_dir.clone());
            let make = move |reporter: TransferReporter,
                             cancel: TransferCancel|
                  -> DeviceTask<'static, TransferReport> {
                Box::pin(async move {
                    backend
                        .push_files(&serial_for_task, &dir_for_task, paths, reporter, cancel)
                        .await
                })
            };
            let _ = this.update(cx, |this, cx| {
                this.start_transfer(TransferDirection::Push, serial, remote_dir, total, make, cx)
            });
        })
        .detach();
    }

    /// 拉取入口（上下文菜单项触发）：先选本地目的地，关闭选择框不启动任务。
    fn pull(&mut self, target: MenuTarget, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        if self.transfer_busy() {
            return;
        }
        self.close_menu();
        let backend = self.backend.clone();
        let picker = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let destination = cx
                .background_spawn(async move { picker.pick_local_destination() })
                .await;
            let Some(local_dir) = destination else {
                return;
            };
            let total = 1;
            let serial_for_task = serial.clone();
            let dir_for_task = local_dir.clone();
            let make = move |reporter: TransferReporter,
                             cancel: TransferCancel|
                  -> DeviceTask<'static, TransferReport> {
                Box::pin(async move {
                    let sources = vec![PullSource {
                        path: target.path.clone(),
                        is_dir: target.is_dir,
                    }];
                    backend
                        .pull_files(&serial_for_task, sources, &dir_for_task, reporter, cancel)
                        .await
                })
            };
            let _ = this.update(cx, |this, cx| {
                this.start_transfer(
                    TransferDirection::Pull,
                    serial,
                    String::new(),
                    total,
                    make,
                    cx,
                )
            });
        })
        .detach();
    }

    fn start_transfer(
        &mut self,
        direction: TransferDirection,
        serial: String,
        remote_dir: String,
        total: usize,
        make: impl FnOnce(TransferReporter, TransferCancel) -> DeviceTask<'static, TransferReport>
        + Send
        + 'static,
        cx: &mut Context<Self>,
    ) {
        self.outcomes.remove(&serial);
        self.result_countdowns.remove(&serial);
        if self.result_exiting.as_deref() == Some(serial.as_str()) {
            self.result_exiting = None;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let latest: Arc<Mutex<Option<TransferProgress>>> = Arc::new(Mutex::new(None));
        let reporter: TransferReporter = {
            let latest = latest.clone();
            Box::new(move |progress| *latest.lock().unwrap() = Some(progress))
        };
        let task_cancel = cancel.clone();
        self.active = Some(ActiveTransfer {
            serial: serial.clone(),
            direction,
            done: 0,
            total,
            current: String::new(),
            fraction: None,
            cancel,
        });
        cx.notify();
        self.poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let progress = latest.lock().unwrap().clone();
                let alive = this
                    .update(cx, |this, cx| {
                        let Some(active) = this.active.as_mut() else {
                            return false;
                        };
                        if let Some(progress) = progress
                            && (active.done != progress.done
                                || active.current != progress.current
                                || active.fraction != progress.fraction)
                        {
                            active.done = progress.done;
                            active.current = progress.current;
                            active.fraction = progress.fraction;
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        }));
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { make(reporter, task_cancel).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.poll_task = None;
                this.active = None;
                let report = match result {
                    Ok(report) => report,
                    Err(error) => TransferReport {
                        succeeded: Vec::new(),
                        failed: vec![TransferFailure {
                            name: text::text(match direction {
                                TransferDirection::Push => DeviceText::TransferPushing,
                                TransferDirection::Pull => DeviceText::TransferPulling,
                            })
                            .into(),
                            error,
                        }],
                        cancelled: false,
                    },
                };
                let refreshed = direction == TransferDirection::Push
                    && this.serial.as_deref() == Some(serial.as_str())
                    && this.directory.path == remote_dir;
                // 全部成功 → 短暂消息，5s 倒计时后自动退出；含失败/取消 → 驻留待手动关闭。
                let success = report.failed.is_empty() && !report.cancelled;
                this.outcomes
                    .insert(serial.clone(), TransferOutcome { direction, report });
                if success {
                    this.result_countdowns.insert(serial, RESULT_DISMISS_SECS);
                    this.ensure_result_countdown(cx);
                }
                if refreshed {
                    this.reload(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cancel_transfer(&mut self, cx: &mut Context<Self>) {
        if let Some(active) = self.active.as_ref() {
            active
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
            cx.notify();
        }
    }

    /// 秒级 tick：所有倒计时递减；归零后未显示的直接删除、正在显示的播退出动画。
    fn ensure_result_countdown(&mut self, cx: &mut Context<Self>) {
        if self.result_timer.is_some() {
            return;
        }
        self.result_timer = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this
                    .update(cx, |this, cx| {
                        if this.result_countdowns.is_empty() {
                            this.result_timer = None;
                            return false;
                        }
                        for sec in this.result_countdowns.values_mut() {
                            *sec = sec.saturating_sub(1);
                        }
                        let expired: Vec<String> = this
                            .result_countdowns
                            .iter()
                            .filter(|(_, sec)| **sec == 0)
                            .map(|(serial, _)| serial.clone())
                            .collect();
                        for serial in expired {
                            this.result_countdowns.remove(&serial);
                            if this.serial.as_deref() == Some(serial.as_str()) {
                                this.begin_result_exit(serial, cx);
                            } else {
                                this.outcomes.remove(&serial);
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        }));
    }

    /// 结果条退出：下移淡出 0.15s 后从布局移除；已有退出动画在播则直接删除。
    fn begin_result_exit(&mut self, serial: String, cx: &mut Context<Self>) {
        if self.result_exiting.is_some() {
            self.outcomes.remove(&serial);
            return;
        }
        self.result_countdowns.remove(&serial);
        self.result_exiting = Some(serial.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RESULT_EXIT).await;
            let _ = this.update(cx, |this, cx| {
                this.outcomes.remove(&serial);
                if this.result_exiting.as_deref() == Some(serial.as_str()) {
                    this.result_exiting = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn close_menu(&mut self) {
        self.menu_generation += 1;
        self.menu = None;
        self.menu_pos = None;
    }

    /// 文件 Tab 底部传输条：进行中显示进度与取消，空闲显示该设备最近一次结果。
    fn transfer_bar(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some(active) = self.active.as_ref() {
            let label = text::text(match active.direction {
                TransferDirection::Push => DeviceText::TransferPushing,
                TransferDirection::Pull => DeviceText::TransferPulling,
            });
            let progress = text::format(
                DeviceText::TransferProgressFmt,
                &[
                    ("done", active.done.to_string().as_str()),
                    ("total", active.total.to_string().as_str()),
                    ("current", active.current.as_str()),
                ],
            );
            let ratio = transfer_ratio(active.done, active.total, active.fraction);
            return Some(
                gpui::div()
                    .id("files-transfer-bar")
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_XS))
                    .px(px(metrics::PAD))
                    .py(px(metrics::GAP_SM))
                    .border_t_1()
                    .border_color(t.border)
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .child(
                                gpui::div()
                                    .text_size(px(metrics::TEXT_SM))
                                    .text_color(t.text_secondary)
                                    .child(SharedString::from(label).test_text(label)),
                            )
                            .child(
                                gpui::div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_ellipsis()
                                    .text_size(px(metrics::TEXT_SM))
                                    .text_color(t.text_weak)
                                    .child(
                                        SharedString::from(progress.clone()).test_text(progress),
                                    ),
                            )
                            .child(button::tiny_danger_icon(
                                "files-transfer-cancel",
                                Icon::Close,
                                text::text(DeviceText::TransferCancel),
                                t,
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.cancel_transfer(cx);
                                }),
                            )),
                    )
                    .child(progress::bar(t, ratio, t.primary))
                    .test_support()
                    .into_any_element(),
            );
        }
        let outcome = self.serial.as_ref().and_then(|s| self.outcomes.get(s))?;
        let ok = outcome.report.succeeded.len();
        let fail = outcome.report.failed.len();
        let head = if outcome.report.cancelled {
            text::text(DeviceText::TransferCancelled)
        } else {
            text::text(match outcome.direction {
                TransferDirection::Push => DeviceText::TransferPushDone,
                TransferDirection::Pull => DeviceText::TransferPullDone,
            })
        };
        let summary = text::format(
            DeviceText::TransferResultFmt,
            &[
                ("ok", ok.to_string().as_str()),
                ("fail", fail.to_string().as_str()),
            ],
        );
        let failures: Vec<String> = outcome
            .report
            .failed
            .iter()
            .map(|f| {
                text::format(
                    DeviceText::TransferFailedItemFmt,
                    &[("name", f.name.as_str()), ("error", f.error.as_str())],
                )
            })
            .collect();
        let serial = self.serial.clone().unwrap_or_default();
        let exiting = self.result_exiting.as_deref() == Some(serial.as_str());
        let countdown = (!exiting)
            .then(|| self.result_countdowns.get(&serial).copied())
            .flatten();
        let body = gpui::div()
            .flex()
            .flex_col()
            .gap(px(metrics::GAP_XS))
            .px(px(metrics::PAD))
            .py(px(metrics::GAP_SM))
            .border_t_1()
            .border_color(t.border)
            .child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::GAP_SM))
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_SM))
                            .text_color(t.text_secondary)
                            .child(SharedString::from(head).test_text(head)),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_SM))
                            .text_color(if fail == 0 { t.text_weak } else { t.error })
                            .child(SharedString::from(summary.clone()).test_text(summary)),
                    )
                    .child(gpui::div().flex_1())
                    .children(countdown.map(|sec| {
                        let label = format!("{sec}s");
                        gpui::div()
                            .font_family(t.mono.clone())
                            .text_size(px(metrics::TEXT_XS))
                            .text_color(t.text_faint)
                            .child(SharedString::from(label.clone()).test_text(label))
                    }))
                    .child(button::icon_button(
                        "files-transfer-close",
                        Icon::Close,
                        t,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.begin_result_exit(serial.clone(), cx);
                        }),
                    )),
            )
            .children(failures.into_iter().map(|line| {
                gpui::div()
                    .text_size(px(metrics::TEXT_XS))
                    .text_color(t.text_faint)
                    .child(SharedString::from(line.clone()).test_text(line))
            }));
        let body = if exiting {
            body.relative()
                .with_animation(
                    "files-result-exit",
                    Animation::new(RESULT_EXIT).with_easing(ease_in_out),
                    |d, delta| d.opacity(1. - delta).top(px(delta * 12.)),
                )
                .into_any_element()
        } else {
            body.into_any_element()
        };
        Some(
            gpui::div()
                .id("files-transfer-result")
                .child(body)
                .test_support()
                .into_any_element(),
        )
    }

    /// 右键行：先做拉取资格检查，通过后才把「拉取到本地」加入可用菜单项。
    /// 菜单是否显示完全由可用菜单项列表是否为空决定；权限不足只导致该项
    /// 不进入列表（没有可显示项 → 不渲染菜单），检查未完成或失败同样如此。
    fn open_menu(&mut self, target: MenuTarget, mouse: Point<Pixels>, cx: &mut Context<Self>) {
        if self.serial.is_none() || self.transfer_busy() {
            return;
        }
        self.menu_generation += 1;
        let generation = self.menu_generation;
        self.menu = None;
        // 菜单左上角：x 跟随鼠标，y 取被右键行的下边缘。行等高（TABLE_ROW_H），
        // 由列表容器顶边（canvas 实测，含滚动偏移）与鼠标 y 反推所在行的底边。
        let row_h = px(metrics::TABLE_ROW_H);
        let top = self.list_top.get();
        let n = ((mouse.y - top) / row_h).max(0.).floor();
        self.menu_pos = Some(point(mouse.x, top + row_h * (n + 1.)));
        let backend = self.backend.clone();
        let serial = self.serial.clone().unwrap();
        let path = target.path.clone();
        cx.spawn(async move |this, cx| {
            let pullable = cx
                .background_spawn(async move { backend.pullable(&serial, &path).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                // 检查未完成（已被新右键取代）或失败 / 不可拉取 → 可用项为空，不显示菜单。
                if this.menu_generation != generation || !matches!(pullable, Ok(true)) {
                    return;
                }
                this.menu = Some(target);
                cx.notify();
            });
        })
        .detach();
    }
}

fn is_ancestor(parent: &str, path: &str) -> bool {
    parent != path
        && (parent == "/"
            || path
                .strip_prefix(parent)
                .is_some_and(|suffix| suffix.starts_with('/')))
}

fn normalize_path(current: &str, input: &str) -> Option<String> {
    if input.is_empty() || input.contains('\0') {
        return None;
    }
    let path = if input.starts_with('/') {
        input.to_owned()
    } else {
        format!("{current}/{input}")
    };
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

fn format_size(size: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = size as f64;
    let mut unit = 0;
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    if unit == 0 {
        format!("{size} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

impl Render for FilesTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(value) = self.input_value.take() {
            self.path_input
                .update(cx, |input, cx| input.set_value(value, window, cx));
        }
        let t = theme::app(cx);
        let mut head = table::head(&t);
        for (key, id, label, width, right) in [
            (
                SortKey::Name,
                "files-sort-name",
                DeviceText::FileName,
                None,
                false,
            ),
            (
                SortKey::Size,
                "files-sort-size",
                DeviceText::FileSize,
                Some(90.),
                true,
            ),
            (
                SortKey::Modified,
                "files-sort-modified",
                DeviceText::FileModified,
                Some(156.),
                false,
            ),
        ] {
            head = head.child(table::sort_th(
                id,
                text::text(label),
                width,
                right,
                false,
                (self.sort.0 == key).then_some(self.sort.1),
                &t,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_sort(key);
                    cx.notify();
                }),
            ));
        }
        head = head.child(table::th(
            text::text(DeviceText::FilePermissions),
            Some(116.),
            false,
            true,
            &t,
        ));
        let mut rows: Vec<AnyElement> = Vec::new();
        if self.directory.loaded && self.directory.path != "/" {
            let path = normalize_path(&self.directory.path, "..").unwrap();
            rows.push(
                table::row(&t)
                    .id("files-parent")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if event.click_count() == 2 {
                            this.open_directory(path.clone(), cx);
                        }
                    }))
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w(px(0.))
                            .px(px(metrics::PAD))
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .child(button::svg_icon(Icon::Folder, 14., t.primary))
                            .child(
                                gpui::div()
                                    .text_size(px(metrics::TEXT_MD))
                                    .text_color(t.text_secondary)
                                    .child(SharedString::from("..").test_text("..")),
                            ),
                    )
                    .child(table::td(Some(90.), true, true, "—", &t))
                    .child(table::td(Some(156.), false, true, "", &t))
                    .child(table::td(Some(116.), false, true, "", &t))
                    .test_support()
                    .into_any_element(),
            );
        }
        for entry in self.sorted() {
            let path = normalize_path(&self.directory.path, &entry.name).unwrap();
            let is_dir = entry.is_dir;
            let menu_target = MenuTarget {
                path: path.clone(),
                name: entry.name.clone(),
                is_dir,
            };
            let click_path = path.clone();
            let row = table::row(&t)
                .id(SharedString::from(format!("files-entry-{}", entry.name)))
                .when(is_dir, |row| row.cursor_pointer())
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    if is_dir && event.click_count() == 2 {
                        this.open_directory(click_path.clone(), cx);
                    }
                }))
                .on_aux_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                    this.open_menu(menu_target.clone(), event.position(), cx);
                }))
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w(px(0.))
                        .overflow_hidden()
                        .px(px(metrics::PAD))
                        .flex()
                        .items_center()
                        .gap(px(metrics::GAP_SM))
                        .child(button::svg_icon(
                            if is_dir { Icon::Folder } else { Icon::File },
                            14.,
                            if is_dir { t.primary } else { t.text_weak },
                        ))
                        .child(
                            gpui::div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_ellipsis()
                                .text_size(px(metrics::TEXT_MD))
                                .text_color(t.text_secondary)
                                .child(
                                    SharedString::from(entry.name.clone()).test_text(entry.name),
                                ),
                        ),
                )
                .child(table::td(
                    Some(90.),
                    true,
                    true,
                    if is_dir {
                        "—".into()
                    } else {
                        format_size(entry.size)
                    },
                    &t,
                ))
                .child(table::td(Some(156.), false, true, entry.modified_text, &t))
                .child(table::td(Some(116.), false, true, entry.permissions, &t))
                .test_support();
            rows.push(row.into_any_element());
        }
        // Android PopupMenu 式模态拦截层：菜单打开期间覆盖整个窗口，
        // 拦截一切鼠标按下与滚轮事件——菜单之外的第一次交互只关菜单，
        // 不会触发底下的控件（含列表滚动）。半透明压暗底色 + 120ms 淡入
        // 提示当前处于模态。
        let scrim = self.menu.is_some().then(|| {
            let scrim_bg = t.menu_scrim;
            let viewport = window.bounds().size;
            deferred(
                anchored().position(point(px(0.), px(0.))).child(
                    gpui::div()
                        .id("files-menu-scrim")
                        .absolute()
                        .top_0()
                        .left_0()
                        .w(viewport.width)
                        .h(viewport.height)
                        .bg(scrim_bg)
                        .on_any_mouse_down(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            this.close_menu();
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .on_scroll_wheel(cx.listener(|this, _: &ScrollWheelEvent, _, cx| {
                            this.close_menu();
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .test_support()
                        .with_animation(
                            "files-menu-scrim-fade",
                            Animation::new(Duration::from_millis(120)).with_easing(ease_in_out),
                            move |this, delta| this.bg(scrim_bg.alpha(scrim_bg.a * delta)),
                        ),
                ),
            )
            .with_priority(POPUP_PRIORITY - 1)
        });
        // 菜单本体：Positioner 按 (鼠标x, 行底y) 定位，越界自动钳制回窗口内。
        // 树序在遮罩之后、优先级更高，保证 hit test 与绘制都让菜单盖住遮罩。
        // 菜单是否显示完全由「可用菜单项列表是否为空」决定：当前唯一项
        // 「拉取到本地」需拉取资格检查通过才会进入列表。资格检查未通过、
        // 未完成或失败时列表为空，这里就不渲染菜单——不显示的原因是
        // 「没有可显示的菜单项」，而非「因权限问题隐藏菜单」；权限问题只
        // 参与拉取资格判断。
        let menu_overlay = self.menu.as_ref().zip(self.menu_pos).map(|(target, pos)| {
            deferred(
                Positioner::corner(Anchor::TopLeft, pos)
                    .margin(px(8.))
                    .occlude()
                    .child(context_menu(&t, target.clone(), cx)),
            )
            .with_priority(POPUP_PRIORITY)
        });
        gpui::div()
            .id("files-content")
            .relative()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .pt(px(metrics::PAGE_PT))
            .px(px(metrics::PAGE_PX))
            .pb(px(metrics::PAGE_PX))
            .child(
                panel::panel(&t)
                    .flex()
                    .flex_col()
                    .h_full()
                    .min_h(px(0.))
                    .child(
                        gpui::div()
                            .p(px(metrics::PAD))
                            .flex()
                            .flex_col()
                            .gap(px(metrics::GAP_SM))
                            .child(
                                gpui::div()
                                    .flex()
                                    .items_center()
                                    .gap(px(metrics::GAP_SM))
                                    .child(gpui::div().flex_1().min_w(px(0.)).child(input::field(
                                        "files-path",
                                        &self.path_input,
                                        Some(Icon::Folder),
                                        &t,
                                    )))
                                    .child(
                                        button::secondary_icon(
                                            "files-push-dir",
                                            Icon::Upload,
                                            text::text(DeviceText::PushDir),
                                            &t,
                                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                                this.push(true, cx);
                                            }),
                                        )
                                        .disabled(self.transfer_busy() || self.serial.is_none()),
                                    )
                                    .child(
                                        button::secondary_icon(
                                            "files-push-file",
                                            Icon::Upload,
                                            text::text(DeviceText::PushFile),
                                            &t,
                                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                                this.push(false, cx);
                                            }),
                                        )
                                        .disabled(self.transfer_busy() || self.serial.is_none()),
                                    ),
                            )
                            .children(self.error.as_ref().map(|error| {
                                gpui::div()
                                    .id("files-path-error")
                                    .pt(px(metrics::GAP_SM))
                                    .text_size(px(metrics::TEXT_SM))
                                    .text_color(t.error)
                                    .child(
                                        SharedString::from(error.clone()).test_text(error.clone()),
                                    )
                                    .test_support()
                            })),
                    )
                    .child(head)
                    .child(
                        gpui::div()
                            .id("files-directory-view")
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.))
                            .child(
                                self.scroll.render(
                                    scrollbar::ScrollbarIds {
                                        bar: "files-scrollbar",
                                        track: "files-scroll-track",
                                        thumb: "files-scroll-thumb",
                                        start: "files-scroll-up",
                                        end: "files-scroll-down",
                                    },
                                    gpui::div().id("files-scroll").child(
                                        gpui::div()
                                            .relative()
                                            .child(
                                                canvas(
                                                    {
                                                        let top = self.list_top.clone();
                                                        move |bounds, _window, _cx| {
                                                            top.set(bounds.origin.y);
                                                        }
                                                    },
                                                    |_, _, _, _| {},
                                                )
                                                .absolute()
                                                .size_full()
                                                .top_0()
                                                .left_0(),
                                            )
                                            .children(rows),
                                    ),
                                    &t,
                                    cx,
                                ),
                            )
                            .children(
                                (!self.loading
                                    && self.directory.loaded
                                    && self.directory.entries.is_empty())
                                .then(|| {
                                    gpui::div()
                                        .id("files-empty-state")
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .bottom_0()
                                        .top(px(if self.directory.path == "/" {
                                            0.
                                        } else {
                                            metrics::TABLE_ROW_H
                                        }))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            gpui::div()
                                                .id("files-empty-message")
                                                .font_family(t.sans.clone())
                                                .text_size(px(metrics::TEXT_SM))
                                                .text_color(t.text_faint)
                                                .child(
                                                    SharedString::from(text::text(
                                                        DeviceText::FilesEmpty,
                                                    ))
                                                    .test_text(text::text(DeviceText::FilesEmpty)),
                                                )
                                                .test_support(),
                                        )
                                        .test_support()
                                }),
                            )
                            .children(self.loading.then(|| loading_overlay(&t)))
                            .test_support(),
                    )
                    .children(self.transfer_bar(&t, cx)),
            )
            .children(scrim)
            .children(menu_overlay)
            .test_support()
    }
}

/// 右键上下文菜单：可用菜单项列表为空时调用方不会渲染此内容。
/// 当前唯一项为「拉取到本地」，其资格由异步拉取检查决定。
fn context_menu(
    t: &theme::AppTokens,
    target: MenuTarget,
    cx: &mut Context<FilesTab>,
) -> impl IntoElement {
    let path = target.path.clone();
    let name = target.name.clone();
    let is_dir = target.is_dir;
    gpui::div()
        .id("files-context-menu")
        .flex()
        .flex_col()
        .py(px(4.))
        .min_w(px(148.))
        .rounded(px(metrics::RADIUS))
        .bg(t.panel)
        .border_1()
        .border_color(t.border)
        .child(
            gpui::div()
                .id("files-menu-pull")
                .flex()
                .items_center()
                .gap(px(metrics::GAP_SM))
                .px(px(metrics::PAD))
                .py(px(6.))
                .cursor_pointer()
                .text_size(px(metrics::TEXT_MD))
                .text_color(t.text_secondary)
                .hover(|el| el.bg(t.hover))
                .child(button::svg_icon(Icon::Download, 14., t.primary))
                .child(
                    SharedString::from(text::text(DeviceText::PullTo))
                        .test_text(text::text(DeviceText::PullTo)),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.pull(
                        MenuTarget {
                            path: path.clone(),
                            name: name.clone(),
                            is_dir,
                        },
                        cx,
                    );
                }))
                .test_support(),
        )
        .test_support()
}

fn loading_overlay(t: &theme::AppTokens) -> impl IntoElement {
    gpui::div()
        .id("files-loading-overlay")
        .absolute()
        .inset_0()
        .occlude()
        .bg(t.panel)
        .flex()
        .flex_col()
        .child(
            gpui::div()
                .id("files-loading-skeleton")
                .px(px(metrics::PAD_X))
                .child(table::skeleton(
                    t,
                    &[0.85, 0.6, 0.75, 0.5, 0.9, 0.65, 0.4, 0.8],
                ))
                .test_support(),
        )
        .test_support()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::*;
    use gpui_kit::gpui::InputEvent as _;
    use gpui_kit::gpui::{
        AnyWindowHandle, App, Bounds, MouseButton, MouseDownEvent, MouseUpEvent, WindowBounds,
        WindowOptions, point, size,
    };
    use gpui_kit::test::TestWindowExt;
    use std::sync::Mutex;

    /// 传输测试桩配置：pullable 的返回、pick 的返回值与调用记录。
    #[derive(Default)]
    struct TransferStub {
        pullable: Option<Result<bool, String>>,
        local_files: Vec<String>,
        local_folders: Vec<String>,
        destination: Option<String>,
        picks: Vec<&'static str>,
        transfers: Vec<(&'static str, Vec<String>)>,
    }

    #[derive(Default)]
    struct Backend {
        requests: Mutex<Vec<(String, String)>>,
        transfer: Mutex<TransferStub>,
    }
    impl Backend {
        fn configure(&self, stub: TransferStub) {
            *self.transfer.lock().unwrap() = stub;
        }
        fn picks(&self) -> Vec<&'static str> {
            self.transfer.lock().unwrap().picks.clone()
        }
        fn transfers(&self) -> Vec<(&'static str, Vec<String>)> {
            self.transfer.lock().unwrap().transfers.clone()
        }
        fn transfers_record(&self, op: &'static str, names: &[String]) {
            self.transfer
                .lock()
                .unwrap()
                .transfers
                .push((op, names.to_vec()));
        }
    }
    impl DeviceBackend for Backend {
        fn files<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
            self.requests
                .lock()
                .unwrap()
                .push((serial.into(), path.into()));
            Box::pin(async move {
                match path {
                    "/missing" => Err("目录不存在".into()),
                    "/denied" => Err("权限不足".into()),
                    "/pending" => std::future::pending().await,
                    "/empty" => Ok(Vec::new()),
                    "/long" => Ok((0..200)
                        .map(|i| file(&format!("folder-{i:03}"), true, 0, i))
                        .collect()),
                    _ => Ok(vec![
                        file("z-dir", true, 0, 0),
                        file(".hidden", false, 200, 1),
                        file("a.txt", false, 10, 2),
                    ]),
                }
            })
        }
        fn pick_local_files(&self) -> Vec<String> {
            let mut stub = self.transfer.lock().unwrap();
            stub.picks.push("files");
            stub.local_files.clone()
        }
        fn pick_local_folders(&self) -> Vec<String> {
            let mut stub = self.transfer.lock().unwrap();
            stub.picks.push("folders");
            stub.local_folders.clone()
        }
        fn pick_local_destination(&self) -> Option<String> {
            let mut stub = self.transfer.lock().unwrap();
            stub.picks.push("destination");
            stub.destination.clone()
        }
        fn pullable<'a>(&self, _: &'a str, _: &'a str) -> DeviceTask<'a, bool> {
            let result = self
                .transfer
                .lock()
                .unwrap()
                .pullable
                .clone()
                .unwrap_or(Ok(true));
            Box::pin(async move { result })
        }
        fn push_files<'a>(
            &self,
            _: &'a str,
            _: &'a str,
            local_paths: Vec<String>,
            progress: TransferReporter,
            cancel: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            let names = local_paths
                .iter()
                .map(|path| path.rsplit(['/', '\\']).next().unwrap_or(path).into())
                .collect::<Vec<String>>();
            self.transfers_record("push", &names);
            Box::pin(async move {
                for (index, name) in names.iter().enumerate() {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        return Ok(TransferReport {
                            succeeded: names[..index].into(),
                            failed: Vec::new(),
                            cancelled: true,
                        });
                    }
                    progress(TransferProgress {
                        done: index,
                        total: names.len(),
                        current: name.clone(),
                        fraction: None,
                    });
                }
                Ok(TransferReport {
                    succeeded: names,
                    failed: Vec::new(),
                    cancelled: false,
                })
            })
        }
        fn pull_files<'a>(
            &self,
            _: &'a str,
            sources: Vec<PullSource>,
            _: &'a str,
            progress: TransferReporter,
            _: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            let names = sources
                .into_iter()
                .map(|source| source.path.rsplit('/').next().unwrap_or("").into())
                .collect::<Vec<String>>();
            self.transfers_record("pull", &names);
            Box::pin(async move {
                progress(TransferProgress {
                    done: 0,
                    total: names.len(),
                    current: names.first().cloned().unwrap_or_default(),
                    fraction: None,
                });
                Ok(TransferReport {
                    succeeded: names,
                    failed: Vec::new(),
                    cancelled: false,
                })
            })
        }
        fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>> {
            unimplemented!()
        }
        fn props<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
            unimplemented!()
        }
        fn permissions(&self, _: &str) -> Result<Vec<DevicePermission>, String> {
            unimplemented!()
        }
        fn framework_signature<'a>(
            &self,
            _: &'a str,
            _: crate::device::SignatureReporter,
        ) -> DeviceTask<'a, SignatureInfo> {
            unimplemented!()
        }
        fn disks<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DiskInfo>> {
            unimplemented!()
        }
        fn runtime<'a>(&self, _: &'a str) -> DeviceTask<'a, RuntimeInfo> {
            unimplemented!()
        }
        fn load_packages(&self, _: &str) -> Result<(), String> {
            unimplemented!()
        }
        fn kill_process(&self, _: &str, _: &str) -> Result<(), String> {
            unimplemented!()
        }
        fn action(&self, _: &str, _: &str) -> Result<(), String> {
            unimplemented!()
        }
        fn connect_wifi<'a>(&self, _: &'a str) -> DeviceTask<'a, String> {
            unimplemented!()
        }
        fn wifi_history(&self) -> Vec<String> {
            unimplemented!()
        }
        fn setting(&self, _: &str) -> Option<String> {
            unimplemented!()
        }
        fn save_setting(&self, _: &str, _: &str) {
            unimplemented!()
        }
    }

    fn file(name: &str, is_dir: bool, size: u64, modified: i64) -> DeviceFile {
        DeviceFile {
            name: name.into(),
            is_dir,
            size,
            modified,
            modified_text: "2026-11-25 10:00:00".into(),
            permissions: if is_dir { "drwxr-xr-x" } else { "-rw-r--r--" }.into(),
        }
    }

    fn setup(
        cx: &mut gpui_kit::TestAppContext,
    ) -> (AnyWindowHandle, Entity<FilesTab>, Arc<Backend>) {
        let backend = Arc::new(Backend::default());
        let (window, tab) = cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
            gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(720.), px(500.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| FilesTab::new(backend.clone(), window, cx)),
            )
            .unwrap()
        });
        cx.update(|cx| tab.update(cx, |tab, cx| tab.on_activate("one".into(), cx)));
        cx.run_until_parked();
        (window, tab, backend)
    }

    fn drive<R>(
        cx: &mut gpui_kit::TestAppContext,
        window: AnyWindowHandle,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            f(window, cx)
        })
        .unwrap()
    }

    fn double_click(window: &mut Window, id: &'static str, cx: &mut App) {
        let position = window.find(id).bounds().center();
        window.dispatch_event(
            MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count: 2,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count: 2,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    }

    #[test]
    fn paths_and_sizes() {
        assert_eq!(
            normalize_path("/sdcard/Download", "../DCIM/./"),
            Some("/sdcard/DCIM".into())
        );
        assert_eq!(normalize_path("/", "../../"), Some("/".into()));
        assert_eq!(normalize_path("/", ""), None);
        assert_eq!(normalize_path("/", "bad\0path"), None);
        assert_eq!(
            normalize_path("/", " 文件 ' 名.txt "),
            Some("/ 文件 ' 名.txt ".into())
        );
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(2048), "2.0 KiB");
    }

    #[gpui_kit::test]
    fn navigation_errors_and_device_memory(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-parent").is_none());
            assert!(window.try_find("files-entry-.hidden").is_some());
            assert_eq!(tab.read(cx).path_input.read(cx).value().as_ref(), "/");
            window.click("files-entry-z-dir", cx);
            assert_eq!(tab.read(cx).directory.path, "/");
            double_click(window, "files-entry-z-dir", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/z-dir");
            assert!(window.try_find("files-parent").is_some());
            window.click("files-path", cx);
            window.press("ctrl-a", cx);
            window.input("/missing", cx);
            window.press("enter", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/z-dir");
            assert_eq!(
                tab.read(cx).path_input.read(cx).value().as_ref(),
                "/missing"
            );
            assert!(window.try_find("files-path-error").is_some());
            assert!(window.try_find("files-entry-a.txt").is_some());
            double_click(window, "files-parent", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/");
            assert!(window.try_find("files-parent").is_none());
            double_click(window, "files-entry-a.txt", cx);
            tab.update(cx, |tab, cx| tab.open_directory("/empty".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-parent").is_some());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::FilesEmpty)
            ));
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/");
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("one".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/empty")
        });
        assert!(
            backend
                .requests
                .lock()
                .unwrap()
                .contains(&("one".into(), "/missing".into()))
        );
    }

    #[gpui_kit::test]
    fn parent_restores_row_135_without_reading_and_reentry_loads_again(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/long".into(), cx))
        });
        cx.run_until_parked();
        let offset = point(px(0.), px(-130. * metrics::TABLE_ROW_H));
        drive(cx, window, |window, cx| {
            window.click("files-sort-size", cx);
            tab.read(cx).scroll.handle.set_offset(offset);
            window.render_frame(cx);
            double_click(window, "files-entry-folder-135", cx);
            assert!(tab.read(cx).loading);
        });
        cx.run_until_parked();
        let count = backend.requests.lock().unwrap().len();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/long/folder-135");
            window.click("files-sort-modified", cx);
            double_click(window, "files-parent", cx);
            assert_eq!(tab.read(cx).directory.path, "/long");
            assert!(!tab.read(cx).loading);
            assert!(window.try_find("files-loading-overlay").is_none());
            assert!(tab.read(cx).sort == (SortKey::Size, true));
            assert_eq!(tab.read(cx).scroll.handle.offset(), offset);
            assert_eq!(backend.requests.lock().unwrap().len(), count);
            tab.update(cx, |tab, cx| tab.reload(cx));
            assert!(tab.read(cx).loading);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).scroll.handle.offset(), offset);
            assert_eq!(tab.read(cx).ancestors.len(), 1);
            double_click(window, "files-entry-folder-135", cx);
            assert!(tab.read(cx).loading);
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/long/folder-135");
            assert_eq!(tab.read(cx).scroll.handle.offset().y, px(0.));
        });
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/long/folder-135")
                .count(),
            2
        );
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/long")
                .count(),
            2
        );
    }

    #[gpui_kit::test]
    fn direct_ancestor_return_pops_children_and_cancels_pending_navigation(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        for path in ["/a", "/a/b", "/a/b/c"] {
            drive(cx, window, |_, cx| {
                tab.update(cx, |tab, cx| tab.open_directory(path.into(), cx))
            });
            cx.run_until_parked();
        }
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/pending".into(), cx))
        });
        cx.run_until_parked();
        let count = backend.requests.lock().unwrap().len();
        drive(cx, window, |window, cx| {
            window.click("files-path", cx);
            window.press("ctrl-a", cx);
            window.input("/a", cx);
            window.press("enter", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/a");
            assert_eq!(tab.read(cx).ancestors.len(), 1);
            assert!(!tab.read(cx).loading);
            assert!(window.try_find("files-loading-overlay").is_none());
            assert_eq!(backend.requests.lock().unwrap().len(), count);
            tab.update(cx, |tab, cx| tab.open_directory("/a/b".into(), cx));
        });
        cx.run_until_parked();
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/a/b")
                .count(),
            2
        );
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/missing".into(), cx))
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/a/b");
            assert_eq!(tab.read(cx).ancestors.len(), 2);
            tab.update(cx, |tab, cx| tab.open_directory("/ab".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).ancestors.len(), 1);
            tab.update(cx, |tab, cx| tab.open_directory("/a".into(), cx));
            assert!(
                tab.read(cx).loading,
                "a popped directory must be fetched again"
            );
        });
        cx.run_until_parked();
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/a")
                .count(),
            2
        );
    }

    #[gpui_kit::test]
    fn directory_stacks_are_separate_per_device(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        for path in ["/a", "/a/b"] {
            drive(cx, window, |_, cx| {
                tab.update(cx, |tab, cx| tab.open_directory(path.into(), cx))
            });
            cx.run_until_parked();
        }
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            })
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/other".into(), cx))
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("one".into(), cx);
            })
        });
        cx.run_until_parked();
        let count = backend.requests.lock().unwrap().len();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/a/b");
            double_click(window, "files-parent", cx);
            assert_eq!(tab.read(cx).directory.path, "/a");
            assert!(!tab.read(cx).loading);
            assert_eq!(backend.requests.lock().unwrap().len(), count);
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/other");
            assert_eq!(tab.read(cx).ancestors.len(), 1);
        });
    }

    #[gpui_kit::test]
    fn empty_message_is_centered_below_parent(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        for path in ["/", "/empty"] {
            drive(cx, window, |window, cx| {
                tab.update(cx, |tab, cx| {
                    tab.directory.path = path.into();
                    tab.directory.entries.clear();
                    cx.notify();
                });
                window.render_frame(cx);
                let region = window.find("files-directory-view").bounds();
                let empty = window.find("files-empty-state").bounds();
                let message = window.find("files-empty-message").bounds();
                let parent_height = if path == "/" {
                    px(0.)
                } else {
                    px(metrics::TABLE_ROW_H)
                };
                assert_eq!(empty.origin.y, region.origin.y + parent_height);
                assert_eq!(empty.size.height, region.size.height - parent_height);
                assert!((message.center().x - empty.center().x).abs() < px(1.));
                assert!((message.center().y - empty.center().y).abs() < px(1.));
                if path != "/" {
                    let parent = window.find("files-parent").bounds();
                    assert!(parent.origin.y + parent.size.height <= empty.origin.y);
                    double_click(window, "files-parent", cx);
                }
            });
        }
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/");
            assert!(window.try_find("files-empty-state").is_none());
        });
    }

    #[gpui_kit::test]
    fn loading_stays_in_directory_view_and_keeps_path_available(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        drive(cx, window, |window, cx| {
            tab.update(cx, |tab, cx| {
                tab.directory.entries = (0..100)
                    .map(|i| file(&format!("file-{i}"), false, i, 0))
                    .collect();
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            tab.read(cx)
                .scroll
                .handle
                .set_offset(point(px(0.), px(-1500.)));
            window.render_frame(cx);
            assert!(tab.read(cx).scroll.handle.offset().y < px(0.));
            tab.update(cx, |tab, cx| tab.open_directory("/pending".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            let content = window.find("files-directory-view").bounds();
            let overlay = window.find("files-loading-overlay").bounds();
            assert_eq!(overlay, content);
            let address = window.find("files-path").bounds();
            let header = window.find("files-sort-size").bounds();
            assert!(address.origin.y + address.size.height <= overlay.origin.y);
            assert!(header.origin.y + header.size.height <= overlay.origin.y);
            let skeleton = window.find("files-loading-skeleton").bounds();
            assert!(skeleton.origin.y >= overlay.origin.y);
            assert!(skeleton.size.width <= overlay.size.width);
            let sort = tab.read(cx).sort;
            window.click("files-sort-size", cx);
            assert!(
                tab.read(cx).sort != sort,
                "the header stays available while loading"
            );
            window.click("files-path", cx);
            window.press("ctrl-a", cx);
            window.input("/missing", cx);
            window.press("enter", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-loading-overlay").is_none());
            assert!(window.try_find("files-path-error").is_some());
            assert_eq!(tab.read(cx).directory.entries.len(), 100);
            assert!(tab.read(cx).scroll.handle.offset().y < px(0.));
        });
    }

    #[gpui_kit::test]
    fn sorting_and_cancelled_loading(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        drive(cx, window, |window, cx| {
            assert_eq!(
                tab.read(cx)
                    .sorted()
                    .iter()
                    .map(|f| f.name.as_str())
                    .collect::<Vec<_>>(),
                ["z-dir", ".hidden", "a.txt"]
            );
            window.click("files-sort-size", cx);
            assert_eq!(tab.read(cx).sorted()[1].name, "a.txt");
            window.click("files-sort-size", cx);
            assert_eq!(tab.read(cx).sorted()[0].name, "z-dir");
            assert_eq!(tab.read(cx).sorted()[1].name, ".hidden");
            window.click("files-sort-modified", cx);
            assert_eq!(tab.read(cx).sorted()[1].modified, 1);
            tab.update(cx, |tab, cx| tab.open_directory("/pending".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(tab.read(cx).loading);
            assert!(window.try_find("files-loading-skeleton").is_some());
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert!(!tab.read(cx).loading);
            assert_eq!(tab.read(cx).serial.as_deref(), Some("two"));
            assert_eq!(tab.read(cx).directory.path, "/");
        });
    }

    fn right_click(window: &mut Window, id: &'static str, cx: &mut App) {
        let position = window.find(id).bounds().center();
        window.dispatch_event(
            MouseDownEvent {
                position,
                button: MouseButton::Right,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                position,
                button: MouseButton::Right,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    }

    fn active_transfer(total: usize) -> ActiveTransfer {
        ActiveTransfer {
            serial: "one".into(),
            direction: TransferDirection::Push,
            done: 2,
            total,
            current: "a.txt".into(),
            fraction: None,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn transfer_ratio_covers_item_and_byte_progress() {
        assert_eq!(transfer_ratio(0, 1, None), 0.);
        assert!((transfer_ratio(3, 10, None) - 0.3).abs() < 1e-6);
        // 单文件：条走字节占比。
        assert!((transfer_ratio(0, 1, Some((50, 200))) - 0.25).abs() < 1e-6);
        // 多项：已完成项 + 当前项字节占比。
        assert!((transfer_ratio(1, 2, Some((50, 100))) - 0.75).abs() < 1e-6);
        // 旧远端文件偏大等异常读数钳制在 [0,1]。
        assert_eq!(transfer_ratio(0, 1, Some((999, 100))), 1.);
        assert_eq!(transfer_ratio(0, 0, None), 0.);
    }

    #[gpui_kit::test]
    fn context_menu_shown_only_when_pullable_check_passes(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        // 检查未通过（不可拉取）：可用菜单项为空 → 不渲染菜单。
        backend.configure(TransferStub {
            pullable: Some(Ok(false)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-context-menu").is_none());
            assert!(tab.read(cx).menu.is_none());
        });
        // 检查失败：同样没有可用项，不显示菜单，也不新增错误提示。
        backend.configure(TransferStub {
            pullable: Some(Err("设备离线".into())),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-context-menu").is_none());
            assert!(window.try_find("files-path-error").is_none());
        });
        // 检查通过：菜单与唯一菜单项出现；点击菜单项外的左键关闭菜单。
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-context-menu").is_some());
            assert!(window.try_find("files-menu-pull").is_some());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::PullTo)
            ));
            window.click("files-sort-name", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-context-menu").is_none());
        });
    }

    #[gpui_kit::test]
    fn context_menu_follows_mouse_position(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        let (click, row) = drive(cx, window, |window, cx| {
            let bounds = window.find("files-entry-a.txt").bounds();
            right_click(window, "files-entry-a.txt", cx);
            (bounds.center(), bounds)
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            let menu = window.find("files-context-menu").bounds();
            // 水平跟随鼠标 x，垂直仍锚定在被右键行的下方。
            assert!(
                (menu.origin.x - click.x).abs() < px(2.),
                "menu x={:?}, click x={:?}",
                menu.origin.x,
                click.x
            );
            assert!(
                (menu.origin.y - row.bottom()).abs() < px(2.),
                "menu y={:?}, row bottom={:?}",
                menu.origin.y,
                row.bottom()
            );
        });
    }

    #[gpui_kit::test]
    fn context_menu_stays_inside_window_on_right_edge(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            let bounds = window.find("files-entry-a.txt").bounds();
            let position = point(bounds.right() - px(5.), bounds.center().y);
            window.dispatch_event(
                MouseDownEvent {
                    position,
                    button: MouseButton::Right,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    position,
                    button: MouseButton::Right,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            let menu = window.find("files-context-menu").bounds();
            // 靠右点击：菜单整体左移贴边，仍完整可见。
            assert!(
                menu.right() <= px(720.) - px(8.) + px(1.) && menu.origin.x >= px(8.),
                "menu bounds={:?}",
                menu
            );
        });
    }

    #[gpui_kit::test]
    fn parent_row_has_no_context_menu(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        drive(cx, window, |_window, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/a".into(), cx))
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            right_click(window, "files-parent", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-context-menu").is_none());
        });
    }

    #[gpui_kit::test]
    fn scrim_swallows_outside_click(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        let sort_before = tab.update(cx, |tab, _cx| tab.sort);
        drive(cx, window, |window, cx| {
            window.click("files-sort-size", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-context-menu").is_none());
            assert!(window.try_find("files-menu-scrim").is_none());
        });
        // 遮罩吞掉了点击：排序未触发，与菜单打开前的状态一致。
        assert!(tab.update(cx, |tab, _cx| tab.sort) == sort_before);
    }

    #[gpui_kit::test]
    fn scrim_swallows_scroll(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        drive(cx, window, |_window, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/long".into(), cx))
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-folder-005", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            let position = window.find("files-entry-folder-005").bounds().center();
            window.dispatch_event(
                gpui::ScrollEvent {
                    position,
                    delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-120.))),
                    modifiers: Default::default(),
                    touch_phase: gpui::TouchPhase::Moved,
                    source: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-context-menu").is_none());
            assert!(window.try_find("files-menu-scrim").is_none());
        });
        // 遮罩吞掉了滚轮：列表滚动偏移保持为 0。
        assert_eq!(
            tab.update(cx, |tab, _cx| tab.scroll.handle.offset().y),
            px(0.)
        );
    }

    #[gpui_kit::test]
    fn pull_menu_item_picks_destination_then_starts_transfer(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            destination: Some("C:\\Downloads".into()),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            window.click("files-menu-pull", cx);
        });
        cx.run_until_parked();
        assert_eq!(backend.picks(), ["destination"]);
        assert_eq!(backend.transfers(), [("pull", vec!["a.txt".into()])]);
        drive(cx, window, |window, _cx| {
            // 拉取完成后结果条显示成功汇总。
            assert!(window.try_find("files-transfer-result").is_some());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::TransferPullDone)
            ));
            assert!(window.try_find("files-context-menu").is_none());
        });
    }

    /// 全部成功的结果条：显示 5s 倒计时，归零后播退出动画并自动移除。
    #[gpui_kit::test]
    fn successful_result_auto_dismisses_after_countdown(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            destination: Some("C:\\Downloads".into()),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            window.click("files-menu-pull", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-transfer-result").is_some());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                "5s"
            ));
        });
        cx.executor().advance_clock(Duration::from_secs(1));
        drive(cx, window, |window, _cx| {
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                "4s"
            ));
        });
        cx.executor().advance_clock(Duration::from_secs(4));
        drive(cx, window, |window, _cx| {
            // 倒计时归零：退出动画播放中，条仍在布局里，倒计时文字已撤下。
            assert!(window.try_find("files-transfer-result").is_some());
            assert!(!crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                "1s"
            ));
        });
        cx.executor().advance_clock(Duration::from_millis(200));
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-transfer-result").is_none());
        });
    }

    /// 含失败的结果条不自动消失；手动关闭同样播退出动画。
    #[gpui_kit::test]
    fn failed_result_stays_and_manual_close_animates(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _backend) = setup(cx);
        drive(cx, window, |window, cx| {
            tab.update(cx, |tab, _cx| {
                tab.outcomes.insert(
                    "one".into(),
                    TransferOutcome {
                        direction: TransferDirection::Pull,
                        report: TransferReport {
                            succeeded: Vec::new(),
                            failed: vec![TransferFailure {
                                name: "a.txt".into(),
                                error: "boom".into(),
                            }],
                            cancelled: false,
                        },
                    },
                );
            });
            window.render_frame(cx);
            assert!(window.try_find("files-transfer-result").is_some());
        });
        cx.executor().advance_clock(Duration::from_secs(6));
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-transfer-result").is_some());
            window.click("files-transfer-close", cx);
        });
        drive(cx, window, |window, _cx| {
            // 手动关闭也走 0.15s 退出动画。
            assert!(window.try_find("files-transfer-result").is_some());
        });
        cx.executor().advance_clock(Duration::from_millis(200));
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-transfer-result").is_none());
        });
    }

    #[gpui_kit::test]
    fn closing_destination_picker_does_not_start_transfer(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            destination: None,
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            window.click("files-menu-pull", cx);
        });
        cx.run_until_parked();
        assert_eq!(backend.transfers(), []);
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-transfer-result").is_none());
        });
    }

    #[gpui_kit::test]
    fn push_starts_transfer_and_shows_progress_bar(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            local_files: vec!["C:\\tmp\\a.txt".into(), "C:\\tmp\\b.log".into()],
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            window.click("files-push-file", cx);
        });
        cx.run_until_parked();
        assert_eq!(backend.picks(), ["files"]);
        assert_eq!(
            backend.transfers(),
            [("push", vec!["a.txt".into(), "b.log".into()])]
        );
        drive(cx, window, |window, cx| {
            // 完成后进度条切换为结果汇总。
            assert!(window.try_find("files-transfer-result").is_some());
            assert!(window.try_find("files-transfer-bar").is_none());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::TransferPushDone)
            ));
            // 结果可关闭（带退出动画）。
            window.click("files-transfer-close", cx);
        });
        cx.executor().advance_clock(Duration::from_millis(200));
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-transfer-result").is_none());
        });
    }

    #[gpui_kit::test]
    fn push_button_disabled_while_transferring(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        drive(cx, window, |window, cx| {
            tab.update(cx, |tab, cx| {
                tab.active = Some(active_transfer(5));
                cx.notify();
            });
            window.render_frame(cx);
            // 进行中：底部显示进度条与取消按钮，推送按钮禁用。
            assert!(window.try_find("files-transfer-bar").is_some());
            assert!(window.try_find("files-transfer-cancel").is_some());
            window.click("files-push-file", cx);
            window.click("files-push-dir", cx);
        });
        cx.run_until_parked();
        assert!(backend.picks().is_empty());
        drive(cx, window, |window, cx| {
            // 取消：置位取消标志，任务结束前按钮仍保持禁用。
            window.click("files-transfer-cancel", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |_window, cx| {
            assert!(
                tab.read(cx)
                    .active
                    .as_ref()
                    .unwrap()
                    .cancel
                    .load(std::sync::atomic::Ordering::Relaxed)
            );
        });
    }

    #[gpui_kit::test]
    fn pull_blocked_while_transferring_and_result_survives_tab_switch(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            tab.update(cx, |tab, cx| {
                tab.active = Some(active_transfer(3));
                cx.notify();
            });
            window.render_frame(cx);
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            // 传输进行中右键不弹出菜单。
            assert!(window.try_find("files-context-menu").is_none());
            tab.update(cx, |tab, cx| {
                tab.active = None;
                tab.outcomes.insert(
                    "one".into(),
                    TransferOutcome {
                        direction: TransferDirection::Pull,
                        report: TransferReport {
                            succeeded: vec!["a.txt".into()],
                            failed: vec![TransferFailure {
                                name: "z-dir".into(),
                                error: "同名类型冲突".into(),
                            }],
                            cancelled: true,
                        },
                    },
                );
                cx.notify();
            });
            window.render_frame(cx);
            assert!(window.try_find("files-transfer-result").is_some());
            // 切走再切回，结果仍可查看。
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-transfer-result").is_none());
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("one".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-transfer-result").is_some());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::TransferCancelled)
            ));
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                "z-dir：同名类型冲突"
            ));
        });
    }
}
