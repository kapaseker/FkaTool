use crate::ui::interaction::PressFeedbackExt;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Task, Window, px,
};

use crate::device::{DeviceBackend, ProcessDetail, ProcessInfo, RuntimeInfo};
use crate::resource::icons::Icon;
use crate::resource::text::{self, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::theme::{self, AppTokens};
use crate::ui::{button, list_row, metrics, panel, progress, scrollbar, select, table};

use super::perf::{format_kb, legend, metric_card, metric_top};

/// 详情页轮询间隔预设（秒），0 = 关闭。
const DETAIL_INTERVALS: [u64; 4] = [3, 5, 7, 0];
const DETAIL_INTERVAL_KEY: &str = "perf_detail_interval";

fn interval_label(seconds: u64) -> SharedString {
    if seconds == 0 {
        SharedString::from(text::text(DeviceText::IntervalOff))
    } else {
        SharedString::from(text::format(
            DeviceText::SecondsFmt,
            &[("secs", &seconds.to_string())],
        ))
    }
}

fn interval_labels() -> Vec<SharedString> {
    DETAIL_INTERVALS
        .iter()
        .map(|v| interval_label(*v))
        .collect()
}

/// 与进程 CPU 来自同一轮 top 的系统占用快照。
#[derive(Clone, Copy)]
struct SystemUsage {
    cpu_used_percent: f32,
    mem_used_kb: u64,
    mem_total_kb: u64,
}

/// 进程性能详情：独立整页（隐藏 Tab 条），dumpsys meminfo + /proc 明细。
pub struct PerfDetailTab {
    serial: String,
    process: ProcessInfo,
    backend: Arc<dyn DeviceBackend>,
    on_back: Rc<dyn Fn(&mut Window, &mut App)>,
    pub(crate) state: LoadState<ProcessDetail>,
    pub(crate) gone: bool,
    system: Option<SystemUsage>,
    interval: u64,
    interval_open: bool,
    pub(crate) session: u64,
    poll_task: Option<Task<()>>,
    scroll: ScrollHandle,
    scroll_drag: scrollbar::DragState,
    scroll_overflow: bool,
}

impl PerfDetailTab {
    pub fn new(
        backend: Arc<dyn DeviceBackend>,
        serial: String,
        process: ProcessInfo,
        on_back: Rc<dyn Fn(&mut Window, &mut App)>,
        _cx: &mut Context<Self>,
    ) -> Self {
        let interval = backend
            .setting(DETAIL_INTERVAL_KEY)
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| DETAIL_INTERVALS.contains(value))
            .unwrap_or(5);
        Self {
            serial,
            process,
            backend,
            on_back,
            state: LoadState::Loading,
            gone: false,
            system: None,
            interval,
            interval_open: false,
            session: 0,
            poll_task: None,
            scroll: ScrollHandle::default(),
            scroll_drag: scrollbar::DragState::default(),
            scroll_overflow: false,
        }
    }

    pub fn serial(&self) -> &str {
        &self.serial
    }

    /// 更新与进程共用的系统 CPU 时间和内存快照。
    pub(crate) fn set_system(&mut self, info: &RuntimeInfo, cx: &mut Context<Self>) {
        self.system = Some(SystemUsage {
            cpu_used_percent: (info.cpu_user + info.cpu_system).clamp(0., 100.),
            mem_used_kb: info.mem_used_kb,
            mem_total_kb: info.mem_total_kb,
        });
        cx.notify();
    }

    /// 页面重新可见时恢复轮询：已有数据延迟抓取避免闪烁，失败态保留待手动重试。
    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        if self.gone {
            return;
        }
        let delay_first = matches!(self.state, LoadState::Ready(_));
        self.start_polling(delay_first, cx);
    }

    pub fn on_deactivate(&mut self) {
        self.session += 1;
        self.poll_task = None;
        self.interval_open = false;
    }

    fn start_polling(&mut self, delay_first: bool, cx: &mut Context<Self>) {
        self.session += 1;
        let session = self.session;
        let backend = self.backend.clone();
        let serial = self.serial.clone();
        let process = self.process.clone();
        self.poll_task = Some(cx.spawn(async move |this, cx| {
            if delay_first {
                let wait = this.update(cx, |this, _| this.interval).unwrap_or(5).max(1);
                cx.background_executor()
                    .timer(Duration::from_secs(wait))
                    .await;
            }
            loop {
                let backend = backend.clone();
                let target = serial.clone();
                let proc = process.clone();
                let result = cx
                    .background_spawn(async move {
                        let runtime = backend.runtime(&target).await?;
                        let Some(current) =
                            runtime.processes.iter().find(|item| item.pid == proc.pid)
                        else {
                            return Ok(None);
                        };
                        let cpu_percent = current.cpu_percent;
                        let detail = backend.process_detail(&target, current).await?;
                        Ok::<_, String>(detail.map(|mut detail| {
                            detail.cpu_percent = cpu_percent;
                            (detail, runtime)
                        }))
                    })
                    .await;
                let keep_polling = this
                    .update(cx, |this, cx| {
                        if this.session != session {
                            return false;
                        }
                        match result {
                            Ok(Some((detail, runtime))) => {
                                this.set_system(&runtime, cx);
                                this.state = LoadState::Ready(detail);
                            }
                            Ok(None) => {
                                this.gone = true;
                                this.poll_task = None;
                            }
                            Err(error) => {
                                this.state = LoadState::Failed(error);
                                this.poll_task = None;
                            }
                        }
                        cx.notify();
                        !this.gone && !matches!(this.state, LoadState::Failed(_))
                    })
                    .unwrap_or(false);
                if !keep_polling {
                    break;
                }
                let interval = this.update(cx, |this, _| this.interval).unwrap_or(0);
                if interval == 0 {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_secs(interval))
                    .await;
                let alive = this
                    .update(cx, |this, _| this.session == session)
                    .unwrap_or(false);
                if !alive {
                    break;
                }
            }
        }));
    }

    fn set_interval(&mut self, value: u64, cx: &mut Context<Self>) {
        let changed = self.interval != value;
        self.interval = value;
        self.backend
            .save_setting(DETAIL_INTERVAL_KEY, &value.to_string());
        if changed && !self.gone {
            // 重新计时：立即抓一轮，之后按新间隔轮询。
            self.start_polling(false, cx);
        }
        cx.notify();
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        self.reload_now(cx);
    }

    /// 立即重抓一轮并恢复轮询计时；消失态下同样允许重探（进程可能已重启）。
    pub fn reload_now(&mut self, cx: &mut Context<Self>) {
        self.gone = false;
        self.state = LoadState::Loading;
        self.start_polling(false, cx);
        cx.notify();
    }

    fn head(&self, t: &AppTokens, cx: &mut Context<Self>) -> Div {
        let crumb_back = cx.listener({
            let on_back = self.on_back.clone();
            move |_, _: &ClickEvent, window, cx| (on_back)(window, cx)
        });
        let back_target = cx.listener({
            let on_back = self.on_back.clone();
            move |_, _: &ClickEvent, window, cx| (on_back)(window, cx)
        });
        let refresh = cx.listener(|this, _: &ClickEvent, _window, cx| this.retry(cx));
        let toggle = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.interval_open = !this.interval_open;
            cx.notify();
        });
        let weak = cx.entity().downgrade();
        let pick: select::Picker = Rc::new(move |index, window, cx| {
            let _ = weak.update(cx, |this, cx| {
                this.interval_open = false;
                this.set_interval(DETAIL_INTERVALS[index], cx);
                let _ = window;
            });
        });
        let selected = DETAIL_INTERVALS
            .iter()
            .position(|value| *value == self.interval)
            .unwrap_or(1);

        // 原型 `.pagehead`：crumb + 返回 + 标题 + chips，右侧刷新间隔与手动刷新。
        gpui::div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(metrics::GAP_XL))
            .w_full()
            .h(px(60.))
            .px(px(metrics::PAGE_PX))
            .flex_shrink_0()
            .border_b_1()
            .border_color(t.border_strong)
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .min_w(px(0.))
                    .child(
                        gpui::div()
                            .id("perf-detail-crumb")
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .text_size(px(metrics::TEXT_SM))
                            .font_family(t.sans.clone())
                            .child(
                                gpui::div()
                                    .id("perf-detail-crumb-perf")
                                    .cursor_pointer()
                                    .text_color(t.text_weak)
                                    .hover(|s| s.text_color(t.primary))
                                    .press_feedback(t.pressed)
                                    .on_click(crumb_back)
                                    .child(text::text(DeviceText::TabPerf)),
                            )
                            .child(gpui::div().text_color(t.control_border).child("/"))
                            .child(
                                gpui::div()
                                    .text_color(t.text_secondary)
                                    .child(text::text(DeviceText::ProcDetailTitle)),
                            )
                            .test_support(),
                    )
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP))
                            .child(
                                gpui::div()
                                    .id("perf-detail-back")
                                    .child(button::icon_small(
                                        "perf-detail-back-button",
                                        Icon::Back,
                                        t.text_secondary,
                                        t,
                                        back_target,
                                    ))
                                    .test_support(),
                            )
                            .child(
                                gpui::div()
                                    .text_size(px(metrics::TEXT_2XL))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_family(t.sans.clone())
                                    .text_color(t.text)
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(self.process.args.clone()),
                            )
                            .child(chip(t, format!("PID {}", self.process.pid)))
                            .child(chip(t, self.process.user.clone())),
                    ),
            )
            .child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::GAP))
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_SM))
                            .font_family(t.sans.clone())
                            .text_color(t.text_weak)
                            .child(text::text(DeviceText::RefreshInterval)),
                    )
                    .child(select::dropdown(
                        "detail-interval",
                        interval_label(self.interval),
                        self.interval_open,
                        selected,
                        interval_labels(),
                        84.,
                        t,
                        toggle,
                        pick,
                    ))
                    .child(
                        gpui::div()
                            .id("perf-detail-refresh")
                            .child(button::icon_button(
                                "perf-detail-refresh-button",
                                Icon::Refresh,
                                t,
                                refresh,
                            ))
                            .test_support(),
                    ),
            )
    }

    /// 系统占比卡：整条 = 系统总量，段1 = 本进程（primary），段2 = 系统其他已用（info）。
    /// 标题数字为"进程 / 系统已用"占比，图例给出进程值与系统已用值。
    fn share_panel(&self, detail: &ProcessDetail, t: &AppTokens) -> Option<Div> {
        let system = self.system?;
        let proc_cpu = detail.cpu_percent.clamp(0., 100.);
        let other_cpu = (system.cpu_used_percent - proc_cpu).max(0.);
        let cpu_share = if system.cpu_used_percent > 0. {
            format!(
                "{:.0}%",
                (proc_cpu / system.cpu_used_percent * 100.).clamp(0., 100.)
            )
        } else {
            "—".to_string()
        };

        let mem_total = system.mem_total_kb.max(1) as f64;
        let proc_mem = detail.total_pss_kb;
        let other_mem = system.mem_used_kb.saturating_sub(proc_mem);
        let mem_share = if system.mem_used_kb > 0 {
            format!(
                "{:.1}%",
                (proc_mem as f64 / system.mem_used_kb as f64 * 100.).clamp(0., 100.)
            )
        } else {
            "—".to_string()
        };

        Some(
            gpui::div()
                .flex()
                .flex_shrink_0()
                .gap(px(metrics::GAP_XL))
                .child(
                    metric_card(t)
                        .child(metric_top(
                            text::text(DeviceText::ShareCpuTitle),
                            String::new(),
                            t,
                            t.primary,
                        ))
                        .child(progress::stacked(
                            t,
                            &[(proc_cpu / 100., t.primary), (other_cpu / 100., t.info)],
                        ))
                        .child(
                            gpui::div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(legend(
                                    &format!(
                                        "{} {:.1}%",
                                        text::text(DeviceText::ShareProc),
                                        proc_cpu
                                    ),
                                    t.primary,
                                    t,
                                ))
                                .child(legend(
                                    &format!(
                                        "{} {:.0}%",
                                        text::text(DeviceText::ShareSysUsed),
                                        system.cpu_used_percent
                                    ),
                                    t.info,
                                    t,
                                ))
                                .child(legend(
                                    &format!(
                                        "{} {}",
                                        text::text(DeviceText::ShareRatio),
                                        cpu_share
                                    ),
                                    t.text_faint,
                                    t,
                                )),
                        ),
                )
                .child(
                    metric_card(t)
                        .child(metric_top(
                            text::text(DeviceText::ShareMemTitle),
                            String::new(),
                            t,
                            t.primary,
                        ))
                        .child(progress::stacked(
                            t,
                            &[
                                ((proc_mem as f64 / mem_total) as f32, t.primary),
                                ((other_mem as f64 / mem_total) as f32, t.info),
                            ],
                        ))
                        .child(
                            gpui::div()
                                .flex()
                                .items_center()
                                .gap(px(12.))
                                .child(legend(
                                    &format!(
                                        "{} {}",
                                        text::text(DeviceText::ShareProc),
                                        format_kb(proc_mem)
                                    ),
                                    t.primary,
                                    t,
                                ))
                                .child(legend(
                                    &format!(
                                        "{} {} / {}",
                                        text::text(DeviceText::ShareSysUsed),
                                        format_kb(system.mem_used_kb),
                                        format_kb(system.mem_total_kb)
                                    ),
                                    t.info,
                                    t,
                                ))
                                .child(legend(
                                    &format!(
                                        "{} {}",
                                        text::text(DeviceText::ShareRatio),
                                        mem_share
                                    ),
                                    t.text_faint,
                                    t,
                                )),
                        ),
                ),
        )
    }

    fn info_panel(&self, detail: &ProcessDetail, t: &AppTokens) -> Div {
        let uid = detail
            .uid
            .map(|uid| uid.to_string())
            .unwrap_or_else(|| "-".into());
        gpui::div()
            .flex()
            .flex_col()
            .child(panel::head(
                t,
                panel::title(text::text(DeviceText::DetailProcessInfo), t),
                gpui::div(),
            ))
            .child(
                gpui::div()
                    .flex()
                    .flex_wrap()
                    .gap(px(metrics::GAP_XL))
                    .px(px(metrics::PAD_X))
                    .pt(px(metrics::GAP_SM))
                    .pb(px(metrics::GAP_XL))
                    .child(info_cell(
                        text::text(DeviceText::ProcPid),
                        self.process.pid.clone(),
                        t,
                    ))
                    .child(info_cell(
                        text::text(DeviceText::ProcUser),
                        detail.user.clone(),
                        t,
                    ))
                    .child(info_cell(text::text(DeviceText::DetailUid), uid, t))
                    .child(info_cell(
                        text::text(DeviceText::ProcCpu),
                        format!("{:.1}%", detail.cpu_percent),
                        t,
                    ))
                    .child(info_cell(
                        text::text(DeviceText::DetailRss),
                        format_kb(detail.rss_kb),
                        t,
                    ))
                    .child(info_cell(
                        text::text(DeviceText::DetailThreads),
                        detail.threads.to_string(),
                        t,
                    ))
                    .child(info_cell(
                        text::text(DeviceText::DetailSwap),
                        format_kb(detail.vm_swap_kb),
                        t,
                    ))
                    .child(info_cell(
                        text::text(DeviceText::DetailStartTime),
                        detail.start_time.clone(),
                        t,
                    )),
            )
            .child(
                gpui::div()
                    .px(px(metrics::PAD_X))
                    .pb(px(metrics::PAD))
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_XS))
                            .font_family(t.sans.clone())
                            .text_color(t.text_weak)
                            .child(text::text(DeviceText::DetailCmdline)),
                    )
                    .child(
                        gpui::div()
                            .mt(px(2.))
                            .text_size(px(metrics::TEXT_SM))
                            .font_family(t.sans.clone())
                            .text_color(t.text)
                            .child(detail.cmdline.clone()),
                    ),
            )
    }

    fn summary_panel(&self, detail: &ProcessDetail, t: &AppTokens) -> Div {
        gpui::div()
            .flex()
            .flex_col()
            .child(panel::head(
                t,
                panel::title(text::text(DeviceText::DetailMemSummary), t),
                panel::meta(text::text(DeviceText::SumTotalPss), t),
            ))
            .child(
                gpui::div()
                    .flex()
                    .flex_wrap()
                    .gap(px(metrics::GAP_XL))
                    .px(px(metrics::PAD_X))
                    .pt(px(metrics::GAP_SM))
                    .pb(px(metrics::PAD))
                    .child(summary_cell(
                        text::text(DeviceText::SumJavaHeap),
                        detail.java_heap_kb,
                        t,
                    ))
                    .child(summary_cell(
                        text::text(DeviceText::SumNativeHeap),
                        detail.native_heap_kb,
                        t,
                    ))
                    .child(summary_cell(
                        text::text(DeviceText::SumCode),
                        detail.code_kb,
                        t,
                    ))
                    .child(summary_cell(
                        text::text(DeviceText::SumStack),
                        detail.stack_kb,
                        t,
                    ))
                    .child(summary_cell(
                        text::text(DeviceText::SumGraphics),
                        detail.graphics_kb,
                        t,
                    ))
                    .child(summary_cell(
                        text::text(DeviceText::SumSystem),
                        detail.system_kb,
                        t,
                    ))
                    .child(summary_cell(
                        text::text(DeviceText::SumTotalPss),
                        detail.total_pss_kb,
                        t,
                    )),
            )
    }

    fn categories_panel(
        &self,
        detail: &ProcessDetail,
        t: &AppTokens,
        cx: &mut Context<Self>,
    ) -> Div {
        let head = table::head(t)
            .child(table::th(
                text::text(DeviceText::ColCategory),
                None,
                false,
                false,
                t,
            ))
            .child(table::th(
                text::text(DeviceText::ColPss),
                Some(84.),
                true,
                true,
                t,
            ))
            .child(table::th(
                text::text(DeviceText::ColPrivateDirty),
                Some(104.),
                true,
                true,
                t,
            ))
            .child(table::th(
                text::text(DeviceText::ColPrivateClean),
                Some(104.),
                true,
                true,
                t,
            ))
            .child(table::th(
                text::text(DeviceText::ColSwapPss),
                Some(84.),
                true,
                true,
                t,
            ));
        let mut body = gpui::div().flex().flex_col();
        for category in &detail.categories {
            let total = category.name == "TOTAL";
            body = body.child(
                table::row(t)
                    .id(ElementId::from(format!("cat-{}", category.name)))
                    .child(table::td(None, false, false, category.name.clone(), t))
                    .child(table::td(
                        Some(84.),
                        true,
                        true,
                        format_kb(category.pss_kb),
                        t,
                    ))
                    .child(table::td(
                        Some(104.),
                        true,
                        true,
                        format_kb(category.private_dirty_kb),
                        t,
                    ))
                    .child(table::td(
                        Some(104.),
                        true,
                        true,
                        format_kb(category.private_clean_kb),
                        t,
                    ))
                    .child(table::td(
                        Some(84.),
                        true,
                        true,
                        format_kb(category.swap_pss_kb),
                        t,
                    ))
                    .when(total, |row| row.border_t_1().border_color(t.border_strong))
                    .test_support(),
            );
        }

        panel::panel(t)
            .flex_1()
            .min_h(px(0.))
            .child(panel::head(
                t,
                panel::title(text::text(DeviceText::DetailMemCategories), t),
                gpui::div(),
            ))
            .child(head)
            .child(
                gpui::div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(
                        gpui::div()
                            .on_children_prepainted({
                                let weak = cx.entity().downgrade();
                                move |_, _window, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        let content_h = this
                                            .scroll
                                            .bounds_for_item(0)
                                            .map(|bounds| f32::from(bounds.size.height))
                                            .unwrap_or(0.0);
                                        let viewport_h =
                                            f32::from(this.scroll.bounds().size.height);
                                        let overflow = content_h > viewport_h + 0.5;
                                        if overflow != this.scroll_overflow {
                                            this.scroll_overflow = overflow;
                                            cx.notify();
                                        }
                                    });
                                }
                            })
                            .id("proc-detail-scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .test_support()
                            .child(gpui::div().flex().flex_col().flex_shrink_0().child(body)),
                    )
                    .children(self.scroll_overflow.then(|| {
                        let weak = cx.entity().downgrade();
                        let notify: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
                            let _ = weak.update(cx, |_, cx| cx.notify());
                        });
                        scrollbar::scrollbar(
                            scrollbar::ScrollbarIds {
                                bar: "proc-detail-scrollbar",
                                track: "proc-detail-scroll-track",
                                thumb: "proc-detail-scroll-thumb",
                                start: "proc-detail-scroll-up",
                                end: "proc-detail-scroll-down",
                            },
                            scrollbar::Axis::Vertical,
                            &self.scroll,
                            self.scroll_drag.clone(),
                            notify,
                            t,
                        )
                    })),
            )
    }

    fn gone_view(&self, t: &AppTokens, cx: &mut Context<Self>) -> AnyElement {
        let on_back = self.on_back.clone();
        let back = cx.listener(move |_, _: &ClickEvent, window, cx| (on_back)(window, cx));
        gpui::div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .items_center()
            .justify_center()
            .child(
                panel::panel(t)
                    .w(px(420.))
                    .p(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP))
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .child(list_row::dot(t.warning, 6.))
                            .child(
                                gpui::div()
                                    .text_size(px(metrics::TEXT_MD))
                                    .font_family(t.sans.clone())
                                    .text_color(t.text)
                                    .child(text::format(
                                        DeviceText::DetailGoneFmt,
                                        &[("pid", &self.process.pid)],
                                    )),
                            ),
                    )
                    .child(gpui::div().flex().child(button::primary(
                        "perf-detail-gone-back",
                        text::text(DeviceText::DetailBack),
                        t,
                        back,
                    )))
                    .id("perf-detail-gone")
                    .test_support(),
            )
            .into_any_element()
    }
}

