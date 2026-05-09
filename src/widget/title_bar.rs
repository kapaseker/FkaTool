use iced::widget::{row, space, text};
use iced::Element;

use crate::resource::{dimens, image};
use crate::widget::icon_button::{icon_button, IconButtonOption};

/// 构建通用标题栏，包含返回按钮、标题文本与右侧操作按钮组。
///
/// 入参：
/// - `title`: 标题文本。
/// - `on_back`: 点击返回按钮时发送的消息。
/// - `actions`: 右侧操作按钮元素集合。
///
/// 出参：
/// - `Element<'a, Message>`: 标题栏元素。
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
