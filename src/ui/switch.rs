use crate::ui::interaction::PressFeedbackExt;

use std::time::Duration;

use gpui_kit::TestSupportExt;
use gpui_kit::base::motion::{Easing, Transition, transition};
use gpui_kit::gpui::{
    self, App, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Rgba, StatefulInteractiveElement, Styled, Window, px,
};

use super::metrics::{ANIM_MS, GAP_SM, RADIUS_SM, RADIUS_XS, TEXT_SM};
use super::theme::AppTokens;

/// 开关：左侧 11px 文案 + 34×20 轨道（开启时琥珀）。S4/S5 的编辑模式与 symlink 复用。
pub fn switch(
    id: impl Into<ElementId>,
    on: bool,
    label: &'static str,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id = id.into();
    let track = gpui::div()
        .relative()
        .w(px(34.))
        .h(px(20.))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(if on { t.primary } else { t.input_border })
        .bg(if on { t.warning_bg } else { t.input_bg })
        .child(SwitchThumb {
            id: id.clone(),
            on,
            off_color: t.text_dim.into(),
            on_color: t.primary.into(),
        });

    gpui::div()
        .id(id)
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .gap(px(GAP_SM))
        .cursor_pointer()
        .press_feedback(t.pressed)
        .on_click(on_click)
        .child(
            gpui::div()
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(track)
        .test_support()
}

#[derive(IntoElement)]
struct SwitchThumb {
    id: ElementId,
    on: bool,
    off_color: Rgba,
    on_color: Rgba,
}

impl RenderOnce for SwitchThumb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let progress = transition(
            self.id,
            if self.on { 1.0_f32 } else { 0.0 },
            Transition::new(Duration::from_millis(ANIM_MS)).easing(Easing::Ease),
            window,
            cx,
        );
        gpui::div()
            .absolute()
            .top(px(2.))
            .left(px(2. + 14. * progress))
            .w(px(14.))
            .h(px(14.))
            .rounded(px(RADIUS_XS))
            .bg(Hsla::from(
                self.off_color.blend(self.on_color.alpha(progress)),
            ))
    }
}
