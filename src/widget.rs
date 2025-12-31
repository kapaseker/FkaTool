use iced::widget::{button, svg};
use iced::{Element, Color};

/// Generic back button widget
/// Accepts any message type and can be used in any context
pub fn back_button<Message>(on_press: Message) -> Element<'static, Message>
where
    Message: Clone + 'static,
{
    let back_icon = format!("{}/assets/icon/icon_back.svg", env!("CARGO_MANIFEST_DIR"));
    button(
        svg(svg::Handle::from_path(back_icon))
            .width(42)
            .height(42)
            .style(|_, _| svg::Style {
                color: Some(Color::WHITE),
            }),
    )
    .style(button::text)
    .on_press(on_press)
    .into()
}

