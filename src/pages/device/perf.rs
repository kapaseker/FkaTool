use crate::ui::interaction::PressFeedbackExt;

use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::input::{Input, InputEvent, InputState};
use gpui_kit::base::{DialogChangeReason, VirtualListScrollHandle, v_virtual_list};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, Focusable,
    InteractiveElement, IntoElement, ParentElement, Pixels, Render, SharedString, Size,
    StatefulInteractiveElement, Styled, Task, Window, px, size,
};
use gpui_kit::{AppContext, TestSupportExt};

use crate::device::{
    DeviceBackend, ProcessApps, ProcessInfo, RestartOutcome, RuntimeInfo, StopOutcome,
};
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::theme::{self, AppTokens};
use crate::ui::{
    button, dialog, input, list_row, metrics, panel, progress, scrollbar, select, table, toast,
};

use super::DeviceFailure;
use super::perf_detail::PerfDetailTab;

const INTERVALS: [u64; 5] = [1, 5, 10, 20, 50];
const PROCESS_ACTIONS_WIDTH: f32 = 96.;
fn interval_value(value: u64) -> String {
    if value % 10 == 0 {
        (value / 10).to_string()
    } else {
        format!("{}.{}", value / 10, value % 10)
    }
}
fn parse_interval(value: &str) -> Option<u64> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || !whole.bytes().all(|c| c.is_ascii_digit())
        || fraction.len() > 1
        || !fraction.bytes().all(|c| c.is_ascii_digit())
        || (value.contains('.') && fraction.is_empty())
    {
        return None;
    }
    let value =
        whole
            .parse::<u64>()
            .ok()?
            .checked_mul(10)?
            .checked_add(if fraction.is_empty() {
                0
            } else {
                fraction.parse().ok()?
            })?;
    (1..=600).contains(&value).then_some(value)
}
fn interval_labels() -> Vec<SharedString> {
    INTERVALS
        .iter()
        .map(|value| {
            SharedString::from(text::format(
                DeviceText::SecondsFmt,
                &[("secs", &interval_value(*value))],
            ))
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Pid,
    User,
    Cpu,
    Mem,
    Time,
    Args,
}

impl SortKey {
    const ALL: [SortKey; 6] = [
        SortKey::Pid,
        SortKey::User,
        SortKey::Cpu,
        SortKey::Mem,
        SortKey::Time,
        SortKey::Args,
    ];

    fn label(self) -> &'static str {
        match self {
            SortKey::Pid => text::text(DeviceText::ProcPid),
            SortKey::User => text::text(DeviceText::ProcUser),
            SortKey::Cpu => text::text(DeviceText::ProcCpu),
            SortKey::Mem => text::text(DeviceText::ProcMem),
            SortKey::Time => text::text(DeviceText::ProcTime),
            SortKey::Args => text::text(DeviceText::ProcArgs),
        }
    }

    fn key(self) -> &'static str {
        match self {
            SortKey::Pid => "pid",
            SortKey::User => "user",
            SortKey::Cpu => "cpu",
            SortKey::Mem => "mem",
            SortKey::Time => "time",
            SortKey::Args => "args",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.key() == key)
    }

    fn id(self) -> &'static str {
        match self {
            SortKey::Pid => "proc-sort-pid",
            SortKey::User => "proc-sort-user",
            SortKey::Cpu => "proc-sort-cpu",
            SortKey::Mem => "proc-sort-mem",
            SortKey::Time => "proc-sort-time",
            SortKey::Args => "proc-sort-args",
        }
    }

    fn width(self) -> Option<f32> {
        match self {
            SortKey::Pid | SortKey::Cpu | SortKey::Mem => Some(64.),
            SortKey::User => Some(82.),
            SortKey::Time => Some(92.),
            SortKey::Args => None,
        }
    }

    fn right(self) -> bool {
        !matches!(self, SortKey::User | SortKey::Args)
    }
}

/// 性能 Tab：CPU / 内存指标 + 轮询进程表 + 结束进程确认。
pub struct PerfTab {
    serial: Option<String>,
    backend: Arc<dyn DeviceBackend>,
    info: LoadState<RuntimeInfo>,
    interval: u64,
    interval_open: bool,
    interval_input: Entity<InputState>,
    interval_error: bool,
    sync_interval_input: bool,
    sort: (SortKey, bool),
    search: Entity<InputState>,
    query: String,
    processes: Vec<ProcessInfo>,
    filtered: Vec<usize>,
    row_sizes: Rc<Vec<Size<Pixels>>>,
    scroll: VirtualListScrollHandle,
    scroll_drag: scrollbar::DragState,
    scroll_overflow: bool,
    packages_loading: bool,
    process_apps: ProcessApps,
    process_actions: HashSet<(String, String)>,
    kill_target: Option<ProcessInfo>,
    /// 打开的进程详情页（独立整页，跨 rail 切换保留）。
    detail: Option<Entity<PerfDetailTab>>,
    /// 镜像详情页的失败态：嵌套实体 notify 不会冒泡，供 DevicePage 断联观察读取。
    detail_failure: Option<(String, String)>,
    dialog_focus: FocusHandle,
    session: u64,
    poll_task: Option<Task<()>>,
    manual_task: Option<Task<()>>,
    packages_task: Option<Task<()>>,
}

