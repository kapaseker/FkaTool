use iced::widget::{row, space, text};
use iced::Element;

use crate::resource::{dimens, image};
use crate::widget::icon_button::{icon_button, IconButtonOption};

pub fn title_bar<'a, Message: Clone + 'a>(
    title: &'a str,
    on_back: Message,
    actions: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = Vec::new();

    let mut opt = IconButtonOption::new(image::ICON_BACK);
    opt.on_press(on_back);
    items.push(icon_button(opt));

    items.push(text(title).size(dimens::TEXT_SIZE_TITLE).into());
    items.push(space::horizontal().into());

    items.extend(actions);

    row(items)
        .spacing(dimens::SPACING_MEDIUM)
        .align_y(iced::Alignment::Center)
        .into()
}
