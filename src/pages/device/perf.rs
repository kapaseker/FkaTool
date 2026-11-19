use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::AppContext;
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::base::{DialogChangeReason, v_virtual_list};
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, IntoElement,
    ParentElement, Pixels, Render, SharedString, Size, Styled, Task, Window, px, size,
};

use crate::device::{DeviceBackend, ProcessInfo, RuntimeInfo};
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::theme::{self, AppTokens};
use crate::ui::{button, dialog, input, list_row, metrics, panel, progress, select, table, toast};

const INTERVALS: [u64; 3] = [1, 2, 5];

fn interval_labels() -> Vec<SharedString> {
    INTERVALS
        .iter()
        .map(|secs| SharedString::from(text::format(DeviceText::SecondsFmt, &[("secs", &secs.to_string())])))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Pid,
    User,
    Cpu,
    Mem,
    Time,
}

impl SortKey {
    const ALL: [SortKey; 5] = [
        SortKey::Pid,
        SortKey::User,
        SortKey::Cpu,
        SortKey::Mem,
        SortKey::Time,
    ];

    fn label(self) -> &'static str {
        match self {
            SortKey::Pid => text::text(DeviceText::ProcPid),
            SortKey::User => text::text(DeviceText::ProcUser),
            SortKey::Cpu => text::text(DeviceText::ProcCpu),
            SortKey::Mem => text::text(DeviceText::ProcMem),
            SortKey::Time => text::text(DeviceText::ProcTime),
        }
    }

    fn key(self) -> &'static str {
        match self {
            SortKey::Pid => "pid",
            SortKey::User => "user",
            SortKey::Cpu => "cpu",
            SortKey::Mem => "mem",
            SortKey::Time => "time",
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
        }
    }

    fn width(self) -> f32 {
        match self {
            SortKey::Pid | SortKey::Cpu | SortKey::Mem => 64.,
            SortKey::User => 82.,
            SortKey::Time => 92.,
        }
    }

    fn right(self) -> bool {
        !matches!(self, SortKey::User)
    }
}

/// 性能 Tab：CPU / 内存指标 + 轮询进程表 + 结束进程确认。
pub struct PerfTab {
    serial: Option<String>,
    backend: Arc<dyn DeviceBackend>,
    info: LoadState<RuntimeInfo>,
    interval: u64,
    interval_open: bool,
    sort: (SortKey, bool),
    search: Entity<InputState>,
    query: String,
    processes: Vec<ProcessInfo>,
    filtered: Vec<usize>,
    row_sizes: Rc<Vec<Size<Pixels>>>,
    packages_loading: bool,
    kill_target: Option<ProcessInfo>,
    dialog_focus: FocusHandle,
    session: u64,
    poll_task: Option<Task<()>>,
    manual_task: Option<Task<()>>,
    packages_task: Option<Task<()>>,
}

