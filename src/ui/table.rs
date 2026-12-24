use crate::ui::interaction::PressFeedbackExt;

use gpui_kit::TestSupportExt;
use gpui_kit::base::TestTextExt;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Div, ElementId, Hsla, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, px, relative,
};

use super::button::svg_icon;
use super::metrics::{
    GAP, GAP_LG, GAP_SM, PAD, PAD_X, RADIUS_SM, TABLE_ROW_H, TEXT_LINE_HEIGHT, TEXT_MD, TEXT_SM,
    TEXT_XS,
};
use super::theme::AppTokens;
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText};

/// 表头容器：sticky 视觉（独立底色 + 下边线）。
pub fn head(t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .h(px(TABLE_ROW_H))
        .bg(t.table_head_bg)
        .border_b_1()
        .border_color(t.border)
}

/// 普通表头单元格。`tabular` 为数值列样式（等宽数字）。
pub fn th(
    label: &'static str,
    width: Option<f32>,
    right: bool,
    tabular: bool,
    t: &AppTokens,
) -> AnyElement {
    th_inner(label, width, right, tabular, t.text_faint, t).into_any_element()
}

/// 可排序表头单元格：`sorted` 为 `None` 表示未参与排序。`tabular` 为数值列样式（等宽数字）。
#[allow(clippy::too_many_arguments)]
pub fn sort_th(
    id: impl Into<ElementId>,
    label: &'static str,
    width: Option<f32>,
    right: bool,
    tabular: bool,
    sorted: Option<bool>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let cell = th_inner(label, width, right, tabular, t.text_faint, t)
        .id(id)
        .gap(px(3.))
        .cursor_pointer()
        .press_feedback(t.pressed)
        .on_click(on_click);
    let cell = match sorted {
        Some(ascending) => cell.child(
            // 实测（100% DPI）：行盒中心比中文墨迹中心低 0.5px、比英文大写低 1.15px，
            // 混排字体基线差无法用 line_height 消除；pb(2) 包裹层把图标上提 1px，
            // 两种脚本的偏差都收敛到 ≤0.5px。
            gpui::div().flex().items_start().pb(px(2.)).child(svg_icon(
                if ascending {
                    Icon::SortUp
                } else {
                    Icon::SortDown
                },
                9.,
                t.primary,
            )),
        ),
        None => cell,
    };
    cell.test_support().into_any_element()
}

fn th_inner(
    label: &'static str,
    width: Option<f32>,
    right: bool,
    tabular: bool,
    color: Hsla,
    t: &AppTokens,
) -> Div {
    let cell = gpui::div()
        .flex()
        .items_center()
        .h_full()
        .px(px(PAD))
        .min_w(px(0.));
    let cell = match width {
        Some(width) => cell.w(px(width)),
        None => cell.flex_1(),
    };
    cell.when(right, |d| d.justify_end())
        .text_size(px(TEXT_XS))
        .line_height(relative(TEXT_LINE_HEIGHT))
        .font_family(t.sans.clone())
        .when(tabular, |d| d.font_features(super::theme::tnum_features()))
        .text_color(color)
        .child(SharedString::from(label).test_text(label))
}

/// 表格行：28px、行分隔线、hover 底色。
pub fn row(t: &AppTokens) -> Div {
    selectable_row(t, false)
}

pub fn selectable_row(t: &AppTokens, selected: bool) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .w_full()
        .h(px(TABLE_ROW_H))
        .border_b_1()
        .border_color(t.border_row)
        .when(selected, |row| row.bg(t.selected))
        .when(!selected, |row| row.hover(|s| s.bg(t.hover)))
}

/// 普通单元格。`tabular` 为数值列样式（MiSans `tnum` 等宽数字）。
pub fn td(
    width: Option<f32>,
    right: bool,
    tabular: bool,
    text: impl Into<SharedString>,
    t: &AppTokens,
) -> Div {
    let text: SharedString = text.into();
    let cell = gpui::div()
        .flex()
        .items_center()
        .h_full()
        .px(px(PAD))
        .min_w(px(0.))
        .overflow_hidden();
    let cell = match width {
        Some(width) => cell.w(px(width)),
        None => cell.flex_1(),
    };
    cell.when(right, |d| d.justify_end())
        .text_size(px(if tabular { TEXT_SM } else { TEXT_MD }))
        .font_family(t.sans.clone())
        .when(tabular, |d| d.font_features(super::theme::tnum_features()))
        .text_color(t.text_secondary)
        .child(
            gpui::div()
                .min_w(px(0.))
                .truncate()
                .child(text.clone().test_text(text.as_ref())),
        )
}

/// 表内提示（空态 / 无匹配 / 加载中）。
pub fn hint(t: &AppTokens, text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    gpui::div()
        .py(px(22.))
        .w_full()
        .text_size(px(TEXT_SM))
        .font_family(t.sans.clone())
        .text_color(t.text_faint)
        .child(text.clone().test_text(text))
}

/// 表内错误态：失败命令文案 + 重试按钮。
pub fn error(
    t: &AppTokens,
    message: impl Into<SharedString>,
    on_retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(GAP))
        .py(px(18.))
        .child(
            gpui::div()
                .flex()
                .items_start()
                .gap(px(GAP_SM))
                .w_full()
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.error)
                // 原型 `.ph.err .ic`：22px 告警图标。
                .child(svg_icon(Icon::Alert, 22., t.error))
                .child(gpui::div().flex_1().min_w(px(0.)).child(message.into())),
        )
        .child(super::button::tiny(
            "table-retry",
            text::text(CommonText::Retry),
            t,
            on_retry,
        ))
}

/// 骨架屏占位条，`widths` 为每行条宽占比。
pub fn skeleton(t: &AppTokens, widths: &[f32]) -> Div {
    let mut rows = gpui::div().flex().flex_col().gap(px(GAP_LG)).py(px(PAD_X));
    for width in widths {
        rows = rows.child(skeleton_bar(t, *width));
    }
    rows
}

pub fn skeleton_bar(t: &AppTokens, width: f32) -> Div {
    gpui::div()
        .h(px(10.))
        .w(gpui::relative(width))
        .rounded(px(RADIUS_SM))
        .bg(t.progress_track)
}
