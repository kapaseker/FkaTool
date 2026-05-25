use std::sync::Arc;
use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Background, Border};
use iced::{Element, Length, Task};
use tokio::sync::Semaphore;

use crate::app::ViewModel;
use crate::db::Db;
use crate::platform::{
    disable_single_project_filemode_diff, fetch_single_project_branch,
    fetch_single_project_status_summary, parse_repo_manifest,
    GitStatusCode, RepoProject, BRANCH_FETCH_CONCURRENCY,
};
use crate::resource::{colors, dimens, strings};
use crate::widget::gray_button::button_style_gray_bg;
use crate::widget::title_bar::title_bar;

#[derive(Debug, Clone)]
pub enum RepoDetailMessage {
    Init { id: i64, name: String, path: String },
    ManifestLoaded(Result<Vec<RepoProject>, String>),
    BranchAndStatusLoaded(usize, Option<String>, Option<String>, Vec<GitStatusCode>),
    OpenGitDetail { path: String, name: String },
    Back,
    GoToHome,
}

#[derive(Debug, Default)]
pub struct RepoDetailState {
    pub repo_id: i64,
    pub repo_name: String,
    pub repo_path: String,
    pub projects: Vec<RepoProject>,
    pub loading: bool,
    pub scanning_branches: bool,
    pub branch_tasks_remaining: usize,
    pub error_message: Option<String>,
}

impl ViewModel<RepoDetailMessage> for RepoDetailState {
    fn update(&mut self, msg: RepoDetailMessage, _db: &Arc<Db>) -> Task<RepoDetailMessage> {
        match msg {
            RepoDetailMessage::Init { id, name, path } => {
                self.repo_id = id;
                self.repo_name = name;
                self.repo_path = path.clone();
                self.projects.clear();
                self.loading = true;
                self.scanning_branches = false;
                self.branch_tasks_remaining = 0;
                self.error_message = None;

                Task::perform(
                    async move { parse_repo_manifest(&path).map_err(|e| e.to_string()) },
                    RepoDetailMessage::ManifestLoaded,
                )
            }
            RepoDetailMessage::ManifestLoaded(result) => {
                match result {
                    Ok(projects) => {
                        self.error_message = None;
                        self.loading = false;
                        self.scanning_branches = true;
                        self.projects = projects;
                        let count = self.projects.len();
                        self.branch_tasks_remaining = count;
                        let repo_path = self.repo_path.clone();
                        let semaphore = Arc::new(Semaphore::new(BRANCH_FETCH_CONCURRENCY));
                        let tasks: Vec<_> = (0..count)
                            .map(|i| {
                                let path = self.projects[i].path.clone();
                                let rp = repo_path.clone();
                                let sem = semaphore.clone();
                                Task::perform(
                                    async move {
                                        let _permit = sem.acquire().await.unwrap();
                                        let path_for_status = path.clone();
                                        let (local, remote, statuses) = tokio::task::spawn_blocking(move || {
                                            disable_single_project_filemode_diff(&rp, &path);
                                            let (local, remote) = fetch_single_project_branch(&rp, &path);
                                            let statuses =
                                                fetch_single_project_status_summary(&rp, &path_for_status);
                                            (local, remote, statuses)
                                        }).await.unwrap();
                                        (i, local, remote, statuses)
                                    },
                                    |(i, local, remote, statuses)| {
                                        RepoDetailMessage::BranchAndStatusLoaded(
                                            i, local, remote, statuses,
                                        )
                                    },
                                )
                            })
                            .collect();
                        Task::batch(tasks)
                    }
                    Err(err) => {
                        self.loading = false;
                        self.projects.clear();
                        self.error_message = Some(err);
                        Task::none()
                    }
                }
            }
            RepoDetailMessage::BranchAndStatusLoaded(idx, local, remote, statuses) => {
                if !self.scanning_branches {
                    return Task::none();
                }
                if let Some(project) = self.projects.get_mut(idx) {
                    project.local_branch = local;
                    project.actual_remote_branch = remote;
                    project.status_codes = statuses;
                }
                self.branch_tasks_remaining = self.branch_tasks_remaining.saturating_sub(1);
                if self.branch_tasks_remaining == 0 {
                    self.scanning_branches = false;
                }
                Task::none()
            }
            RepoDetailMessage::OpenGitDetail { .. } => Task::none(),
            RepoDetailMessage::Back => Task::none(),
            RepoDetailMessage::GoToHome => Task::none(),
        }
    }
}

pub struct RepoDetailPage;

