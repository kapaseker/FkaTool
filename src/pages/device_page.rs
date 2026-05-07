use iced::widget::{button, column, container, pick_list, row, text};
use iced::{Element, Length};

use crate::app::DeviceState;
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::title_bar::title_bar;

pub struct DevicePage;

impl DevicePage {
    pub fn view(state: &DeviceState) -> Element<'_, Message> {
        let device_picker = pick_list(
            state.devices.clone(),
            state.selected_device.clone(),
            Message::DeviceSelected,
        )
        .placeholder(strings::DEVICE_PLACEHOLDER)
        .width(Length::FillPortion(2));

        let can_refresh = state.selected_device.is_some() && !state.refreshing_signature;
        let open_settings_button = {
            let base = button(strings::OPEN_SYSTEM_SETTINGS)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL]);
            if state.selected_device.is_some() {
                base.on_press(Message::DeviceOpenSystemSettings)
            } else {
                base
            }
        };
        let get_signature_button = {
            let base = button(strings::GET_DEVICE_SIGNATURE)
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
                button(strings::RELOAD_DEVICES)
                    .padding([
                        dimens::BUTTON_PADDING_VERTICAL,
                        dimens::BUTTON_PADDING_HORIZONTAL_SMALL,
                    ])
                    .on_press(Message::DeviceLoadDevices),
            ]
            .spacing(dimens::SPACING_MEDIUM)
            .align_y(iced::Alignment::Center),
            open_settings_button,
            get_signature_button,
        ]
        .spacing(dimens::SPACING_LARGE);

        if let Some(message) = &state.status_message {
            body = body.push(text(message));
        }

        if let Some(signature) = &state.signature {
            body = body.push(container(
                column![
                    text(strings::SYSTEM_SIGNATURE_TITLE).size(dimens::TEXT_SIZE_TITLE),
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

        let mut props_option = IconButtonOption::new(image::ICON_PROPS);
        props_option.tip(strings::TOOLTIP_DEVICE_PROPS);
        if state.selected_device.is_some() { props_option.on_press(Message::NavigateToProp); }
        let props_button = icon_button(props_option);

        let mut cpu_option = IconButtonOption::new(image::ICON_CPU);
        cpu_option.tip(strings::TOOLTIP_RUNTIME_INFO);
        // if state.selected_device.is_some() { cpu_option.on_press(Message::DeviceLoadProps); }
        if state.selected_device.is_some() { cpu_option.on_press(Message::NavigateToRuntime); }
        let cpu_button = icon_button(cpu_option);

        let mut disk_option = IconButtonOption::new(image::ICON_DISK);
        disk_option.tip(strings::TOOLTIP_DISK_INFO);
        if state.selected_device.is_some() { disk_option.on_press(Message::NavigateToDisk); }
        let disk_button = icon_button(disk_option);

        column![
            title_bar(
                strings::DEVICE_PAGE,
                Message::NavigateToHome,
                [cpu_button, disk_button, props_button],
            ),
            body.width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE)
        .into()
    }
}
