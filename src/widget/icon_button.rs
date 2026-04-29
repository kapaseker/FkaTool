use iced::widget::{button, svg};
use iced::{Element, Theme};

pub fn icon_button<'a, Message: Clone + 'a>(
    icon_path: &'a str,
    icon_size: f32,
    padding: impl Into<iced::Padding>,
    on_press: Message,
) -> Element<'a, Message> {
    let icon = svg::Svg::from_path(icon_path)
        .width(icon_size)
        .height(icon_size)
        .style(|theme: &Theme, _status| svg::Style { color: Some(theme.palette().text) });

    button(icon).padding(padding).on_press(on_press).into()
}
