use gpui_kit::gpui::{self, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, px};

use super::metrics::{
    GAP, GAP_XL, PANEL_HEADER_H, PAD, RADIUS, TEXT_MD, TEXT_SM, TEXT_XS,
};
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

/// 面板头弱说明：等宽小字（原型 `.panel-head em` 用极淡色）。
pub fn meta(text: impl Into<SharedString>, t: &AppTokens) -> Div {
    gpui::div()
        .text_size(px(TEXT_XS))
        .font_family(t.mono.clone())
        .text_color(t.text_dim)
        .child(text.into())
}

/// 键值行：左侧标签 11px 弱色，右侧值 12px。
pub fn kv(label: &'static str, value: impl Into<SharedString>, t: &AppTokens, mono: bool) -> Div {
    gpui::div()
        .flex()
        .items_start()
        .gap(px(GAP_XL))
        .py(px(5.))
        .child(
            gpui::div()
                .w(px(112.))
                .flex_shrink_0()
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_faint)
                .child(label),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(if mono { TEXT_SM } else { TEXT_MD }))
                .font_family(if mono { t.mono.clone() } else { t.sans.clone() })
                .text_color(t.text_secondary)
                .child(value.into()),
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
