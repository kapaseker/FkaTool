use gpui_kit::base::{Dialog, DialogChangeReason, DialogPopup};
use gpui_kit::gpui::{
    self, App, ClickEvent, FocusHandle, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window, hsla, px,
};

use super::theme::AppTokens;
use crate::resource::icons::Icon;

/// 统一弹窗外壳：遮罩 + 居中面板（标题 / 内容 / 底部动作）。
#[allow(clippy::too_many_arguments)]
pub fn modal(
    cx: &mut App,
    title: impl Into<SharedString>,
    body: impl IntoElement,
    footer: impl IntoElement,
    t: &AppTokens,
    focus: FocusHandle,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_change: impl Fn(bool, DialogChangeReason, &mut Window, &mut App) + 'static,
) -> Dialog {
    let title = title.into();
    Dialog::new(cx)
        .open(true)
        .focus_handle(focus)
        .backdrop(gpui::div().absolute().inset_0().bg(hsla(0., 0., 0., 0.5)))
        .on_open_change(on_open_change)
        .popup(
            DialogPopup::new()
                .flex()
                .flex_col()
                .w(px(460.))
                .max_h(px(440.))
                .rounded(px(6.))
                .border_1()
                .border_color(t.border)
                .bg(t.panel)
                .shadow(t.shadow_lg.clone())
                .overflow_hidden()
                .child(
                    gpui::div()
                        .flex()
                        .items_center()
                        .h(px(38.))
                        .px(px(14.))
                        .border_b_1()
                        .border_color(t.border)
                        .child(
                            gpui::div()
                                .flex_1()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .font_family(t.sans.clone())
                                .text_color(t.text)
                                .child(title),
                        )
                        .child(super::button::icon_button(
                            "dialog-close",
                            Icon::Close,
                            t,
                            on_close,
                        )),
                )
                .child(gpui::div().p(px(14.)).child(body))
                .child(
                    gpui::div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .px(px(14.))
                        .py(px(10.))
                        .border_t_1()
                        .border_color(t.border)
                        .child(footer),
                ),
        )
}
