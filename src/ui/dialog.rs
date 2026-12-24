use gpui_kit::base::{Dialog, DialogChangeReason, DialogPopup, TestTextExt};
use gpui_kit::gpui::{
    self, App, ClickEvent, FocusHandle, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window, hsla, px,
};

use super::metrics::{
    GAP, GAP_XL, PAD, PAD_X, PANEL_HEADER_H, RADIUS, TEXT_LINE_HEIGHT, TEXT_MD, TEXT_SM,
};
use super::theme::AppTokens;
use crate::resource::icons::Icon;

/// 统一弹窗外壳：遮罩 + 居中面板（标题 / 内容 / 底部动作），默认 420×440。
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
    modal_sized(
        cx,
        title,
        body,
        footer,
        t,
        focus,
        on_close,
        on_open_change,
        px(420.),
        px(440.),
        "dialog-close",
    )
}

/// 弹窗外壳的尺寸可变版本：内容较高的列表类弹窗（如设备选择）用更大的画布。
/// `close_id`：关闭按钮元素 id，叠加显示的弹窗必须各不相同，否则点击会路由到同 id 的下层按钮。
#[allow(clippy::too_many_arguments)]
pub fn modal_sized(
    cx: &mut App,
    title: impl Into<SharedString>,
    body: impl IntoElement,
    footer: Option<impl IntoElement>,
    t: &AppTokens,
    focus: FocusHandle,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_open_change: impl Fn(bool, DialogChangeReason, &mut Window, &mut App) + 'static,
    width: gpui::Pixels,
    max_height: gpui::Pixels,
    close_id: impl Into<SharedString>,
) -> Dialog {
    let title = title.into();
    Dialog::new(cx)
        .open(true)
        .focus_handle(focus)
        .backdrop(gpui::div().absolute().inset_0().bg(hsla(0., 0., 0., 0.5)))
        .on_open_change(on_open_change)
        .popup(
            DialogPopup::new()
                .line_height(gpui::relative(TEXT_LINE_HEIGHT))
                .flex()
                .flex_col()
                .w(width)
                .max_h(max_height)
                .rounded(px(RADIUS))
                .border_1()
                .border_color(t.border)
                .bg(t.panel)
                .shadow(t.shadow_lg.clone())
                .overflow_hidden()
                .child(
                    gpui::div()
                        .flex()
                        .items_center()
                        .h(px(PANEL_HEADER_H))
                        .px(px(PAD))
                        .border_b_1()
                        .border_color(t.border)
                        .child(
                            gpui::div()
                                .flex_1()
                                .text_size(px(TEXT_MD))
                                .font_weight(FontWeight::SEMIBOLD)
                                .font_family(t.sans.clone())
                                .text_color(t.text)
                                .child(title.clone().test_text(title)),
                        )
                        .child(super::button::icon_button(
                            close_id.into(),
                            Icon::Close,
                            t,
                            on_close,
                        )),
                )
                // 原型 `.modal-body`：padding 14/12、纵向 gap 12。
                // flex_1 + min_h 0：内容超出 max_h 时收缩的是内容区，标题与底栏始终可见。
                .child(
                    gpui::div()
                        .flex()
                        .flex_1()
                        .min_h(px(0.))
                        .flex_col()
                        .gap(px(GAP_XL))
                        .px(px(PAD))
                        .py(px(PAD_X))
                        .text_size(px(TEXT_SM))
                        .font_weight(FontWeight::NORMAL)
                        .font_family(t.sans.clone())
                        .child(body),
                )
                // 原型 .modal-foot 仅在正常态出现：None 时整条（含分隔线）不渲染。
                .children(footer.map(|footer| {
                    gpui::div()
                        .flex()
                        .justify_end()
                        .gap(px(GAP))
                        .p(px(PAD))
                        .border_t_1()
                        .border_color(t.border)
                        .child(footer)
                })),
        )
}
