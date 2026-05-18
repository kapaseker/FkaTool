use iced::widget::{button, column, container, pick_list, row, scrollable, space, text};
use iced::{Element, Length, Task, Theme};
use std::sync::Arc;

use crate::app::ViewModel;
use crate::db::Db;
use crate::platform::{
    connect_adb_wifi, fetch_framework_signature, list_adb_devices, open_developer_options,
    open_system_settings, send_key_event, DeviceInfo, SignatureInfo, KEYCODE_BACK, KEYCODE_HOME,
};
use crate::resource::{dimens, image, strings};
use crate::widget::gray_button::button_style_gray_bg;
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::overlay_sheet::overlay_sheet;
use crate::widget::search_input::search_input;
use crate::widget::title_bar::title_bar;

/// 设备页状态，包含设备列表、选中项与签名查询状态。
#[derive(Default)]
pub struct DeviceState {
    pub devices: Vec<DeviceInfo>,
    pub selected_device: Option<DeviceInfo>,
    pub loading_devices: bool,
    pub refreshing_signature: bool,
    pub signature: Option<SignatureInfo>,
    pub status_message: Option<String>,
    pub wifi_dialog_open: bool,
    pub wifi_ip_input: String,
    pub wifi_connecting: bool,
    pub wifi_error: Option<String>,
    pub pending_wifi_addr: Option<String>,
    pub wifi_history: Vec<String>,
}

/// 设备页消息枚举。
#[derive(Debug, Clone)]
pub enum DeviceMessage {
    LoadDevices,
    DevicesLoaded(Result<Vec<DeviceInfo>, String>),
    DeviceSelected(DeviceInfo),
    RefreshSignature,
    SignatureLoaded(Result<SignatureInfo, String>),
    OpenSystemSettings,
    OpenDeveloperOptions,
    PressHome,
    PressBack,
    WifiDialogOpen,
    WifiDialogClose,
    WifiIpChanged(String),
    WifiIpClear,
    WifiSelected(String),
    WifiConnect,
    WifiConnected(Result<String, String>),
    GoToProp,
    GoToRuntime,
    GoToDisk,
    GoToHome,
}

