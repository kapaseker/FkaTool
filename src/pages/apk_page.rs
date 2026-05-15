use iced::Task;
use std::sync::Arc;

use crate::app::ViewModel;
use crate::db::Db;
use crate::platform::get_apk_signature;
use crate::resource::{dimens, strings};
use iced::widget::{button, column, container, row, text, text_input};
use iced::{Element, Length};
use crate::widget::title_bar::title_bar;

#[derive(Debug, Default)]
pub struct ApkState {
    pub apk_path: String,
    pub signature: Option<(String, String)>,
    pub loading: bool,
    pub status_message: Option<String>,
}

#[derive(Debug, Clone)]
pub enum ApkMessage {
    PickFile,
    FilePicked(Option<String>),
    SignatureLoaded(Result<(String, String), String>),
    GoToHome,
}

impl ViewModel<ApkMessage> for ApkState {
    fn update(&mut self, msg: ApkMessage, _db: &Arc<Db>) -> Task<ApkMessage> {
        match msg {
            ApkMessage::PickFile => {
                Task::perform(
                    async {
                        let file = rfd::AsyncFileDialog::new()
                            .add_filter(strings::FILE_FILTER_APK, &["apk"])
                            .pick_file()
                            .await;
                        file.map(|f| f.path().to_string_lossy().to_string())
                    },
                    ApkMessage::FilePicked,
                )
            }
            ApkMessage::FilePicked(path) => {
                if let Some(p) = path {
                    self.apk_path = p.clone();
                    self.loading = true;
                    self.signature = None;
                    self.status_message = Some(strings::READING_SIGNATURE.to_string());
                    return Task::perform(
                        async move {
                            let path = std::path::Path::new(&p);
                            get_apk_signature(path).map_err(|e| e.to_string())
                        },
                        ApkMessage::SignatureLoaded,
                    );
                }
                Task::none()
            }
            ApkMessage::SignatureLoaded(result) => {
                self.loading = false;
                match result {
                    Ok(sig) => {
                        self.signature = Some(sig);
                        self.status_message = None;
                    }
                    Err(err) => {
                        self.signature = None;
                        self.status_message = Some(err);
                    }
                }
                Task::none()
            }
            ApkMessage::GoToHome => Task::none(),
        }
    }
}

pub struct ApkPage;

impl ApkPage {
    pub fn view(state: &ApkState) -> Element<'_, ApkMessage> {
        let file_picker = row![
            text_input(strings::APK_FILE_PLACEHOLDER, &state.apk_path)
                .padding(dimens::PADDING_SMALL)
                .width(Length::Fill),
            button(strings::SELECT_APK_FILE)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                .on_press(ApkMessage::PickFile),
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
            title_bar(strings::APK_PAGE, ApkMessage::GoToHome, []),
            body.width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
