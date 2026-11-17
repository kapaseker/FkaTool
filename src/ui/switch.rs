use gpui_kit::TestSupportExt;
use gpui_kit::gpui::{
    self, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, px,
};

use super::metrics::{GAP_SM, RADIUS_SM, RADIUS_XS, TEXT_SM};
use super::theme::AppTokens;

/// 开关：左侧 11px 文案 + 34×20 轨道（开启时琥珀）。S4/S5 的编辑模式与 symlink 复用。
pub fn switch(
    id: impl Into<ElementId>,
    on: bool,
    label: &'static str,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let track = gpui::div()
        .relative()
        .w(px(34.))
        .h(px(20.))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(if on { t.primary } else { t.input_border })
        .bg(if on { t.warning_bg } else { t.input_bg })
        .child(
            gpui::div()
                .absolute()
                .top(px(2.))
                .left(px(if on { 16. } else { 2. }))
                .w(px(14.))
                .h(px(14.))
                .rounded(px(RADIUS_XS))
                .bg(if on { t.primary } else { t.text_dim }),
        );

    gpui::div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(GAP_SM))
        .cursor_pointer()
        .on_click(on_click)
        .child(
            gpui::div()
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(track)
        .test_support()
}
