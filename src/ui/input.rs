use gpui_kit::TestSupportExt;
use gpui_kit::base::input::InputEditorStyle;
use gpui_kit::base::input::{Input, InputState};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, Window, px,
};

use super::button::svg_icon;
use super::metrics::{CONTROL_H, GAP, GAP_SM, RADIUS, TEXT_SM};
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

/// 30px 单行输入框（原型 `.input`）：可选前置图标 + 内嵌文本域 + 非空时尾部清除按钮。
///
/// 清除按钮作为 flex 兄弟节点排在文本域之后，文本域 `flex_1 + min_w(0)` 会自动让位，
/// 按钮不会覆盖文字；与文本域之间由容器 `gap` 控制间距。
pub fn field(
    id: impl Into<gpui::ElementId>,
    input: &Entity<InputState>,
    icon: Option<Icon>,
    t: &AppTokens,
    cx: &App,
) -> impl IntoElement {
    let has_value = !input.read(cx).value().is_empty();
    let clear_input = input.clone();
    gpui::div()
        .flex()
        .items_center()
        .gap(px(GAP_SM))
        .h(px(CONTROL_H))
        .px(px(GAP))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(t.input_border)
        .bg(t.input_bg)
        .text_size(px(TEXT_SM))
        .text_color(t.text)
        .children(icon.map(|icon| svg_icon(icon, 13., t.text_faint)))
        .child(gpui::div().flex_1().min_w(px(0.)).child(Input::new(input)))
        .when(has_value, move |el| {
            el.child(
                super::button::icon_small(
                    "input-clear",
                    Icon::InputClear,
                    t.text_faint,
                    t,
                    move |_event, window, cx| {
                        // 清除是用户编辑，需发出 Change，让搜索等订阅者同步更新。
                        clear_input.update(cx, |state, cx| state.replace_all("", window, cx));
                    },
                )
                .focusable(false),
            )
        })
        .id(id)
        .test_support()
}

/// 实体输入框取值。
pub fn value(input: &Entity<InputState>, cx: &App) -> SharedString {
    input.read(cx).value()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::gpui::Render;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext};

    struct Probe {
        input: Entity<InputState>,
    }
    impl Render for Probe {
        fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = crate::ui::theme::app(cx);
            gpui::div()
                .w(px(240.))
                .child(field("probe-field", &self.input, None, &t, cx))
        }
    }

    /// 空值不显示清除按钮；输入非空后按钮出现；点击按钮清空且按钮消失。
    #[gpui_kit::test]
    fn clear_button_toggle(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (view, cx) = cx.add_window_view(|window, cx| Probe {
            input: cx.new(|cx| state(window, cx, "p")),
        });
        // 直接持有实体句柄，后续仅更新实体、不触碰视图，验证 GPUI 自动跟踪渲染期读取的实体。
        let input = cx.update(|_, cx| view.read(cx).input.clone());
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert!(
                window.try_find("input-clear").is_none(),
                "空值不应出现清除按钮"
            );

            input.update(cx, |s, cx| s.set_value("abc", window, cx));
            window.render_frame(cx);
            assert!(
                window.try_find("input-clear").is_some(),
                "非空应出现清除按钮"
            );

            window.click("input-clear", cx);
            window.render_frame(cx);
            assert_eq!(input.read(cx).value(), "", "点击应清空输入");
            assert!(
                window.try_find("input-clear").is_none(),
                "点击清除后按钮应消失"
            );
        });
    }
}