impl RepoDetailPage {
    pub fn view(state: &RepoDetailState) -> Element<'_, RepoDetailMessage> {
        let header = title_bar(
            &state.repo_name,
            RepoDetailMessage::Back,
            [],
        );

        let mut content_column = column![].spacing(dimens::SPACING_SMALL);

        if state.loading {
            content_column = content_column.push(
                text(strings::LOADING_MANIFEST)
                    .size(dimens::TEXT_SIZE_DEFAULT),
            );
        } else if let Some(err) = &state.error_message {
            content_column = content_column.push(
                text(err)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .style(text::danger),
            );
        } else {
            if state.scanning_branches {
                content_column = content_column.push(
                    text(strings::LOADING_BRANCHES)
                        .size(dimens::TEXT_SIZE_DESC)
                        .style(text::secondary),
                );
            }

            for project in &state.projects {
                let local = project.local_branch.as_deref().unwrap_or(strings::BRANCH_UNKNOWN);
                let actual_remote = project.actual_remote_branch.as_deref().unwrap_or(strings::BRANCH_UNKNOWN);
                let xml_remote = project.xml_branch.as_deref().unwrap_or(strings::BRANCH_UNKNOWN);

                let remote_mismatch = match (&project.actual_remote_branch, &project.xml_branch) {
                    (Some(actual), Some(xml)) => {
                        let stripped = actual.strip_prefix("origin/").unwrap_or(actual);
                        stripped != xml.as_str()
                    }
                    _ => false,
                };

                let actual_remote_text = if remote_mismatch {
                    text(format!("{}: {}", strings::BRANCH_REMOTE_ACTUAL, actual_remote))
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .style(|_theme| text::Style { color: Some(colors::WARNING) })
                } else {
                    text(format!("{}: {}", strings::BRANCH_REMOTE_ACTUAL, actual_remote))
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .style(text::secondary)
                };

                let branch_row = row![
                    text(format!("{}: {}", strings::BRANCH_LOCAL, local))
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .style(text::secondary),
                    text(" | ")
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .style(text::secondary),
                    actual_remote_text,
                    text(" | ")
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .style(text::secondary),
                    text(format!("{}: {}", strings::BRANCH_REMOTE_XML, xml_remote))
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .style(text::secondary),
                ]
                .spacing(dimens::SPACING_SMALL)
                .wrap();

                let badges_row = row(
                    project
                        .status_codes
                        .iter()
                        .map(|code| {
                            let badge = container(
                                text(code.short()).size(dimens::TEXT_SIZE_DEFAULT).style(text::base),
                            )
                            .padding([1, 6])
                            .style(move |_theme| container::Style {
                                background: Some(Background::Color(status_color(*code))),
                                border: Border {
                                    radius: dimens::RADIUS_MINI.into(),
                                    ..Border::default()
                                },
                                ..container::Style::default()
                            });
                            badge.into()
                        }),
                )
                .spacing(dimens::SPACING_SMALL);

                let card = column![
                    row![
                        text(&project.path)
                            .size(dimens::TEXT_SIZE_TITLE)
                            .style(text::base)
                            .width(Length::Fill),
                        badges_row,
                    ]
                    .align_y(iced::Alignment::Center)
                    .spacing(dimens::SPACING_SMALL),
                    branch_row,
                ]
                .spacing(dimens::SPACING_SMALL)
                .padding(dimens::PADDING_SMALL);

                let item = button(card)
                    .width(Length::Fill)
                    .style(|_theme, status| {
                        button_style_gray_bg(status, dimens::RADIUS_DEFAULT, false)
                    })
                    .on_press(RepoDetailMessage::OpenGitDetail {
                        path: project.path.clone(),
                        name: project.name.clone(),
                    });

                content_column = content_column.push(item);
            }
        }

        column![
            header,
            scrollable(content_column).width(Length::Fill).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_XL)
        .padding(dimens::PADDING_LARGE)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn status_color(code: GitStatusCode) -> iced::Color {
    match code {
        GitStatusCode::Added => colors::GIT_STATUS_ADDED,
        GitStatusCode::Modified => colors::GIT_STATUS_MODIFIED,
        GitStatusCode::Deleted => colors::GIT_STATUS_DELETED,
        GitStatusCode::Renamed => colors::GIT_STATUS_RENAMED,
        GitStatusCode::Copied => colors::GIT_STATUS_COPIED,
        GitStatusCode::Unmerged => colors::GIT_STATUS_UNMERGED,
        GitStatusCode::Untracked => colors::GIT_STATUS_UNTRACKED,
    }
}
