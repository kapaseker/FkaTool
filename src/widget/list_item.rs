use iced::widget::{button, column, container, row, text};
use iced::{Element, Length};

use crate::resource::dimens;
use crate::widget::gray_button::button_style_gray_bg;

pub fn list_item<'a, Message: Clone + 'a>(
    name: &'a str,
    path: &'a str,
    actions: impl IntoIterator<Item = Element<'a, Message>>,
    on_click: Option<Message>,
    edit_mode: bool,
) -> Element<'a, Message> {
    let mut row_items: Vec<Element<'a, Message>> = vec![
        column![
            text(name)
                .size(dimens::TEXT_SIZE_TITLE)
                .style(text::base),
            text(path)
                .size(dimens::TEXT_SIZE_DEFAULT)
                .style(text::secondary),
        ]
        .width(Length::Fill)
        .into(),
    ];

    row_items.extend(actions);

    let inner = row(row_items)
        .spacing(dimens::SPACING_MEDIUM)
        .align_y(iced::Alignment::Center);

    let mut item = button(
        container(inner)
            .padding(dimens::PADDING_LIST_ITEM)
            .width(Length::Fill),
    )
    .width(Length::Fill);

    if edit_mode {
        item = item.style(|_theme, _status| button::Style::default());
    }else {
        item = item.style(|_theme, status| button_style_gray_bg(status, dimens::RADIUS_DEFAULT, false));
    }

    if on_click.is_some() {
        item = item.on_press(on_click.unwrap())
    }

    item.into()
}

pub fn delete_confirm_buttons<'a, Message: Clone + 'a>(
    on_confirm: Message,
    on_cancel: Message,
) -> [Element<'a, Message>; 2] {
    [
        button(text(crate::resource::strings::CONFIRM_DELETE))
            .padding([
                dimens::BUTTON_PADDING_VERTICAL,
                dimens::BUTTON_PADDING_HORIZONTAL,
            ])
            .style(button::danger)
            .on_press(on_confirm)
            .into(),
        button(text(crate::resource::strings::CANCEL))
            .padding([
                dimens::BUTTON_PADDING_VERTICAL,
                dimens::BUTTON_PADDING_HORIZONTAL,
            ])
            .on_press(on_cancel)
            .into(),
    ]
}
