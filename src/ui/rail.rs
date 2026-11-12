use gpui_kit::TestSupportExt;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, Window, px,
};

use super::button::svg_icon;
use super::metrics::{RAIL_ITEM_H, RAIL_RADIUS, RAIL_W};
use super::theme::AppTokens;
use crate::resource::icons::Icon;

/// 左侧 64px 图标栏容器。
pub fn rail(children: Vec<AnyElement>, t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .w(px(RAIL_W))
        .h_full()
        .px(px(8.))
        .py(px(8.))
        .bg(t.chrome_bg)
        .border_r_1()
        .border_color(t.border)
        .children(children)
}

/// 单个 rail 项：图标 18px + 10px 文字；激活态底色 + 左侧 2px 琥珀指示条。
pub fn rail_item(
    id: impl Into<ElementId>,
    icon: Icon,
    label: &'static str,
    active: bool,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let fg = if active { t.text } else { t.text_weak };
    gpui::div()
        .id(id)
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.))
        .w_full()
        .h(px(RAIL_ITEM_H))
        .rounded(px(RAIL_RADIUS))
        .cursor_pointer()
        .when(active, |d| d.bg(t.selected))
        .hover(|s| s.bg(t.hover))
        .on_click(on_click)
        .child(svg_icon(icon, 18., fg))
        .child(
            gpui::div()
                .text_size(px(10.))
                .font_family(t.sans.clone())
                .text_color(fg)
                .child(label),
        )
        .when(active, |d| {
            d.child(
                gpui::div()
                    .absolute()
                    .left(px(0.))
                    .top(px(8.))
                    .bottom(px(8.))
                    .w(px(2.))
                    .rounded_full()
                    .bg(t.primary),
            )
        })
        .test_support()
}
