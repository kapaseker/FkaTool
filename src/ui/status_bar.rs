use std::time::Duration;

use gpui_kit::base::Button;
use gpui_kit::gpui::{
    self, Animation, AnimationExt, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    SharedString, Styled, Window, ease_in_out, px,
};

use super::metrics::STATUS_H;
use super::theme::AppTokens;
use crate::resource::strings;

/// 状态栏左侧轮播的一项：`adb 1.0.41` 这样的标签 + 可用性。
pub struct ToolBadge {
    pub label: SharedString,
    pub ok: bool,
}

/// 轮播过渡阶段。原型是 180ms 淡出 → 换文案与状态点 → 180ms 淡入；
/// `Idle` 用于首次渲染，避免开机时文字从透明淡入。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RotPhase {
    Idle,
    FadingOut,
    FadingIn,
}

/// 24px 状态栏：左侧轮播各工具状态（点击打开工具可用性），右侧版本。
pub fn status_bar(
    t: &AppTokens,
    badges: &[ToolBadge],
    index: usize,
    phase: RotPhase,
    on_tools_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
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
            SharedString::from(format!("{} -", strings::TOOL_ADB)),
        ),
    };

    let label = gpui::div()
        .text_size(px(10.))
        .line_height(px(10.))
        .font_family(t.mono.clone())
        .whitespace_nowrap()
        .child(label);

    let label = match phase {
        RotPhase::Idle => label.into_any_element(),
        RotPhase::FadingOut | RotPhase::FadingIn => {
            let fading_out = phase == RotPhase::FadingOut;
            label
                .with_animation(
                    format!("tool-rot-{}-{cycle}", if fading_out { "out" } else { "in" }),
                    Animation::new(Duration::from_millis(180)).with_easing(ease_in_out),
                    move |el, delta| el.opacity(if fading_out { 1. - delta } else { delta }),
                )
                .into_any_element()
        }
    };

    gpui::div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(STATUS_H))
        .w_full()
        .px(px(12.))
        .bg(t.chrome_bg)
        .border_t_1()
        .border_color(t.border)
        .child(
            Button::new("status-tools")
                .flex()
                .items_center()
                // gpui_base 的 Button 默认居中，原型是贴左开始排布。
                .justify_start()
                .gap(px(6.))
                .h_full()
                .min_w(px(132.))
                .cursor_pointer()
                .text_color(t.text_dim)
                .hover(|s| s.text_color(t.text_secondary))
                .on_click(on_tools_click)
                .child(gpui::div().size(px(6.)).rounded_full().bg(dot))
                .child(label),
        )
        .child(
            gpui::div()
                .text_size(px(10.))
                .font_family(t.sans.clone())
                .text_color(t.text_dim)
                .child(SharedString::from(format!(
                    "{} {}",
                    strings::APP_TITLE,
                    env!("CARGO_PKG_VERSION")
                ))),
        )
}