impl PerfTab {
    pub fn new(
        backend: Arc<dyn DeviceBackend>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| input::state(window, cx, text::text(DeviceText::ProcSearchPlaceholder)));
        input::style(&search, cx);
        cx.subscribe(&search, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = this.search.read(cx).value().to_lowercase();
                this.apply_filter();
                cx.notify();
            }
        })
        .detach();

        let interval_input = cx.new(|cx| {
            input::state(window, cx, "")
                .validate(|value, _| value.bytes().all(|c| c.is_ascii_digit() || c == b'.'))
        });
        input::style(&interval_input, cx);
        cx.subscribe_in(
            &interval_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.interval_error =
                        parse_interval(&this.interval_input.read(cx).value()).is_none();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.commit_interval(true, window, cx);
                    window.blur(cx);
                }
                InputEvent::Blur => this.commit_interval(true, window, cx),
                _ => {}
            },
        )
        .detach();
        Self {
            serial: None,
            backend,
            info: LoadState::Idle,
            interval: 10,
            interval_open: false,
            interval_input,
            interval_error: false,
            sync_interval_input: true,
            sort: (SortKey::Pid, true),
            search,
            query: String::new(),
            processes: Vec::new(),
            filtered: Vec::new(),
            row_sizes: Rc::new(Vec::new()),
            scroll: VirtualListScrollHandle::new(),
            scroll_drag: scrollbar::DragState::default(),
            scroll_overflow: false,
            packages_loading: false,
            process_apps: ProcessApps::default(),
            process_actions: HashSet::new(),
            kill_target: None,
            detail: None,
            detail_failure: None,
            dialog_focus: cx.focus_handle(),
            session: 0,
            poll_task: None,
            manual_task: None,
            packages_task: None,
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        // 详情页在场且设备未变：恢复详情轮询，列表暂停；换设备则关闭详情。
        if let Some(detail) = self.detail.clone() {
            if detail.read(cx).serial() == serial {
                self.serial = Some(serial);
                self.session += 1;
                detail.update(cx, |tab, cx| tab.on_activate(cx));
                cx.notify();
                return;
            }
            self.detail = None;
            self.detail_failure = None;
        }
        self.serial = Some(serial);
        self.session += 1;
        self.info = LoadState::Loading;
        self.process_apps = ProcessApps::default();
        self.kill_target = None;
        self.interval_open = false;
        self.load_prefs();
        self.sync_interval_input = true;
        self.start_polling(false, cx);
        self.load_process_apps(cx);
        cx.notify();
    }

    pub fn on_deactivate(&mut self, cx: &mut Context<Self>) {
        self.serial = None;
        self.session += 1;
        self.poll_task = None;
        self.manual_task = None;
        self.packages_task = None;
        self.kill_target = None;
        self.interval_open = false;
        if let Some(detail) = self.detail.clone() {
            detail.update(cx, |tab, _| tab.on_deactivate());
        }
    }

    pub fn detail_open(&self) -> bool {
        self.detail.is_some()
    }

    /// 原型 Dock 演示态：详情未开则用第一个应用进程打开，已开则立即重抓一轮。
    #[cfg(target_arch = "wasm32")]
    pub fn preview_open_or_reload_detail(&mut self, cx: &mut Context<Self>) {
        if let Some(detail) = self.detail.clone() {
            detail.update(cx, |tab, cx| tab.reload_now(cx));
            return;
        }
        let target = self.info.ready().and_then(|info| {
            info.processes
                .iter()
                .find(|process| process.android_app_uid().is_some())
                .cloned()
        });
        if let Some(target) = target {
            self.open_detail(target, cx);
        }
    }

    fn open_detail(&mut self, target: ProcessInfo, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        if self.detail.is_some() {
            return;
        }
        // 暂停列表轮询，保留已加载数据供返回时复用。
        self.session += 1;
        self.poll_task = None;
        self.manual_task = None;
        let backend = self.backend.clone();
        let weak = cx.entity().downgrade();
        let on_back: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            let _ = weak.update(cx, |this, cx| this.close_detail(window, cx));
        });
        let detail = cx.new(|cx| PerfDetailTab::new(backend, serial, target, on_back, cx));
        // 详情页失败态镜像到本 Tab，使 DevicePage 的断联观察能感知嵌套实体变化。
        cx.observe(&detail, |this, detail, cx| {
            this.detail_failure = detail.read(cx).device_failure();
            cx.notify();
        })
        .detach();
        detail.update(cx, |tab, cx| tab.on_activate(cx));
        self.detail = Some(detail);
        self.sync_detail_system(cx);
        cx.notify();
    }

    fn close_detail(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.detail = None;
        self.detail_failure = None;
        cx.notify();
        // 回到列表：立即抓取并恢复轮询。
        if self.serial.is_some() {
            self.start_polling(false, cx);
        }
    }

    /// 手动刷新：单次抓取，轮询循环不受影响。
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.load_process_apps(cx);
        self.reload_runtime(cx);
    }

    fn reload_runtime(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let session = self.session;
        let backend = self.backend.clone();
        self.manual_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.runtime(&serial).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.session != session {
                    return;
                }
                this.info = match result {
                    Ok(info) => LoadState::Ready(info),
                    Err(error) => LoadState::Failed(error),
                };
                this.refresh_rows();
                this.sync_detail_system(cx);
                cx.notify();
            });
        }));
    }

    fn load_prefs(&mut self) {
        if let Some(value) = self.backend.setting("runtime_refresh_interval")
            && let Some(secs) = parse_interval(&value)
        {
            self.interval = secs;
        }
        if let Some(value) = self.backend.setting("runtime_proc_sort") {
            let mut parts = value.splitn(2, ':');
            let key = parts
                .next()
                .and_then(SortKey::from_key)
                .unwrap_or(SortKey::Pid);
            let ascending = parts.next().map(|dir| dir != "desc").unwrap_or(true);
            self.sort = (key, ascending);
        }
    }

    /// `top` 轮询：每轮后台抓取 → 更新 → 等待刷新间隔；会话失效即退出。
    fn start_polling(&mut self, delay_first: bool, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let session = self.session;
        let backend = self.backend.clone();
        let initial_interval = self.interval;
        self.poll_task = Some(cx.spawn(async move |this, cx| {
            if delay_first {
                cx.background_executor()
                    .timer(Duration::from_millis(initial_interval * 100))
                    .await;
            }
            loop {
                let target = serial.clone();
                let backend = backend.clone();
                let result = cx
                    .background_spawn(async move { backend.runtime(&target).await })
                    .await;
                let alive = this
                    .update(cx, |this, cx| {
                        if this.session != session {
                            return false;
                        }
                        this.info = match result {
                            Ok(info) => LoadState::Ready(info),
                            Err(error) => LoadState::Failed(error),
                        };
                        this.refresh_rows();
                        this.sync_detail_system(cx);
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
                let interval = this.update(cx, |this, _| this.interval).unwrap_or(10);
                cx.background_executor()
                    .timer(Duration::from_millis(interval * 100))
                    .await;
            }
        }));
    }

    /// 系统信息刷新后，把系统占用快照喂给打开中的详情页（供占比条使用）。
    fn sync_detail_system(&self, cx: &mut Context<Self>) {
        let LoadState::Ready(info) = &self.info else {
            return;
        };
        let info = info.clone();
        if let Some(detail) = self.detail.clone() {
            detail.update(cx, |tab, cx| tab.set_system(&info, cx));
        }
    }

    fn set_interval(&mut self, value: u64, window: &mut Window, cx: &mut Context<Self>) {
        let changed = self.interval != value;
        self.interval = value;
        self.interval_error = false;
        self.interval_input.update(cx, |input, cx| {
            input.set_value(interval_value(value), window, cx)
        });
        self.backend
            .save_setting("runtime_refresh_interval", &interval_value(value));
        if changed && self.serial.is_some() {
            self.start_polling(true, cx);
        }
        cx.notify();
    }
    fn commit_interval(&mut self, blur: bool, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.interval_input.read(cx).value();
        if let Some(value) = parse_interval(&value) {
            self.set_interval(value, window, cx);
        } else if blur {
            self.interval_error = false;
            self.interval_input.update(cx, |input, cx| {
                input.set_value(interval_value(self.interval), window, cx)
            });
            cx.notify();
        } else {
            self.interval_error = true;
            cx.notify();
        }
    }

    fn load_process_apps(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let session = self.session;
        self.packages_loading = true;
        cx.notify();
        let backend = self.backend.clone();
        self.packages_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.process_apps(&serial) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.session != session {
                    return;
                }
                this.packages_loading = false;
                this.process_apps = result.unwrap_or_default();
                cx.notify();
            });
        }));
    }

    fn refresh_rows(&mut self) {
        self.processes = match self.info.ready() {
            Some(info) => sorted_processes(&info.processes, self.sort),
            None => Vec::new(),
        };
        self.apply_filter();
    }

    fn apply_filter(&mut self) {
        let query = self.query.as_str();
        self.filtered = if query.is_empty() {
            (0..self.processes.len()).collect()
        } else {
            self.processes
                .iter()
                .enumerate()
                .filter(|(_, proc)| {
                    proc.pid.to_lowercase().contains(query)
                        || proc.args.to_lowercase().contains(query)
                })
                .map(|(index, _)| index)
                .collect()
        };
        self.row_sizes = Rc::new(
            (0..self.filtered.len())
                .map(|_| size(px(0.), px(metrics::TABLE_ROW_H)))
                .collect(),
        );
    }

    fn toggle_sort(&mut self, key: SortKey, cx: &mut Context<Self>) {
        let ascending = if self.sort.0 == key {
            !self.sort.1
        } else {
            true
        };
        self.sort = (key, ascending);
        self.backend.save_setting(
            "runtime_proc_sort",
            &format!("{}:{}", key.key(), if ascending { "asc" } else { "desc" }),
        );
        self.refresh_rows();
        cx.notify();
    }

    fn process_row(&self, index: usize, t: &AppTokens, cx: &mut Context<Self>) -> AnyElement {
        let Some(proc) = self
            .filtered
            .get(index)
            .and_then(|row| self.processes.get(*row))
        else {
            return gpui::div().into_any_element();
        };

        let busy = self.serial.as_ref().is_some_and(|serial| {
            self.process_actions
                .contains(&(serial.clone(), proc.args.clone()))
        });
        let restart_target = proc.clone();
        let restart = cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.restart_process(restart_target.clone(), cx);
        });
        let target = proc.clone();
        let kill = cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.kill_target = Some(target.clone());
            window.focus(&this.dialog_focus, cx);
            cx.notify();
        });
        let detail_proc = proc.clone();
        let open_detail = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.open_detail(detail_proc.clone(), cx);
        });

        table::row(t)
            .child(table::td(
                SortKey::Pid.width(),
                true,
                true,
                proc.pid.clone(),
                t,
            ))
            .child(table::td(
                SortKey::User.width(),
                false,
                true,
                proc.user.clone(),
                t,
            ))
            .child(table::td(
                SortKey::Cpu.width(),
                true,
                true,
                format!("{:.1}", proc.cpu_percent),
                t,
            ))
            .child(table::td(
                SortKey::Mem.width(),
                true,
                true,
                format!("{:.1}", proc.mem_percent),
                t,
            ))
            .child(table::td(
                SortKey::Time.width(),
                true,
                true,
                proc.time.clone(),
                t,
            ))
            .child(table::td(
                SortKey::Args.width(),
                false,
                false,
                proc.args.clone(),
                t,
            ))
            .child(
                gpui::div()
                    .w(px(PROCESS_ACTIONS_WIDTH))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .pr(px(11.))
                    .gap(px(6.))
                    .when(proc.android_app_uid().is_some(), |row| {
                        row.child(
                            button::icon_small(
                                ElementId::from(format!("detail-{}", proc.pid)),
                                Icon::MoreVertical,
                                t.text_weak,
                                t,
                                open_detail,
                            )
                            .accessibility_label(text::text(DeviceText::ViewProcDetail)),
                        )
                    })
                    .when(
                        !busy
                            && self
                                .process_apps
                                .restartable
                                .iter()
                                .any(|app| app.matches(proc)),
                        |row| {
                            row.child(
                                button::icon_small(
                                    ElementId::from(format!("restart-{}", proc.pid)),
                                    Icon::Refresh,
                                    t.text_weak,
                                    t,
                                    restart,
                                )
                                .accessibility_label(text::text(DeviceText::RestartProcess)),
                            )
                        },
                    )
                    .when(self.process_apps.can_stop(proc), |row| {
                        row.child(
                            button::icon_small(
                                ElementId::from(format!("kill-{}", proc.pid)),
                                Icon::Stop,
                                t.error,
                                t,
                                kill,
                            )
                            .disabled(busy),
                        )
                    }),
            )
            .into_any_element()
    }

    fn metrics(&self, info: &RuntimeInfo, t: &AppTokens) -> Div {
        let cpu_user = info.cpu_user.clamp(0., 100.);
        let cpu_system = info.cpu_system.clamp(0., 100.);
        let cpu_idle = info.cpu_idle.clamp(0., 100.);
        let cpu_total = cpu_user + cpu_system;

        let mem_total = info.mem_total_kb as f64;
        let mem_used = info.mem_used_kb as f64;
        let mem_ratio = if mem_total > 0. {
            (mem_used / mem_total) as f32
        } else {
            0.
        };

        gpui::div()
            .flex()
            .gap(px(12.))
            .child(
                metric_card(t)
                    .child(metric_top(
                        text::text(DeviceText::CpuUsageTitle),
                        format!("{:.0}%", cpu_total),
                        t,
                        t.primary,
                    ))
                    .child(progress::stacked(
                        t,
                        &[(cpu_user / 100., t.primary), (cpu_system / 100., t.info)],
                    ))
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(legend(
                                &format!("{} {:.0}%", text::text(DeviceText::CpuUser), cpu_user),
                                t.primary,
                                t,
                            ))
                            .child(legend(
                                &format!(
                                    "{} {:.0}%",
                                    text::text(DeviceText::CpuSystem),
                                    cpu_system
                                ),
                                t.info,
                                t,
                            ))
                            .child(legend(
                                &format!("{} {:.0}%", text::text(DeviceText::CpuIdle), cpu_idle),
                                t.text_faint,
                                t,
                            )),
                    ),
            )
            .child(
                metric_card(t)
                    .child(metric_top(
                        text::text(DeviceText::MemUsageTitle),
                        format!(
                            "{} / {}",
                            format_kb(info.mem_used_kb),
                            format_kb(info.mem_total_kb)
                        ),
                        t,
                        t.info,
                    ))
                    .child(progress::bar(t, mem_ratio, t.info))
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(legend(
                                &format!(
                                    "{} {:.0}%",
                                    text::text(DeviceText::MemUsed),
                                    mem_ratio * 100.
                                ),
                                t.info,
                                t,
                            ))
                            .child(legend(
                                &format!(
                                    "{} {}",
                                    text::text(DeviceText::MemTotal),
                                    format_kb(info.mem_total_kb)
                                ),
                                t.text_faint,
                                t,
                            ))
                            .child(legend(
                                &format!(
                                    "{} {}",
                                    text::text(DeviceText::MemFree),
                                    format_kb(info.mem_free_kb)
                                ),
                                t.text_faint,
                                t,
                            )),
                    ),
            )
    }

    fn process_panel(&self, t: &AppTokens, cx: &mut Context<Self>) -> Div {
        let count = self.filtered.len();
        let search = gpui::div().w(px(200.)).child(input::field(
            "proc-search",
            &self.search,
            Some(Icon::Search),
            t,
            cx,
        ));

        let weak = cx.entity().downgrade();
        let pick: select::Picker = Rc::new(move |index, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.interval_open = false;
                this.set_interval(INTERVALS[index], window, cx);
            });
        });
        let toggle = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.interval_open = !this.interval_open;
            cx.notify();
        });
        let selected = INTERVALS
            .iter()
            .position(|value| *value == self.interval)
            .unwrap_or(usize::MAX);
        let trigger = gpui::div()
            .flex()
            .items_center()
            .h(px(26.))
            .rounded(px(4.))
            .border_1()
            .border_color(if self.interval_error {
                t.error
            } else {
                t.input_border
            })
            .bg(t.input_bg)
            .child(
                gpui::div()
                    .flex_1()
                    .min_w(px(0.))
                    .pl(px(8.))
                    .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                        if this
                            .interval_input
                            .read(cx)
                            .focus_handle(cx)
                            .is_focused(window)
                        {
                            this.commit_interval(true, window, cx);
                            window.blur(cx);
                        }
                    }))
                    .text_color(t.text)
                    .text_size(px(metrics::TEXT_SM))
                    .child(Input::new(&self.interval_input)),
            )
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_SM))
                    .text_color(t.text_faint)
                    .child("s"),
            )
            .child(
                gpui::div()
                    .id("interval-arrow")
                    .h_full()
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .cursor_pointer()
                    .press_feedback(t.pressed)
                    .on_click(toggle)
                    .child(button::svg_icon(
                        Icon::CaretDown,
                        metrics::ICON_SM,
                        t.text_faint,
                    ))
                    .test_support(),
            );
        let right = gpui::div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.sans.clone())
                    .text_color(t.text_weak)
                    .child(text::text(DeviceText::RefreshInterval)),
            )
            .child(select::dropdown_with_trigger(
                "proc-interval",
                trigger.into_any_element(),
                self.interval_open,
                selected,
                interval_labels(),
                84.,
                t,
                pick,
            ))
            .when(self.interval_error, |d| {
                d.child(
                    gpui::div()
                        .text_size(px(metrics::TEXT_SM))
                        .text_color(t.error)
                        .child("0.1–60，步长 0.1"),
                )
            })
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_XS))
                    .font_family(t.sans.clone())
                    .text_color(t.text_faint)
                    .child(text::format(
                        CommonText::ItemCount,
                        &[("count", &count.to_string())],
                    )),
            );

        let left = gpui::div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(panel::title(text::text(DeviceText::ProcessListTitle), t))
            .child(search);

        let mut head = table::head(t).when(self.scroll_overflow, |head| head.pr(px(14.)));
        for key in SortKey::ALL {
            let listener = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.toggle_sort(key, cx);
            });
            let sorted = match self.sort {
                (current, ascending) if current == key => Some(ascending),
                _ => None,
            };
            head = head.child(table::sort_th(
                key.id(),
                key.label(),
                key.width(),
                key.right(),
                true,
                sorted,
                t,
                listener,
            ));
        }
        head = head.child(table::th("", Some(PROCESS_ACTIONS_WIDTH), false, false, t));

        let hint = if self.filtered.is_empty() {
            let text = if self.processes.is_empty() {
                text::text(DeviceText::NoRuntimeInfo)
            } else {
                text::text(DeviceText::NoMatchingProcess)
            };
            Some(table::hint(t, text).pl(px(metrics::PAD)))
        } else {
            None
        };

        let list = v_virtual_list(
            cx.entity().clone(),
            "proc-list",
            self.row_sizes.clone(),
            |this, range, _window, cx| {
                let t = theme::app(cx);
                range
                    .map(|index| this.process_row(index, &t, cx))
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.scroll);

        let mut body = gpui::div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .children(hint);
        let weak = cx.entity().downgrade();
        let notify: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
            let _ = weak.update(cx, |_, cx| cx.notify());
        });
        body = body.child(
            gpui::div()
                .flex()
                .flex_1()
                .min_h(px(0.))
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w(px(0.))
                        .min_h(px(0.))
                        .on_children_prepainted({
                            let weak = cx.entity().downgrade();
                            move |_, _, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    let overflow = this.scroll.max_offset().y > px(0.5);
                                    if this.scroll_overflow != overflow {
                                        this.scroll_overflow = overflow;
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        .child(list),
                )
                .children(self.scroll_overflow.then(|| {
                    scrollbar::scrollbar(
                        scrollbar::ScrollbarIds {
                            bar: "proc-scrollbar",
                            track: "proc-scroll-track",
                            thumb: "proc-scroll-thumb",
                            start: "proc-scroll-up",
                            end: "proc-scroll-down",
                        },
                        scrollbar::Axis::Vertical,
                        self.scroll.base_handle(),
                        self.scroll_drag.clone(),
                        notify,
                        t,
                    )
                })),
        );

        let mut content = panel::panel(t)
            .flex_1()
            .min_h(px(0.))
            .child(panel::head(t, left, right));
        if self.packages_loading {
            content = content.child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(14.))
                    .py(px(6.))
                    .bg(t.info_bg)
                    .border_b_1()
                    .border_color(t.border)
                    .child(list_row::dot(t.info, 6.))
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_SM))
                            .font_family(t.sans.clone())
                            .text_color(t.text_weak)
                            .child(text::text(DeviceText::PackagesLoading)),
                    ),
            );
        }
        content.child(head).child(body)
    }

    fn kill_dialog(&self, t: &AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let target = self.kill_target.clone()?;

        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.kill_target = None;
            cx.notify();
        });
        let confirm = cx.listener(|this, _: &ClickEvent, _window, cx| this.confirm_kill(cx));

        let footer = gpui::div()
            .flex()
            .gap(px(8.))
            .child(button::secondary(
                "kill-cancel",
                text::text(CommonText::Cancel),
                t,
                cancel,
            ))
            .child(button::primary(
                "kill-confirm",
                text::text(DeviceText::KillConfirmAction),
                t,
                confirm,
            ));

        let body = gpui::div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_MD))
                    .font_family(t.sans.clone())
                    .text_color(t.text)
                    .child(target.args.clone()),
            )
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.sans.clone())
                    .text_color(t.text_faint)
                    .child(text::format(
                        DeviceText::KillSummary,
                        &[("pid", &target.pid), ("user", &target.user)],
                    )),
            )
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.sans.clone())
                    .text_color(t.text_secondary)
                    .child(text::text(DeviceText::KillConfirmMessage)),
            )
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.sans.clone())
                    .text_color(t.warning)
                    .child(text::text(DeviceText::KillConfirmRisk)),
            );

        let close = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.kill_target = None;
            cx.notify();
        });
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, _window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| {
                        this.kill_target = None;
                        cx.notify();
                    });
                }
            };

        Some(
            dialog::modal(
                cx,
                text::text(DeviceText::KillConfirmTitle),
                body,
                Some(footer),
                t,
                self.dialog_focus.clone(),
                close,
                on_open_change,
            )
            .into_any_element(),
        )
    }

    fn restart_process(&mut self, target: ProcessInfo, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let key = (serial.clone(), target.args.clone());
        if !self
            .process_apps
            .restartable
            .iter()
            .any(|app| app.matches(&target))
            || !self.process_actions.insert(key.clone())
        {
            return;
        }
        cx.notify();
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let name = target.args.clone();
            let selected = target.clone();
            let result = cx
                .background_spawn(async move { backend.restart_process(&serial, &target) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.process_actions.remove(&key);
                if this.serial.as_ref() == Some(&key.0) {
                    match result {
                        Ok(RestartOutcome::DidNotStop) => {
                            this.process_apps.exclude(&selected);
                            this.reload_runtime(cx);
                        }
                        Ok(RestartOutcome::Restarted) => this.reload_runtime(cx),
                        Err(_) => this.reload(cx),
                    }
                }
                match result {
                    Ok(RestartOutcome::Restarted) => toast::success(
                        window,
                        cx,
                        text::format(DeviceText::RestartSuccess, &[("name", &name)]),
                    ),
                    Ok(RestartOutcome::DidNotStop) => {
                        toast::error(window, cx, text::text(DeviceText::RestartDidNotStop))
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        text::format(DeviceText::RestartFailed, &[("error", &error)]),
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn confirm_kill(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.kill_target.take() else {
            return;
        };
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let key = (serial.clone(), target.args.clone());
        cx.notify();
        if !self.process_apps.can_stop(&target) || !self.process_actions.insert(key.clone()) {
            return;
        }

        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let selected = target.clone();
            let result = cx
                .background_spawn(async move { backend.kill_process(&serial, &target) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.process_actions.remove(&key);
                if this.serial.as_ref() == Some(&key.0) {
                    if matches!(result, Ok(StopOutcome::StillRunning)) {
                        this.process_apps.exclude(&selected);
                    }
                    this.reload_runtime(cx);
                }
                match result {
                    Ok(StopOutcome::Stopped) => toast::success(
                        window,
                        cx,
                        text::format(DeviceText::KillSuccess, &[("name", &selected.args)]),
                    ),
                    Ok(StopOutcome::StillRunning) => toast::error(
                        window,
                        cx,
                        text::format(
                            DeviceText::KillFailed,
                            &[("error", text::text(DeviceText::RestartDidNotStop))],
                        ),
                    ),
                    Err(error) => toast::error(
                        window,
                        cx,
                        text::format(DeviceText::KillFailed, &[("error", &error)]),
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub(crate) fn metric_card(t: &AppTokens) -> Div {
    gpui::div()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(4.))
        .border_1()
        .border_color(t.border)
        .bg(t.panel)
}

pub(crate) fn metric_top(
    label: &'static str,
    value: String,
    t: &AppTokens,
    color: gpui::Hsla,
) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            gpui::div()
                .text_size(px(metrics::TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(
            gpui::div()
                .text_size(px(metrics::TEXT_XL))
                .font_family(t.sans.clone())
                .text_color(color)
                .child(value),
        )
}

pub(crate) fn legend(label: &str, color: gpui::Hsla, t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(list_row::dot(color, 5.))
        .child(
            gpui::div()
                .text_size(px(metrics::TEXT_XS))
                .font_family(t.sans.clone())
                .line_height(gpui::relative(metrics::TEXT_LINE_HEIGHT))
                .text_color(t.text_faint)
                .child(label.to_string()),
        )
}

pub(crate) fn format_kb(kb: u64) -> String {
    let mb = kb as f64 / 1024.;
    if mb >= 1024. {
        format!("{:.1} GB", mb / 1024.)
    } else {
        format!("{:.0} MB", mb)
    }
}

fn parse_time(text: &str) -> u64 {
    text.split(':')
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .fold(0, |acc, part| acc * 60 + part)
}

fn sorted_processes(processes: &[ProcessInfo], sort: (SortKey, bool)) -> Vec<ProcessInfo> {
    let mut rows = processes.to_vec();
    let (key, ascending) = sort;
    rows.sort_by(|a, b| {
        let ordering = match key {
            SortKey::Pid => a
                .pid
                .parse::<i64>()
                .unwrap_or(0)
                .cmp(&b.pid.parse::<i64>().unwrap_or(0)),
            SortKey::User => a.user.cmp(&b.user),
            SortKey::Cpu => a.cpu_percent.total_cmp(&b.cpu_percent),
            SortKey::Mem => a.mem_percent.total_cmp(&b.mem_percent),
            SortKey::Time => parse_time(&a.time).cmp(&parse_time(&b.time)),
            SortKey::Args => a.args.cmp(&b.args),
        };
        if ascending {
            ordering
        } else {
            ordering.reverse()
        }
    });
    rows
}

impl Render for PerfTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.sync_interval_input {
            self.sync_interval_input = false;
            self.interval_input.update(cx, |input, cx| {
                input.set_value(interval_value(self.interval), window, cx)
            });
        }
        let t = theme::app(cx);
        if self.serial.is_none() {
            return panel::centered(&t, text::text(DeviceText::SelectDeviceFirst))
                .into_any_element();
        }
        if let Some(detail) = self.detail.clone() {
            return detail.into_any_element();
        }

        let content: AnyElement = match &self.info {
            LoadState::Idle | LoadState::Loading => gpui::div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .pt(px(metrics::PAGE_PT))
                .px(px(metrics::PAGE_PX))
                .pb(px(metrics::PAGE_PX))
                .child(
                    gpui::div()
                        .flex()
                        .gap(px(12.))
                        .child(
                            metric_card(&t)
                                .child(table::skeleton(&t, &[0.4, 0.9, 0.6]))
                                .into_any_element(),
                        )
                        .child(
                            metric_card(&t)
                                .child(table::skeleton(&t, &[0.4, 0.9, 0.6]))
                                .into_any_element(),
                        ),
                )
                .child(
                    panel::panel(&t)
                        .flex_1()
                        .min_h(px(0.))
                        .child(panel::head(
                            &t,
                            panel::title(text::text(DeviceText::ProcessListTitle), &t),
                            panel::meta(text::text(DeviceText::LoadingRuntimeInfo), &t),
                        ))
                        .child(
                            gpui::div()
                                .p(px(14.))
                                .child(table::skeleton(&t, &[0.7, 0.4, 0.6, 0.9, 0.5])),
                        ),
                )
                .into_any_element(),
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                gpui::div()
                    .pt(px(metrics::PAGE_PT))
                    .px(px(metrics::PAGE_PX))
                    .pb(px(metrics::PAGE_PX))
                    .child(panel::panel(&t).p(px(18.)).child(table::error(
                        &t,
                        error.clone(),
                        retry,
                    )))
                    .into_any_element()
            }
            LoadState::Ready(info) => {
                let metrics = self.metrics(info, &t);
                let panel = self.process_panel(&t, cx);
                gpui::div()
                    .h_full()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .pt(px(metrics::PAGE_PT))
                    .px(px(metrics::PAGE_PX))
                    .pb(px(metrics::PAGE_PX))
                    .child(metrics)
                    .child(panel)
                    .into_any_element()
            }
        };

        gpui::div()
            .h_full()
            .w_full()
            .child(content)
            .children(self.kill_dialog(&t, cx))
            .into_any_element()
    }
}

impl super::DeviceFailure for PerfTab {
    fn device_failure(&self) -> Option<(String, String)> {
        if let LoadState::Failed(error) = &self.info {
            return Some((self.serial.clone()?, error.clone()));
        }
        self.detail_failure.clone()
    }
}

#[cfg(test)]
mod interval_tests {
    use super::{ProcessInfo, SortKey, interval_value, parse_interval, sorted_processes};
    #[gpui_kit::test]
    fn commits_and_restores_interval(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::AppContext;
        use std::sync::Arc;
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(cx, None, |window, cx| {
            let db = Arc::new(crate::db::Db::in_memory().unwrap());
            cx.new(|cx| {
                super::PerfTab::new(
                    Arc::new(crate::device::NativeDeviceBackend::new(db)),
                    window,
                    cx,
                )
            })
        });
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.interval_input
                    .update(cx, |input, cx| input.set_value("0.5", window, cx));
                tab.commit_interval(false, window, cx);
                assert_eq!(tab.interval, 5);
                tab.interval_input
                    .update(cx, |input, cx| input.set_value("61", window, cx));
                tab.commit_interval(false, window, cx);
                assert!(tab.interval_error);
                assert_eq!(tab.interval, 5);
                tab.commit_interval(true, window, cx);
                assert!(!tab.interval_error);
                assert_eq!(tab.interval_input.read(cx).value(), "0.5");
            });
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn process_scrollbar_tracks_overflow(cx: &mut gpui_kit::TestAppContext) {
        use super::*;
        use gpui_kit::AppContext;
        use gpui_kit::test::TestWindowExt;
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(cx, None, |window, cx| {
            let db = Arc::new(crate::db::Db::in_memory().unwrap());
            cx.new(|cx| {
                PerfTab::new(
                    Arc::new(crate::device::NativeDeviceBackend::new(db)),
                    window,
                    cx,
                )
            })
        });
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("fixture".into());
                tab.process_apps.stoppable.extend([
                    (10152, "com.example.app".into()),
                    (10152, "com.example.worker".into()),
                ]);
                tab.process_apps.restartable = vec![crate::device::RestartableApp {
                    package: "com.example.app".into(),
                    component: "com.example.app/.MainActivity".into(),
                    uid: 10152,
                }];
                tab.info = LoadState::Ready(RuntimeInfo {
                    processes: (0..100)
                        .map(|index| ProcessInfo {
                            pid: index.to_string(),
                            user: "u0_a152".into(),
                            args: match index {
                                0 => "com.example.app",
                                1 => "system_server",
                                2 => "com.example.worker",
                                3 => "com.example.app:remote",
                                _ => "",
                            }
                            .into(),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                });
                tab.refresh_rows();
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("proc-scrollbar").is_some());
            let restart = window
                .try_find("restart-0")
                .expect("restartable app action")
                .bounds();
            let kill = window.try_find("kill-0").expect("stop action").bounds();
            let kill_only = window
                .try_find("kill-2")
                .expect("stop-only action")
                .bounds();
            assert_eq!(restart.size, size(px(22.), px(22.)));
            assert_eq!(restart.size, kill.size);
            assert_eq!(restart.center().y, kill.center().y);
            assert!(restart.origin.x < kill.origin.x);
            assert_eq!(kill.origin.x, kill_only.origin.x);
            assert!(window.try_find("restart-1").is_none());
            assert!(window.try_find("kill-1").is_none());
            assert!(window.try_find("restart-2").is_none());
            assert!(window.try_find("kill-3").is_none());
            assert!(window.try_find("proc-scroll-thumb").is_some());
            window.click("proc-scroll-down", cx);
            assert!(tab.read(cx).scroll.offset().y < px(0.));
            tab.update(cx, |tab, cx| {
                tab.query = "no-matching-process".into();
                tab.apply_filter();
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("proc-scrollbar").is_none());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn interval_blurs_on_enter_and_outside_click(cx: &mut gpui_kit::TestAppContext) {
        use super::*;
        use gpui_kit::AppContext;
        use gpui_kit::test::TestWindowExt;
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(cx, None, |window, cx| {
            let db = Arc::new(crate::db::Db::in_memory().unwrap());
            cx.new(|cx| {
                PerfTab::new(
                    Arc::new(crate::device::NativeDeviceBackend::new(db)),
                    window,
                    cx,
                )
            })
        });
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, _cx| {
                tab.serial = Some("fixture".into());
                tab.info = LoadState::Ready(RuntimeInfo::default());
            });
            window.render_frame(cx);
            tab.update(cx, |tab, cx| {
                tab.interval_input.update(cx, |input, cx| {
                    input.set_value("61", window, cx);
                    input.focus(window, cx);
                })
            });
        })
        .unwrap();
        cx.update_window(window, |_, window, cx| {
            window.press("enter", cx);
        })
        .unwrap();
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                assert!(
                    !tab.interval_input
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                );
                assert_eq!(tab.interval_input.read(cx).value(), "1");
                tab.interval_input.update(cx, |input, cx| {
                    input.set_value("0", window, cx);
                    input.focus(window, cx);
                });
            });
            window.render_frame(cx);
            window.click("interval-arrow", cx);
        })
        .unwrap();
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                assert!(
                    !tab.interval_input
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                );
                assert_eq!(tab.interval_input.read(cx).value(), "1");
                assert!(tab.interval_open);
            });
        })
        .unwrap();
    }

    #[test]
    fn sorts_processes_by_args() {
        let rows = vec![
            ProcessInfo {
                pid: "1".into(),
                args: "system_server".into(),
                ..Default::default()
            },
            ProcessInfo {
                pid: "2".into(),
                args: "com.example.app".into(),
                ..Default::default()
            },
        ];
        let sorted = sorted_processes(&rows, (SortKey::Args, true));
        assert_eq!(sorted[0].args, "com.example.app");
        let sorted = sorted_processes(&rows, (SortKey::Args, false));
        assert_eq!(sorted[0].args, "system_server");
    }

    #[test]
    fn validates_refresh_intervals() {
        for (input, expected) in [
            ("0.1", Some(1)),
            ("0.5", Some(5)),
            ("1", Some(10)),
            ("60", Some(600)),
            ("0", None),
            ("60.1", None),
            ("0.15", None),
            ("1..2", None),
            ("", None),
            ("-1", None),
            ("1.", None),
        ] {
            assert_eq!(parse_interval(input), expected, "{input}");
        }
        assert_eq!(interval_value(5), "0.5");
        assert_eq!(interval_value(10), "1");
    }

    #[gpui_kit::test]
    fn three_dot_opens_process_detail(cx: &mut gpui_kit::TestAppContext) {
        use super::*;
        use crate::device::{MemCategory, ProcessDetail};
        use gpui_kit::AppContext;
        use gpui_kit::test::TestWindowExt;
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(cx, None, |window, cx| {
            let db = Arc::new(crate::db::Db::in_memory().unwrap());
            cx.new(|cx| {
                PerfTab::new(
                    Arc::new(crate::device::NativeDeviceBackend::new(db)),
                    window,
                    cx,
                )
            })
        });
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("fixture".into());
                tab.info = LoadState::Ready(RuntimeInfo {
                    processes: vec![
                        ProcessInfo {
                            pid: "100".into(),
                            user: "u0_a152".into(),
                            args: "com.example.app".into(),
                            ..Default::default()
                        },
                        ProcessInfo {
                            pid: "200".into(),
                            user: "root".into(),
                            args: "kworker".into(),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                });
                tab.refresh_rows();
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(
                window.try_find("detail-100").is_some(),
                "app row must expose detail entry"
            );
            assert!(
                window.try_find("detail-200").is_none(),
                "non-app row must not"
            );
            window.click("detail-100", cx);
            assert!(tab.read(cx).detail.is_some());
            let detail = tab.read(cx).detail.clone().unwrap();
            // 停掉轮询任务，避免其覆盖手动注入的状态。
            detail.update(cx, |d, _cx| d.session += 1000);
            detail.update(cx, |d, _cx| {
                d.state = LoadState::Ready(ProcessDetail {
                    user: "u0_a152".into(),
                    uid: Some(10152),
                    categories: vec![MemCategory {
                        name: "TOTAL".into(),
                        pss_kb: 100,
                        ..Default::default()
                    }],
                    ..Default::default()
                });
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("perf-detail-crumb").is_some());
            assert!(window.try_find("proc-detail-scroll").is_some());
            detail.update(cx, |d, _cx| d.state = LoadState::Failed("boom".into()));
            window.render_frame(cx);
            assert!(window.try_find("proc-detail-scroll").is_none());
            assert!(window.try_find("perf-detail-refresh").is_some());
            detail.update(cx, |d, _cx| d.gone = true);
            window.render_frame(cx);
            assert!(window.try_find("perf-detail-gone").is_some());
            // 消失态下重新抓取必须恢复轮询，否则 Dock 演示态与刷新按钮全部卡死。
            detail.update(cx, |d, cx| d.reload_now(cx));
            assert!(!detail.read(cx).gone);
            window.render_frame(cx);
            assert!(window.try_find("perf-detail-gone").is_none());
            window.click("perf-detail-back", cx);
            assert!(tab.read(cx).detail.is_none());
        })
        .unwrap();
    }
}
