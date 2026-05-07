use iced::widget::{button, column, container, row, space, text, text_input};
use iced::{Element, Length};

use crate::app::ApkState;
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};

pub struct ApkPage;

impl ApkPage {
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
            row![
                {
                    let mut opt = IconButtonOption::new(image::ICON_BACK);
                    opt.on_press(Message::NavigateToHome);
                    icon_button(opt)
                },
                text(strings::APK_PAGE).size(dimens::TEXT_SIZE_HEAD),
                space::horizontal(),
            ]
            .spacing(dimens::SPACING_SMALL)
            .align_y(iced::Alignment::Center),
            body.width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
