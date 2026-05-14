use iced::widget::{button, row, space, svg, text};
use iced::{Alignment, Border, Element, Length, Theme};

use crate::resource::dimens;
use crate::util::sort::SortDirection;
use crate::widget::gray_button::button_style_gray_bg;

/// 构建可点击的排序表头，点击后发送排序消息，当前列显示升序/降序图标。
///
/// 入参：
/// - `label`: 表头文本。
/// - `is_active`: 是否为当前排序列。
/// - `direction`: 当前排序方向。
/// - `width`: 列宽。
/// - `on_sort`: 点击时发送的消息。
///
/// 出参：
/// - `Element<'a, M>`: 排序表头按钮元素。
pub fn sort_header<'a, M: Clone + 'a>(
    label: &'a str,
    is_active: bool,
    direction: SortDirection,
    width: Length,
    on_sort: M,
) -> Element<'a, M> {
    let icon: Element<'a, M> = if is_active {
        let icon_data = match direction {
            SortDirection::Asc => crate::resource::image::ICON_SORT_UP,
            SortDirection::Desc => crate::resource::image::ICON_SORT_DOWN,
        };
        let handle = svg::Handle::from_memory(icon_data.to_vec());
        svg::Svg::new(handle)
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
            let mut style = button_style_gray_bg(status, dimens::RADIUS_DEFAULT, true);
            style.text_color = theme.palette().text;
            style
        } else {
            button::Style {
                text_color: theme.palette().text,
                border: Border {
                    radius: dimens::RADIUS_MINI.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        }
    })
    .on_press(on_sort)
    .into()
}
