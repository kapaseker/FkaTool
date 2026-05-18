use iced::widget::{button, column, row, scrollable, text};
use iced::{Element, Length, Task};
use std::path::PathBuf;
use std::sync::Arc;

use crate::app::ViewModel;
use crate::db::{Db, Repo};
use crate::platform::{git_installed, is_repo_dir};
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::list_item::{delete_confirm_buttons, list_item};
use crate::widget::overlay_sheet::overlay_sheet;
use crate::widget::search_input::search_input;
use crate::widget::title_bar::title_bar;

pub struct RepoState {
    pub repos: Vec<Repo>,
    pub input_name: String,
    pub input_path: String,
    pub editor_open: bool,
    pub git_installed: bool,
    pub error_message: Option<String>,
    pub edit_mode: bool,
    pub deleting_id: Option<i64>,
    pub editing_id: Option<i64>,
}

impl Default for RepoState {
    fn default() -> Self {
        Self {
            repos: Vec::new(),
            input_name: String::new(),
            input_path: String::new(),
            editor_open: false,
            git_installed: git_installed(),
            error_message: None,
            edit_mode: false,
            deleting_id: None,
            editing_id: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum RepoMessage {
    LoadRepos,
    ReposLoaded(Result<Vec<Repo>, String>),
    StartCreate,
    NameInputChanged(String),
    NameClear,
    PathInputChanged(String),
    PathClear,
    PickFolder,
    FolderPicked(Option<String>),
    SaveRepo,
    CancelEdit,
    DeleteRepo(i64),
    ToggleEditMode,
    EditRepo(i64),
    ConfirmDelete(i64),
    CancelDelete,
    OpenFolder(String),
    GoToDetail { id: i64, name: String, path: String },
    GoToHome,
}

impl ViewModel<RepoMessage> for RepoState {
    fn update(&mut self, msg: RepoMessage, db: &Arc<Db>) -> Task<RepoMessage> {
        match msg {
            RepoMessage::LoadRepos => {
                let db = Arc::clone(db);
                Task::perform(
                    async move { db.get_repos().map_err(|e| e.to_string()) },
                    RepoMessage::ReposLoaded,
                )
            }
            RepoMessage::ReposLoaded(result) => {
                if let Ok(repos) = result {
                    self.repos = repos;
                }
                Task::none()
            }
            RepoMessage::StartCreate => {
                self.input_name.clear();
                self.input_path.clear();
                self.editing_id = None;
                self.editor_open = true;
                self.error_message = None;
                Task::none()
            }
            RepoMessage::NameInputChanged(name) => {
                self.input_name = name;
                Task::none()
            }
            RepoMessage::NameClear => {
                self.input_name.clear();
                Task::none()
            }
            RepoMessage::PathInputChanged(path) => {
                self.input_path = path;
                Task::none()
            }
            RepoMessage::PathClear => {
                self.input_path.clear();
                Task::none()
            }
            RepoMessage::PickFolder => {
                Task::perform(
                    async {
                        let folder = rfd::AsyncFileDialog::new().pick_folder().await;
                        folder.map(|f| f.path().to_string_lossy().to_string())
                    },
                    RepoMessage::FolderPicked,
                )
            }
            RepoMessage::FolderPicked(path) => {
                if let Some(p) = path {
                    let path_buf = PathBuf::from(&p);
                    if !is_repo_dir(&path_buf) {
                        self.error_message = Some(strings::NOT_REPO_DIR.to_string());
                    } else {
                        self.input_path = p;
                        if self.input_name.trim().is_empty() {
                            self.input_name = path_buf
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                        }
                        self.error_message = None;
                    }
                }
                Task::none()
            }
            RepoMessage::SaveRepo => {
                let name = self.input_name.trim();
                let path = self.input_path.trim();

                if name.is_empty() || path.is_empty() {
                    return Task::none();
                }

                if let Some(id) = self.editing_id {
                    let _ = db.update_repo(id, name, path);
                } else {
                    let _ = db.add_repo(name, path);
                }

                self.input_name.clear();
                self.input_path.clear();
                self.editor_open = false;
                self.editing_id = None;
                self.error_message = None;

                self.update(RepoMessage::LoadRepos, db)
            }
            RepoMessage::CancelEdit => {
                self.input_name.clear();
                self.input_path.clear();
                self.editing_id = None;
                self.editor_open = false;
                self.error_message = None;
                Task::none()
            }
            RepoMessage::DeleteRepo(id) => {
                let _ = db.delete_repo(id);
                self.deleting_id = None;
                self.update(RepoMessage::LoadRepos, db)
            }
            RepoMessage::ToggleEditMode => {
                self.edit_mode = !self.edit_mode;
                if !self.edit_mode {
                    self.deleting_id = None;
                }
                Task::none()
            }
            RepoMessage::EditRepo(id) => {
                if let Some(repo) = self.repos.iter().find(|r| r.id == id) {
                    self.input_name = repo.name.clone();
                    self.input_path = repo.path.clone();
                    self.editing_id = Some(id);
                    self.editor_open = true;
                    self.error_message = None;
                }
                Task::none()
            }
            RepoMessage::ConfirmDelete(id) => {
                self.deleting_id = Some(id);
                Task::none()
            }
            RepoMessage::CancelDelete => {
                self.deleting_id = None;
                Task::none()
            }
            RepoMessage::OpenFolder(path) => {
                let _ = crate::platform::new_command(&path).spawn();
                Task::none()
            }
            RepoMessage::GoToDetail { .. } => Task::none(),
            RepoMessage::GoToHome => Task::none(),
        }
    }
}

pub struct RepoPage;

impl RepoPage {
    pub fn view(state: &RepoState) -> Element<'_, RepoMessage> {
        let edit_action = {
            let mut opt = IconButtonOption::new(image::ICON_SETTING);
            opt.on_press(RepoMessage::ToggleEditMode);
            opt.tip(strings::TOOLTIP_EDIT_MODE);
            icon_button(opt)
        };
        let add_action = {
            let mut opt = IconButtonOption::new(image::ICON_ADD);
            opt.on_press(RepoMessage::StartCreate);
            icon_button(opt)
        };
        let header = title_bar(
            strings::REPO_PAGE,
            RepoMessage::GoToHome,
            [edit_action, add_action],
        );

        let mut repos_column = column![].spacing(dimens::SPACING_SMALL);

        for repo in &state.repos {
            let id = repo.id;
            let path = repo.path.clone();

            let mut actions: Vec<Element<'_, RepoMessage>> = Vec::new();
            if state.deleting_id == Some(id) {
                let [confirm, cancel] = delete_confirm_buttons(
                    RepoMessage::DeleteRepo(id),
                    RepoMessage::CancelDelete,
                );
                actions.push(confirm);
                actions.push(cancel);
            } else if state.edit_mode {
                actions.push(
                    button(strings::EDIT)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(RepoMessage::EditRepo(id))
                        .into(),
                );
                actions.push(
                    button(strings::DELETE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(RepoMessage::ConfirmDelete(id))
                        .into(),
                );
            }

            let item = list_item(
                &repo.name,
                &repo.path,
                actions,
                if state.edit_mode {
                    None
                } else {
                    Some(RepoMessage::GoToDetail {
                        id,
                        name: repo.name.clone(),
                        path,
                    })
                },
                state.edit_mode,
            );

            repos_column = repos_column.push(item);
        }

        let error_text = if !state.git_installed {
            Some(
                text(strings::NOT_INSTALLED)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .style(text::danger),
            )
        } else if let Some(err) = &state.error_message {
            Some(
                text(err)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .style(text::danger),
            )
        } else {
            None
        };

        let form = {
            let mut col = column![
                text(if state.editing_id.is_some() {
                    strings::EDIT_REPO
                } else {
                    strings::ADD_REPO
                })
                .size(dimens::TEXT_SIZE_TITLE),
                search_input(
                    strings::REPO_NAME_PLACEHOLDER,
                    &state.input_name,
                    RepoMessage::NameInputChanged,
                    RepoMessage::NameClear,
                ),
                row![
                    search_input(
                        strings::REPO_PATH_PLACEHOLDER,
                        &state.input_path,
                        RepoMessage::PathInputChanged,
                        RepoMessage::PathClear,
                    ),
                    button(strings::SELECT_FOLDER)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(RepoMessage::PickFolder),
                ]
                .spacing(dimens::SPACING_MEDIUM),
                row![
                    button(strings::SAVE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(RepoMessage::SaveRepo),
                    button(strings::CANCEL)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(RepoMessage::CancelEdit),
                ]
                .spacing(dimens::SPACING_MEDIUM),
            ]
            .spacing(dimens::SPACING_LARGE)
            .padding(dimens::PADDING_LARGE);

            if let Some(err_text) = error_text {
                col = col.push(err_text);
            }
            col
        };

        let main_column = column![
            header,
            scrollable(repos_column).height(Length::Fill),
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
