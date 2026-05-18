use iced::Task;
use std::sync::Arc;

use crate::app::ViewModel;
use crate::db::{Db, Launcher};
use crate::platform;
use crate::resource::{dimens, image, strings};
use iced::widget::{button, column, row, scrollable, text};
use iced::{Element, Length};
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::list_item::{delete_confirm_buttons, list_item};
use crate::widget::overlay_sheet::overlay_sheet;
use crate::widget::search_input::search_input;
use crate::widget::title_bar::title_bar;

#[derive(Debug, Default)]
pub struct StartupState {
    pub launchers: Vec<Launcher>,
    pub input_name: String,
    pub input_path: String,
    pub editing_id: Option<i64>,
    pub editor_open: bool,
    pub edit_mode: bool,
    pub deleting_id: Option<i64>,
}

#[derive(Debug, Clone)]
pub enum StartupMessage {
    LoadLaunchers,
    LaunchersLoaded(Result<Vec<Launcher>, String>),
    NameInputChanged(String),
    NameClear,
    PathInputChanged(String),
    PathClear,
    StartCreate,
    PickFile,
    FilePicked(Option<String>),
    SaveLauncher,
    EditLauncher(i64),
    CancelEdit,
    DeleteLauncher(i64),
    LaunchProgram(String),
    ToggleEditMode,
    ConfirmDelete(i64),
    CancelDelete,
    GoToHome,
}

impl ViewModel<StartupMessage> for StartupState {
    fn update(&mut self, msg: StartupMessage, db: &Arc<Db>) -> Task<StartupMessage> {
        match msg {
            StartupMessage::LoadLaunchers => {
                let db = Arc::clone(db);
                Task::perform(
                    async move { db.get_launchers().map_err(|e| e.to_string()) },
                    StartupMessage::LaunchersLoaded,
                )
            }
            StartupMessage::LaunchersLoaded(result) => {
                if let Ok(launchers) = result {
                    self.launchers = launchers;
                }
                Task::none()
            }
            StartupMessage::NameInputChanged(name) => {
                self.input_name = name;
                Task::none()
            }
            StartupMessage::NameClear => {
                self.input_name.clear();
                Task::none()
            }
            StartupMessage::PathInputChanged(path) => {
                self.input_path = path;
                Task::none()
            }
            StartupMessage::PathClear => {
                self.input_path.clear();
                Task::none()
            }
            StartupMessage::StartCreate => {
                self.input_name.clear();
                self.input_path.clear();
                self.editing_id = None;
                self.editor_open = true;
                Task::none()
            }
            StartupMessage::PickFile => {
                Task::perform(
                    async {
                        let file = rfd::AsyncFileDialog::new()
                            .add_filter(strings::FILE_FILTER_EXECUTABLE, &["exe", "bat", "cmd"])
                            .pick_file()
                            .await;
                        file.map(|f| f.path().to_string_lossy().to_string())
                    },
                    StartupMessage::FilePicked,
                )
            }
            StartupMessage::FilePicked(path) => {
                if let Some(p) = path {
                    self.input_path = p;
                }
                Task::none()
            }
            StartupMessage::SaveLauncher => {
                let name = self.input_name.trim();
                let path = self.input_path.trim();

                if name.is_empty() || path.is_empty() {
                    return Task::none();
                }

                if let Some(id) = self.editing_id {
                    let _ = db.update_launcher(id, name, path);
                } else {
                    let _ = db.add_launcher(name, path);
                }

                self.input_name.clear();
                self.input_path.clear();
                self.editing_id = None;
                self.editor_open = false;

                self.update(StartupMessage::LoadLaunchers, db)
            }
            StartupMessage::EditLauncher(id) => {
                if let Some(launcher) = self.launchers.iter().find(|l| l.id == id) {
                    self.input_name = launcher.name.clone();
                    self.input_path = launcher.path.clone();
                    self.editing_id = Some(id);
                    self.editor_open = true;
                }
                Task::none()
            }
            StartupMessage::CancelEdit => {
                self.input_name.clear();
                self.input_path.clear();
                self.editing_id = None;
                self.editor_open = false;
                Task::none()
            }
            StartupMessage::DeleteLauncher(id) => {
                let _ = db.delete_launcher(id);
                self.update(StartupMessage::LoadLaunchers, db)
            }
            StartupMessage::LaunchProgram(path) => {
                let _ = platform::new_command(&path).spawn();
                Task::none()
            }
            StartupMessage::ToggleEditMode => {
                self.edit_mode = !self.edit_mode;
                if !self.edit_mode {
                    self.deleting_id = None;
                }
                Task::none()
            }
            StartupMessage::ConfirmDelete(id) => {
                self.deleting_id = Some(id);
                Task::none()
            }
            StartupMessage::CancelDelete => {
                self.deleting_id = None;
                Task::none()
            }
            StartupMessage::GoToHome => Task::none(),
        }
    }
}

