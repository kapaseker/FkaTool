use crate::ui::interaction::PressFeedbackExt;

use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use gpui_kit::base::{
    POPUP_PRIORITY, Positioner, TestTextExt,
    input::{InputEvent, InputState},
};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, Anchor, Animation, AnimationExt, AnyElement, App, ClickEvent, Context, DragMoveEvent,
    Entity, ExternalPaths, FileDropEvent, InteractiveElement, IntoElement, MouseDownEvent,
    ParentElement, Pixels, Point, Render, ScrollEvent, SharedString, StatefulInteractiveElement,
    Styled, Task, Window, anchored, canvas, deferred, ease_in_out, point, px,
};
use gpui_kit::{AppContext, TestSupportExt};

use crate::device::{
    DeviceBackend, DeviceFile, FileOperation, FileOutcome, PullSource, TransferDirection,
    TransferFailure, TransferProgress, TransferReport, TransferReporter,
};
use crate::resource::{
    icons::Icon,
    text::{self, CommonText, DeviceText},
};
use crate::ui::{
    button, dialog, input, metrics, panel, scrollbar, table, theme,
    toast::{self, TaskResult, TaskToast},
};

const MODIFIED_W: f32 = 184.;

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

fn transfer_detail(done: usize, total: usize, current: &str) -> String {
    if current.is_empty() {
        format!("{done}/{total}")
    } else {
        text::format(
            DeviceText::TransferProgressFmt,
            &[
                ("done", &done.to_string()),
                ("total", &total.to_string()),
                ("current", current),
            ],
        )
    }
}

fn show_transfer_result(
    toast: TaskToast,
    direction: TransferDirection,
    report: TransferReport,
    cx: &mut App,
) {
    let completed_title = match direction {
        TransferDirection::Push => DeviceText::TransferPushDone,
        TransferDirection::Pull => DeviceText::TransferPullDone,
    };
    let (result, title) = if report.cancelled {
        (TaskResult::Cancelled, DeviceText::TransferCancelled)
    } else if report.failed.is_empty() {
        (TaskResult::Success, completed_title)
    } else {
        (TaskResult::Error, completed_title)
    };
    let summary = text::format(
        DeviceText::TransferResultFmt,
        &[
            ("ok", &report.succeeded.len().to_string()),
            ("fail", &report.failed.len().to_string()),
        ],
    );
    let failures = report
        .failed
        .into_iter()
        .map(|failure| {
            text::format(
                DeviceText::TransferFailedItemFmt,
                &[("name", &failure.name), ("error", &failure.error)],
            )
            .into()
        })
        .collect();
    toast.finish(result, text::text(title), summary, failures, cx);
}

/// 文件行的右键操作目标。
#[derive(Clone)]
struct MenuTarget {
    path: String,
    name: String,
    is_dir: bool,
    is_apk: bool,
    parent_write_denied: bool,
}

#[derive(Clone, Copy)]
enum FileAction {
    CopyPath,
    NewFolder,
    Install,
    Pull,
    Select(FileOperation),
    Paste(FileOperation),
    Delete,
}

#[derive(Clone)]
struct FileMenu {
    target: MenuTarget,
    actions: Vec<FileAction>,
}

enum Confirmation {
    Delete(MenuTarget),
    Overwrite,
}

enum QueuedSource {
    Push(String),
    Pull(PullSource),
}

