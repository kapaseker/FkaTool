use iced::widget::{button, column, container, pick_list, row, svg, text};
use iced::{Element, Length, Theme};

use crate::app::DeviceState;
use crate::message::Message;
use crate::resource::dimens;
use crate::resource::strings;

/// 设备页视图构建器。
pub struct DevicePage;

const BACK_ICON_PATH: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon/icon_back.svg");

impl DevicePage {
    /// 构建设备页视图，支持设备选择与签名读取。
    ///
    /// 入参：
    /// - `state`: 设备页状态数据。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: 设备页对应的 UI 节点。
    pub fn view(state: &DeviceState) -> Element<'_, Message> {
        let back_icon = svg::Svg::from_path(BACK_ICON_PATH)
            .width(dimens::ICON_SIZE)
            .height(dimens::ICON_SIZE)
            .style(|theme: &Theme, status| {
                let color = match status {
                    svg::Status::Hovered => {
                        theme.extended_palette().primary.strong.color
                    }
                    svg::Status::Idle => theme.palette().text,
                };

                svg::Style { color: Some(color) }
            });

        let device_picker = pick_list(
            state.devices.clone(),
            state.selected_device.clone(),
            Message::DeviceSelected,
        )
        .placeholder(strings::DEVICE_PLACEHOLDER)
        .width(Length::FillPortion(2));

        let can_refresh = state.selected_device.is_some() && !state.refreshing_signature;
        let refresh_button = {
            let base = button(strings::REFRESH)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL]);
            if can_refresh {
                base.on_press(Message::DeviceRefreshSignature)
            } else {
                base
            }
        };

        let mut body = column![
            row![
                text(strings::DEVICE_LABEL).width(Length::Shrink),
                device_picker,
                refresh_button,
                button(strings::RELOAD_DEVICES)
                    .padding([
                        dimens::BUTTON_PADDING_VERTICAL,
                        dimens::BUTTON_PADDING_HORIZONTAL_SMALL,
                    ])
                    .on_press(Message::DeviceLoadDevices),
            ]
            .spacing(dimens::SPACING_MEDIUM)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(dimens::SPACING_LARGE);

        if let Some(message) = &state.status_message {
            body = body.push(text(message));
        }

        if let Some(signature) = &state.signature {
            body = body.push(container(
                column![
                    text(strings::SYSTEM_SIGNATURE_TITLE).size(dimens::SIGNATURE_TITLE_TEXT_SIZE),
                    text(format!(
                        "{}: {}",
                        strings::PULL_PATH_LABEL,
                        signature.pulled_apk_path.display()
                    )),
                    text(format!("{}: {}", strings::SHA1_LABEL, signature.sha1)),
                    text(format!("{}: {}", strings::SHA256_LABEL, signature.sha256)),
                ]
                .spacing(dimens::SPACING_SMALL),
            ));
        }

        column![
            row![
                button(back_icon)
                    .padding(dimens::PADDING_SMALL)
                    .on_press(Message::NavigateToHome),
            ],
            body.width(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
