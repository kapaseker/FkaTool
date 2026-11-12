use gpui_kit::gpui::{self, ParentElement, Styled, px};

use super::theme::AppTokens;

/// 占位页内容：居中弱提示，S0 期间替代尚未迁移的页面。
pub fn placeholder(t: &AppTokens, text: &'static str) -> gpui::Div {
    gpui::div().size_full().flex().items_center().justify_center().child(
        gpui::div()
            .text_size(px(12.))
            .font_family(t.sans.clone())
            .text_color(t.text_faint)
            .child(text),
    )
}
