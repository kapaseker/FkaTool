use crate::ui::interaction::PressFeedbackExt;

use std::time::Duration;

use gpui_kit::TestSupportExt;
use gpui_kit::base::Button;
use gpui_kit::gpui::{
    self, Animation, AnimationExt, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, ease_in_out, px,
};

use super::metrics::{ANIM_MS, GAP_SM, PAD, STATUS_H, TEXT_LINE_HEIGHT, TEXT_XS};
use super::theme::AppTokens;
use crate::resource::strings;
use crate::resource::text::{self, ShellText};

/// 状态栏左侧轮播的一项：`adb 1.0.41` 这样的标签 + 可用性。
pub struct ToolBadge {
    pub label: SharedString,
    pub ok: bool,
}

/// 轮播过渡阶段。统一过渡时长 `metrics::ANIM_MS`：淡出 → 换文案与状态点 → 淡入；
/// `Idle` 用于首次渲染，避免开机时文字从透明淡入。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RotPhase {
    Idle,
    FadingOut,
    FadingIn,
}

/// 状态栏设备区域：由设备页状态推导的文案 + 是否已连接（圆点色）。
pub struct DeviceStatus {
    pub label: SharedString,
    pub connected: bool,
}

/// 24px 状态栏：左侧轮播各工具状态（点击打开工具可用性）、当前设备（点击打开设备弹窗）、右侧版本。
pub fn status_bar(
    t: &AppTokens,
    badges: &[ToolBadge],
    index: usize,
    phase: RotPhase,
    device: DeviceStatus,
    on_tools_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_device_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    let cycle = if badges.is_empty() {
        0
    } else {
        index % badges.len()
    };
    let (dot, label) = match badges.get(cycle) {
        Some(badge) => (
            if badge.ok { t.success } else { t.error },
            badge.label.clone(),
        ),
        // 还没探测完：先占位显示 adb，圆点用未探测的弱色。
        None => (
            t.text_dim,
            SharedString::from(text::format(
                ShellText::ToolUnknown,
                &[("tool", strings::TOOL_ADB)],
            )),
        ),
    };

    let label = gpui::div()
        .text_size(px(TEXT_XS))
        .line_height(gpui::relative(TEXT_LINE_HEIGHT))
        .font_family(t.sans.clone())
        .whitespace_nowrap()
        .child(label);

    let label = match phase {
        RotPhase::Idle => label.into_any_element(),
        RotPhase::FadingOut | RotPhase::FadingIn => {
            let fading_out = phase == RotPhase::FadingOut;
            label
                .with_animation(
                    format!("tool-rot-{}-{cycle}", if fading_out { "out" } else { "in" }),
                    Animation::new(Duration::from_millis(ANIM_MS)).with_easing(ease_in_out),
                    move |el, delta| el.opacity(if fading_out { 1. - delta } else { delta }),
                )
                .into_any_element()
        }
    };

    // 当前设备：圆点 + 状态文案/序列号，点击打开设备选择弹窗；行高与工具轮播一致。
    let device_text = device.label;
    let device_dot = if device.connected {
        t.success
    } else {
        t.text_dim
    };
    let device_item = gpui::div()
        .id("status-device")
        .aria_label(device_text.clone())
        .flex()
        .items_center()
        .gap(px(GAP_SM))
        .cursor_pointer()
        .text_color(t.text_dim)
        .hover(|s| s.text_color(t.text_secondary))
        .press_feedback(t.pressed)
        .on_click(on_device_click)
        .child(gpui::div().size(px(6.)).rounded_full().bg(device_dot))
        .child(
            gpui::div()
                .min_w(px(0.))
                .overflow_hidden()
                .text_ellipsis()
                .text_size(px(TEXT_XS))
                .line_height(gpui::relative(TEXT_LINE_HEIGHT))
                .font_family(t.sans.clone())
                .whitespace_nowrap()
                .child(device_text),
        )
        .test_support();

    gpui::div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(STATUS_H))
        .w_full()
        .px(px(PAD))
        .bg(t.chrome_bg)
        .border_t_1()
        .border_color(t.border)
        .child(
            // 左侧一组：工具轮播 + 当前设备（原型 gap 18px）。
            gpui::div()
                .flex()
                .items_center()
                .gap(px(18.))
                .min_w(px(0.))
                .child(
                    Button::new("status-tools")
                        .flex()
                        .items_center()
                        // gpui_base 的 Button 默认居中，原型是贴左开始排布。
                        .justify_start()
                        .gap(px(GAP_SM))
                        .h_full()
                        .min_w(px(132.))
                        .cursor_pointer()
                        .text_color(t.text_dim)
                        .hover(|s| s.text_color(t.text_secondary))
                        .press_feedback(t.pressed)
                        .on_click(on_tools_click)
                        .child(gpui::div().size(px(6.)).rounded_full().bg(dot))
                        .child(label),
                )
                .child(device_item),
        )
        .child(
            gpui::div()
                .text_size(px(TEXT_XS))
                .font_family(t.sans.clone())
                .text_color(t.text_dim)
                .child(SharedString::from(text::format(
                    ShellText::AppVersion,
                    &[
                        ("app", text::text(ShellText::AppTitle)),
                        ("version", env!("CARGO_PKG_VERSION")),
                    ],
                ))),
        )
}

#[cfg(test)]
mod tests {
    use super::{DeviceStatus, RotPhase, status_bar};
    use crate::ui::theme;
    use gpui_kit::TestAppContext;
    use gpui_kit::gpui::{Context, IntoElement, Render, Window};
    use gpui_kit::test::TestWindowExt;

    struct Fixture {
        device: DeviceStatus,
    }

    impl Render for Fixture {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = theme::app(cx);
            status_bar(
                &t,
                &[],
                0,
                RotPhase::Idle,
                DeviceStatus {
                    label: self.device.label.clone(),
                    connected: self.device.connected,
                },
                |_, _, _| {},
                |_, _, _| {},
            )
        }
    }

    #[gpui_kit::test]
    fn status_bar_shows_current_device_serial(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| Fixture {
            device: DeviceStatus {
                label: "emulator-5554".into(),
                connected: true,
            },
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("status-device").label(), Some("emulator-5554"));
        });
    }

    #[gpui_kit::test]
    fn status_bar_shows_placeholder_without_device(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| Fixture {
            device: DeviceStatus {
                label: crate::resource::text::text(crate::resource::text::ShellText::DeviceNone)
                    .into(),
                connected: false,
            },
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("status-device").label(), Some("请连接设备"));
        });
    }
}