struct QueuedTransfer {
    direction: TransferDirection,
    serial: String,
    target_dir: String,
    source: QueuedSource,
    removed: Arc<AtomicBool>,
    toast: Option<TaskToast>,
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
    loading_path: Option<String>,
    generation: u64,
    task: Option<Task<()>>,
    sort: (SortKey, bool),
    scroll: scrollbar::VerticalScroll,
    transfer_queue: VecDeque<QueuedTransfer>,
    queue_running: bool,
    installing: HashSet<(String, String)>,
    deleting: HashSet<(String, String)>,
    confirmation: Option<Confirmation>,
    pending: Option<(FileOperation, MenuTarget)>,
    transferring: bool,
    dialog_focus: gpui::FocusHandle,
    cancel_focus: gpui::FocusHandle,
    folder_input: Entity<InputState>,
    folder_focus: gpui::FocusHandle,
    /// 新建文件夹的目标父目录；Some 表示新建文件夹弹窗打开。
    new_folder: Option<String>,
    folder_error: Option<String>,
    menu: Option<FileMenu>,
    /// 菜单左上角（窗口坐标）：x 取右键鼠标位置，y 取被右键行的下边缘。
    menu_pos: Option<Point<Pixels>>,
    /// 外部文件拖拽正悬停在页面上（显示推送提示遮罩）。
    drop_hover: bool,
    /// 行列表容器顶边 y（canvas 每帧刷新，含滚动偏移），用于换算行底边。
    list_top: Rc<Cell<Pixels>>,
    menu_generation: u64,
}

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
        let folder_input =
            cx.new(|cx| input::state(window, cx, text::text(DeviceText::NewFolderPlaceholder)));
        input::style(&folder_input, cx);
        cx.subscribe_in(
            &folder_input,
            window,
            |this, _, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::Change) && this.folder_error.take().is_some() {
                    cx.notify();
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
            loading_path: None,
            generation: 0,
            task: None,
            sort: (SortKey::Name, true),
            scroll: scrollbar::VerticalScroll::default(),
            transfer_queue: VecDeque::new(),
            queue_running: false,
            installing: HashSet::new(),
            deleting: HashSet::new(),
            confirmation: None,
            pending: None,
            transferring: false,
            dialog_focus: cx.focus_handle(),
            cancel_focus: cx.focus_handle(),
            folder_input,
            folder_focus: cx.focus_handle(),
            new_folder: None,
            folder_error: None,
            menu: None,
            menu_pos: None,
            drop_hover: false,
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
        self.confirmation = None;
        self.new_folder = None;
        self.folder_error = None;
        self.cancel_load();
        if let Some(serial) = self.serial.take() {
            let current = self.take_frame();
            let ancestors = std::mem::take(&mut self.ancestors);
            self.remembered
                .insert(serial, DirectorySession { current, ancestors });
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn set_preview_drop_hover(&mut self, hovering: bool, cx: &mut Context<Self>) {
        self.drop_hover = hovering;
        cx.notify();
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
        self.close_menu();
        self.generation += 1;
        self.task = None;
        self.loading_path = None;
        self.error = None;
    }

    #[cfg(feature = "ui-test")]
    pub(super) fn show_loading_for_test(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.task = None;
        self.loading_path = Some(self.directory.path.clone());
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
        self.confirmation = None;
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
        self.loading_path = Some(path.clone());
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
                this.loading_path = None;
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

    /// 推送入口：`folders` 决定选择本地目录还是文件；关闭选择框不入队。
    fn push(&mut self, folders: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let remote_dir = self.directory.path.clone();
        self.close_menu();
        let picker = self.backend.clone();
        cx.spawn_in(window, async move |this, cx| {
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
            let _ = this.update_in(cx, |this, window, cx| {
                this.enqueue_transfers(
                    paths.into_iter().map(QueuedSource::Push),
                    serial,
                    remote_dir,
                    window,
                    cx,
                );
            });
        })
        .detach();
    }

    /// 拖拽入口：外部拖入的本地文件/目录按顶层项逐个入队推送到当前目录。
    fn push_dropped(&mut self, paths: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        let remote_dir = self.directory.path.clone();
        self.close_menu();
        self.enqueue_transfers(
            paths.into_iter().map(QueuedSource::Push),
            serial,
            remote_dir,
            window,
            cx,
        );
    }

    /// 拉取入口（上下文菜单项触发）：先选本地目的地，关闭选择框不入队；单目标占一个队列项。
    fn pull(&mut self, target: MenuTarget, window: &mut Window, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.close_menu();
        let picker = self.backend.clone();
        cx.spawn_in(window, async move |this, cx| {
            let destination = cx
                .background_spawn(async move { picker.pick_local_destination() })
                .await;
            let Some(local_dir) = destination else {
                return;
            };
            let source = QueuedSource::Pull(PullSource {
                path: target.path,
                is_dir: target.is_dir,
            });
            let _ = this.update_in(cx, |this, window, cx| {
                this.enqueue_transfers([source], serial, local_dir, window, cx);
            });
        })
        .detach();
    }

    /// 每个源生成一个独立队列任务和 pending toast，确认选择时加入队尾。
    fn enqueue_transfers(
        &mut self,
        sources: impl IntoIterator<Item = QueuedSource>,
        serial: String,
        target_dir: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for source in sources {
            let (direction, label, name) = match &source {
                QueuedSource::Push(path) => {
                    let name = path
                        .rsplit(['/', '\\'])
                        .next()
                        .filter(|name| !name.is_empty())
                        .unwrap_or(path);
                    (
                        TransferDirection::Push,
                        DeviceText::TransferPush,
                        name.to_string(),
                    )
                }
                QueuedSource::Pull(pull) => {
                    let name = pull
                        .path
                        .trim_end_matches('/')
                        .rsplit('/')
                        .next()
                        .unwrap_or(&pull.path);
                    (
                        TransferDirection::Pull,
                        DeviceText::TransferPull,
                        name.to_string(),
                    )
                }
            };
            let removed = Arc::new(AtomicBool::new(false));
            let toast =
                TaskToast::start_pending(window, cx, format!("{} · {name}", text::text(label)), {
                    let removed = removed.clone();
                    move || removed.store(true, Ordering::Relaxed)
                });
            self.transfer_queue.push_back(QueuedTransfer {
                direction,
                serial: serial.clone(),
                target_dir: target_dir.clone(),
                source,
                removed,
                toast,
            });
        }
        self.ensure_queue_worker(cx);
    }

    /// 单 worker 串行消费全局队列（push/pull、跨设备均排队）；队列排空后退出并释放运行标记。
    fn ensure_queue_worker(&mut self, cx: &mut Context<Self>) {
        if self.queue_running {
            return;
        }
        self.queue_running = true;
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let popped = this.update(cx, |this, cx| {
                    while let Some(job) = this.transfer_queue.pop_front() {
                        if job.removed.load(Ordering::Relaxed) {
                            continue;
                        }
                        let cancel = Arc::new(AtomicBool::new(false));
                        let running = match job.direction {
                            TransferDirection::Push => DeviceText::TransferPushing,
                            TransferDirection::Pull => DeviceText::TransferPulling,
                        };
                        if let Some(toast) = &job.toast {
                            toast.begin_progress(
                                text::text(running),
                                transfer_detail(0, 1, ""),
                                {
                                    let cancel = cancel.clone();
                                    move || cancel.store(true, Ordering::Relaxed)
                                },
                                cx,
                            );
                        }
                        return Some((job, cancel));
                    }
                    this.queue_running = false;
                    None
                });
                let Ok(Some((job, cancel))) = popped else {
                    break;
                };
                let latest: Arc<Mutex<Option<TransferProgress>>> = Arc::new(Mutex::new(None));
                let reporter: TransferReporter = {
                    let latest = latest.clone();
                    Box::new(move |progress| *latest.lock().unwrap() = Some(progress))
                };
                let poll = cx.spawn({
                    let latest = latest.clone();
                    let toast = job.toast.clone();
                    async move |cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(80))
                                .await;
                            let Some(progress) = latest.lock().unwrap().take() else {
                                continue;
                            };
                            let Some(toast) = &toast else {
                                break;
                            };
                            cx.update(|cx| {
                                toast.progress(
                                    transfer_detail(
                                        progress.done,
                                        progress.total,
                                        &progress.current,
                                    ),
                                    transfer_ratio(
                                        progress.done,
                                        progress.total,
                                        progress.fraction,
                                    ),
                                    cx,
                                );
                            });
                        }
                    }
                });
                let result = cx
                    .background_spawn({
                        let backend = backend.clone();
                        let serial = job.serial.clone();
                        let target_dir = job.target_dir.clone();
                        async move {
                            match job.source {
                                QueuedSource::Push(path) => {
                                    backend
                                        .push_files(
                                            &serial,
                                            &target_dir,
                                            vec![path],
                                            reporter,
                                            cancel,
                                        )
                                        .await
                                }
                                QueuedSource::Pull(source) => {
                                    backend
                                        .pull_files(
                                            &serial,
                                            vec![source],
                                            &target_dir,
                                            reporter,
                                            cancel,
                                        )
                                        .await
                                }
                            }
                        }
                    })
                    .await;
                drop(poll);
                let _ = this.update(cx, |this, cx| {
                    let direction = job.direction;
                    let running = match direction {
                        TransferDirection::Push => DeviceText::TransferPushing,
                        TransferDirection::Pull => DeviceText::TransferPulling,
                    };
                    let report = match result {
                        Ok(report) => report,
                        Err(error) => TransferReport {
                            succeeded: Vec::new(),
                            failed: vec![TransferFailure {
                                name: text::text(running).into(),
                                error,
                            }],
                            cancelled: false,
                        },
                    };
                    let refreshed = direction == TransferDirection::Push
                        && this.serial.as_deref() == Some(job.serial.as_str())
                        && this.directory.path == job.target_dir;
                    if let Some(toast) = job.toast.clone() {
                        show_transfer_result(toast, direction, report, cx);
                    }
                    if refreshed {
                        this.reload(cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    fn install(&mut self, target: MenuTarget, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu();
        cx.notify();
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let key = (serial, target.path);
        if !self.installing.insert(key.clone()) {
            return;
        }
        let detail = SharedString::from(target.name);
        let toast = TaskToast::start_indeterminate(
            window,
            cx,
            text::text(DeviceText::InstallingApk),
            detail.clone(),
        );
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let install_key = key.clone();
            let result = cx
                .background_spawn(async move {
                    backend.install_apk(&install_key.0, &install_key.1).await
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.installing.remove(&key);
                if let Some(toast) = toast {
                    let (status, title, errors) = match result {
                        Ok(()) => (TaskResult::Success, DeviceText::ApkInstalled, Vec::new()),
                        Err(error) => (
                            TaskResult::Error,
                            DeviceText::ApkInstallFailed,
                            vec![error.into()],
                        ),
                    };
                    toast.finish(status, text::text(title), detail, errors, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn confirmation_dialog(
        &self,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (target, title, prompt) = match self.confirmation.as_ref()? {
            Confirmation::Overwrite => {
                let (_, target) = self.pending.as_ref()?;
                let prompt = if target.is_dir {
                    DeviceText::MergePrompt
                } else {
                    DeviceText::OverwritePrompt
                };
                (target, DeviceText::Overwrite, prompt)
            }
            Confirmation::Delete(t) if t.is_dir => {
                (t, DeviceText::DeleteFolder, DeviceText::DeleteFolderPrompt)
            }
            Confirmation::Delete(t) => (t, DeviceText::DeleteFile, DeviceText::DeleteFilePrompt),
        };
        let overwrite = title == DeviceText::Overwrite;
        let message = text::format(prompt, &[("name", &target.name)]);
        let body = gpui::div()
            .text_color(t.text)
            .child(SharedString::from(message.clone()).test_text(message));
        let cancel = || {
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.confirmation = None;
                cx.notify();
            })
        };
        let footer = gpui::div()
            .flex()
            .gap(px(metrics::GAP))
            .child(
                button::secondary(
                    if overwrite {
                        "files-overwrite-cancel"
                    } else {
                        "files-delete-cancel"
                    },
                    text::text(CommonText::Cancel),
                    t,
                    cancel(),
                )
                .track_focus(&self.cancel_focus),
            )
            .child(button::danger(
                if overwrite {
                    "files-overwrite-confirm"
                } else {
                    "files-delete-confirm"
                },
                if overwrite {
                    text::text(DeviceText::Overwrite)
                } else {
                    text::text(CommonText::Delete)
                },
                t,
                cx.listener(
                    |this, _: &ClickEvent, window, cx| match this.confirmation.take() {
                        Some(Confirmation::Overwrite) => this.paste(true, window, cx),
                        Some(Confirmation::Delete(target)) => {
                            this.confirm_delete(target, window, cx)
                        }
                        None => {}
                    },
                ),
            ));
        let weak = cx.entity().downgrade();
        let close = cancel();
        Some(
            dialog::modal(
                cx,
                text::text(title),
                body,
                Some(footer),
                t,
                self.dialog_focus.clone(),
                close,
                move |open, _, _, cx| {
                    if !open {
                        let _ = weak.update(cx, |this, cx| {
                            this.confirmation = None;
                            cx.notify();
                        });
                    }
                },
            )
            .into_any_element(),
        )
    }

    fn new_folder_dialog(
        &self,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.new_folder.as_ref()?;
        let body = gpui::div()
            .flex()
            .flex_col()
            .gap(px(metrics::GAP_SM))
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_XS))
                    .font_family(t.sans.clone())
                    .text_color(t.text_weak)
                    .child(text::text(DeviceText::NewFolderNameLabel)),
            )
            .child(input::field(
                "files-new-folder-name",
                &self.folder_input,
                Some(Icon::Folder),
                t,
                cx,
            ))
            .children(self.folder_error.as_ref().map(|error| {
                gpui::div()
                    .id("files-new-folder-error")
                    .text_size(px(metrics::TEXT_SM))
                    .text_color(t.error)
                    .child(SharedString::from(error.clone()).test_text(error.clone()))
                    .test_support()
            }));
        let cancel = || cx.listener(|this, _: &ClickEvent, _window, cx| this.close_new_folder(cx));
        let cancel_button = cancel();
        let footer = gpui::div()
            .flex()
            .gap(px(metrics::GAP))
            .child(button::secondary(
                "files-new-folder-cancel",
                text::text(CommonText::Cancel),
                t,
                cancel_button,
            ))
            .child(button::primary(
                "files-new-folder-confirm",
                text::text(DeviceText::NewFolder),
                t,
                cx.listener(|this, _: &ClickEvent, window, cx| this.confirm_new_folder(window, cx)),
            ));
        let entity = cx.entity().clone();
        let on_confirm = move |_event: &ClickEvent, window: &mut Window, cx: &mut App| -> bool {
            entity.update(cx, |this, cx| this.confirm_new_folder(window, cx));
            false
        };
        let weak = cx.entity().downgrade();
        let close = cancel();
        Some(
            dialog::modal(
                cx,
                text::text(DeviceText::NewFolder),
                body,
                Some(footer),
                t,
                self.folder_focus.clone(),
                close,
                move |open, _, _, cx| {
                    if !open {
                        let _ = weak.update(cx, |this, cx| this.close_new_folder(cx));
                    }
                },
            )
            .on_ok(on_confirm)
            .into_any_element(),
        )
    }

    fn confirm_delete(&mut self, target: MenuTarget, window: &mut Window, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        cx.notify();
        let key = (serial, target.path);
        if !self.deleting.insert(key.clone()) {
            return;
        }
        let parent = self.directory.path.clone();
        let detail = SharedString::from(target.name.clone());
        let toast = TaskToast::start_indeterminate(
            window,
            cx,
            text::text(DeviceText::Deleting),
            detail.clone(),
        );
        let backend = self.backend.clone();
        let is_dir = target.is_dir;
        cx.spawn(async move |this, cx| {
            let (serial, path) = key.clone();
            let result = cx
                .background_spawn(async move { backend.delete_file(&serial, &path, is_dir).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.deleting.remove(&key);
                if let Some(toast) = toast {
                    let (status, title, errors) = match result {
                        Ok(()) => (TaskResult::Success, DeviceText::Deleted, Vec::new()),
                        Err(error) => (
                            TaskResult::Error,
                            if is_dir {
                                DeviceText::DeleteFolderFailed
                            } else {
                                DeviceText::DeleteFailed
                            },
                            vec![error.into()],
                        ),
                    };
                    toast.finish(status, text::text(title), detail, errors, cx);
                }
                if this.serial.as_ref() == Some(&key.0)
                    && this.directory.path == parent
                    && this
                        .loading_path
                        .as_ref()
                        .is_none_or(|path| path == &parent)
                {
                    this.reload(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn clear_pending(&mut self) {
        self.pending = None;
        self.confirmation = None;
        self.new_folder = None;
        self.folder_error = None;
        self.close_menu();
    }

    fn paste_action(&self) -> Option<FileAction> {
        let (op, target) = self.pending.as_ref()?;
        let dir = &self.directory.path;
        let dest = normalize_path(dir, &target.name)?;
        if self.transferring
            || target.path == dest
            || is_ancestor(&target.path, &dest)
            || is_ancestor(&dest, &target.path)
        {
            return None;
        }
        Some(FileAction::Paste(*op))
    }

    fn paste(&mut self, overwrite: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu();
        let (Some(serial), Some((op, target))) = (self.serial.clone(), self.pending.clone()) else {
            return;
        };
        if self.paste_action().is_none() {
            return;
        }
        self.transferring = true;
        cx.notify();
        let dir = self.directory.path.clone();
        let (progress, done, failed) = match op {
            FileOperation::Copy => (
                DeviceText::CopyingFile,
                DeviceText::FileCopied,
                DeviceText::FileCopyFailed,
            ),
            FileOperation::Move => (
                DeviceText::MovingFile,
                DeviceText::FileMoved,
                DeviceText::FileMoveFailed,
            ),
        };
        let detail = SharedString::from(target.name.clone());
        let toast =
            TaskToast::start_indeterminate(window, cx, text::text(progress), detail.clone());
        let backend = self.backend.clone();
        cx.spawn_in(window, async move |this, cx| {
            let device = serial.clone();
            let source = target.path.clone();
            let destination = dir.clone();
            let result = cx
                .background_spawn(async move {
                    backend
                        .transfer_file(&device, &source, &destination, op, overwrite)
                        .await
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.transferring = false;
                cx.notify();
                let active = this.serial.as_ref() == Some(&serial);
                let (status, title, errors) = match result {
                    Ok(FileOutcome::Conflict) => {
                        if let Some(toast) = toast {
                            toast.dismiss(cx);
                        }
                        if active
                            && this.directory.path == dir
                            && this.loading_path.is_none()
                            && this.pending.is_some()
                        {
                            this.close_menu();
                            this.confirmation = Some(Confirmation::Overwrite);
                            window.focus(&this.cancel_focus, cx);
                        }
                        return;
                    }
                    Ok(FileOutcome::Complete) => {
                        this.pending = None;
                        (TaskResult::Success, done, Vec::new())
                    }
                    Err(error) => (TaskResult::Error, failed, vec![error.into()]),
                };
                if let Some(toast) = toast {
                    toast.finish(status, text::text(title), detail, errors, cx);
                }
                let parent = normalize_path(&target.path, "..").unwrap();
                let dest = normalize_path(&dir, &target.name).unwrap();
                let affected = |path: &str| {
                    path == dir
                        || path == dest
                        || is_ancestor(&dest, path)
                        || (op == FileOperation::Move
                            && (path == parent
                                || path == target.path
                                || is_ancestor(&target.path, path)))
                };
                if active {
                    this.ancestors
                        .retain(|frame| !affected(&frame.directory.path));
                    if affected(&this.directory.path) && this.loading_path.is_none() {
                        this.reload(cx);
                    }
                } else if let Some(session) = this.remembered.get_mut(&serial) {
                    session
                        .ancestors
                        .retain(|frame| !affected(&frame.directory.path));
                }
            });
        })
        .detach();
    }

    fn close_menu(&mut self) {
        self.menu_generation += 1;
        self.menu = None;
        self.menu_pos = None;
    }

    /// 复制设备绝对路径到剪贴板（无设备往返，同步完成）。
    fn copy_path(&mut self, target: MenuTarget, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(target.path));
        toast::success(window, cx, text::text(CommonText::Copied));
    }

    fn open_new_folder(&mut self, dir: String, window: &mut Window, cx: &mut Context<Self>) {
        self.close_menu();
        self.new_folder = Some(dir);
        self.folder_error = None;
        self.folder_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&self.folder_focus, cx);
        cx.notify();
    }

    fn close_new_folder(&mut self, cx: &mut Context<Self>) {
        self.new_folder = None;
        self.folder_error = None;
        cx.notify();
    }

    fn confirm_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(dir), Some(serial)) = (self.new_folder.clone(), self.serial.clone()) else {
            return;
        };
        let value = self.folder_input.read(cx).value().to_string();
        let Some(path) = new_folder_path(&dir, &value) else {
            self.folder_error = Some(text::text(DeviceText::NewFolderInvalidName).into());
            cx.notify();
            return;
        };
        let name = path.rsplit('/').next().unwrap_or("").to_string();
        self.new_folder = None;
        self.folder_error = None;
        cx.notify();
        let detail = SharedString::from(name);
        let toast = TaskToast::start_indeterminate(
            window,
            cx,
            text::text(DeviceText::CreatingFolder),
            detail.clone(),
        );
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let device = serial.clone();
            let target = path.clone();
            let result = cx
                .background_spawn(async move { backend.create_dir(&device, &target).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(toast) = toast {
                    let (status, title, errors) = match result {
                        Ok(()) => (TaskResult::Success, DeviceText::FolderCreated, Vec::new()),
                        Err(error) => (
                            TaskResult::Error,
                            DeviceText::FolderCreateFailed,
                            vec![error.into()],
                        ),
                    };
                    toast.finish(status, text::text(title), detail, errors, cx);
                }
                if this.serial.as_ref() == Some(&serial)
                    && this.directory.path == dir
                    && this
                        .loading_path
                        .as_ref()
                        .is_none_or(|current| current == &dir)
                {
                    this.reload(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_menu(&mut self, row: Option<MenuTarget>, mouse: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.close_menu();
        let generation = self.menu_generation;
        let paste = self.paste_action();
        let dir = self.directory.path.clone();
        let path = row.as_ref().map(|target| target.path.clone());
        let mut can_delete = false;
        let mut immediate = Vec::new();
        let target = if let Some(target) = row {
            immediate.push(FileAction::CopyPath);
            let key = (serial.clone(), target.path.clone());
            if target.is_apk && !self.installing.contains(&key) {
                immediate.push(FileAction::Install);
            }
            can_delete = !target.parent_write_denied && !self.deleting.contains(&key);
            let top = self.list_top.get();
            let row_h = px(metrics::TABLE_ROW_H);
            let n = ((mouse.y - top) / row_h).max(0.).floor();
            self.menu_pos = Some(point(mouse.x, top + row_h * (n + 1.)));
            if can_delete {
                immediate.push(FileAction::Delete);
            }
            self.menu = Some(FileMenu {
                target: target.clone(),
                actions: immediate.clone(),
            });
            cx.notify();
            target
        } else {
            if self.loading_path.is_some() || !self.directory.loaded {
                return;
            }
            MenuTarget {
                path: dir.clone(),
                name: String::new(),
                is_dir: true,
                is_apk: false,
                parent_write_denied: false,
            }
        };
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let access = cx
                .background_spawn(async move {
                    backend.file_access(&serial, &dir, path.as_deref()).await
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.menu_generation != generation {
                    return;
                }
                let Ok(access) = access else {
                    return;
                };
                // 纯追加：异步检查返回的项只追加到菜单末尾，已显示项的位置不变。
                let mut actions = immediate;
                if !actions.is_empty() {
                    if access.pull {
                        actions.push(FileAction::Pull);
                    }
                    if !this.transferring {
                        if access.copy {
                            actions.push(FileAction::Select(FileOperation::Copy));
                        }
                        if can_delete && access.writable {
                            actions.push(FileAction::Select(FileOperation::Move));
                        }
                    }
                }
                if access.writable {
                    actions.push(FileAction::NewFolder);
                }
                if access.writable
                    && let Some(paste) = paste
                {
                    actions.push(paste);
                }
                if actions.is_empty() {
                    return;
                }
                this.menu_pos.get_or_insert(mouse);
                this.menu = Some(FileMenu { target, actions });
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

fn new_folder_path(parent: &str, input: &str) -> Option<String> {
    let name = input.trim();
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return None;
    }
    normalize_path(parent, name)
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
                Some(MODIFIED_W),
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
                    .on_aux_click(|_, _, cx| cx.stop_propagation())
                    .cursor_pointer()
                    .press_feedback(t.pressed)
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
                    .child(table::td(Some(MODIFIED_W), false, true, "", &t))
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
                parent_write_denied: entry.parent_write_denied,
                is_apk: entry.permissions.starts_with('-')
                    && entry
                        .name
                        .rsplit_once('.')
                        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("apk")),
            };
            let cut =
                matches!(&self.pending, Some((FileOperation::Move, source)) if source.path == path);
            let click_path = path.clone();
            let row = table::row(&t)
                .id(SharedString::from(format!("files-entry-{}", entry.name)))
                .when(is_dir, |row| row.cursor_pointer().press_feedback(t.pressed))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    if is_dir && event.click_count() == 2 {
                        this.open_directory(click_path.clone(), cx);
                    }
                }))
                .on_aux_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                    cx.stop_propagation();
                    this.open_menu(Some(menu_target.clone()), event.position(), cx);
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
                        .when(cut, |cell| cell.opacity(0.5))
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
                .child(table::td(
                    Some(MODIFIED_W),
                    false,
                    true,
                    entry.modified_text,
                    &t,
                ))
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
                        .on_scroll(cx.listener(|this, _: &ScrollEvent, _, cx| {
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
        let menu_overlay = self.menu.as_ref().zip(self.menu_pos).map(|(menu, pos)| {
            deferred(
                Positioner::corner(Anchor::TopLeft, pos)
                    .margin(px(8.))
                    .occlude()
                    .child(context_menu(&t, menu.clone(), cx)),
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
            // 外部文件拖入：悬停时显示推送提示遮罩，释放即推送到当前目录。
            .on_drag_move::<ExternalPaths>(cx.listener(
                |this, _: &DragMoveEvent<ExternalPaths>, _, cx| {
                    if !this.drop_hover {
                        this.drop_hover = true;
                        cx.notify();
                    }
                },
            ))
            .on_file_drop_exit(cx.listener(|this, _: &FileDropEvent, _, cx| {
                if this.drop_hover {
                    this.drop_hover = false;
                    cx.notify();
                }
            }))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.drop_hover = false;
                let dropped = paths
                    .paths()
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect();
                this.push_dropped(dropped, window, cx);
            }))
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
                                        cx,
                                    )))
                                    .child(
                                        button::secondary_icon(
                                            "files-push-dir",
                                            Icon::Upload,
                                            text::text(DeviceText::PushDir),
                                            &t,
                                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                                this.push(true, window, cx);
                                            }),
                                        )
                                        .disabled(self.serial.is_none()),
                                    )
                                    .child(
                                        button::secondary_icon(
                                            "files-push-file",
                                            Icon::Upload,
                                            text::text(DeviceText::PushFile),
                                            &t,
                                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                                this.push(false, window, cx);
                                            }),
                                        )
                                        .disabled(self.serial.is_none()),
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
                            .on_aux_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                                this.open_menu(None, event.position(), cx)
                            }))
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
                                (self.loading_path.is_none()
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
                            .children(self.loading_path.is_some().then(|| loading_overlay(&t)))
                            .test_support(),
                    ),
            )
            .children(self.drop_hover.then(|| drop_overlay(&t)))
            .children(scrim)
            .children(menu_overlay)
            .children(self.confirmation_dialog(&t, cx))
            .children(self.new_folder_dialog(&t, cx))
            .test_support()
    }
}

fn context_menu(
    t: &theme::AppTokens,
    menu: FileMenu,
    cx: &mut Context<FilesTab>,
) -> impl IntoElement {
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
        .children(menu.actions.into_iter().map(|action| {
            let (id, icon, label) = match action {
                FileAction::CopyPath => (
                    "files-menu-copy-path",
                    Icon::CopyPath,
                    text::text(DeviceText::CopyPath),
                ),
                FileAction::NewFolder => (
                    "files-menu-new-folder",
                    Icon::Add,
                    text::text(DeviceText::NewFolder),
                ),
                FileAction::Install => (
                    "files-menu-install",
                    Icon::App,
                    text::text(DeviceText::InstallApk),
                ),
                FileAction::Pull => (
                    "files-menu-pull",
                    Icon::Download,
                    text::text(DeviceText::PullTo),
                ),
                FileAction::Select(FileOperation::Copy) => (
                    "files-menu-copy",
                    Icon::Copy,
                    text::text(DeviceText::FileCopy),
                ),
                FileAction::Select(FileOperation::Move) => (
                    "files-menu-move",
                    Icon::Forward,
                    text::text(DeviceText::FileMove),
                ),
                FileAction::Paste(FileOperation::Copy) => (
                    "files-menu-copy-here",
                    Icon::Copy,
                    text::text(DeviceText::CopyHere),
                ),
                FileAction::Paste(FileOperation::Move) => (
                    "files-menu-move-here",
                    Icon::Forward,
                    text::text(DeviceText::MoveHere),
                ),
                FileAction::Delete => (
                    "files-menu-delete",
                    Icon::Trash,
                    text::text(CommonText::Delete),
                ),
            };
            let danger = matches!(action, FileAction::Delete);
            let target = menu.target.clone();
            gpui::div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(metrics::GAP_SM))
                .px(px(metrics::PAD))
                .py(px(6.))
                .cursor_pointer()
                .text_size(px(metrics::TEXT_MD))
                .text_color(if danger { t.error } else { t.text_secondary })
                .hover(|el| el.bg(t.hover))
                .child(button::svg_icon(
                    icon,
                    14.,
                    if danger { t.error } else { t.primary },
                ))
                .child(SharedString::from(label).test_text(label))
                .press_feedback(t.pressed)
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, window, cx| match action {
                        FileAction::CopyPath => this.copy_path(target.clone(), window, cx),
                        FileAction::NewFolder => {
                            this.open_new_folder(target.path.clone(), window, cx)
                        }
                        FileAction::Install => this.install(target.clone(), window, cx),
                        FileAction::Pull => this.pull(target.clone(), window, cx),
                        FileAction::Select(op) => {
                            this.close_menu();
                            this.pending = Some((op, target.clone()));
                            cx.notify();
                        }
                        FileAction::Paste(_) => this.paste(false, window, cx),
                        FileAction::Delete => {
                            this.close_menu();
                            this.confirmation = Some(Confirmation::Delete(target.clone()));
                            window.focus(&this.cancel_focus, cx);
                            cx.notify();
                        }
                    }),
                )
                .test_support()
        }))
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

