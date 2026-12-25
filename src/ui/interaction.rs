use gpui_kit::gpui::{Hsla, StatefulInteractiveElement, Styled};

/// 所有点击区域共用原生按下态，不在业务组件内维护按下状态。
/// 按下反馈仅由左键触发：非左键按下在 capture 阶段 prevent_default，
/// 使 active 置位处理器（bubble 阶段检查 default_prevented）跳过，右键/中键不产生按下态。
pub trait PressFeedbackExt: StatefulInteractiveElement {
    fn press_feedback(self, color: Hsla) -> Self {
        self.active(|style| style.bg(color))
            .capture_any_mouse_down(move |event, window, _| {
                if event.button != gpui_kit::gpui::MouseButton::Left {
                    window.prevent_default();
                }
            })
    }
}

impl<T: StatefulInteractiveElement> PressFeedbackExt for T {}

#[cfg(test)]
mod tests {
    use gpui_kit::gpui::{
        self, ClickEvent, Context, InputEvent, InteractiveElement, IntoElement, MouseButton,
        MouseDownEvent, MouseUpEvent, ParentElement, Render, StatefulInteractiveElement, Styled,
        Window, px,
    };
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext, TestSupportExt};

    use super::PressFeedbackExt;

    struct Probe {
        activations: usize,
        probe_clicks: usize,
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
                // 无焦点句柄的普通 div 探针：base::Button 的焦点处理器会对任意按键
                // prevent_default，无法用它区分左/右键的 default_prevented 断言。
                gpui::div()
                    .id("probe")
                    .w(px(80.))
                    .h(px(30.))
                    .press_feedback(t.pressed)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.probe_clicks += 1;
                        cx.notify();
                    }))
                    .test_support()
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
        let (window, view) = crate::test_window::open_test_window(cx, None, |_, cx| {
            cx.new(|_| Probe {
                activations: 0,
                probe_clicks: 0,
            })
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
            // 非左键按下在 capture 阶段被 prevent_default，active 置位处理器跳过，不产生按下态；
            // 左键按下不被拦截，按下反馈路径保持原行为。断言必须打在无焦点句柄的 div 探针上。
            let probe_position = window.find("probe").bounds().center();
            window.dispatch_event(
                MouseDownEvent {
                    position: probe_position,
                    button: MouseButton::Right,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            assert!(
                window.default_prevented(),
                "右键按下应被拦截，不触发按下态"
            );
            window.dispatch_event(
                MouseUpEvent {
                    position: probe_position,
                    button: MouseButton::Right,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(view.read(cx).probe_clicks, 0, "右键按下松开不触发操作");
            window.dispatch_event(
                MouseDownEvent {
                    position: probe_position,
                    button: MouseButton::Left,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            assert!(!window.default_prevented(), "左键按下不应被拦截");
            window.dispatch_event(
                MouseUpEvent {
                    position: probe_position,
                    button: MouseButton::Left,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            assert_eq!(view.read(cx).probe_clicks, 1, "左键点击继续可用");
        })
        .unwrap();
    }
}