impl PerfTab {
    pub fn new(backend: Arc<dyn DeviceBackend>, window: &mut Window, cx: &mut Context<Self>) -> Self {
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

        Self {
            serial: None,
            backend,
            info: LoadState::Idle,
            interval: INTERVALS[0],
            interval_open: false,
            sort: (SortKey::Pid, true),
            search,
            query: String::new(),
            processes: Vec::new(),
            filtered: Vec::new(),
            row_sizes: Rc::new(Vec::new()),
            packages_loading: false,
            kill_target: None,
            dialog_focus: cx.focus_handle(),
            session: 0,
            poll_task: None,
            manual_task: None,
            packages_task: None,
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        self.serial = Some(serial);
        self.session += 1;
        self.info = LoadState::Loading;
        self.kill_target = None;
        self.interval_open = false;
        self.load_prefs();
        self.start_polling(cx);
        self.load_packages(cx);
        cx.notify();
    }

    pub fn on_deactivate(&mut self) {
        self.session += 1;
        self.poll_task = None;
        self.manual_task = None;
        self.packages_task = None;
        self.kill_target = None;
        self.interval_open = false;
    }

    /// 手动刷新：单次抓取，轮询循环不受影响。
    pub fn reload(&mut self, cx: &mut Context<Self>) {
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
                cx.notify();
            });
        }));
    }

    fn load_prefs(&mut self) {
        if let Some(value) = self.backend.setting("runtime_refresh_interval")
            && let Ok(secs) = value.parse::<u64>()
            && INTERVALS.contains(&secs)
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
    fn start_polling(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let session = self.session;
        let backend = self.backend.clone();
        self.poll_task = Some(cx.spawn(async move |this, cx| {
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
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    break;
                }
                let interval = this.update(cx, |this, _| this.interval).unwrap_or(1);
                cx.background_executor()
                    .timer(Duration::from_secs(interval))
                    .await;
            }
        }));
    }

    /// 包列表仅用于加载提示条（R8），结束进程对所有行开放（R7）。
    fn load_packages(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let session = self.session;
        self.packages_loading = true;
        cx.notify();
        let backend = self.backend.clone();
        self.packages_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.load_packages(&serial) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.session != session {
                    return;
                }
                this.packages_loading = false;
                let _ = result;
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

        let target = proc.clone();
        let kill = cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.kill_target = Some(target.clone());
            window.focus(&this.dialog_focus, cx);
            cx.notify();
        });

        table::row(t)
            .child(table::td(
                Some(SortKey::Pid.width()),
                true,
                true,
                proc.pid.clone(),
                t,
            ))
            .child(table::td(
                Some(SortKey::User.width()),
                false,
                true,
                proc.user.clone(),
                t,
            ))
            .child(table::td(
                Some(SortKey::Cpu.width()),
                true,
                true,
                format!("{:.1}", proc.cpu_percent),
                t,
            ))
            .child(table::td(
                Some(SortKey::Mem.width()),
                true,
                true,
                format!("{:.1}", proc.mem_percent),
                t,
            ))
            .child(table::td(
                Some(SortKey::Time.width()),
                true,
                true,
                proc.time.clone(),
                t,
            ))
            .child(table::td(None, false, false, proc.args.clone(), t))
            .child(
                gpui::div()
                    .w(px(44.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(button::icon_small(
                        ElementId::from(format!("kill-{}", proc.pid)),
                        Icon::Stop,
                        t.error,
                        t,
                        kill,
                    )),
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
        ));

        let weak = cx.entity().downgrade();
        let pick: select::Picker = Rc::new(move |index, _window, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.interval = INTERVALS[index];
                this.interval_open = false;
                this.backend
                    .save_setting("runtime_refresh_interval", &this.interval.to_string());
                cx.notify();
            });
        });
        let toggle = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.interval_open = !this.interval_open;
            cx.notify();
        });
        let selected = INTERVALS
            .iter()
            .position(|secs| *secs == self.interval)
            .unwrap_or(0);

        let options = interval_labels();
        let right = gpui::div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(t.text_weak)
                    .child(text::text(DeviceText::RefreshInterval)),
            )
            .child(select::dropdown(
                "proc-interval",
                options[selected].clone(),
                self.interval_open,
                selected,
                options,
                84.,
                t,
                toggle,
                pick,
            ))
            .child(
                gpui::div()
                    .text_size(px(10.))
                    .font_family(t.mono.clone())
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

        let mut head = table::head(t);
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
                Some(key.width()),
                key.right(),
                true,
                sorted,
                t,
                listener,
            ));
        }
        head = head.child(table::th(text::text(DeviceText::ProcArgs), None, false, true, t));
        head = head.child(table::th("", Some(44.), false, false, t));

        let hint = if self.filtered.is_empty() {
            let text = if self.processes.is_empty() {
                text::text(DeviceText::NoRuntimeInfo)
            } else {
                text::text(DeviceText::NoMatchingProcess)
            };
            Some(table::hint(t, text))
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
        );

        let mut body = gpui::div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .children(hint);
        body = body.child(gpui::div().flex_1().min_h(px(0.)).child(list));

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
                            .text_size(px(10.))
                            .font_family(t.mono.clone())
                            .text_color(t.info)
                            .child("pm list packages"),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(11.))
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
            .child(button::secondary("kill-cancel", text::text(CommonText::Cancel), t, cancel))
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
                    .text_size(px(12.))
                    .font_family(t.mono.clone())
                    .text_color(t.text)
                    .child(target.args.clone()),
            )
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.mono.clone())
                    .text_color(t.text_faint)
                    .child(text::format(
                        DeviceText::KillSummary,
                        &[("pid", &target.pid), ("user", &target.user)],
                    )),
            )
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(t.text_secondary)
                    .child(text::text(DeviceText::KillConfirmMessage)),
            )
            .child(
                gpui::div()
                    .text_size(px(11.))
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

    fn confirm_kill(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.kill_target.take() else {
            return;
        };
        let Some(serial) = self.serial.clone() else {
            return;
        };
        cx.notify();

        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let name = target.args.clone();
            let result = cx
                .background_spawn(async move { backend.kill_process(&serial, &name) })
                .await;
            let _ = this.update_in(cx, |_this, window, cx| match result {
                Ok(()) => toast::success(
                    window,
                    cx,
                    text::format(DeviceText::KillSuccess, &[("name", &target.args)]),
                ),
                Err(error) => toast::error(
                    window,
                    cx,
                    text::format(DeviceText::KillFailed, &[("error", &error)]),
                ),
            });
        })
        .detach();
    }
}

fn metric_card(t: &AppTokens) -> Div {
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

fn metric_top(label: &'static str, value: String, t: &AppTokens, color: gpui::Hsla) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            gpui::div()
                .text_size(px(11.))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(
            gpui::div()
                .text_size(px(14.))
                .font_family(t.mono.clone())
                .text_color(color)
                .child(value),
        )
}

fn legend(label: &str, color: gpui::Hsla, t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(list_row::dot(color, 5.))
        .child(
            gpui::div()
                .text_size(px(10.))
                .font_family(t.mono.clone())
                .text_color(t.text_faint)
                .child(label.to_string()),
        )
}

fn format_kb(kb: u64) -> String {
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
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        if self.serial.is_none() {
            return panel::centered(&t, text::text(DeviceText::SelectDeviceFirst)).into_any_element();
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
