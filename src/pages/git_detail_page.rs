use iced::widget::{column, scrollable, text};
use iced::{Element, Length, Task};
use std::sync::Arc;

use crate::app::ViewModel;
use crate::db::Db;
use crate::platform::fetch_single_project_status_lines_ignoring_symlinks;
use crate::resource::{dimens, strings};
use crate::widget::title_bar::title_bar;

#[derive(Debug, Clone)]
pub enum GitDetailMessage {
    Init {
        repo_path: String,
        project_path: String,
        project_name: String,
    },
    StatusLoaded(Vec<String>),
    Back,
    GoToHome,
}

#[derive(Debug, Default)]
pub struct GitDetailState {
    pub repo_path: String,
    pub project_path: String,
    pub project_name: String,
    pub loading: bool,
    pub status_lines: Vec<String>,
}

impl ViewModel<GitDetailMessage> for GitDetailState {
    fn update(&mut self, msg: GitDetailMessage, _db: &Arc<Db>) -> Task<GitDetailMessage> {
        match msg {
            GitDetailMessage::Init {
                repo_path,
                project_path,
                project_name,
            } => {
                self.repo_path = repo_path.clone();
                self.project_path = project_path.clone();
                self.project_name = project_name;
                self.loading = true;
                self.status_lines.clear();
                Task::perform(
                    async move {
                        fetch_single_project_status_lines_ignoring_symlinks(&repo_path, &project_path)
                    },
                    GitDetailMessage::StatusLoaded,
                )
            }
            GitDetailMessage::StatusLoaded(lines) => {
                self.loading = false;
                self.status_lines = lines;
                Task::none()
            }
            GitDetailMessage::Back => Task::none(),
            GitDetailMessage::GoToHome => Task::none(),
        }
    }
}

pub struct GitDetailPage;

impl GitDetailPage {
    pub fn view(state: &GitDetailState) -> Element<'_, GitDetailMessage> {
        let title = if state.project_name.is_empty() {
            state.project_path.as_str()
        } else {
            state.project_name.as_str()
        };

        let header = title_bar(title, GitDetailMessage::Back, []);

        let mut content = column![
            text(&state.project_path)
                .size(dimens::TEXT_SIZE_DESC)
                .style(text::secondary),
        ]
        .spacing(dimens::SPACING_SMALL);

        if state.loading {
            content = content.push(text(strings::GIT_STATUS_LOADING).size(dimens::TEXT_SIZE_DEFAULT));
        } else if state.status_lines.is_empty() {
            content = content.push(text(strings::GIT_STATUS_CLEAN).size(dimens::TEXT_SIZE_DEFAULT));
        } else {
            for line in &state.status_lines {
                content = content.push(text(line).size(dimens::TEXT_SIZE_DEFAULT));
            }
        }

        column![
            header,
            scrollable(content).width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_XL)
        .padding(dimens::PADDING_LARGE)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
