use gpui_kit::gpui::{
    self, App, ClickEvent, InteractiveElement, ParentElement, SharedString, Styled, Window, px,
};
use gpui_kit::base::Button;

use super::metrics::STATUS_H;
use super::theme::AppTokens;
use crate::resource::strings;

/// 24px 状态栏：左侧 adb 指示（点击打开工具可用性），右侧版本。
pub fn status_bar(
    t: &AppTokens,
    adb_ok: Option<bool>,
    on_tools_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    let dot = match adb_ok {
        Some(true) => t.success,
        Some(false) => t.error,
        None => t.text_faint,
    };

    gpui::div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(STATUS_H))
        .w_full()
        .px(px(6.))
        .bg(t.chrome_bg)
        .border_t_1()
        .border_color(t.border)
        .child(
            Button::new("status-tools")
                .flex()
                .items_center()
                .gap(px(6.))
                .h_full()
                .px(px(8.))
                .rounded(px(3.))
                .cursor_pointer()
                .hover(|s| s.bg(t.hover))
                .on_click(on_tools_click)
                .child(gpui::div().size(px(6.)).rounded_full().bg(dot))
                .child(
                    gpui::div()
                        .text_size(px(11.))
                        .font_family(t.mono.clone())
                        .text_color(t.text_weak)
                        .child(strings::TOOL_ADB),
                ),
        )
        .child(
            gpui::div()
                .pr(px(8.))
                .text_size(px(10.))
                .font_family(t.sans.clone())
                .text_color(t.text_faint)
                .child(SharedString::from(format!(
                    "{} {}",
                    strings::APP_TITLE,
                    env!("CARGO_PKG_VERSION")
                ))),
        )
}
