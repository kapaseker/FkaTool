use iced::widget::{button, container, space, stack, svg, text_input};
use iced::{Alignment, Element, Length, Padding, Theme};

use crate::resource::dimens::{CLEAR_BTN_PADDING, RADIUS_DEFAULT};
use crate::resource::{dimens, image};
use crate::widget::gray_button::button_style_gray_bg;

const INPUT_RIGHT_PADDING: u16 = dimens::PADDING_SMALL + dimens::CLEAR_ICON_SIZE as u16 + CLEAR_BTN_PADDING as u16 * 2;

/// 构建带清除按钮的搜索输入框，输入为空时隐藏清除按钮。
///
/// 入参：
/// - `placeholder`: 输入框占位文本。
/// - `query`: 当前搜索文本。
/// - `on_input`: 文本变化时的回调。
/// - `on_clear`: 点击清除按钮时发送的消息。
///
/// 出参：
/// - `Element<'a, Message>`: 搜索输入框元素。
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

    let handle = svg::Handle::from_memory(image::ICON_CLEAR.to_vec());
    let clear_icon = svg::Svg::new(handle)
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
                button_style_gray_bg(status, RADIUS_DEFAULT, true)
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
