use iced::Element;
use iced::widget::{button, center, column, row, text};
use std::string::String;

use crate::message::Message;
use crate::resource::dimens;
use crate::resource::strings;

/// 拼接工具名称与安装状态文本。
///
/// 入参：
/// - `tool_name`: 工具显示名称。
/// - `installed`: 是否已安装。
///
/// 出参：
/// - `String`: 如 `"adb ✓"` 或 `"adb ✗"`。
fn tool_status_text(tool_name: &str, installed: bool) -> String {
    let status = if installed {
        strings::INSTALLED
    } else {
        strings::NOT_INSTALLED
    };
    format!("{}{}", tool_name, status)
}

/// 首页视图构建器。
pub struct HomePage;

impl HomePage {
    /// 构建首页视图，展示工具可用性与导航入口。
    ///
    /// 入参：
    /// - `adb_installed`: 是否检测到 `adb`。
    /// - `keytool_installed`: 是否检测到 `keytool`。
    /// - `apksigner_installed`: 是否检测到 `apksigner`。
    ///
    /// 出参：
    /// - `Element<'static, Message>`: 首页对应的 UI 节点。
    pub fn view(
        adb_installed: bool,
        keytool_installed: bool,
        apksigner_installed: bool,
        git_installed: bool,
    ) -> Element<'static, Message> {
        let adb_text = tool_status_text(strings::TOOL_ADB, adb_installed);
        let keytool_text = tool_status_text(strings::TOOL_KEYTOOL, keytool_installed);
        let apksigner_text = tool_status_text(strings::TOOL_APKSIGNER, apksigner_installed);
        let git_text = tool_status_text(strings::TOOL_GIT, git_installed);

        column![
            center(column![
                text(adb_text).size(dimens::TEXT_SIZE_TITLE),
                text(keytool_text).size(dimens::TEXT_SIZE_TITLE),
                text(apksigner_text).size(dimens::TEXT_SIZE_TITLE),
                text(git_text).size(dimens::TEXT_SIZE_TITLE)
            ]),
            center(
                row![
                    button(strings::DEVICE_PAGE)
                        .padding([
                            dimens::BUTTON_PADDING_VERTICAL,
                            dimens::BUTTON_PADDING_HORIZONTAL
                        ])
                        .on_press(Message::NavigateToDevice),
                    button(strings::STARTUP_PAGE)
                        .padding([
                            dimens::BUTTON_PADDING_VERTICAL,
                            dimens::BUTTON_PADDING_HORIZONTAL
                        ])
                        .on_press(Message::NavigateToStartup),
                    button(strings::APK_PAGE)
                        .padding([
                            dimens::BUTTON_PADDING_VERTICAL,
                            dimens::BUTTON_PADDING_HORIZONTAL
                        ])
                        .on_press(Message::NavigateToApk),
                    button(strings::REPO_PAGE)
                        .padding([
                            dimens::BUTTON_PADDING_VERTICAL,
                            dimens::BUTTON_PADDING_HORIZONTAL
                        ])
                        .on_press(Message::NavigateToRepo),
                ]
                .spacing(dimens::SPACING_XL)
            ),  
        ]
        .spacing(dimens::SPACING_XL)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