impl ViewModel<DeviceMessage> for DeviceState {
    fn update(&mut self, msg: DeviceMessage, db: &Arc<Db>) -> Task<DeviceMessage> {
        match msg {
            DeviceMessage::LoadDevices => {
                self.loading_devices = true;
                self.refreshing_signature = false;
                self.signature = None;
                self.status_message = Some(strings::LOADING_DEVICES.to_string());
                Task::perform(
                    async { list_adb_devices().map_err(|e| e.to_string()) },
                    DeviceMessage::DevicesLoaded,
                )
            }
            DeviceMessage::DevicesLoaded(result) => {
                self.loading_devices = false;
                match result {
                    Ok(devices) => {
                        self.devices = devices;
                        if let Some(addr) = self.pending_wifi_addr.take() {
                            self.selected_device = self
                                .devices
                                .iter()
                                .find(|d| d.serial.starts_with(&addr))
                                .cloned();
                            if self.selected_device.is_none() {
                                self.selected_device = self.devices.first().cloned();
                            }
                        } else {
                            self.selected_device = self.devices.first().cloned();
                        }
                        self.signature = None;
                        self.status_message = if self.devices.is_empty() {
                            Some(strings::NO_CONNECTED_DEVICE.to_string())
                        } else {
                            None
                        };
                    }
                    Err(err) => {
                        self.devices.clear();
                        self.selected_device = None;
                        self.signature = None;
                        self.status_message = Some(err);
                    }
                }
                Task::none()
            }
            DeviceMessage::DeviceSelected(device) => {
                self.selected_device = Some(device);
                self.signature = None;
                self.status_message = None;
                Task::none()
            }
            DeviceMessage::RefreshSignature => {
                let Some(serial) = self.selected_device.as_ref().map(|d| d.serial.clone()) else {
                    self.status_message = Some(strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };
                self.refreshing_signature = true;
                self.signature = None;
                self.status_message = Some(strings::REFRESHING_SIGNATURE.to_string());
                Task::perform(
                    async move { fetch_framework_signature(&serial).map_err(|e| e.to_string()) },
                    DeviceMessage::SignatureLoaded,
                )
            }
            DeviceMessage::SignatureLoaded(result) => {
                self.refreshing_signature = false;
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
            DeviceMessage::OpenSystemSettings => {
                let Some(serial) = self.selected_device.as_ref().map(|d| d.serial.clone()) else {
                    self.status_message = Some(strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };
                Task::perform(
                    async move { open_system_settings(&serial).map_err(|e| e.to_string()) },
                    |_| DeviceMessage::LoadDevices,
                )
            }
            DeviceMessage::OpenDeveloperOptions => {
                let Some(serial) = self.selected_device.as_ref().map(|d| d.serial.clone()) else {
                    self.status_message = Some(strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };
                Task::perform(
                    async move { open_developer_options(&serial).map_err(|e| e.to_string()) },
                    |_| DeviceMessage::LoadDevices,
                )
            }
            DeviceMessage::PressHome => {
                let Some(serial) = self.selected_device.as_ref().map(|d| d.serial.clone()) else {
                    self.status_message = Some(strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };
                Task::perform(
                    async move { send_key_event(&serial, KEYCODE_HOME).map_err(|e| e.to_string()) },
                    |_| DeviceMessage::LoadDevices,
                )
            }
            DeviceMessage::PressBack => {
                let Some(serial) = self.selected_device.as_ref().map(|d| d.serial.clone()) else {
                    self.status_message = Some(strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };
                Task::perform(
                    async move { send_key_event(&serial, KEYCODE_BACK).map_err(|e| e.to_string()) },
                    |_| DeviceMessage::LoadDevices,
                )
            }
            DeviceMessage::WifiDialogOpen => {
                self.wifi_history = db.get_wifi_addresses().unwrap_or_default();
                self.wifi_dialog_open = true;
                self.wifi_ip_input.clear();
                self.wifi_error = None;
                self.wifi_connecting = false;
                Task::none()
            }
            DeviceMessage::WifiDialogClose => {
                self.wifi_dialog_open = false;
                self.wifi_error = None;
                self.wifi_connecting = false;
                Task::none()
            }
            DeviceMessage::WifiIpChanged(ip) => {
                self.wifi_ip_input = ip;
                Task::none()
            }
            DeviceMessage::WifiIpClear => {
                self.wifi_ip_input.clear();
                Task::none()
            }
            DeviceMessage::WifiSelected(addr) => {
                self.wifi_ip_input = addr.clone();
                self.wifi_connecting = true;
                self.wifi_error = None;
                Task::perform(
                    async move { connect_adb_wifi(&addr).map_err(|e| e.to_string()) },
                    DeviceMessage::WifiConnected,
                )
            }
            DeviceMessage::WifiConnect => {
                let ip = self.wifi_ip_input.trim().to_string();
                if ip.is_empty() {
                    self.wifi_error = Some(strings::ERR_WIFI_IP_EMPTY.to_string());
                    return Task::none();
                }
                self.wifi_connecting = true;
                self.wifi_error = None;
                Task::perform(
                    async move { connect_adb_wifi(&ip).map_err(|e| e.to_string()) },
                    DeviceMessage::WifiConnected,
                )
            }
            DeviceMessage::WifiConnected(result) => {
                self.wifi_connecting = false;
                match result {
                    Ok(addr) => {
                        let _ = db.save_wifi_address(&addr);
                        self.wifi_dialog_open = false;
                        self.wifi_error = None;
                        self.pending_wifi_addr = Some(addr);
                        return self.update(DeviceMessage::LoadDevices, db);
                    }
                    Err(err) => {
                        self.wifi_error = Some(err);
                    }
                }
                Task::none()
            }
            DeviceMessage::GoToProp | DeviceMessage::GoToRuntime | DeviceMessage::GoToDisk | DeviceMessage::GoToHome => {
                Task::none()
            }
        }
    }
}

/// 设备管理页，展示设备列表、签名信息及子功能入口。
pub struct DevicePage;

impl DevicePage {
    /// 构建设备页视图，包含设备选择、签名查询、WiFi 连接弹窗及子页面导航。
    pub fn view(state: &DeviceState) -> Element<'_, DeviceMessage> {
        let device_picker = pick_list(
            state.devices.clone(),
            state.selected_device.clone(),
            DeviceMessage::DeviceSelected,
        )
        .placeholder(strings::DEVICE_PLACEHOLDER)
        .width(Length::FillPortion(2));

        let can_refresh = state.selected_device.is_some() && !state.refreshing_signature;
        let open_settings_button = {
            let base = button(strings::OPEN_SYSTEM_SETTINGS)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL]);
            if state.selected_device.is_some() {
                base.on_press(DeviceMessage::OpenSystemSettings)
            } else {
                base
            }
        };
        let open_developer_options_button = {
            let base = button(strings::OPEN_DEVELOPER_OPTIONS)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL]);
            if state.selected_device.is_some() {
                base.on_press(DeviceMessage::OpenDeveloperOptions)
            } else {
                base
            }
        };
        let get_signature_button = {
            let base = button(strings::GET_DEVICE_SIGNATURE)
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL]);
            if can_refresh {
                base.on_press(DeviceMessage::RefreshSignature)
            } else {
                base
            }
        };

