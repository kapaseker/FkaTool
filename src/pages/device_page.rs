use iced::widget::{button, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Element, Length};

use crate::app::DeviceState;
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::icon_button;

pub struct DevicePage;

impl DevicePage {
    /// 构建设备页视图，支持设备选择与签名读取。
    ///
    /// 入参：
    /// - `state`: 设备页状态数据。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: 设备页对应的 UI 节点。
    pub fn view(state: &DeviceState) -> Element<'_, Message> {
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

        if state.selected_device.is_some() {
            let search_input = text_input(
                strings::PROP_SEARCH_PLACEHOLDER,
                &state.prop_search_query,
            )
            .on_input(Message::DevicePropSearchChanged)
            .padding(dimens::PADDING_SMALL)
            .width(Length::Fill);

            let mut props_content = column![].spacing(dimens::SPACING_SMALL);

            if state.loading_props {
                props_content = props_content.push(text(strings::LOADING_PROPS));
            } else if state.props.is_empty() {
                props_content = props_content.push(text(strings::NO_PROPS));
            } else {
                let query = state.prop_search_query.to_lowercase();
                let filtered: Vec<_> = state
                    .props
                    .iter()
                    .filter(|p| {
                        query.is_empty() || p.key.to_lowercase().contains(&query)
                    })
                    .collect();

                if filtered.is_empty() {
                    props_content = props_content.push(text(strings::NO_MATCHING_PROPS));
                } else {
                    for prop in &filtered {
                        let prop_row = row![
                            text(&prop.key)
                                .size(dimens::PROP_KEY_TEXT_SIZE)
                                .width(Length::FillPortion(2)),
                            text(&prop.value)
                                .size(dimens::PROP_VALUE_TEXT_SIZE)
                                .width(Length::FillPortion(3))
                                .style(text::secondary),
                        ]
                        .spacing(dimens::SPACING_MEDIUM);
                        props_content = props_content.push(prop_row);
                    }
                }
            }

            body = body.push(
                column![
                    text(strings::DEVICE_PROPS_TITLE).size(dimens::PROPS_TITLE_TEXT_SIZE),
                    search_input,
                    scrollable(props_content).height(Length::Fill),
                ]
                .spacing(dimens::SPACING_MEDIUM),
            );
        }

        column![
            row![
                icon_button(image::ICON_BACK, dimens::ICON_SIZE, dimens::PADDING_SMALL, Message::NavigateToHome),
            ],
            body.width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