impl super::DeviceFailure for PerfDetailTab {
    fn device_failure(&self) -> Option<(String, String)> {
        let LoadState::Failed(error) = &self.state else {
            return None;
        };
        Some((self.serial.clone(), error.clone()))
    }
}

impl Render for PerfDetailTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        let body: AnyElement = if self.gone {
            self.gone_view(&t, cx)
        } else {
            match &self.state {
                LoadState::Idle | LoadState::Loading => gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_XL))
                    .pt(px(metrics::PAGE_PT))
                    .px(px(metrics::PAGE_PX))
                    .pb(px(metrics::PAGE_PX))
                    .child(table::skeleton(&t, &[0.9, 0.6, 0.75, 0.5, 0.8, 0.65]))
                    .into_any_element(),
                LoadState::Failed(error) => {
                    let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.retry(cx));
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
                LoadState::Ready(detail) => {
                    let detail = detail.clone();
                    let share = self.share_panel(&detail, &t);
                    let info = self.info_panel(&detail, &t);
                    let summary = self.summary_panel(&detail, &t);
                    let categories = self.categories_panel(&detail, &t, cx);
                    gpui::div()
                        .flex()
                        .flex_1()
                        .min_h(px(0.))
                        .child(
                            gpui::div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.))
                                .overflow_hidden()
                                .pt(px(metrics::PAGE_PT))
                                .px(px(metrics::PAGE_PX))
                                .pb(px(metrics::PAGE_PX))
                                .gap(px(metrics::GAP_XL))
                                .children(share)
                                .child(info.flex_shrink_0())
                                .child(summary.flex_shrink_0())
                                .child(categories),
                        )
                        .into_any_element()
                }
            }
        };

        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.bg)
            .child(self.head(&t, cx))
            .child(body)
            .into_any_element()
    }
}

/// 头部 PID / 用户 chip：与仓库详情同款信息 chip。
fn chip(t: &AppTokens, label: String) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(metrics::CHIP_H))
        .px(px(metrics::CHIP_PX))
        .rounded(px(metrics::RADIUS_SM))
        .bg(t.info_bg)
        .text_size(px(metrics::TEXT_XS))
        .font_family(t.sans.clone())
        .text_color(t.info)
        .child(label)
}

/// 进程信息单元格：上弱标签下等宽值。
fn info_cell(label: &'static str, value: String, t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            gpui::div()
                .text_size(px(metrics::TEXT_XS))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(
            gpui::div()
                .text_size(px(metrics::TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text)
                .child(value),
        )
}

/// 内存摘要单元格：标签 + 大号数值。
fn summary_cell(label: &'static str, kb: u64, t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            gpui::div()
                .text_size(px(metrics::TEXT_XS))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(
            gpui::div()
                .text_size(px(metrics::TEXT_XL))
                .font_family(t.sans.clone())
                .text_color(t.info)
                .child(format_kb(kb)),
        )
}
