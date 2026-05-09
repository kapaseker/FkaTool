use iced::widget::{button, column, container, row, text, text_input};
use iced::{Element, Length};

use crate::app::ApkState;
use crate::message::Message;
use crate::resource::{dimens, strings};
use crate::widget::title_bar::title_bar;

/// APK 校验页，选择本地 APK 文件后读取其 SHA1/SHA256 签名。
pub struct ApkPage;

impl ApkPage {
    /// 构建 APK 校验页视图，包含文件选择器与签名展示区。
    ///
    /// 入参：
    /// - `state`: APK 页状态数据。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: APK 页对应的 UI 节点。
    pub fn view(state: &ApkState) -> Element<'_, Message> {
        let file_picker = row![
            text_input(strings::APK_FILE_PLACEHOLDER, &state.apk_path)
                .padding(dimens::PADDING_SMALL)
                .width(Length::Fill),
            button(strings::SELECT_APK_FILE)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                .on_press(Message::ApkPickFile),
        ]
        .spacing(dimens::SPACING_MEDIUM);

        let mut body = column![file_picker].spacing(dimens::SPACING_LARGE);

        if let Some(message) = &state.status_message {
            body = body.push(text(message));
        }

        if let Some((sha1, sha256)) = &state.signature {
            body = body.push(container(
                column![
                    text(strings::APK_SIGNATURE_TITLE).size(dimens::TEXT_SIZE_TITLE),
                    text(format!("{}: {}", strings::SHA1_LABEL, sha1)),
                    text(format!("{}: {}", strings::SHA256_LABEL, sha256)),
                ]
                .spacing(dimens::SPACING_SMALL),
            ));
        }

        column![
            title_bar(strings::APK_PAGE, Message::NavigateToHome, []),
            body.width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
