use std::sync::Arc;
use iced::widget::{column, row, scrollable, text};
use iced::{Element, Length, Task};
use tokio::sync::Semaphore;

use crate::app::ViewModel;
use crate::db::Db;
use crate::platform::{fetch_single_project_branch, parse_repo_manifest, RepoProject, BRANCH_FETCH_CONCURRENCY};
use crate::resource::{colors, dimens, strings};
use crate::widget::title_bar::title_bar;

#[derive(Debug, Clone)]
pub enum RepoDetailMessage {
    Init { id: i64, name: String, path: String },
    ManifestLoaded(Result<Vec<RepoProject>, String>),
    BranchLoaded(usize, Option<String>, Option<String>),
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
                                        let (local, remote) = tokio::task::spawn_blocking(move || {
                                            fetch_single_project_branch(&rp, &path)
                                        }).await.unwrap();
                                        (i, local, remote)
                                    },
                                    |(i, local, remote)| RepoDetailMessage::BranchLoaded(i, local, remote),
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
            RepoDetailMessage::BranchLoaded(idx, local, remote) => {
                if !self.scanning_branches {
                    return Task::none();
                }
                if let Some(project) = self.projects.get_mut(idx) {
                    project.local_branch = local;
                    project.actual_remote_branch = remote;
                }
                self.branch_tasks_remaining = self.branch_tasks_remaining.saturating_sub(1);
                if self.branch_tasks_remaining == 0 {
                    self.scanning_branches = false;
                }
                Task::none()
            }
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

                content_column = content_column.push(
                    column![
                        text(&project.path)
                            .size(dimens::TEXT_SIZE_TITLE)
                            .style(text::base),
                        branch_row,
                    ]
                    .spacing(dimens::SPACING_SMALL)
                    .padding(dimens::PADDING_SMALL),
                );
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