        let mut wifi_option = IconButtonOption::new(image::ICON_WIFI);
        wifi_option.tip(strings::TOOLTIP_WIFI_ADB);
        wifi_option.on_press(DeviceMessage::WifiDialogOpen);
        let wifi_button = icon_button(wifi_option);
        let connect_button = button(strings::RELOAD_DEVICES)
            .padding([
                dimens::BUTTON_PADDING_VERTICAL,
                dimens::BUTTON_PADDING_HORIZONTAL_SMALL,
            ])
            .on_press(DeviceMessage::LoadDevices);

        let home_button = button(strings::SEND_HOME_KEY)
            .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
            .on_press_maybe(
                state.selected_device.as_ref().map(|_| DeviceMessage::PressHome),
            );
        let back_button = button(strings::SEND_BACK_KEY)
            .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
            .on_press_maybe(
                state.selected_device.as_ref().map(|_| DeviceMessage::PressBack),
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
        if state.selected_device.is_some() {
            props_option.on_press(DeviceMessage::GoToProp);
        }
        let props_button = icon_button(props_option);

        let mut cpu_option = IconButtonOption::new(image::ICON_CPU);
        cpu_option.tip(strings::TOOLTIP_RUNTIME_INFO);
        if state.selected_device.is_some() {
            cpu_option.on_press(DeviceMessage::GoToRuntime);
        }
        let cpu_button = icon_button(cpu_option);

        let mut disk_option = IconButtonOption::new(image::ICON_DISK);
        disk_option.tip(strings::TOOLTIP_DISK_INFO);
        if state.selected_device.is_some() {
            disk_option.on_press(DeviceMessage::GoToDisk);
        }
        let disk_button = icon_button(disk_option);

        let main_column: Element<'_, DeviceMessage> = column![
            title_bar(
                strings::DEVICE_PAGE,
                DeviceMessage::GoToHome,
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
            search_input(
                strings::WIFI_IP_PLACEHOLDER,
                &state.wifi_ip_input,
                DeviceMessage::WifiIpChanged,
                DeviceMessage::WifiIpClear,
            ),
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
                    .style(|theme: &Theme, status: button::Status| {
                        let mut style = button_style_gray_bg(status, dimens::RADIUS_DEFAULT, false);
                        style.text_color = theme.palette().text;
                        style
                    })
                    .on_press(DeviceMessage::WifiSelected(addr.to_string()));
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
                    Some(DeviceMessage::WifiConnect)
                }),
                button(strings::CANCEL)
                    .padding([
                        dimens::BUTTON_PADDING_VERTICAL,
                        dimens::BUTTON_PADDING_HORIZONTAL,
                    ])
                    .on_press(DeviceMessage::WifiDialogClose),
            ]
            .spacing(dimens::SPACING_MEDIUM),
        );

        let form = container(form).padding(dimens::PADDING_LARGE);

        overlay_sheet(main_column, form)
    }
}
