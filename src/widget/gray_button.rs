use iced::widget::button;
use iced::{Background, Border, Color};
use crate::resource::colors::GRAY_BG_BASE;

/// 生成灰色半透明背景的按钮样式，根据交互状态调整透明度。
///
/// 入参：
/// - `status`: 按钮当前交互状态（正常/悬停/按下）。
/// - `border_radius`: 圆角半径。
/// - `need_default_alpha`: 是否需要默认透明度（0.5）。如果是 false，将使用 0.0 透明度。
///
/// 出参：
/// - `button::Style`: 按钮样式。
pub fn button_style_gray_bg(status: button::Status, border_radius: f32, need_default_alpha:bool) -> button::Style {

    let bg_alpha = match status {
        button::Status::Hovered => 0.35,
        button::Status::Pressed => 0.25,
        _ => if need_default_alpha { 0.5 } else { 0.0 },
    };
    
    button::Style {
        background: Some(Background::Color(Color::from_rgba(
            GRAY_BG_BASE.r,
            GRAY_BG_BASE.g,
            GRAY_BG_BASE.b,
            bg_alpha,
        ))),
        border: Border {
            radius: border_radius.into(),
            ..Border::default()
        },
        ..button::Style::default()
    }
}