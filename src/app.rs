use iced::widget::center;
use iced::widget::text;
use iced::Element;
use iced::Task;

use crate::platform::current_platform;
use crate::resource::dimens;
use crate::resource::strings;

pub struct App {
    adb_installed: bool,
}

impl Default for App {
    fn default() -> Self {
        let platform = current_platform();
        let adb_installed = platform.adb_installed();
        Self { adb_installed }
    }
}

#[derive(Debug, Clone)]
pub enum Message {}

impl App {
    pub fn update(&mut self, _msg: Message) -> Task<Message> {
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let platform = current_platform();
        let platform_text = platform.name();

        let adb_text = if matches!(platform, crate::platform::Platform::Mac) {
            strings::PLATFORM_NOT_SUPPORT
        } else if self.adb_installed {
            strings::ADB_INSTALLED
        } else {
            strings::ADB_NOT_INSTALLED
        };

        center(
            iced::widget::column![
                text(platform_text).size(dimens::PLATFORM_TEXT_SIZE),
                text(adb_text).size(dimens::ADB_TEXT_SIZE),
            ]
            .spacing(dimens::COLUMN_SPACING)
            .align_x(iced::Alignment::Center),
        )
        .into()
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        iced::Subscription::none()
    }
}
