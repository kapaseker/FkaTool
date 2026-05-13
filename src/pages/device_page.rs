use iced::widget::{button, column, container, pick_list, row, scrollable, space, text, text_input};
use iced::{Element, Length, Theme};
use crate::app::DeviceState;
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::widget::gray_button::button_style_gray_bg;
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::overlay_sheet::overlay_sheet;
use crate::widget::title_bar::title_bar;

/// 设备管理页，展示设备列表、签名信息及子功能入口。
pub struct DevicePage;

impl DevicePage {
    /// 构建设备页视图，包含设备选择、签名查询、WiFi 连接弹窗及子页面导航。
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
        let open_settings_button = {
            let base = button(strings::OPEN_SYSTEM_SETTINGS)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL]);
            if state.selected_device.is_some() {
                base.on_press(Message::DeviceOpenSystemSettings)
            } else {
                base
            }
        };
        let open_developer_options_button = {
            let base = button(strings::OPEN_DEVELOPER_OPTIONS)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL]);
            if state.selected_device.is_some() {
                base.on_press(Message::DeviceOpenDeveloperOptions)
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

        let mut wifi_option = IconButtonOption::new(image::ICON_WIFI);
        wifi_option.tip(strings::TOOLTIP_WIFI_ADB);
        wifi_option.on_press(Message::DeviceWifiDialogOpen);
        let wifi_button = icon_button(wifi_option);
        let connect_button = button(strings::RELOAD_DEVICES)
            .padding([
                dimens::BUTTON_PADDING_VERTICAL,
                dimens::BUTTON_PADDING_HORIZONTAL_SMALL,
            ])
            .on_press(Message::DeviceLoadDevices);

        let home_button = button(strings::SEND_HOME_KEY)
            .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
            .on_press_maybe(
                state.selected_device.as_ref().map(|_| Message::DevicePressHome),
            );
        let back_button = button(strings::SEND_BACK_KEY)
            .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
            .on_press_maybe(
                state.selected_device.as_ref().map(|_| Message::DevicePressBack),
            );

        let mut body = column![
            row![
                text(strings::DEVICE_LABEL).width(Length::Shrink),
                device_picker,
                connect_button,
                wifi_button,
            ]
            .spacing(dimens::SPACING_MEDIUM)
            .align_y(iced::Alignment::Center),
            row![open_settings_button, open_developer_options_button]
                .spacing(dimens::SPACING_MEDIUM),
            row![home_button, back_button]
                .spacing(dimens::SPACING_MEDIUM),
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

        let main_column: Element<'_, Message> = column![
            title_bar(
                strings::DEVICE_PAGE,
                Message::NavigateToHome,
                [cpu_button, disk_button, props_button],
            ),
            body.width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE)
        .into();

        if !state.wifi_dialog_open {
            return main_column;
        }

        let mut form = column![
            text(strings::WIFI_ADB_TITLE).size(dimens::TEXT_SIZE_TITLE),
            text_input(strings::WIFI_IP_PLACEHOLDER, &state.wifi_ip_input)
                .on_input(Message::DeviceWifiIpChanged)
                .padding(dimens::PADDING_SMALL)
                .width(Length::Fill),
        ]
        .spacing(dimens::SPACING_LARGE);

        let query = state.wifi_ip_input.trim().to_lowercase();
        let filtered: Vec<&String> = if query.is_empty() {
            state.wifi_history.iter().collect()
        } else {
            state
                .wifi_history
                .iter()
                .filter(|addr| addr.to_lowercase().contains(&query))
                .collect()
        };

        if filtered.is_empty() {
            form = form.push(space().height(Length::Fixed(dimens::WIFI_COMBO_MENU_HEIGHT)));
        } else {
            let mut list = column![].spacing(dimens::SPACING_SMALL);
            for addr in &filtered {
                let btn = button(text(addr.as_str()))
                    .width(Length::Fill)
                    .padding(dimens::PADDING_SMALL)
                    .style(|theme: &Theme, status: button::Status|
                        {
                            let mut style = button_style_gray_bg(status, dimens::RADIUS_DEFAULT, false);
                            style.text_color = theme.palette().text;
                            style
                        }
                    )
                    .on_press(Message::DeviceWifiSelected(addr.to_string()));
                list = list.push(btn);
            }
            form = form.push(
                scrollable(list)
                    .height(Length::Fixed(dimens::WIFI_COMBO_MENU_HEIGHT))
                    .width(Length::Fill),
            );
        }

        if let Some(err) = &state.wifi_error {
            form = form.push(text(err).style(text::danger));
        }

        form = form.push(
            row![
                button(if state.wifi_connecting {
                    strings::CONNECTING
                } else {
                    strings::CONNECT
                })
                .padding([
                    dimens::BUTTON_PADDING_VERTICAL,
                    dimens::BUTTON_PADDING_HORIZONTAL,
                ])
                .on_press_maybe(if state.wifi_connecting {
                    None
                } else {
                    Some(Message::DeviceWifiConnect)
                }),
                button(strings::CANCEL)
                    .padding([
                        dimens::BUTTON_PADDING_VERTICAL,
                        dimens::BUTTON_PADDING_HORIZONTAL,
                    ])
                    .on_press(Message::DeviceWifiDialogClose),
            ]
            .spacing(dimens::SPACING_MEDIUM),
        );

        let form = container(form).padding(dimens::PADDING_LARGE);

        overlay_sheet(main_column, form)
    }
}
