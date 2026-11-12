use gpui_kit::gpui::{
    self, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Window, px,
};
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::base::input::InputEditorStyle;
use gpui_kit::TestSupportExt;

use super::button::svg_icon;
use super::theme::{self, AppTokens};
use crate::resource::icons::Icon;

/// 输入状态构造器，配合 `cx.new` 使用。
pub fn state(
    window: &mut Window,
    cx: &mut Context<InputState>,
    placeholder: &'static str,
) -> InputState {
    InputState::new(window, cx).placeholder(placeholder)
}

/// 把设计稿颜色投影到 base 输入框。
pub fn style(input: &Entity<InputState>, cx: &mut App) {
    let t = theme::app(cx);
    input.update(cx, |state, _| {
        state.set_editor_style(InputEditorStyle {
            foreground: t.text,
            muted_foreground: t.text_placeholder,
            background: t.input_bg,
            selection: t.info.alpha(0.35),
            caret: t.primary,
            ..InputEditorStyle::default()
        });
    });
}

/// 28px 单行输入框：可选前置图标 + 内嵌文本域。
pub fn field(
    id: impl Into<gpui::ElementId>,
    input: &Entity<InputState>,
    icon: Option<Icon>,
    t: &AppTokens,
) -> impl IntoElement {
    gpui::div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(6.))
        .h(px(28.))
        .px(px(8.))
        .rounded(px(4.))
        .border_1()
        .border_color(t.input_border)
        .bg(t.input_bg)
        .children(icon.map(|icon| svg_icon(icon, 13., t.text_faint)))
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .child(Input::new(input)),
        )
        .test_support()
}

/// 实体输入框取值。
pub fn value(input: &Entity<InputState>, cx: &App) -> SharedString {
    input.read(cx).value()
}
