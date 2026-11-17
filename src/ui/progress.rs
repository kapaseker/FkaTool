use gpui_kit::gpui::{self, Div, Hsla, ParentElement, Styled, px, relative};

use super::metrics::{PROGRESS_H, RADIUS_XS};
use super::theme::AppTokens;

/// 单段进度条（4px 高，圆角 2px）。
pub fn bar(t: &AppTokens, ratio: f32, color: Hsla) -> Div {
    gpui::div()
        .h(px(PROGRESS_H))
        .w_full()
        .rounded(px(RADIUS_XS))
        .bg(t.progress_track)
        .overflow_hidden()
        .child(
            gpui::div()
                .h_full()
                .w(relative(ratio.clamp(0., 1.)))
                .bg(color),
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
        .rounded(px(RADIUS_XS))
        .bg(t.progress_track)
        .overflow_hidden();
    for (ratio, color) in segments {
        track = track.child(
            gpui::div()
                .h_full()
                .w(relative((ratio.clamp(0., 1.)) * scale))
                .bg(*color),
        );
    }
    track
}
