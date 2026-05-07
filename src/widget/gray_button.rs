use iced::widget::button;
use iced::{Background, Border, Color};
use crate::resource::colors::GRAY_BG_BASE;

pub fn button_style_gray_bg(status: button::Status, border_radius: f32) -> button::Style {

    let bg_alpha = match status {
        button::Status::Hovered => 0.35,
        button::Status::Pressed => 0.25,
        _ => 0.5,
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