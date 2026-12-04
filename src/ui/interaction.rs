use gpui_kit::gpui::{Hsla, StatefulInteractiveElement, Styled};

/// 所有点击区域共用原生按下态，不在业务组件内维护按下状态。
pub trait PressFeedbackExt: StatefulInteractiveElement {
    fn press_feedback(self, color: Hsla) -> Self {
        self.active(|style| style.bg(color))
    }
}

impl<T: StatefulInteractiveElement> PressFeedbackExt for T {}

#[cfg(test)]
mod tests {
    use gpui_kit::gpui::{
        self, Context, InputEvent, IntoElement, MouseButton, MouseDownEvent, MouseUpEvent,
        ParentElement, Render, Styled, Window, px,
    };
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext};

    struct Probe {
        activations: usize,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = crate::ui::theme::app(cx);
            gpui::div().flex().gap(px(20.)).children([
                crate::ui::button::primary(
                    "enabled",
                    "启用",
                    &t,
                    cx.listener(|this, _, _, cx| {
                        this.activations += 1;
                        cx.notify();
                    }),
                )
                .into_any_element(),
                crate::ui::button::primary(
                    "disabled",
                    "禁用",
                    &t,
                    cx.listener(|this, _, _, cx| {
                        this.activations += 100;
                        cx.notify();
                    }),
                )
                .disabled(true)
                .into_any_element(),
            ])
        }
    }

    #[gpui_kit::test]
    fn feedback_preserves_release_activation_cancellation_and_disabled(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::theme::init(cx);
        });
        let (window, view) = cx.update(|cx| {
            gpui_kit::open_window(
                gpui::WindowOptions {
                    show: false,
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| Probe { activations: 0 }),
            )
            .unwrap()
        });
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let bounds = window.find("enabled").bounds();
            let position = bounds.center();
            window.hover("enabled", cx);
            window.dispatch_event(
                MouseDownEvent {
                    position,
                    button: MouseButton::Left,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            assert_eq!(view.read(cx).activations, 0);
            assert_eq!(window.find("enabled").bounds(), bounds, "按下不改变布局");
            window.dispatch_event(
                MouseUpEvent {
                    position,
                    button: MouseButton::Left,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            assert_eq!(view.read(cx).activations, 1);
            window.drag_to("enabled", "disabled", cx);
            assert_eq!(view.read(cx).activations, 1, "移出后松开取消点击");
            assert_eq!(window.find("disabled").disabled(), Some(true));
            window.click("disabled", cx);
            assert_eq!(view.read(cx).activations, 1, "禁用按钮不触发操作");
            window.click("enabled", cx);
            window.press("space", cx);
            assert_eq!(view.read(cx).activations, 3, "原有键盘操作继续可用");
        })
        .unwrap();
    }
}
