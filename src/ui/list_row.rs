use crate::ui::interaction::PressFeedbackExt;

use gpui_kit::TestSupportExt;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, Window, px,
};

use super::metrics::{GAP, GAP_XS, RADIUS};
use super::theme::AppTokens;

/// 设备列表行容器：选中态左侧琥珀指示条；`disabled` 行不响应 hover 与点击。
pub fn row(
    id: impl Into<ElementId>,
    selected: bool,
    disabled: bool,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    content: impl IntoElement,
) -> AnyElement {
    let mut el = gpui::div()
        .id(id)
        .relative()
        .w_full()
        .px(px(GAP))
        .py(px(7.))
        .rounded(px(RADIUS))
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(content)
        .test_support();

    el = if selected {
        el.bg(t.selected).child(
            gpui::div()
                .absolute()
                .left(px(0.))
                .top(px(GAP_XS))
                .bottom(px(GAP_XS))
                .w(px(2.))
                .rounded(px(1.))
                .bg(t.primary),
        )
    } else {
        el
    };

    el = if disabled {
        el.opacity(0.45).cursor_default()
    } else {
        el.cursor_pointer()
            .when(!selected, |d| d.hover(|s| s.bg(t.hover)))
            .press_feedback(t.pressed)
            .on_click(on_click)
    };

    el.into_any_element()
}

/// 状态圆点。
pub fn dot(color: gpui::Hsla, size: f32) -> Div {
    gpui::div().w(px(size)).h(px(size)).rounded_full().bg(color)
}
