use iced::widget::{button, row, space, svg, text};
use iced::{Alignment, Border, Element, Length, Theme};

use crate::resource::dimens;
use crate::util::sort::SortDirection;
use crate::widget::gray_button::button_style_gray_bg;

pub fn sort_header<'a, M: Clone + 'a>(
    label: &'a str,
    is_active: bool,
    direction: SortDirection,
    width: Length,
    on_sort: M,
) -> Element<'a, M> {
    let icon: Element<'a, M> = if is_active {
        let icon_path = match direction {
            SortDirection::Asc => crate::resource::image::ICON_SORT_UP,
            SortDirection::Desc => crate::resource::image::ICON_SORT_DOWN,
        };
        svg::Svg::from_path(icon_path)
            .width(dimens::SORT_ICON_SIZE)
            .height(dimens::SORT_ICON_SIZE)
            .style(|theme: &Theme, _status| svg::Style {
                color: Some(theme.palette().text),
            })
            .into()
    } else {
        space()
            .width(dimens::SORT_ICON_SIZE)
            .height(dimens::SORT_ICON_SIZE)
            .into()
    };

    button(
        row![
            text(label).size(dimens::SORT_HEADER_FONT_SIZE),
            icon
        ]
        .align_y(Alignment::Center)
        .spacing(2),
    )
    .padding(dimens::SORT_HEADER_PADDING)
    .width(width)
    .style(move |theme: &Theme, status: button::Status| {
        if is_active {
            let mut style = button_style_gray_bg(status, dimens::CLEAR_BTN_PADDING);
            style.text_color = theme.palette().text;
            style
        } else {
            button::Style {
                text_color: theme.palette().text,
                border: Border {
                    radius: dimens::CLEAR_BTN_PADDING.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        }
    })
    .on_press(on_sort)
    .into()
}
