use gpui_kit::gpui::{
    self, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Window, px,
};
use gpui_kit::base::Button;

use super::metrics::CONTROL_H;
use super::theme::AppTokens;
use crate::resource::icons::Icon;

/// 自绘主按钮：琥珀底、深色文字。
pub fn primary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .h(px(CONTROL_H))
        .px(px(12.))
        .rounded(px(4.))
        .bg(t.primary)
        .text_color(t.primary_fg)
        .font_family(t.sans.clone())
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(t.primary_hover))
        .on_click(on_click)
        .child(label.into())
}

/// 自绘次级按钮：透明底 + 控件描边。
pub fn secondary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .h(px(CONTROL_H))
        .px(px(12.))
        .rounded(px(4.))
        .border_1()
        .border_color(t.control_border)
        .text_color(t.text_secondary)
        .font_family(t.sans.clone())
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(t.hover).border_color(t.control_border_hover))
        .on_click(on_click)
        .child(label.into())
}

/// 26px 图标按钮，图标 14px。
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: Icon,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .size(px(26.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
        .on_click(on_click)
        .child(svg_icon(icon, 14., t.text_weak))
}

/// 24px 小按钮：表内重试、Tab 条快捷操作。
pub fn tiny(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .h(px(24.))
        .px(px(10.))
        .rounded(px(4.))
        .border_1()
        .border_color(t.control_border)
        .text_color(t.text_secondary)
        .font_family(t.sans.clone())
        .text_size(px(11.))
        .cursor_pointer()
        .hover(|s| s.bg(t.hover).border_color(t.control_border_hover))
        .on_click(on_click)
        .child(label.into())
}

/// 30px 危险按钮：错误色描边与文字（删除确认）。
pub fn danger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .h(px(CONTROL_H))
        .px(px(12.))
        .rounded(px(4.))
        .border_1()
        .border_color(t.error.alpha(0.4))
        .text_color(t.error)
        .font_family(t.sans.clone())
        .text_size(px(12.))
        .cursor_pointer()
        .hover(|s| s.bg(t.error_bg).border_color(t.error.alpha(0.4)))
        .on_click(on_click)
        .child(label.into())
}

/// 24px 危险小按钮（列表行删除）。
pub fn tiny_danger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .h(px(24.))
        .px(px(8.))
        .rounded(px(3.))
        .border_1()
        .border_color(t.error.alpha(0.4))
        .text_color(t.error)
        .font_family(t.sans.clone())
        .text_size(px(11.))
        .cursor_pointer()
        .hover(|s| s.bg(t.error_bg).border_color(t.error.alpha(0.4)))
        .on_click(on_click)
        .child(label.into())
}

/// 22px 图标按钮，图标 13px（表内复制 / 结束进程）。
pub fn icon_small(
    id: impl Into<ElementId>,
    icon: Icon,
    color: gpui::Hsla,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .size(px(22.))
        .rounded(px(3.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
        .on_click(on_click)
        .child(svg_icon(icon, 13., color))
}

/// `svg().path()` 的元素，颜色走 alpha-mask 着色。
pub fn svg_icon(icon: Icon, size: f32, color: gpui::Hsla) -> impl IntoElement {
    gpui::svg()
        .path(icon.path())
        .size(px(size))
        .text_color(color)
}
