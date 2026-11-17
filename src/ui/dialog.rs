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
    footer: Option<impl IntoElement>,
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
                .w(px(420.))
                .max_h(px(440.))
                .rounded(px(4.))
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
                        .px(px(12.))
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
                .child(gpui::div().px(px(12.)).py(px(14.)).child(body))
                // 原型 .modal-foot 仅在正常态出现：None 时整条（含分隔线）不渲染。
                .children(footer.map(|footer| {
                    gpui::div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .p(px(12.))
                        .border_t_1()
                        .border_color(t.border)
                        .child(footer)
                })),
        )
}
