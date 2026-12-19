use crate::ui::interaction::PressFeedbackExt;

use gpui_kit::base::Button;
use gpui_kit::gpui::{
    self, App, ClickEvent, FontWeight, InteractiveElement, ParentElement, Styled, Window,
    WindowControlArea, px,
};

use super::metrics::{GAP, PAD, TEXT_MD, TITLEBAR_H};
use super::theme::AppTokens;
use crate::resource::text::{self, ShellText};

/// 自绘 34px 标题栏：品牌 + 可拖动区 + 三枚窗口按钮（透明标题栏模式）。
pub fn title_bar(t: &AppTokens) -> gpui::Div {
    gpui::div()
        .flex()
        .items_center()
        .h(px(TITLEBAR_H))
        .w_full()
        .bg(t.chrome_bg)
        .border_b_1()
        .border_color(t.border)
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .h_full()
                .pl(px(PAD))
                .child(
                    gpui::img("app/icon_fkatool_small.png")
                        .w(px(20.))
                        .h(px(20.)),
                )
                .child(
                    gpui::div()
                        .text_size(px(TEXT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_family(t.sans.clone())
                        .text_color(t.text_secondary)
                        .child(text::text(ShellText::AppTitle)),
                ),
        )
        .child(
            gpui::div()
                .id("titlebar-drag")
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                    if cfg!(target_os = "linux") {
                        window.start_window_move();
                    }
                }),
        )
        .child(window_controls(t))
}

fn window_controls(t: &AppTokens) -> gpui::Div {
    let control = |id: (&'static str, usize),
                   glyph: &'static str,
                   hover_bg: gpui::Hsla,
                   hover_fg: gpui::Hsla,
                   action: fn(&ClickEvent, &mut Window, &mut App)| {
        Button::new(id)
            .w(px(46.))
            .h(px(TITLEBAR_H))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(TEXT_MD))
            .font_family(t.sans.clone())
            .text_color(t.text_weak)
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
            .press_feedback(if id.0 == "win-close" {
                t.danger_pressed
            } else {
                t.pressed
            })
            .on_click(action)
            .child(glyph)
    };

    gpui::div()
        .flex()
        .items_center()
        .h_full()
        .child(control(
            ("win-min", 0),
            "—",
            t.hover,
            t.text,
            |_, window, _| window.minimize_window(),
        ))
        .child(control(
            ("win-max", 0),
            "▢",
            t.hover,
            t.text,
            |_, window, _| window.zoom_window(),
        ))
        .child(control(
            ("win-close", 0),
            "✕",
            t.error_bg,
            t.error,
            |_, window, _| window.remove_window(),
        ))
}
