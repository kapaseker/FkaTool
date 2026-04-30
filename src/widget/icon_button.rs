use iced::widget::{button, svg, tooltip};
use iced::{Element, Theme};

use crate::resource::dimens;

pub struct IconButtonOption<'a, Message: Clone + 'a> {
    icon_path: &'a str,
    on_press: Option<Message>,
    icon_size: f32,
    padding: iced::Padding,
    tip_text: Option<&'a str>,
}

impl<'a, Message: Clone + 'a> IconButtonOption<'a, Message> {

    pub fn new(icon_path: &'a str) -> Self {
        Self {
            icon_path,
            on_press: None,
            icon_size: dimens::ICON_SIZE,
            padding: dimens::PADDING_SMALL.into(),
            tip_text: None,
        }
    }

    pub fn on_press(&mut self, on_press: Message) -> &mut Self {
        self.on_press = Some(on_press);
        self
    }

    pub fn icon_size(&mut self, size: f32) -> &mut Self {
        self.icon_size = size;
        self
    }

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
    let icon = svg::Svg::from_path(option.icon_path)
        .width(option.icon_size)
        .height(option.icon_size)
        .style(|theme: &Theme, _status| svg::Style { color: Some(theme.palette().text) });

    let button = button(icon).padding(option.padding);

    let el: Element<'a, Message> = if let Some(on_press) = option.on_press {
        button.on_press(on_press).into()
    } else {
        button.into()
    };

    if let Some(text) = option.tip_text {
        tooltip(el, text, tooltip::Position::Top).into()
    } else {
        el
    }
}
