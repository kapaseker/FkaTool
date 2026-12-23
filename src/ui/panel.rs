use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{self, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, px};

use super::metrics::{GAP, PAD, PANEL_HEADER_H, RADIUS, TABLE_ROW_H, TEXT_MD, TEXT_SM, TEXT_XS};
use super::theme::AppTokens;

/// 占位页内容：居中弱提示。
pub fn placeholder(t: &AppTokens, text: &'static str) -> Div {
    gpui::div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            gpui::div()
                .text_size(px(TEXT_MD))
                .font_family(t.sans.clone())
                .text_color(t.text_faint)
                .child(text),
        )
}

/// 面板壳：描边 + 面板底色 + 圆角裁剪。
pub fn panel(t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .rounded(px(RADIUS))
        .border_1()
        .border_color(t.border)
        .bg(t.panel)
        .overflow_hidden()
}

/// 面板头：左标题 / 右操作区（原型 `.panel-head` padding 0 12）。
pub fn head(t: &AppTokens, left: impl IntoElement, right: impl IntoElement) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .h(px(PANEL_HEADER_H))
        .px(px(PAD))
        .border_b_1()
        .border_color(t.border)
        .child(gpui::div().flex_1().min_w(px(0.)).child(left))
        .child(right)
}

/// 面板标题。
pub fn title(text: impl Into<SharedString>, t: &AppTokens) -> Div {
    gpui::div()
        .text_size(px(TEXT_MD))
        .font_weight(FontWeight::SEMIBOLD)
        .font_family(t.sans.clone())
        .text_color(t.text)
        .child(text.into())
}

/// 面板头弱说明：小字（原型 `.panel-head em` 用极淡色）。
pub fn meta(text: impl Into<SharedString>, t: &AppTokens) -> Div {
    gpui::div()
        .text_size(px(TEXT_XS))
        .font_family(t.sans.clone())
        .text_color(t.text_dim)
        .child(text.into())
}

/// 键值行（原型 `.kv`）：28px 行高、分隔线，左标签 230px 弱色，右值 11px 等宽数字或 12px 正文。
/// 值是任意元素：传文本即可，离屏断言文本时用 `.test_text(...)` 包一层。
pub fn kv(label: &'static str, value: impl IntoElement, t: &AppTokens, tabular: bool) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .h(px(TABLE_ROW_H))
        .px(px(PAD))
        .border_b_1()
        .border_color(t.border_row)
        .child(
            gpui::div()
                .w(px(230.))
                .flex_shrink_0()
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .text_ellipsis()
                .child(label),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(if tabular { TEXT_SM } else { TEXT_MD }))
                .font_family(t.sans.clone())
                .when(tabular, |d| {
                    d.font_features(super::theme::tnum_features())
                })
                .text_color(t.text_secondary)
                .child(value),
        )
}

/// 空态文案（原型 `.ph`：11px 弱色居中）。
pub fn empty(t: &AppTokens, text: impl Into<SharedString>) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(GAP))
        .py(px(36.))
        .child(
            gpui::div()
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(text.into()),
        )
}

/// 页级占位（未选设备）：居中提示。
pub fn centered(t: &AppTokens, text: &'static str) -> Div {
    gpui::div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            gpui::div()
                .text_size(px(TEXT_MD))
                .font_family(t.sans.clone())
                .text_color(t.text_faint)
                .child(text),
        )
}
