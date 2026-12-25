use crate::ui::interaction::PressFeedbackExt;

use gpui_kit::TestSupportExt;
use gpui_kit::base::Button;
use gpui_kit::gpui::{
    self, App, ClickEvent, InteractiveElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, px,
};

use super::metrics::{GAP, GAP_SM, PAD, RADIUS_SM, STATUS_H, TEXT_LINE_HEIGHT, TEXT_XS};
use super::theme::AppTokens;
use crate::resource::text::{self, ShellText};

/// 状态栏右下角的一项工具状态：两位大写缩写 + 是否可用。
pub struct ToolBadge {
    pub abbr: &'static str,
    pub ok: bool,
}

/// 状态栏设备区域：由设备页状态推导的文案 + 是否已连接（圆点色）。
pub struct DeviceStatus {
    pub label: SharedString,
    pub connected: bool,
}

/// 工具状态缩写静置时不透明度：保留 success/error 色相，压低亮度避免抢眼；hover 恢复全不透明。
const TOOL_BADGE_ALPHA: f32 = 0.7;

/// 24px 状态栏：左侧当前设备（点击打开设备弹窗），右侧静态工具状态缩写（点击打开工具可用性）与版本。
pub fn status_bar(
    t: &AppTokens,
    badges: &[ToolBadge],
    device: DeviceStatus,
    on_tools_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_device_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    // 当前设备：圆点 + 状态文案/序列号，点击打开设备选择弹窗。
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

    // 工具状态：探测完成前整组隐藏，可用/不可用沿用弹窗的 success/error 颜色并降低不透明度。
    let tools_group = (!badges.is_empty()).then(|| {
        let group: SharedString = "status-tools".into();
        let label = badges
            .iter()
            .map(|badge| badge.abbr)
            .collect::<Vec<_>>()
            .join(" ");
        Button::new("status-tools")
            .accessibility_label(label)
            .group(group.clone())
            .flex()
            .items_center()
            // gpui_base 的 Button 默认居中，工具组是贴左开始排布。
            .justify_start()
            .gap(px(GAP))
            // 按下底色与工具弹窗 tag 同高（18）并带 3px 圆角，左右留白让底色不贴字。
            .h(px(18.))
            .px(px(GAP_SM))
            .rounded(px(RADIUS_SM))
            .cursor_pointer()
            .press_feedback(t.pressed)
            .on_click(on_tools_click)
            .children(badges.iter().map(|badge| {
                let base = if badge.ok { t.success } else { t.error };
                gpui::div()
                    .text_size(px(TEXT_XS))
                    .line_height(gpui::relative(TEXT_LINE_HEIGHT))
                    .font_family(t.sans.clone())
                    .whitespace_nowrap()
                    .text_color(base.alpha(TOOL_BADGE_ALPHA))
                    .group_hover(group.clone(), move |s| s.text_color(base))
                    .child(badge.abbr)
            }))
    });

    let version = gpui::div()
        .text_size(px(TEXT_XS))
        .font_family(t.sans.clone())
        .text_color(t.text_dim)
        .child(SharedString::from(text::format(
            ShellText::AppVersion,
            &[
                ("app", text::text(ShellText::AppTitle)),
                ("version", env!("CARGO_PKG_VERSION")),
            ],
        )));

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
        .child(device_item)
        .child(
            gpui::div()
                .flex()
                .items_center()
                // 工具组自带 6px 右内边距，与版本号之间留 6px 使末字母到版本号仍为 12px。
                .gap(px(GAP_SM))
                .children(tools_group)
                .child(version),
        )
}

#[cfg(test)]
mod tests {
    use super::{DeviceStatus, ToolBadge, status_bar};
    use crate::ui::theme;
    use gpui_kit::TestAppContext;
    use gpui_kit::gpui::{Context, IntoElement, Render, Window};
    use gpui_kit::test::TestWindowExt;

    struct Fixture {
        badges: Vec<ToolBadge>,
        device: DeviceStatus,
    }

    impl Render for Fixture {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = theme::app(cx);
            status_bar(
                &t,
                &self.badges,
                DeviceStatus {
                    label: self.device.label.clone(),
                    connected: self.device.connected,
                },
                |_, _, _| {},
                |_, _, _| {},
            )
        }
    }

    fn badge(abbr: &'static str, ok: bool) -> ToolBadge {
        ToolBadge { abbr, ok }
    }

    #[gpui_kit::test]
    fn status_bar_shows_current_device_serial(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| Fixture {
            badges: Vec::new(),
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
            badges: Vec::new(),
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

    #[gpui_kit::test]
    fn status_bar_shows_tool_abbreviations_only_when_ready(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| Fixture {
            badges: vec![
                badge("AD", true),
                badge("KT", true),
                badge("AS", true),
                badge("A2", false),
                badge("GT", true),
            ],
            device: DeviceStatus {
                label: "emulator-5554".into(),
                connected: true,
            },
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("status-tools").label(),
                Some("AD KT AS A2 GT")
            );
        });

        let (_view, cx) = cx.add_window_view(|_, _| Fixture {
            badges: Vec::new(),
            device: DeviceStatus {
                label: "emulator-5554".into(),
                connected: true,
            },
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("status-tools").is_none());
        });
    }
}
