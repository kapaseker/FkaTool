use iced::widget::{button, container, space, stack, svg, text_input};
use iced::{Alignment, Element, Length, Padding, Theme};

use crate::resource::colors;
use crate::resource::dimens::CLEAR_BTN_PADDING;
use crate::resource::{dimens, image};
use crate::widget::gray_button::button_style_gray_bg;

const INPUT_RIGHT_PADDING: u16 = dimens::PADDING_SMALL + dimens::CLEAR_ICON_SIZE as u16 + CLEAR_BTN_PADDING as u16 * 2;

pub fn search_input<'a, Message: Clone + 'a>(
    placeholder: &'a str,
    query: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_clear: Message,
) -> Element<'a, Message> {
    let input = text_input(placeholder, query)
        .on_input(on_input)
        .padding(iced::Padding {
            top: dimens::PADDING_SMALL as f32,
            right: INPUT_RIGHT_PADDING as f32,
            bottom: dimens::PADDING_SMALL as f32,
            left: dimens::PADDING_SMALL as f32,
        })
        .width(Length::Fill);

    let clear_icon = svg::Svg::from_path(image::ICON_CLEAR)
        .width(dimens::CLEAR_ICON_SIZE)
        .height(dimens::CLEAR_ICON_SIZE)
        .style(|theme: &Theme, _status| svg::Style {
            color: Some(theme.palette().text),
        });

    let clear_el: Element<'a, Message> = if query.is_empty() {
        space().into()
    } else {
        button(clear_icon)
            .padding(CLEAR_BTN_PADDING)
            .on_press(on_clear)
            .style(|_theme: &Theme, status: button::Status| {
                button_style_gray_bg(status, CLEAR_BTN_PADDING)
            })
            .into()
    };

    let overlay = container(clear_el)
        .align_x(Alignment::End)
        .align_y(Alignment::Center)
        .padding(Padding {
            top: 0.0,
            right: dimens::PADDING_SMALL as f32,
            bottom: 0.0,
            left: 0.0,
        })
        .width(Length::Fill)
        .height(Length::Fill);

    stack![input, overlay].into()
}
