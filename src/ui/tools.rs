use std::{cell::Cell, rc::Rc};

use gpui_kit::TestSupportExt;
use gpui_kit::base::DialogChangeReason;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, Pixels, ScrollHandle, StatefulInteractiveElement, Styled, Window, px, relative,
};

use super::{
    button, dialog, metrics, scrollbar,
    state::LoadState,
    status_bar::ToolBadge,
    theme,
};
use crate::resource::{
    icons::Icon,
    strings,
    text::{self, CommonText, ShellText},
};

pub struct ToolStatus {
    pub name: &'static str,
    pub ok: bool,
    pub path: String,
    /// 工具自报的版本号，探测不到时为 `None`（界面上显示 `-`）。
    pub version: Option<String>,
}

impl ToolStatus {
    /// 状态栏右下角使用的两位大写缩写。
    pub(crate) fn abbr(&self) -> &'static str {
        match self.name {
            strings::TOOL_ADB => "AD",
            strings::TOOL_KEYTOOL => "KT",
            strings::TOOL_APKSIGNER => "AS",
            strings::TOOL_AAPT2 => "A2",
            strings::TOOL_GIT => "GT",
            _ => "??",
        }
    }
}

pub struct ToolReport {
    pub items: Vec<ToolStatus>,
}

impl ToolReport {
    pub fn badges(&self) -> Vec<ToolBadge> {
        self.items
            .iter()
            .map(|item| ToolBadge {
                abbr: item.abbr(),
                ok: item.ok,
            })
            .collect()
    }

    pub fn summary(&self) -> String {
        let summary = self
            .items
            .iter()
            .map(|item| {
                let mark = if item.ok {
                    ShellText::Installed
                } else {
                    ShellText::NotInstalled
                };
                format!("{}{}", item.name, text::text(mark))
            })
            .collect::<Vec<_>>()
            .join(" · ");
        text::format(ShellText::ToolsDetected, &[("summary", &summary)])
    }
}

pub struct ToolsDialog {
    pub open: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
    drag: scrollbar::DragState,
    overflow: bool,
}

impl ToolsDialog {
    pub fn new(cx: &App) -> Self {
        Self {
            open: false,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            drag: Rc::new(Cell::new(None)),
            overflow: false,
        }
    }

    pub fn open<V: 'static>(&mut self, window: &mut Window, cx: &mut Context<V>) {
        self.open = true;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn close(&mut self) {
        self.open = false;
        self.drag.set(None);
    }

    pub fn render<V: 'static>(
        &self,
        report: &LoadState<ToolReport>,
        t: &theme::AppTokens,
        cx: &mut Context<V>,
        dialog_state: fn(&mut V) -> &mut Self,
        refresh: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Option<AnyElement> {
        if !self.open {
            return None;
        }
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, _window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| {
                        dialog_state(this).close();
                        cx.notify();
                    });
                }
            };
        let close = move |this: &mut V, _: &ClickEvent, _: &mut Window, cx: &mut Context<V>| {
            dialog_state(this).close();
            cx.notify();
        };
        let footer = gpui::div()
            .flex()
            .gap(px(8.))
            .child(probe(
                "tools-refresh",
                button::secondary_icon(
                    "tools-refresh-button",
                    Icon::Refresh,
                    text::text(CommonText::Refresh),
                    t,
                    refresh,
                ),
            ))
            .child(probe(
                "tools-close",
                button::secondary(
                    "tools-close-button",
                    text::text(CommonText::Close),
                    t,
                    cx.listener(close),
                ),
            ));
        let body = self.body(report, cx, t, dialog_state);
        let close = cx.listener(close);
        Some(
            dialog::modal(
                cx,
                text::text(ShellText::ToolsTitle),
                body,
                Some(footer),
                t,
                self.focus.clone(),
                close,
                on_open_change,
            )
            .into_any_element(),
        )
    }

    fn body<V: 'static>(
        &self,
        report: &LoadState<ToolReport>,
        cx: &mut Context<V>,
        t: &theme::AppTokens,
        dialog_state: fn(&mut V) -> &mut Self,
    ) -> AnyElement {
        let content = match report {
            LoadState::Ready(report) => tool_columns(report, t),
            LoadState::Loading | LoadState::Idle => hint(text::text(ShellText::ToolsLoading), t),
            LoadState::Failed(message) => hint(message, t),
        };
        let overflow = matches!(report, LoadState::Ready(_)) && self.overflow;
        let owner = cx.entity().downgrade();
        let scroll = gpui::div()
            .on_children_prepainted(move |_, _, cx| {
                let _ = owner.update(cx, |owner, cx| {
                    let dialog = dialog_state(owner);
                    let width = dialog
                        .scroll
                        .bounds_for_item(0)
                        .map(|bounds| bounds.size.width);
                    let overflow = width
                        .is_some_and(|width| width > dialog.scroll.bounds().size.width + px(0.5));
                    if dialog.overflow != overflow {
                        dialog.overflow = overflow;
                        cx.notify();
                    }
                });
            })
            .id("tools-scroll")
            .flex()
            .items_start()
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            .child(content);
        let strip = overflow.then(|| {
            let weak = cx.entity().downgrade();
            let notify: Rc<dyn Fn(&mut App)> = Rc::new(move |cx: &mut App| {
                let _ = weak.update(cx, |_, cx| cx.notify());
            });
            scrollbar::scrollbar(
                scrollbar::ScrollbarIds {
                    bar: "tools-scrollbar",
                    track: "tools-track",
                    thumb: "tools-thumb",
                    start: "tools-scroll-left",
                    end: "tools-scroll-right",
                },
                scrollbar::Axis::Horizontal,
                &self.scroll,
                self.drag.clone(),
                notify,
                t,
            )
        });
        gpui::div()
            .relative()
            .flex()
            .flex_col()
            .when(overflow, |d| d.pb(scrollbar::STRIP + SCROLL_GAP))
            .child(scroll)
            .children(strip)
            .into_any_element()
    }
}

