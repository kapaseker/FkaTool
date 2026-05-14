use std::time::Duration;

use iced::widget::{button, container, svg, text, tooltip};
use iced::{Border, Element, Theme};

use crate::resource::dimens;

pub struct IconButtonOption<'a, Message: Clone + 'a> {
    icon_data: &'a [u8],
    on_press: Option<Message>,
    icon_size: f32,
    padding: iced::Padding,
    tip_text: Option<&'a str>,
}

impl<'a, Message: Clone + 'a> IconButtonOption<'a, Message> {

    pub fn new(icon_data: &'a [u8]) -> Self {
        Self {
            icon_data,
            on_press: None,
            icon_size: dimens::ICON_SIZE,
            padding: dimens::PADDING_SMALL.into(),
            tip_text: None,
        }
    }

    /// 设置点击后发送的消息。
    pub fn on_press(&mut self, on_press: Message) -> &mut Self {
        self.on_press = Some(on_press);
        self
    }

    pub fn icon_size(&mut self, size: f32) -> &mut Self {
        self.icon_size = size;
        self
    }

    /// 设置按钮内边距。
    pub fn padding(&mut self, padding: impl Into<iced::Padding>) -> &mut Self {
        self.padding = padding.into();
        self
    }

    pub fn tip(&mut self, text: &'a str) -> &mut Self {
        self.tip_text = Some(text);
        self
    }
}

pub fn icon_button<'a, Message: Clone + 'a>(option: IconButtonOption<'a, Message>) -> Element<'a, Message> {
    let handle = svg::Handle::from_memory(option.icon_data.to_vec());
    let icon = svg::Svg::new(handle)
        .width(option.icon_size)
        .height(option.icon_size)
        .style(|theme: &Theme, _status| svg::Style { color: Some(theme.palette().text) });

    let button = button(icon).padding(option.padding);

    let el: Element<'a, Message> = if let Some(on_press) = option.on_press {
        button.on_press(on_press).into()
    } else {
        button.into()
    };

    if let Some(tip) = option.tip_text {
        tooltip(
            el,
            text(tip).size(dimens::TEXT_SIZE_MINI),
            tooltip::Position::Top,
        )
        .delay(Duration::from_secs(1))
        .padding(6)
        .gap(4)
        .style(|_theme| container::Style {
            background: Some(iced::Color::from_rgb(0.15, 0.15, 0.15).into()),
            text_color: Some(iced::Color::WHITE),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
    } else {
        el
    }
}