pub struct StartupPage;

impl StartupPage {
    pub fn view(state: &StartupState) -> Element<'_, StartupMessage> {
        let edit_action = {
            let mut opt = IconButtonOption::new(image::ICON_SETTING);
            opt.on_press(StartupMessage::ToggleEditMode);
            opt.tip(strings::TOOLTIP_EDIT_MODE);
            icon_button(opt)
        };
        let add_action = {
            let mut opt = IconButtonOption::new(image::ICON_ADD);
            opt.on_press(StartupMessage::StartCreate);
            icon_button(opt)
        };
        let header = title_bar(
            strings::STARTUP_PAGE,
            StartupMessage::GoToHome,
            [edit_action, add_action],
        );

        let mut launchers_column = column![].spacing(dimens::SPACING_SMALL);

        for launcher in &state.launchers {
            let id = launcher.id;
            let path = launcher.path.clone();

            let mut actions: Vec<Element<'_, StartupMessage>> = Vec::new();
            if state.deleting_id == Some(id) {
                let [confirm, cancel] = delete_confirm_buttons(
                    StartupMessage::DeleteLauncher(id),
                    StartupMessage::CancelDelete,
                );
                actions.push(confirm);
                actions.push(cancel);
            } else if state.edit_mode {
                actions.push(
                    button(strings::EDIT)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(StartupMessage::EditLauncher(id))
                        .into(),
                );
                actions.push(
                    button(strings::DELETE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(StartupMessage::ConfirmDelete(id))
                        .into(),
                );
            }

            let item = list_item(
                &launcher.name,
                &launcher.path,
                actions,
                Some(StartupMessage::LaunchProgram(path)),
                state.edit_mode,
            );

            launchers_column = launchers_column.push(item);
        }

        let form = column![
            text(if state.editing_id.is_some() {
                strings::EDIT_LAUNCHER
            } else {
                strings::ADD_LAUNCHER
            })
            .size(dimens::TEXT_SIZE_TITLE),
            search_input(
                strings::LAUNCHER_NAME_PLACEHOLDER,
                &state.input_name,
                StartupMessage::NameInputChanged,
                StartupMessage::NameClear,
            ),
            row![
                search_input(
                    strings::LAUNCHER_PATH_PLACEHOLDER,
                    &state.input_path,
                    StartupMessage::PathInputChanged,
                    StartupMessage::PathClear,
                ),
                button(strings::SELECT_FILE)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(StartupMessage::PickFile),
            ]
            .spacing(dimens::SPACING_MEDIUM),
            row![
                button(strings::SAVE)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(StartupMessage::SaveLauncher),
                button(strings::CANCEL)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(StartupMessage::CancelEdit),
            ]
            .spacing(dimens::SPACING_MEDIUM),
        ]
        .spacing(dimens::SPACING_LARGE)
        .padding(dimens::PADDING_LARGE);

        let main_column = column![
            header,
            scrollable(launchers_column).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_XL)
        .padding(dimens::PADDING_LARGE)
        .width(Length::Fill)
        .height(Length::Fill);

        if !state.editor_open {
            return main_column.into();
        }

        overlay_sheet(main_column, form)
    }
}