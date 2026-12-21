use crate::ui::interaction::PressFeedbackExt;

use gpui_kit::TestSupportExt;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, px,
};

use super::metrics::{GAP, RADIUS_XS, RAIL_ITEM_H, RAIL_ITEM_W, RAIL_RADIUS, RAIL_W, TEXT_XS};
use super::theme::AppTokens;
use crate::resource::icons::Icon;

/// 左侧 64px 图标栏容器（原型 `.rail`：padding 8/0/10、gap 8、右边线用强分隔）。
pub fn rail(children: Vec<AnyElement>, t: &AppTokens) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(GAP))
        .w(px(RAIL_W))
        .h_full()
        .pt(px(GAP))
        .pb(px(10.))
        .bg(t.chrome_bg)
        .border_r_1()
        .border_color(t.border_strong)
        .children(children)
}

/// 单个 rail 项：图标 18px + 10px 文字；激活态底色 + 左侧 2px 琥珀指示条。
pub fn rail_item(
    id: impl Into<SharedString>,
    icon: Icon,
    label: &'static str,
    active: bool,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let group: SharedString = id.into();
    let fg = if active { t.primary } else { t.text_weak };
    gpui::div()
        .id(ElementId::Name(group.clone().into()))
        .group(group.clone())
        .relative()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        // 原型 rail 项图标/文字间距 3，阶梯外一次性值（design-spec 未收录，仅此处使用）。
        .gap(px(3.))
        .w(px(RAIL_ITEM_W))
        .h(px(RAIL_ITEM_H))
        .rounded(px(RAIL_RADIUS))
        .cursor_pointer()
        .text_color(fg)
        .when(active, |d| d.bg(t.selected))
        // 原型 hover：底色 + 文字、图标一并提到 `#cfd5da`（design-spec §3 currentColor 语义）。
        .when(!active, |d| {
            d.hover(|s| s.bg(t.hover).text_color(t.text_secondary))
        })
        .press_feedback(t.pressed)
        .on_click(on_click)
        // 原型 rail 图标 18px，阶梯外一次性值（ICON_* 覆盖 11/12/16，此值仅此处使用）。
        // svg 不继承父级文字色，用 group_hover 改自身 text_color 与文字同步提亮。
        .child(
            gpui::svg()
                .path(icon.path())
                .size(px(18.))
                .text_color(fg)
                .when(!active, |s| {
                    s.group_hover(group, |s| s.text_color(t.text_secondary))
                }),
        )
        .child(
            gpui::div()
                .text_size(px(TEXT_XS))
                .font_family(t.sans.clone())
                .child(label),
        )
        .when(active, |d| {
            d.child(
                gpui::div()
                    .absolute()
                    .left(px(-4.))
                    .top(px(11.))
                    .bottom(px(11.))
                    .w(px(2.))
                    .rounded(px(RADIUS_XS))
                    .bg(t.primary),
            )
        })
        .test_support()
}
