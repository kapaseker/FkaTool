use iced::widget::{button, center, column, row, text};
use iced::Element;

use crate::message::Message;
use crate::resource::dimens;
use crate::resource::strings;

/// 首页视图构建器。
pub struct HomePage;

impl HomePage {
    /// 构建首页视图，展示工具可用性与导航入口。
    ///
    /// 入参：
    /// - `adb_installed`: 是否检测到 `adb`。
    /// - `keytool_installed`: 是否检测到 `keytool`。
    ///
    /// 出参：
    /// - `Element<'static, Message>`: 首页对应的 UI 节点。
    pub fn view(adb_installed: bool, keytool_installed: bool) -> Element<'static, Message> {
        let adb_text = if adb_installed {
            strings::ADB_INSTALLED
        } else {
            strings::ADB_NOT_INSTALLED
        };
        let keytool_text = if keytool_installed {
            strings::KEYTOOL_INSTALLED
        } else {
            strings::KEYTOOL_NOT_INSTALLED
        };

        column![
            center(text(adb_text).size(dimens::ADB_TEXT_SIZE)),
            center(text(keytool_text).size(dimens::TOOL_STATUS_TEXT_SIZE)),
            center(
                row![
                    button(strings::DEVICE_PAGE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::NavigateToDevice),
                    button(strings::STARTUP_PAGE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::NavigateToStartup),
                ]
                .spacing(dimens::SPACING_XL)
            ),
        ]
        .spacing(dimens::SPACING_XL)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
