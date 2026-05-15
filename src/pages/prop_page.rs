use iced::widget::{button, checkbox, column, row, scrollable, space, text};
use iced::{Border, Element, Length, Task, Theme};
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::app::ViewModel;
use crate::db::Db;
use crate::platform::{list_device_permissions, list_device_props, DevicePermission, DeviceProp};
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::search_input::search_input;
use crate::widget::title_bar::title_bar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropTab {
    Props,
    Permissions,
}

#[derive(Debug)]
pub struct PropState {
    pub device_serial: String,
    pub active_tab: PropTab,
    pub props: Vec<DeviceProp>,
    pub prop_search_query: String,
    pub loading_props: bool,
    pub permissions: Vec<DevicePermission>,
    pub permission_search_query: String,
    pub loading_permissions: bool,
    pub selected_protection_levels: Vec<String>,
}

impl Default for PropState {
    fn default() -> Self {
        Self {
            device_serial: String::new(),
            active_tab: PropTab::Props,
            props: Vec::new(),
            prop_search_query: String::new(),
            loading_props: false,
            permissions: Vec::new(),
            permission_search_query: String::new(),
            loading_permissions: false,
            selected_protection_levels: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PropMessage {
    Init { serial: String },
    TabChanged(PropTab),
    LoadProps,
    PropsLoaded(Result<Vec<DeviceProp>, String>),
    LoadPermissions,
    PermissionsLoaded(Result<Vec<DevicePermission>, String>),
    SearchChanged(String),
    SearchClear,
    ProtectionLevelToggled(String, bool),
    GoToDevice,
}

impl ViewModel<PropMessage> for PropState {
    fn update(&mut self, msg: PropMessage, _db: &Arc<Db>) -> Task<PropMessage> {
        match msg {
            PropMessage::Init { serial } => {
                self.device_serial = serial.clone();
                self.active_tab = PropTab::Props;
                self.loading_props = true;
                self.props.clear();
                self.prop_search_query.clear();
                self.permissions.clear();
                self.permission_search_query.clear();
                self.loading_permissions = false;
                self.selected_protection_levels.clear();
                Task::perform(
                    async move { list_device_props(&serial).map_err(|e| e.to_string()) },
                    PropMessage::PropsLoaded,
                )
            }
            PropMessage::TabChanged(tab) => {
                if self.active_tab == tab {
                    return Task::none();
                }
                self.active_tab = tab;
                match tab {
                    PropTab::Props => {
                        if self.props.is_empty() && !self.device_serial.is_empty() {
                            self.loading_props = true;
                            let serial = self.device_serial.clone();
                            Task::perform(
                                async move { list_device_props(&serial).map_err(|e| e.to_string()) },
                                PropMessage::PropsLoaded,
                            )
                        } else {
                            Task::none()
                        }
                    }
                    PropTab::Permissions => {
                        if self.permissions.is_empty() && !self.device_serial.is_empty() {
                            self.loading_permissions = true;
                            let serial = self.device_serial.clone();
                            Task::perform(
                                async move { list_device_permissions(&serial).map_err(|e| e.to_string()) },
                                PropMessage::PermissionsLoaded,
                            )
                        } else {
                            Task::none()
                        }
                    }
                }
            }
            PropMessage::LoadProps => {
                let serial = self.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                self.active_tab = PropTab::Props;
                self.loading_props = true;
                self.props.clear();
                self.prop_search_query.clear();
                Task::perform(
                    async move { list_device_props(&serial).map_err(|e| e.to_string()) },
                    PropMessage::PropsLoaded,
                )
            }
            PropMessage::PropsLoaded(result) => {
                self.loading_props = false;
                match result {
                    Ok(props) => {
                        self.props = props;
                    }
                    Err(_) => {
                        self.props.clear();
                    }
                }
                Task::none()
            }
            PropMessage::LoadPermissions => {
                let serial = self.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                self.active_tab = PropTab::Permissions;
                self.loading_permissions = true;
                self.permissions.clear();
                self.permission_search_query.clear();
                self.selected_protection_levels.clear();
                Task::perform(
                    async move { list_device_permissions(&serial).map_err(|e| e.to_string()) },
                    PropMessage::PermissionsLoaded,
                )
            }
            PropMessage::PermissionsLoaded(result) => {
                self.loading_permissions = false;
                match result {
                    Ok(permissions) => {
                        self.permissions = permissions;
                    }
                    Err(_) => {
                        self.permissions.clear();
                    }
                }
                Task::none()
            }
            PropMessage::SearchChanged(query) => {
                match self.active_tab {
                    PropTab::Props => self.prop_search_query = query,
                    PropTab::Permissions => self.permission_search_query = query,
                }
                Task::none()
            }
            PropMessage::SearchClear => {
                match self.active_tab {
                    PropTab::Props => self.prop_search_query.clear(),
                    PropTab::Permissions => self.permission_search_query.clear(),
                }
                Task::none()
            }
            PropMessage::ProtectionLevelToggled(level, is_checked) => {
                if is_checked {
                    if !self.selected_protection_levels.contains(&level) {
                        self.selected_protection_levels.push(level);
                    }
                } else {
                    self.selected_protection_levels.retain(|l| l != &level);
                }
                Task::none()
            }
            PropMessage::GoToDevice => Task::none(),
        }
    }
}

pub struct PropPage;

impl PropPage {
    pub fn view(state: &PropState) -> Element<'_, PropMessage> {
        let refresh_msg = match state.active_tab {
            PropTab::Props => PropMessage::LoadProps,
            PropTab::Permissions => PropMessage::LoadPermissions,
        };

        let mut refresh_option = IconButtonOption::new(image::ICON_REFRESH);
        refresh_option
            .tip(strings::TOOLTIP_REFRESH)
            .on_press(refresh_msg);
        let refresh_button = icon_button(refresh_option);

        let header = title_bar(
            strings::DEVICE_PROPS_TITLE,
            PropMessage::GoToDevice,
            [
                tab_button(strings::TAB_PROPS, PropTab::Props, state.active_tab),
                tab_button(strings::TAB_PERMISSIONS, PropTab::Permissions, state.active_tab),
                refresh_button,
            ],
        );

        let (search_placeholder, search_query, content) = match state.active_tab {
            PropTab::Props => {
                let search_query = &state.prop_search_query;
                let mut content = column![].spacing(dimens::SPACING_SMALL);

                if state.loading_props {
                    content = content.push(text(strings::LOADING_PROPS));
                } else if state.props.is_empty() {
                    content = content.push(text(strings::NO_PROPS));
                } else {
                    let query = search_query.to_lowercase();
                    let filtered: Vec<&DeviceProp> = state
                        .props
                        .iter()
                        .filter(|p| query.is_empty() || p.key.to_lowercase().contains(&query))
                        .collect();

                    if filtered.is_empty() {
                        content = content.push(text(strings::NO_MATCHING_PROPS));
                    } else {
                        for prop in &filtered {
                            let prop_row = row![
                                text(&prop.key)
                                    .size(dimens::TEXT_SIZE_DEFAULT)
                                    .width(Length::FillPortion(2)),
                                text(&prop.value)
                                    .size(dimens::TEXT_SIZE_DEFAULT)
                                    .width(Length::FillPortion(3))
                                    .style(text::secondary),
                            ]
                            .spacing(dimens::SPACING_MEDIUM);
                            content = content.push(prop_row);
                        }
                    }
                }

                (strings::PROP_SEARCH_PLACEHOLDER, search_query, content)
            }
            PropTab::Permissions => {
                let search_query = &state.permission_search_query;
                let mut content = column![].spacing(dimens::SPACING_SMALL);

                if state.loading_permissions {
                    content = content.push(text(strings::LOADING_PERMISSIONS));
                } else if state.permissions.is_empty() {
                    content = content.push(text(strings::NO_PERMISSIONS));
                } else {
                    let mut all_levels = BTreeSet::new();
                    for perm in &state.permissions {
                        if let Some(level) = &perm.protection_level {
                            for part in level.split('|') {
                                all_levels.insert(part.trim().to_string());
                            }
                        }
                    }

                    let mut filter_row = row![].spacing(dimens::SPACING_MEDIUM).align_y(iced::Alignment::Center);
                    filter_row = filter_row.push(text(strings::FILTER_PROTECTION_LEVEL).size(dimens::TEXT_SIZE_DEFAULT));
                    for level in &all_levels {
                        let is_checked = state.selected_protection_levels.contains(level);
                        let lvl1 = level.clone();
                        let lvl2 = level.clone();
                        filter_row = filter_row.push(
                            checkbox(is_checked)
                                .label(lvl1)
                                .on_toggle(move |checked| {
                                    PropMessage::ProtectionLevelToggled(lvl2.clone(), checked)
                                }),
                        );
                    }
                    content = content.push(filter_row.align_y(iced::Alignment::Center));

                    let query = search_query.to_lowercase();
                    let selected = &state.selected_protection_levels;
                    let filtered: Vec<&DevicePermission> = state
                        .permissions
                        .iter()
                        .filter(|p| {
                            let name_match = query.is_empty() || p.name.to_lowercase().contains(&query);
                            let level_match = if selected.is_empty() {
                                true
                            } else {
                                match &p.protection_level {
                                    Some(level) => selected.iter().all(|sel| {
                                        level.split('|').any(|part| part.trim() == sel.as_str())
                                    }),
                                    None => false,
                                }
                            };
                            name_match && level_match
                        })
                        .collect();

                    if filtered.is_empty() {
                        content = content.push(text(strings::NO_MATCHING_PERMISSIONS));
                    } else {
                        for perm in &filtered {

                            let mut item = column![text(&perm.name).size(dimens::TEXT_SIZE_TITLE)].spacing(dimens::SPACING_SMALL);

                            if let Some(level) = &perm.protection_level {
                                item = item.push(
                                    text(format!("{}: {}", strings::PERMISSION_PROTECTION_LEVEL, level))
                                        .size(dimens::TEXT_SIZE_DEFAULT),
                                );
                            }

                            if let Some(label) = &perm.label {
                                item = item.push(
                                    text(format!("label: {}", label))
                                        .size(dimens::TEXT_SIZE_DEFAULT)
                                );
                            }
                            if let Some(desc) = &perm.description {
                                item = item.push(
                                    text(format!("description: {}", desc))
                                        .size(dimens::TEXT_SIZE_DEFAULT)
                                );
                            }

                            item = item.push(space().height(Length::Fixed(dimens::SPACING_MEDIUM)));

                            content = content.push(item);
                        }
                    }
                }

                (strings::PERMISSION_SEARCH_PLACEHOLDER, search_query, content)
            }
        };

        let search_el = search_input(
            search_placeholder,
            search_query,
            PropMessage::SearchChanged,
            PropMessage::SearchClear,
        );

        column![
            header,
            search_el,
            scrollable(content).width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_MEDIUM)
        .padding(dimens::PADDING_LARGE)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn tab_button<'a>(label: &'a str, tab: PropTab, current: PropTab) -> Element<'a, PropMessage> {
    let is_selected = current == tab;

    let btn = button(text(label).size(dimens::TEXT_SIZE_DEFAULT))
        .padding([
            dimens::BUTTON_PADDING_VERTICAL,
            dimens::BUTTON_PADDING_HORIZONTAL_SMALL,
        ])
        .style(move |theme: &Theme, _status| {
            if is_selected {
                button::Style {
                    background: Some(theme.palette().primary.into()),
                    border: Border {
                        radius: dimens::RADIUS_MINI.into(),
                        ..Border::default()
                    },
                    text_color: theme.palette().text,
                    ..button::Style::default()
                }
            } else {
                button::Style {
                    text_color: theme.palette().text,
                    ..button::Style::default()
                }
            }
        });

    if is_selected {
        btn.into()
    } else {
        btn.on_press(PropMessage::TabChanged(tab)).into()
    }
}