/// 原型 `.tool-scroll` 的 padding-bottom：末行与条带之间的间隙。
const SCROLL_GAP: Pixels = px(4.);

/// 三列各自纵向排列：列宽随该列最宽的内容（标签 / 版本 / 路径），
/// 行底边由各列同一行的单元格拼成，整行仍随滚动容器横向展开。
fn tool_columns(report: &ToolReport, t: &theme::AppTokens) -> gpui::Div {
    let last = report.items.len().saturating_sub(1);
    let mut tags = gpui::div().flex().flex_col().flex_none();
    let mut versions = gpui::div().flex().flex_col().flex_none();
    let mut paths = gpui::div().flex().flex_col().flex_none();
    for (index, item) in report.items.iter().enumerate() {
        let bottom = index != last;
        tags = tags.child(tag_cell(item, bottom, t));
        versions = versions.child(version_cell(item, bottom, t));
        paths = paths.child(path_cell(item, bottom, t));
    }
    gpui::div()
        .flex()
        .items_start()
        .flex_none()
        .min_w(relative(1.))
        .child(tags)
        .child(versions)
        .child(paths)
}

/// 单元格：行高 28（含 1px 分隔线），最后一行不画线。
fn tool_cell(bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    let cell = gpui::div()
        .h(px(28.))
        .flex()
        .items_center()
        .border_color(t.border_row);
    if bottom { cell.border_b_1() } else { cell }
}

fn tag_cell(item: &ToolStatus, bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    let (chip_bg, chip_fg, mark) = if item.ok {
        (t.success_bg, t.success, text::text(ShellText::Installed))
    } else {
        (t.error_bg, t.error, text::text(ShellText::NotInstalled))
    };

    tool_cell(bottom, t).pl(px(10.)).pr(px(10.)).child(
        gpui::div()
            .h(px(18.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(3.))
            .bg(chip_bg)
            .text_size(px(metrics::TEXT_XS))
            .font_family(t.sans.clone())
            .text_color(chip_fg)
            .child(format!("{}{}", item.name, mark)),
    )
}

fn version_cell(item: &ToolStatus, bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    tool_cell(bottom, t).pr(px(10.)).child(
        gpui::div()
            .whitespace_nowrap()
            .text_size(px(metrics::TEXT_SM))
            .font_family(t.sans.clone())
            .text_color(t.text_weak)
            .child(match &item.version {
                Some(version) => format!("v{version}"),
                None => "—".to_string(),
            }),
    )
}

fn path_cell(item: &ToolStatus, bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    tool_cell(bottom, t).pr(px(10.)).child(
        gpui::div()
            .whitespace_nowrap()
            .text_size(px(metrics::TEXT_SM))
            .font_family(t.sans.clone())
            .text_color(t.text_faint)
            .child(if item.ok {
                item.path.clone()
            } else {
                "-".to_string()
            }),
    )
}

fn hint(text: &str, t: &theme::AppTokens) -> gpui::Div {
    gpui::div()
        .py(px(10.))
        .text_size(px(metrics::TEXT_SM))
        .font_family(t.sans.clone())
        .text_color(t.text_faint)
        .child(text.to_string())
}

/// `Button` 不满足 `test_support` 的 Element 约束，用同尺寸容器包一层供 ui-test 定位。
fn probe(id: &'static str, element: impl IntoElement) -> impl IntoElement {
    gpui::div().id(id).child(element).test_support()
}
