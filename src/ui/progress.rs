use std::time::Duration;

use gpui_kit::gpui::InteractiveElement;
use gpui_kit::gpui::{
    self, Animation, AnimationExt, Div, Hsla, ParentElement, Styled, px, relative,
};

use super::metrics::PROGRESS_H;
use super::theme::AppTokens;

/// 单段进度条（4px 高，圆角 2px）。
pub fn bar(t: &AppTokens, ratio: f32, color: Hsla) -> Div {
    gpui::div()
        .h(px(PROGRESS_H))
        .w_full()
        .rounded(px(PROGRESS_H / 2.))
        .bg(t.progress_track)
        .overflow_hidden()
        .child(
            gpui::div()
                .h_full()
                .w(relative(ratio.clamp(0., 1.)))
                .rounded(px(PROGRESS_H / 2.))
                .bg(color),
        )
}

pub fn indeterminate(t: &AppTokens, color: Hsla) -> Div {
    gpui::div()
        .h(px(PROGRESS_H))
        .w_full()
        .overflow_hidden()
        .rounded(px(PROGRESS_H / 2.))
        .bg(t.progress_track)
        .child(
            gpui::div()
                .id("indeterminate-progress-segment")
                .h_full()
                .w(relative(0.25))
                .rounded(px(PROGRESS_H / 2.))
                .bg(color)
                .with_animation(
                    "indeterminate-progress",
                    Animation::new(Duration::from_millis(1200)).repeat(),
                    |bar, delta| bar.ml(relative(delta)),
                ),
        )
}

/// 多段堆叠条，按 `segments` 顺序从左到右排列，剩余部分露出轨道色。
pub fn stacked(t: &AppTokens, segments: &[(f32, Hsla)]) -> Div {
    let total: f32 = segments.iter().map(|(ratio, _)| *ratio).sum();
    let scale = if total > 1. { 1. / total } else { 1. };

    let mut track = gpui::div()
        .flex()
        .h(px(PROGRESS_H))
        .w_full()
        .rounded(px(PROGRESS_H / 2.))
        .bg(t.progress_track)
        .overflow_hidden();
    let first = segments.iter().position(|(ratio, _)| *ratio > 0.);
    let last = segments.iter().rposition(|(ratio, _)| *ratio > 0.);
    for (index, (ratio, color)) in segments.iter().enumerate() {
        let mut segment = gpui::div()
            .h_full()
            .w(relative((ratio.clamp(0., 1.)) * scale))
            .bg(*color);
        if Some(index) == first {
            segment = segment
                .rounded_tl(px(PROGRESS_H / 2.))
                .rounded_bl(px(PROGRESS_H / 2.));
        }
        if Some(index) == last {
            segment = segment
                .rounded_tr(px(PROGRESS_H / 2.))
                .rounded_br(px(PROGRESS_H / 2.));
        }
        track = track.child(segment);
    }
    track
}
