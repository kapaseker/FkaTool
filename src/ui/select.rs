use crate::ui::interaction::PressFeedbackExt;

use std::rc::Rc;

use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, deferred, px,
};

use super::metrics::{CONTROL_H_SM, GAP, GAP_XS, RADIUS, RADIUS_SM, TEXT_SM};
use super::theme::AppTokens;

/// 下拉选项回调：`(选项下标, window, cx)`。
pub type Picker = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// 轻量下拉：触发器 + 绝对定位菜单。菜单通过 `deferred` 提升绘制优先级。
/// ponytail: 未实现点击外部关闭（选项点击或再次点触发器即关闭），当前两处用法可接受。
#[allow(clippy::too_many_arguments)]
pub fn dropdown(
    id: &'static str,
    label: impl Into<SharedString>,
    open: bool,
    selected: usize,
    options: Vec<SharedString>,
    width: f32,
    t: &AppTokens,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_pick: Picker,
) -> Div {
    let trigger = gpui::div()
        .id(ElementId::from(id))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(GAP))
        .h(px(CONTROL_H_SM))
        .px(px(GAP))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(t.input_border)
        .bg(t.input_bg)
        .cursor_pointer()
        .hover(|s| s.border_color(t.control_border_hover))
        .press_feedback(t.pressed)
        .on_click(on_toggle)
        .child(
            gpui::div()
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_secondary)
                .child(label.into()),
        )
        .child(
            gpui::div()
                .text_size(px(9.))
                .font_family(t.mono.clone())
                .text_color(t.text_faint)
                .child("▾"),
        );

    dropdown_with_trigger(
        id,
        trigger.into_any_element(),
        open,
        selected,
        options,
        width,
        t,
        on_pick,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn dropdown_with_trigger(
    id: &'static str,
    trigger: gpui::AnyElement,
    open: bool,
    selected: usize,
    options: Vec<SharedString>,
    width: f32,
    t: &AppTokens,
    on_pick: Picker,
) -> Div {
    let root = gpui::div().relative().w(px(width)).child(trigger);
    if !open {
        return root;
    }

    let mut menu = gpui::div()
        .absolute()
        .top(px(30.))
        .left(px(0.))
        .w(px(width))
        .flex()
        .flex_col()
        .p(px(GAP_XS))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(t.border)
        .bg(t.panel)
        .shadow(t.shadow_lg.clone());
    for (index, option) in options.iter().enumerate() {
        let pick = on_pick.clone();
        menu = menu.child(
            gpui::div()
                .id(ElementId::from(format!("{}-{}", id, index)))
                .h(px(CONTROL_H_SM))
                .px(px(GAP))
                .flex()
                .items_center()
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .when(index == selected, |d| d.bg(t.selected))
                .when(index != selected, |d| d.hover(|s| s.bg(t.hover)))
                .press_feedback(t.pressed)
                .on_click(move |_event, window: &mut Window, cx: &mut App| pick(index, window, cx))
                .child(
                    gpui::div()
                        .text_size(px(TEXT_SM))
                        .font_family(t.sans.clone())
                        .text_color(if index == selected {
                            t.text
                        } else {
                            t.text_secondary
                        })
                        .child(option.clone()),
                ),
        );
    }
    root.child(deferred(menu).with_priority(1))
}
