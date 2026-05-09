use iced::widget::{column, container, opaque, space, stack};
use iced::{Element, Length, Theme};

use crate::resource::colors;

/// 将内容覆盖在主视图上方，底部显示半透明遮罩，形成弹出面板效果。
///
/// 入参：
/// - `main_content`: 底层主内容。
/// - `sheet_content`: 覆盖在上方的面板内容。
///
/// 出参：
/// - `Element<'a, Message>`: 叠加后的复合 UI 元素。
pub fn overlay_sheet<'a, Message: Clone + 'a>(
    main_content: impl Into<Element<'a, Message>>,
    sheet_content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let main_content: Element<'a, Message> = main_content.into();
    let sheet_content: Element<'a, Message> = sheet_content.into();

    let backdrop = container(
        opaque(
            container(space::vertical())
                .width(Length::Fill)
                .style(|_theme: &Theme| container::Style {
                    background: Some(colors::OVERLAY_DIM.into()),
                    ..container::Style::default()
                }),
        ),
    )
    .width(Length::Fill)
    .height(Length::Fill);

    let sheet = column![
        backdrop,
        container(sheet_content).style(container::bordered_box),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    stack![main_content, sheet]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