/// 外部文件拖入悬停提示：半透明高亮 + 提示文字，不遮挡命中（释放需落在下层 drop 目标上）。
fn drop_overlay(t: &theme::AppTokens) -> impl IntoElement {
    let label = text::text(DeviceText::FilesDropPush);
    gpui::div()
        .id("files-drop-overlay")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(t.primary.alpha(0.06))
        .border_2()
        .border_color(t.primary)
        .child(
            gpui::div()
                .id("files-drop-hint")
                .text_size(px(metrics::TEXT_2XL))
                .text_color(t.primary)
                .child(SharedString::from(label).test_text(label))
                .test_support(),
        )
        .test_support()
}

impl super::DeviceFailure for FilesTab {
    fn device_failure(&self) -> Option<(String, String)> {
        Some((self.serial.clone()?, self.error.clone()?))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DevicePage, Tab};
    use super::*;
    use crate::demo_device::DemoDeviceBackend;
    use crate::device::*;
    use gpui_kit::gpui::InputEvent as _;
    use gpui_kit::gpui::{
        AnyWindowHandle, ExternalPaths, FileDropEvent, MouseButton, MouseDownEvent, MouseUpEvent,
        point, size,
    };
    use gpui_kit::test::TestWindowExt;
    use std::path::PathBuf;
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
        hold_push: bool,
        hold_pull: bool,
        failed_item: Option<String>,
        push_error: Option<String>,
    }

    #[derive(Default)]
    struct Backend {
        requests: Mutex<Vec<(String, String)>>,
        executor: Option<gpui_kit::gpui::BackgroundExecutor>,
        transfer: Mutex<TransferStub>,
        operations: Mutex<Vec<(String, String, FileOperation, bool)>>,
        installs: Mutex<Vec<(String, String)>>,
        deletes: Mutex<Vec<(String, String, bool)>>,
        creates: Mutex<Vec<(String, String)>>,
        calls: Mutex<Vec<(String, &'static str, String, String)>>,
        active: Arc<std::sync::atomic::AtomicUsize>,
        max_active: Arc<std::sync::atomic::AtomicUsize>,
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
        fn installed_apps<'a>(
            &self,
            _: &'a str,
            _: crate::device::AppInventoryReporter,
        ) -> DeviceTask<'a, ()> {
            unreachable!()
        }

        fn app_icons<'a>(
            &self,
            _: &'a str,
            _: &'a [String],
        ) -> DeviceTask<'a, Vec<Option<crate::device::AppIcon>>> {
            unreachable!()
        }

        fn clear_app_data(&self, _: &str, _: &str, _: u32) -> Result<(), String> {
            unreachable!()
        }

        fn uninstall_app(&self, _: &str, _: &str, _: u32) -> Result<(), String> {
            unreachable!()
        }

        fn files<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
            self.requests
                .lock()
                .unwrap()
                .push((serial.into(), path.into()));
            Box::pin(async move {
                match path {
                    "/apks" => Ok(vec![
                        file("demo.APK", false, 10, 0),
                        file("folder.apk", true, 0, 1),
                        file("invalid.apk", false, 10, 2),
                    ]),
                    "/readonly" => Ok(vec![DeviceFile {
                        parent_write_denied: true,
                        ..file("locked", false, 1, 0)
                    }]),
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
        fn file_access<'a>(
            &self,
            _: &'a str,
            dir: &'a str,
            _: Option<&'a str>,
        ) -> DeviceTask<'a, FileAccess> {
            let result = self
                .transfer
                .lock()
                .unwrap()
                .pullable
                .clone()
                .unwrap_or(Ok(true));
            Box::pin(async move {
                result.map(|pull| FileAccess {
                    pull,
                    copy: pull,
                    writable: dir != "/readonly",
                })
            })
        }
        fn transfer_file<'a>(
            &'a self,
            _: &'a str,
            source: &'a str,
            dir: &'a str,
            op: FileOperation,
            overwrite: bool,
        ) -> DeviceTask<'a, FileOutcome> {
            Box::pin(async move {
                self.operations
                    .lock()
                    .unwrap()
                    .push((source.into(), dir.into(), op, overwrite));
                match dir {
                    "/busy" => {
                        self.executor
                            .as_ref()
                            .unwrap()
                            .timer(Duration::from_secs(1))
                            .await;
                        Ok(FileOutcome::Complete)
                    }
                    "/conflict" if !overwrite => Ok(FileOutcome::Conflict),
                    "/fail" if op == FileOperation::Move => {
                        Err("复制成功，但删除源文件失败".into())
                    }
                    "/fail" => Err("权限不足".into()),
                    _ => Ok(FileOutcome::Complete),
                }
            })
        }
        fn push_files<'a>(
            &self,
            serial: &'a str,
            remote_dir: &'a str,
            local_paths: Vec<String>,
            progress: TransferReporter,
            cancel: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            let names = local_paths
                .iter()
                .map(|path| path.rsplit(['/', '\\']).next().unwrap_or(path).into())
                .collect::<Vec<String>>();
            self.transfers_record("push", &names);
            self.calls.lock().unwrap().push((
                serial.into(),
                "push",
                names.join(","),
                remote_dir.into(),
            ));
            let stub = self.transfer.lock().unwrap();
            let hold = stub.hold_push;
            let failed_item = stub.failed_item.clone();
            let push_error = stub.push_error.clone();
            drop(stub);
            let executor = self.executor.clone();
            let active = self.active.clone();
            let max_active = self.max_active.clone();
            Box::pin(async move {
                active.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                max_active.fetch_max(
                    active.load(std::sync::atomic::Ordering::SeqCst),
                    std::sync::atomic::Ordering::SeqCst,
                );
                let result = async {
                    if let Some(error) = push_error {
                        return Err(error);
                    }
                    let mut report = TransferReport::default();
                    for (index, name) in names.iter().enumerate() {
                        progress(TransferProgress {
                            done: index,
                            total: names.len(),
                            current: name.clone(),
                            fraction: Some((1, 2)),
                        });
                        if hold {
                            executor
                                .as_ref()
                                .unwrap()
                                .timer(Duration::from_secs(7))
                                .await;
                        }
                        if cancel.load(Ordering::Relaxed) {
                            report.cancelled = true;
                            break;
                        }
                        if failed_item.as_ref() == Some(name) {
                            report.failed.push(TransferFailure {
                                name: name.clone(),
                                error: "同名类型冲突".into(),
                            });
                        } else {
                            report.succeeded.push(name.clone());
                        }
                    }
                    Ok(report)
                }
                .await;
                active.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                result
            })
        }
        fn pull_files<'a>(
            &self,
            serial: &'a str,
            sources: Vec<PullSource>,
            local_dir: &'a str,
            progress: TransferReporter,
            cancel: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            let names = sources
                .into_iter()
                .map(|source| source.path.rsplit('/').next().unwrap_or("").into())
                .collect::<Vec<String>>();
            self.transfers_record("pull", &names);
            self.calls.lock().unwrap().push((
                serial.into(),
                "pull",
                names.join(","),
                local_dir.into(),
            ));
            let hold = self.transfer.lock().unwrap().hold_pull;
            let executor = self.executor.clone();
            let active = self.active.clone();
            let max_active = self.max_active.clone();
            Box::pin(async move {
                active.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                max_active.fetch_max(
                    active.load(std::sync::atomic::Ordering::SeqCst),
                    std::sync::atomic::Ordering::SeqCst,
                );
                if hold {
                    executor
                        .as_ref()
                        .unwrap()
                        .timer(Duration::from_secs(7))
                        .await;
                }
                let mut report = TransferReport {
                    succeeded: Vec::new(),
                    failed: Vec::new(),
                    cancelled: false,
                };
                if cancel.load(Ordering::Relaxed) {
                    report.cancelled = true;
                } else {
                    report.succeeded = names.clone();
                }
                progress(TransferProgress {
                    done: 0,
                    total: names.len(),
                    current: names.first().cloned().unwrap_or_default(),
                    fraction: None,
                });
                active.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                Ok(report)
            })
        }
        fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>> {
            unimplemented!()
        }
        fn delete_file<'a>(
            &self,
            serial: &'a str,
            path: &'a str,
            is_dir: bool,
        ) -> DeviceTask<'a, ()> {
            self.deletes
                .lock()
                .unwrap()
                .push((serial.into(), path.into(), is_dir));
            let executor = self.executor.clone().unwrap();
            Box::pin(async move {
                executor.timer(Duration::from_secs(1)).await;
                if is_dir {
                    Err("Permission denied".into())
                } else {
                    Ok(())
                }
            })
        }
        fn create_dir<'a>(&'a self, serial: &'a str, path: &'a str) -> DeviceTask<'a, ()> {
            self.creates
                .lock()
                .unwrap()
                .push((serial.into(), path.into()));
            let exists = path.ends_with("/exists");
            Box::pin(async move {
                if exists {
                    Err(text::text(DeviceText::FolderExists).into())
                } else {
                    Ok(())
                }
            })
        }
        fn install_apk<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, ()> {
            self.installs
                .lock()
                .unwrap()
                .push((serial.into(), path.into()));
            let executor = self.executor.clone().unwrap();
            Box::pin(async move {
                executor.timer(Duration::from_secs(2)).await;
                if path.ends_with("invalid.apk") {
                    Err("INSTALL_FAILED_INVALID_APK".into())
                } else {
                    Ok(())
                }
            })
        }
        fn props<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
            unimplemented!()
        }
        fn wifi_info<'a>(&self, _: &'a str) -> DeviceTask<'a, crate::device::WifiInfo> {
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
        fn process_apps(&self, _: &str) -> Result<ProcessApps, String> {
            unimplemented!()
        }
        fn restart_process(&self, _: &str, _: &ProcessInfo) -> Result<RestartOutcome, String> {
            unimplemented!()
        }
        fn kill_process(&self, _: &str, _: &ProcessInfo) -> Result<StopOutcome, String> {
            unimplemented!()
        }
        fn process_detail<'a>(
            &self,
            _: &'a str,
            _: &'a ProcessInfo,
        ) -> DeviceTask<'a, Option<ProcessDetail>> {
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
        fn delete_wifi_address(&self, _: &str) -> Result<(), String> {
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
            parent_write_denied: false,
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
        let backend = Arc::new(Backend {
            executor: Some(cx.executor().clone()),
            ..Default::default()
        });
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(
            cx,
            Some(size(px(720.), px(500.))),
            |window, cx| cx.new(|cx| FilesTab::new(backend.clone(), window, cx)),
        );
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
        assert_eq!(
            new_folder_path("/sdcard", " 新目录 "),
            Some("/sdcard/新目录".into())
        );
        assert_eq!(new_folder_path("/", "a/b"), None);
        assert_eq!(new_folder_path("/", ".."), None);
        assert_eq!(new_folder_path("/", "  "), None);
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
            assert!(tab.read(cx).loading_path.is_some());
        });
        cx.run_until_parked();
        let count = backend.requests.lock().unwrap().len();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/long/folder-135");
            window.click("files-sort-modified", cx);
            double_click(window, "files-parent", cx);
            assert_eq!(tab.read(cx).directory.path, "/long");
            assert!(tab.read(cx).loading_path.is_none());
            assert!(window.try_find("files-loading-overlay").is_none());
            assert!(tab.read(cx).sort == (SortKey::Size, true));
            assert_eq!(tab.read(cx).scroll.handle.offset(), offset);
            assert_eq!(backend.requests.lock().unwrap().len(), count);
            tab.update(cx, |tab, cx| tab.reload(cx));
            assert!(tab.read(cx).loading_path.is_some());
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).scroll.handle.offset(), offset);
            assert_eq!(tab.read(cx).ancestors.len(), 1);
            double_click(window, "files-entry-folder-135", cx);
            assert!(tab.read(cx).loading_path.is_some());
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
            assert!(tab.read(cx).loading_path.is_none());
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
                tab.read(cx).loading_path.is_some(),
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
            assert!(tab.read(cx).loading_path.is_none());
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
            assert!(tab.read(cx).loading_path.is_some());
            assert!(window.try_find("files-loading-skeleton").is_some());
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert!(tab.read(cx).loading_path.is_none());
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
    fn pull_item_requires_pullable_check_to_pass(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        // 检查未通过（不可拉取）：菜单仍立即弹出，但无"拉取"。
        backend.configure(TransferStub {
            pullable: Some(Ok(false)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-context-menu").is_some());
            assert!(window.try_find("files-menu-copy-path").is_some());
            assert!(window.try_find("files-menu-pull").is_none());
        });
        // 检查失败：同样隐藏拉取项，不新增错误提示。
        backend.configure(TransferStub {
            pullable: Some(Err("设备离线".into())),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            window.click("files-sort-name", cx); // 先关闭上一轮残留菜单再重新右键
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("files-menu-copy-path").is_some());
            assert!(window.try_find("files-menu-pull").is_none());
            assert!(window.try_find("files-path-error").is_none());
        });
        // 检查通过：追加拉取项；点击菜单项外的左键关闭菜单。
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            window.click("files-sort-name", cx); // 先关闭上一轮残留菜单再重新右键
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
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
    fn copy_path_item_shows_immediately_and_copies(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Err("不应参与复制".into())),
            ..Default::default()
        });
        // 右键目录：菜单与"复制路径"同帧出现，不等 pullable 检查。
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-z-dir", cx);
            assert!(window.try_find("files-menu-copy-path").is_some());
            assert!(window.try_find("files-menu-pull").is_none());
            window.click("files-menu-copy-path", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-context-menu").is_none());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(CommonText::Copied)
            ));
            // 剪贴板回读校验；无剪贴板的测试环境返回 None 时跳过。
            if let Some(item) = cx.read_from_clipboard() {
                assert_eq!(item.text().as_deref(), Some("/z-dir"));
            }
        });
    }

    fn menu_click(
        cx: &mut gpui_kit::TestAppContext,
        window: AnyWindowHandle,
        row: &'static str,
        action: &'static str,
    ) {
        drive(cx, window, |w, cx| right_click(w, row, cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| w.click(action, cx));
        cx.run_until_parked();
    }

    fn demo_files(
        cx: &mut gpui_kit::TestAppContext,
    ) -> (AnyWindowHandle, Entity<DevicePage>, Arc<DemoDeviceBackend>) {
        let mut demo = DemoDeviceBackend::default();
        demo.executor = Some(cx.executor().clone());
        let backend = Arc::new(demo);
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, page) = crate::test_window::open_test_window(
            cx,
            Some(size(px(1100.), px(700.))),
            |window, cx| cx.new(|cx| DevicePage::new(backend.clone(), window, cx)),
        );
        cx.update(|cx| {
            page.update(cx, |page, cx| {
                page.set_tab(Tab::Files, cx);
                page.select_device("emulator-5554".into(), cx);
            })
        });
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            double_click(w, "files-entry-sdcard", cx)
        });
        cx.run_until_parked();
        (window, page, backend)
    }

    #[gpui_kit::test]
    fn demo_create_folder_refreshes_and_reports_conflicts(cx: &mut gpui_kit::TestAppContext) {
        let (window, _page, _backend) = demo_files(cx);
        for (name, created) in [("新目录", true), ("新目录", false)] {
            drive(cx, window, |w, cx| {
                right_click(w, "files-directory-view", cx)
            });
            cx.run_until_parked();
            drive(cx, window, |w, cx| w.click("files-menu-new-folder", cx));
            drive(cx, window, |w, cx| {
                w.click("files-new-folder-name", cx);
                w.input(name, cx);
                w.click("files-new-folder-confirm", cx);
            });
            cx.run_until_parked();
            drive(cx, window, |w, _cx| {
                if created {
                    w.find("files-entry-新目录");
                } else {
                    assert!(text::has(
                        &text::rendered_texts(w),
                        text::text(DeviceText::FolderCreateFailed)
                    ));
                }
            });
        }
    }

    #[gpui_kit::test]
    fn device_switch_and_disconnect_clear_pending_even_off_tab(cx: &mut gpui_kit::TestAppContext) {
        let (window, page, backend) = demo_files(cx);
        let tab = cx.update(|cx| page.read(cx).files.clone());
        menu_click(cx, window, "files-entry-说明.txt", "files-menu-move");
        cx.update(|cx| {
            page.update(cx, |page, cx| {
                page.set_tab(Tab::Props, cx);
                assert!(tab.read(cx).pending.is_some());
                page.select_device("demo-device-02".into(), cx);
                assert!(tab.read(cx).pending.is_none());
                page.set_tab(Tab::Files, cx);
            })
        });
        cx.run_until_parked();
        menu_click(cx, window, "files-entry-system", "files-menu-copy");
        cx.update(|cx| {
            page.update(cx, |page, cx| {
                assert!(tab.read(cx).pending.is_some());
                *backend.unplugged.lock().unwrap() = true;
                page.refresh_devices(cx);
            })
        });
        cx.run_until_parked();
        cx.update(|cx| {
            assert!(page.read(cx).selected.is_none());
            assert!(tab.read(cx).pending.is_none());
        });
    }

    #[gpui_kit::test]
    fn demo_move_refreshes_both_directories_and_isolates_devices(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, page, _) = demo_files(cx);
        menu_click(cx, window, "files-entry-Download", "files-menu-move");
        drive(cx, window, |w, cx| {
            double_click(w, "files-entry-Documents", cx)
        });
        cx.run_until_parked();
        menu_click(cx, window, "files-empty-message", "files-menu-move-here");
        drive(cx, window, |w, _| {
            assert!(text::has(
                &text::rendered_texts(w),
                text::text(DeviceText::MovingFile)
            ))
        });
        cx.executor().advance_clock(Duration::from_millis(500));
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            let texts = text::rendered_texts(w);
            assert!(text::has(&texts, text::text(DeviceText::FileMoved)));
            assert!(text::has(&texts, "Download"));
            double_click(w, "files-entry-Download", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            for id in [
                "files-entry-demo.apk",
                "files-entry-invalid.apk",
                "files-entry-文件 名称.txt",
            ] {
                w.find(id);
            }
            double_click(w, "files-parent", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |w, cx| double_click(w, "files-parent", cx));
        cx.run_until_parked();
        drive(cx, window, |w, _| {
            w.find("files-entry-Documents");
            assert!(w.try_find("files-entry-Download").is_none());
        });
        cx.update(|cx| {
            page.update(cx, |page, cx| {
                page.select_device("demo-device-02".into(), cx)
            })
        });
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            double_click(w, "files-entry-sdcard", cx)
        });
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            w.find("files-entry-Download");
            double_click(w, "files-entry-Documents", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |w, _| {
            assert!(w.try_find("files-empty-message").is_some())
        });
    }

    #[gpui_kit::test]
    fn demo_copy_failure_shows_reason_and_retry_keeps_source(cx: &mut gpui_kit::TestAppContext) {
        let (window, page, backend) = demo_files(cx);
        let tab = cx.update(|cx| page.read(cx).files.clone());
        menu_click(cx, window, "files-entry-说明.txt", "files-menu-copy");
        drive(cx, window, |w, cx| double_click(w, "files-entry-DCIM", cx));
        cx.run_until_parked();
        for fail in [true, false] {
            *backend.transfer_failure.lock().unwrap() = fail;
            menu_click(cx, window, "files-entry-Camera", "files-menu-copy-here");
            drive(cx, window, |w, _| {
                assert!(text::has(
                    &text::rendered_texts(w),
                    text::text(DeviceText::CopyingFile)
                ))
            });
            cx.executor().advance_clock(Duration::from_millis(500));
            cx.run_until_parked();
            drive(cx, window, |w, cx| {
                let texts = text::rendered_texts(w);
                assert!(text::has(&texts, "说明.txt"));
                assert_eq!(tab.read(cx).pending.is_some(), fail);
                assert_eq!(w.try_find("files-entry-说明.txt").is_none(), fail);
                if fail {
                    assert!(text::has(&texts, text::text(DeviceText::FileCopyFailed)));
                    assert!(text::has(&texts, "权限不足"));
                    w.click("toast-close", cx);
                } else {
                    assert!(text::has(&texts, text::text(DeviceText::FileCopied)));
                }
            });
        }
        drive(cx, window, |w, cx| double_click(w, "files-parent", cx));
        cx.run_until_parked();
        cx.update(|cx| tab.update(cx, |tab, cx| tab.reload(cx)));
        cx.run_until_parked();
        drive(cx, window, |w, _| {
            assert!(w.try_find("files-entry-说明.txt").is_some())
        });
    }

    #[gpui_kit::test]
    fn menu_permissions_and_reselection_replace_source_and_intent(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(false)),
            ..Default::default()
        });
        drive(cx, window, |w, cx| right_click(w, "files-entry-a.txt", cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            assert!(w.try_find("files-menu-copy").is_none());
            assert!(w.try_find("files-menu-new-folder").is_some());
            w.click("files-menu-move", cx);
        });
        backend.configure(TransferStub::default());
        menu_click(cx, window, "files-entry-z-dir", "files-menu-copy");
        cx.update(|cx| tab.update(cx, |tab, cx| tab.reload(cx)));
        cx.run_until_parked();
        cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate("/empty".into(), cx)));
        cx.run_until_parked();
        menu_click(cx, window, "files-empty-message", "files-menu-copy-here");
        assert_eq!(
            *backend.operations.lock().unwrap(),
            vec![("/z-dir".into(), "/empty".into(), FileOperation::Copy, false)]
        );
    }

    #[gpui_kit::test]
    fn move_delete_failure_preserves_selection_and_reports_partial_success(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, _) = setup(cx);
        menu_click(cx, window, "files-entry-a.txt", "files-menu-move");
        cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate("/fail".into(), cx)));
        cx.run_until_parked();
        menu_click(cx, window, "files-entry-z-dir", "files-menu-move-here");
        drive(cx, window, |w, cx| {
            let texts = text::rendered_texts(w);
            assert!(text::has(&texts, text::text(DeviceText::FileMoveFailed)));
            assert!(!text::has(&texts, text::text(DeviceText::FileMoved)));
            assert!(text::has(&texts, "复制成功，但删除源文件失败"));
            assert!(
                matches!(&tab.read(cx).pending, Some((FileOperation::Move, source)) if source.path == "/a.txt")
            );
        });
    }

    #[gpui_kit::test]
    fn move_uses_current_directory_and_clears_after_confirmation(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        // 首帧只显示同步项（复制路径、删除）；异步项返回后追加在末尾，已有项位置不变。
        let delete_y = drive(cx, window, |w, cx| {
            right_click(w, "files-entry-a.txt", cx);
            let y = |id| w.find(id).bounds().origin.y;
            assert!(y("files-menu-copy-path") < y("files-menu-delete"));
            assert!(w.try_find("files-menu-pull").is_none());
            y("files-menu-delete")
        });
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            let y = |id| w.find(id).bounds().origin.y;
            assert_eq!(y("files-menu-delete"), delete_y);
            assert!(y("files-menu-copy-path") < y("files-menu-delete"));
            assert!(y("files-menu-delete") < y("files-menu-pull"));
            assert!(y("files-menu-pull") < y("files-menu-copy"));
            assert!(y("files-menu-copy") < y("files-menu-move"));
            w.click("files-menu-move", cx);
        });
        cx.update(|cx| {
            tab.update(cx, |tab, cx| {
                assert!(tab.paste_action().is_none());
                tab.on_deactivate();
                tab.on_activate("one".into(), cx);
            })
        });
        cx.run_until_parked();
        cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate("/conflict".into(), cx)));
        cx.run_until_parked();
        for button in ["files-overwrite-cancel", "files-overwrite-confirm"] {
            drive(cx, window, |w, cx| right_click(w, "files-entry-z-dir", cx));
            cx.run_until_parked();
            drive(cx, window, |w, cx| {
                assert!(w.try_find("files-menu-copy-here").is_none());
                let y = |id| w.find(id).bounds().origin.y;
                assert!(y("files-menu-copy-path") < y("files-menu-move"));
                assert!(y("files-menu-move") < y("files-menu-move-here"));
                w.click("files-menu-move-here", cx);
            });
            cx.run_until_parked();
            drive(cx, window, |w, cx| w.click(button, cx));
            cx.run_until_parked();
        }
        cx.update(|cx| assert!(tab.read(cx).pending.is_none()));
        let ops = backend.operations.lock().unwrap();
        assert_eq!(ops.len(), 3);
        assert_eq!(
            ops[2],
            (
                "/a.txt".into(),
                "/conflict".into(),
                FileOperation::Move,
                true
            )
        );
    }

    #[gpui_kit::test]
    fn blank_menu_requires_valid_destination_and_copy_is_single_use(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        drive(cx, window, |w, cx| right_click(w, "files-entry-z-dir", cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| w.click("files-menu-copy", cx));
        for (path, paste_allowed, writable) in [
            ("/z-dir", false, true),
            ("/z-dir/sub", false, true),
            ("/readonly", false, false),
            ("/fail", true, true),
            ("/empty", true, true),
            ("/empty", false, true),
        ] {
            cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate(path.into(), cx)));
            cx.run_until_parked();
            drive(cx, window, |w, cx| {
                right_click(
                    w,
                    if path == "/empty" {
                        "files-empty-message"
                    } else {
                        "files-directory-view"
                    },
                    cx,
                )
            });
            cx.run_until_parked();
            drive(cx, window, |w, cx| {
                assert_eq!(
                    w.try_find("files-context-menu").is_some(),
                    paste_allowed || writable,
                    "{path}"
                );
                assert_eq!(
                    w.try_find("files-menu-new-folder").is_some(),
                    writable,
                    "{path}"
                );
                assert_eq!(
                    w.try_find("files-menu-copy-here").is_some(),
                    paste_allowed,
                    "{path}"
                );
                assert!(w.try_find("files-menu-copy-path").is_none());
                if paste_allowed {
                    w.click("files-menu-copy-here", cx);
                }
            });
            cx.run_until_parked();
        }
        assert_eq!(backend.operations.lock().unwrap().len(), 2);
    }

    #[gpui_kit::test]
    fn new_folder_dialog_validates_name_and_creates_folder(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        drive(cx, window, |w, cx| {
            right_click(w, "files-directory-view", cx)
        });
        cx.run_until_parked();
        drive(cx, window, |w, cx| w.click("files-menu-new-folder", cx));
        drive(cx, window, |w, cx| {
            assert!(w.try_find("files-new-folder-name").is_some());
            // 空名称：留在弹窗并提示，不调用后端。
            w.click("files-new-folder-confirm", cx);
        });
        drive(cx, window, |w, cx| {
            assert!(w.try_find("files-new-folder-error").is_some());
            assert!(w.try_find("files-new-folder-name").is_some());
            assert!(backend.creates.lock().unwrap().is_empty());
            // 含 / 的名称同样拒绝。
            w.click("files-new-folder-name", cx);
            w.input("bad/name", cx);
        });
        drive(cx, window, |w, cx| w.click("files-new-folder-confirm", cx));
        drive(cx, window, |w, cx| {
            assert!(w.try_find("files-new-folder-error").is_some());
            assert!(backend.creates.lock().unwrap().is_empty());
            w.click("files-new-folder-name", cx);
            w.press("ctrl-a", cx);
            w.input("新目录", cx);
        });
        drive(cx, window, |w, cx| w.click("files-new-folder-confirm", cx));
        cx.run_until_parked();
        drive(cx, window, |w, _cx| {
            assert!(w.try_find("files-new-folder-name").is_none());
            assert!(text::has(
                &text::rendered_texts(w),
                text::text(DeviceText::FolderCreated)
            ));
        });
        assert_eq!(
            *backend.creates.lock().unwrap(),
            [("one".into(), "/新目录".into())]
        );
        // 取消不创建；重名失败走错误 toast。
        for (name, title) in [
            (None, None),
            (Some("exists"), Some(DeviceText::FolderCreateFailed)),
        ] {
            drive(cx, window, |w, cx| {
                right_click(w, "files-directory-view", cx)
            });
            cx.run_until_parked();
            drive(cx, window, |w, cx| w.click("files-menu-new-folder", cx));
            if let Some(name) = name {
                drive(cx, window, |w, cx| {
                    w.click("files-new-folder-name", cx);
                    w.input(name, cx);
                    w.click("files-new-folder-confirm", cx);
                });
                cx.run_until_parked();
                drive(cx, window, |w, _cx| {
                    assert!(text::has(
                        &text::rendered_texts(w),
                        text::text(title.unwrap())
                    ));
                });
            } else {
                drive(cx, window, |w, cx| w.click("files-new-folder-cancel", cx));
                drive(cx, window, |w, _cx| {
                    assert!(w.try_find("files-new-folder-name").is_none());
                });
            }
        }
        assert_eq!(backend.creates.lock().unwrap().len(), 2);
        assert_eq!(backend.creates.lock().unwrap()[1].1, "/exists");
    }

    #[gpui_kit::test]
    fn running_copy_blocks_new_operations_but_allows_navigation(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        drive(cx, window, |w, cx| right_click(w, "files-entry-a.txt", cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| w.click("files-menu-copy", cx));
        cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate("/busy".into(), cx)));
        cx.run_until_parked();
        drive(cx, window, |w, cx| right_click(w, "files-entry-a.txt", cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| w.click("files-menu-copy-here", cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| double_click(w, "files-entry-z-dir", cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| right_click(w, "files-entry-a.txt", cx));
        cx.run_until_parked();
        drive(cx, window, |w, cx| {
            assert_eq!(tab.read(cx).directory.path, "/busy/z-dir");
            assert!(w.try_find("files-menu-copy-path").is_some());
            for id in ["files-menu-copy", "files-menu-move", "files-menu-copy-here"] {
                assert!(w.try_find(id).is_none());
            }
        });
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        cx.update(|cx| assert!(tab.read(cx).pending.is_none()));
        assert_eq!(backend.operations.lock().unwrap().len(), 1);
    }

    #[gpui_kit::test]
    fn delete_hidden_in_read_only_directory(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate("/readonly".into(), cx)));
        cx.run_until_parked();
        drive(cx, window, |w, cx| right_click(w, "files-entry-locked", cx));
        cx.run_until_parked();
        drive(cx, window, |w, _| {
            assert!(w.try_find("files-menu-copy-path").is_some());
            assert!(w.try_find("files-menu-copy").is_some());
            assert!(w.try_find("files-menu-move").is_none());
            assert!(w.try_find("files-menu-delete").is_none());
            assert!(w.try_find("files-menu-new-folder").is_none());
        });
    }

    #[gpui_kit::test]
    fn delete_confirmation_and_results(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        for (row, button, title) in [
            ("files-entry-a.txt", "files-delete-cancel", None),
            (
                "files-entry-a.txt",
                "files-delete-confirm",
                Some(DeviceText::Deleted),
            ),
            (
                "files-entry-z-dir",
                "files-delete-confirm",
                Some(DeviceText::DeleteFolderFailed),
            ),
        ] {
            drive(cx, window, |w, cx| right_click(w, row, cx));
            cx.run_until_parked();
            drive(cx, window, |w, cx| {
                assert!(
                    w.find("files-menu-delete").bounds().origin.y
                        < w.find("files-menu-pull").bounds().origin.y
                );
                w.click("files-menu-delete", cx);
            });
            cx.run_until_parked();
            drive(cx, window, |w, cx| {
                assert!(tab.read(cx).cancel_focus.is_focused(w));
                w.click(button, cx);
            });
            cx.run_until_parked();
            let Some(title) = title else {
                assert!(backend.deletes.lock().unwrap().is_empty());
                continue;
            };
            let before = backend.requests.lock().unwrap().len();
            drive(cx, window, |w, cx| {
                assert!(w.try_find("toast-indeterminate-progress").is_some());
                right_click(w, row, cx);
            });
            drive(cx, window, |w, cx| {
                assert!(w.try_find("files-menu-copy-path").is_some());
                assert!(w.try_find("files-menu-delete").is_none());
                w.click("files-sort-name", cx);
            });
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
            assert_eq!(backend.requests.lock().unwrap().len(), before + 1);
            drive(cx, window, |w, _| {
                assert!(text::has(&text::rendered_texts(w), text::text(title)));
            });
        }
        assert_eq!(
            *backend.deletes.lock().unwrap(),
            [
                ("one".into(), "/a.txt".into(), false),
                ("one".into(), "/z-dir".into(), true)
            ]
        );
    }

    #[gpui_kit::test]
    fn deletion_does_not_interrupt_navigation_or_refresh_another_device(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        for switch_device in [false, true] {
            drive(cx, window, |w, cx| right_click(w, "files-entry-a.txt", cx));
            drive(cx, window, |w, cx| w.click("files-menu-delete", cx));
            drive(cx, window, |w, cx| w.click("files-delete-confirm", cx));
            cx.run_until_parked();
            cx.update(|cx| {
                tab.update(cx, |tab, cx| {
                    if switch_device {
                        tab.on_activate("two".into(), cx);
                    } else {
                        tab.navigate("/pending".into(), cx);
                    }
                })
            });
            cx.run_until_parked();
            let before = backend.requests.lock().unwrap().len();
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
            assert_eq!(backend.requests.lock().unwrap().len(), before);
            if !switch_device {
                cx.update(|cx| {
                    tab.update(cx, |tab, cx| {
                        assert_eq!(tab.loading_path.as_deref(), Some("/pending"));
                        tab.reload(cx);
                    })
                });
                cx.run_until_parked();
            }
        }
        assert_eq!(backend.deletes.lock().unwrap().len(), 2);
    }

    #[gpui_kit::test]
    fn apk_menu_actions_and_install_toast(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate("/apks".into(), cx)));
        cx.run_until_parked();

        backend.configure(TransferStub {
            pullable: Some(Err("拉取检查失败".into())),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-folder.apk", cx)
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            // 目录形态的 folder.apk：不可安装且检查失败，菜单不显示安装和拉取。
            assert!(window.try_find("files-menu-copy-path").is_some());
            assert!(window.try_find("files-menu-install").is_none());
            assert!(window.try_find("files-menu-pull").is_none());
            window.click("files-sort-name", cx); // 先关闭 folder.apk 的残留菜单
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-demo.APK", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-menu-pull").is_none());
            window.click("files-menu-install", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("toast-indeterminate-progress").is_some());
            right_click(window, "files-entry-demo.APK", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, _| {
            // 安装中再次右键：仍有"复制路径"，但安装与拉取项不可用。
            assert!(window.try_find("files-menu-copy-path").is_some());
            assert!(window.try_find("files-menu-install").is_none());
            assert!(window.try_find("files-menu-pull").is_none());
        });
        assert_eq!(
            *backend.installs.lock().unwrap(),
            [("one".into(), "/apks/demo.APK".into())]
        );

        cx.update(|cx| tab.update(cx, |tab, cx| tab.on_activate("two".into(), cx)));
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        drive(cx, window, |window, _| {
            assert!(window.try_find("toast-indeterminate-progress").is_none());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::ApkInstalled),
            ));
        });

        cx.update(|cx| tab.update(cx, |tab, cx| tab.navigate("/apks".into(), cx)));
        cx.run_until_parked();
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            ..Default::default()
        });
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-invalid.apk", cx)
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-menu-pull").is_some());
            window.click("files-menu-install", cx);
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        drive(cx, window, |window, _| {
            let texts = crate::resource::text::rendered_texts(window);
            assert!(window.try_find("toast-indeterminate-progress").is_none());
            assert!(crate::resource::text::has(
                &texts,
                text::text(DeviceText::ApkInstallFailed)
            ));
            assert!(crate::resource::text::has(
                &texts,
                "INSTALL_FAILED_INVALID_APK"
            ));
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
            // 行菜单会盖住该行中部，滚轮落在菜单左侧的遮罩上。
            let bounds = window.find("files-entry-folder-005").bounds();
            let position = point(bounds.origin.x + px(8.), bounds.center().y);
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
            // 拉取完成后 Toast 显示成功汇总。
            assert!(window.try_find("toast-result").is_some());
            let toast = window.find(("toast", 0_u64)).bounds();
            let viewport = window.viewport_size();
            assert_eq!(viewport.width - toast.right(), px(metrics::PAGE_PX));
            assert_eq!(
                viewport.height - toast.bottom(),
                px(metrics::STATUS_H + metrics::PAGE_PX)
            );
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::TransferPullDone)
            ));
            assert!(window.try_find("files-context-menu").is_none());
        });
    }

    /// 全部成功的 Toast 显示 5s 倒计时，归零后自动移除。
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
            assert!(window.try_find("toast-result").is_some());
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
            assert!(window.try_find("toast-result").is_none());
        });
    }

    #[gpui_kit::test]
    fn partially_failed_transfer_stays_until_manually_closed(cx: &mut gpui_kit::TestAppContext) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            local_files: vec!["a.txt".into(), "b.log".into()],
            failed_item: Some("b.log".into()),
            ..Default::default()
        });
        drive(cx, window, |window, cx| window.click("files-push-file", cx));
        cx.run_until_parked();
        assert_eq!(
            backend.transfers(),
            [
                ("push", vec!["a.txt".into()]),
                ("push", vec!["b.log".into()])
            ]
        );
        cx.executor().advance_clock(Duration::from_secs(6));
        drive(cx, window, |window, cx| {
            assert_eq!(window.find_all("toast-result").len(), 1);
            let texts = text::rendered_texts(window);
            assert!(text::has(&texts, "b.log：同名类型冲突"));
            assert!(text::has(&texts, "成功 0 项，失败 1 项"));
            assert!(!text::has(&texts, "5s"));
            let result = window.find("toast-result").bounds();
            let close = window.find("toast-close").bounds();
            assert_eq!(close.right() - px(metrics::GAP_SM), result.right());
            assert_eq!(close.bottom() - px(metrics::GAP_SM), result.bottom());
            window.click("toast-close", cx);
        });
        drive(cx, window, |window, _| {
            assert!(window.try_find("toast-result").is_none());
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
            assert!(window.try_find("toast-result").is_none());
        });
    }

    #[gpui_kit::test]
    fn push_starts_transfer_and_shows_result_toast(cx: &mut gpui_kit::TestAppContext) {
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
            [
                ("push", vec!["a.txt".into()]),
                ("push", vec!["b.log".into()])
            ]
        );
        drive(cx, window, |window, cx| {
            // 每个文件各自完成，两张成功结果卡按入队先后从上到下排列。
            assert_eq!(window.find_all("toast-result").len(), 2);
            assert!(window.try_find("toast-progress").is_none());
            assert!(
                window.find(("toast", 0_u64)).bounds().origin.y
                    < window.find(("toast", 1_u64)).bounds().origin.y
            );
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::TransferPushDone)
            ));
            // 成功结果也可提前关闭，关闭第一张不影响第二张。
            for toast_id in [0_u64, 1_u64] {
                let pos = window
                    .within(("toast", toast_id))
                    .find("toast-close")
                    .bounds()
                    .center();
                window.dispatch_event(
                    MouseDownEvent {
                        position: pos,
                        button: MouseButton::Left,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
                window.dispatch_event(
                    MouseUpEvent {
                        position: pos,
                        button: MouseButton::Left,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
                window.render_frame(cx);
                assert_eq!(
                    window.find_all("toast-result").len(),
                    1 - (toast_id as usize)
                );
            }
        });
        drive(cx, window, |window, _cx| {
            assert!(window.try_find("toast-result").is_none());
        });
    }

    #[gpui_kit::test]
    fn dropping_external_files_pushes_into_current_directory(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        let position = point(px(360.), px(250.));
        let entered = |paths: &[&str]| {
            let mut external = ExternalPaths::default();
            external.0.extend(paths.iter().map(PathBuf::from));
            FileDropEvent::Entered {
                position,
                paths: external,
            }
            .to_platform_input()
        };
        // 拖入悬停显示提示遮罩，释放即推送到当前目录。
        drive(cx, window, |window, cx| {
            window.dispatch_event(entered(&["C:\\tmp\\demo.apk"]), cx);
            window.render_frame(cx);
            assert!(window.try_find("files-drop-overlay").is_some());
            window.dispatch_event(FileDropEvent::Submit { position }.to_platform_input(), cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/");
            assert!(window.try_find("files-drop-overlay").is_none());
        });
        assert_eq!(backend.transfers(), [("push", vec!["demo.apk".into()])]);
        // 拖拽中途移出窗口：遮罩消失且不触发推送。
        drive(cx, window, |window, cx| {
            window.dispatch_event(entered(&["C:\\tmp\\a.txt"]), cx);
            window.render_frame(cx);
            assert!(window.try_find("files-drop-overlay").is_some());
            window.dispatch_event(FileDropEvent::Exited.to_platform_input(), cx);
            window.render_frame(cx);
            assert!(window.try_find("files-drop-overlay").is_none());
        });
        cx.run_until_parked();
        assert_eq!(backend.transfers(), [("push", vec!["demo.apk".into()])]);
    }

    #[gpui_kit::test]
    fn running_cancel_only_stops_current_item_and_buttons_stay_enabled(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            local_files: vec!["a.txt".into(), "b.log".into()],
            hold_push: true,
            ..Default::default()
        });
        drive(cx, window, |window, cx| window.click("files-push-file", cx));
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            // 第 1 个任务运行中，第 2 个任务立刻以 pending toast 展示，且排在运行任务下方。
            assert_eq!(window.find_all("toast-progress").len(), 1);
            assert_eq!(window.find_all("toast-pending").len(), 1);
            assert!(
                window.find(("toast", 0_u64)).bounds().origin.y
                    < window.find(("toast", 1_u64)).bounds().origin.y
            );
            assert!(text::has(
                &text::rendered_texts(window),
                text::text(DeviceText::TransferPending)
            ));
            assert!(text::has(&text::rendered_texts(window), "推送 · b.log"));

            // 传输中推送按钮不再禁用，可再次发起并入队；右键菜单也提供拉取。
            window.click("files-push-file", cx);
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        assert_eq!(backend.picks(), ["files", "files"]);
        drive(cx, window, |window, cx| {
            assert_eq!(window.find_all("toast-progress").len(), 1);
            assert_eq!(window.find_all("toast-pending").len(), 3);
            assert!(window.try_find("files-menu-pull").is_some());
            window.click("files-sort-name", cx);
            // 取消当前运行的 a.txt，不影响后续 3 个排队任务。
            window.click("toast-cancel", cx);
        });
        cx.executor().advance_clock(Duration::from_secs(8));
        cx.run_until_parked();
        drive(cx, window, |window, _| {
            // a.txt 原位显示已取消，b.log 原 pending toast（id 1）原位升级为运行进度。
            assert_eq!(window.find_all("toast-progress").len(), 1);
            assert_eq!(window.find_all("toast-pending").len(), 2);
            assert!(
                window
                    .within(("toast", 1_u64))
                    .find("toast-progress")
                    .bounds()
                    .size
                    .width
                    > px(0.)
            );
            assert!(text::has(
                &text::rendered_texts(window),
                text::text(DeviceText::TransferCancelled)
            ));
        });
    }

    #[gpui_kit::test]
    fn ten_queued_tasks_render_ten_toasts_without_hiding_the_running_one(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, _tab, backend) = setup(cx);
        backend.configure(TransferStub {
            local_files: (0..10).map(|i| format!("C:\\tmp\\f{i:02}.bin")).collect(),
            hold_push: true,
            ..Default::default()
        });
        drive(cx, window, |window, cx| window.click("files-push-file", cx));
        cx.run_until_parked();
        drive(cx, window, |window, _| {
            assert_eq!(window.find_all("toast-progress").len(), 1);
            assert_eq!(window.find_all("toast-pending").len(), 9);
            let first = window.find(("toast", 0_u64)).bounds();
            let last = window.find(("toast", 9_u64)).bounds();
            assert!(first.origin.y < last.origin.y);
            assert!(first.origin.y >= px(0.) && first.bottom() <= window.viewport_size().height);
        });
    }

    #[gpui_kit::test]
    fn pending_toast_cancel_removes_only_that_queued_task(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        backend.configure(TransferStub {
            local_files: vec!["a.txt".into(), "b.log".into(), "c.log".into()],
            hold_push: true,
            ..Default::default()
        });
        drive(cx, window, |window, cx| window.click("files-push-file", cx));
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(window.find_all("toast-pending").len(), 2);
            // 移除排在中间的 b.log（toast id 1）：立即关闭该 toast，a.txt 与 c.log 不受影响。
            window.click(("toast-remove", 1_u64), cx);
            window.render_frame(cx);
            assert!(window.try_find(("toast", 1_u64)).is_none());
            assert_eq!(window.find_all("toast-pending").len(), 1);
            assert_eq!(window.find_all("toast-progress").len(), 1);
        });
        cx.executor().advance_clock(Duration::from_secs(7));
        cx.run_until_parked();
        drive(cx, window, |window, _| {
            // a.txt 完成后直接跳到 c.log（原 toast id 2），跳过已移除的 b.log。
            assert_eq!(window.find_all("toast-pending").len(), 0);
            assert_eq!(window.find_all("toast-progress").len(), 1);
            assert!(
                window
                    .within(("toast", 2_u64))
                    .try_find("toast-progress")
                    .is_some()
            );
        });
        assert_eq!(
            backend.transfers(),
            [
                ("push", vec!["a.txt".into()]),
                ("push", vec!["c.log".into()])
            ]
        );
        cx.executor().advance_clock(Duration::from_secs(7));
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert!(tab.read(cx).transfer_queue.is_empty());
            assert!(!tab.read(cx).queue_running);
        });
    }

    #[gpui_kit::test]
    fn push_pull_across_devices_share_one_fifo_queue_and_survive_errors(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        backend.configure(TransferStub {
            pullable: Some(Ok(true)),
            destination: Some("D:\\out".into()),
            local_files: vec!["a.txt".into()],
            push_error: Some("设备离线".into()),
            ..Default::default()
        });
        // 设备 one：首个 push a.txt 返回 Err，验证错误红卡且不阻断后续队列。
        drive(cx, window, |window, cx| window.click("files-push-file", cx));
        cx.run_until_parked();
        {
            let mut stub = backend.transfer.lock().unwrap();
            stub.local_files = vec!["b.log".into()];
            stub.push_error = None;
            stub.hold_push = true;
            stub.hold_pull = true;
        }
        // 当前队列已空（a.txt 已失败结束）；发 push b.log（hold 7s），切到设备 two 再发 pull a.txt。
        drive(cx, window, |window, cx| window.click("files-push-file", cx));
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            right_click(window, "files-entry-a.txt", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            window.click("files-menu-pull", cx);
        });
        cx.run_until_parked();

        // push_error 任务已红卡失败但后续队列照常启动：push b.log 正在 hold，pull 还在 pending。
        assert_eq!(
            backend.transfers(),
            [
                ("push", vec!["a.txt".into()]),
                ("push", vec!["b.log".into()]),
            ]
        );
        drive(cx, window, |window, _| {
            assert!(text::has(&text::rendered_texts(window), "推送中：设备离线"));
        });
        cx.executor().advance_clock(Duration::from_secs(7));
        cx.run_until_parked();
        assert_eq!(
            backend.transfers(),
            [
                ("push", vec!["a.txt".into()]),
                ("push", vec!["b.log".into()]),
                ("pull", vec!["a.txt".into()]),
            ]
        );
        cx.executor().advance_clock(Duration::from_secs(7));
        cx.run_until_parked();
        assert_eq!(
            backend.max_active.load(std::sync::atomic::Ordering::SeqCst),
            1
        );
        assert_eq!(
            *backend.calls.lock().unwrap(),
            [
                ("one".into(), "push", "a.txt".into(), "/".into()),
                ("one".into(), "push", "b.log".into(), "/".into()),
                ("two".into(), "pull", "a.txt".into(), "D:\\out".into()),
            ]
        );
        drive(cx, window, |window, _| {
            assert!(window.try_find("toast-pending").is_none());
            assert!(window.try_find("toast-progress").is_none());
        });
    }
}
