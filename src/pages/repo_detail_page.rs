use std::fs::File;
use iced::widget::{column, row, scrollable, text};
use iced::{Element, Length};

use crate::app::RepoDetailState;
use crate::message::Message;
use crate::resource::{colors, dimens, strings};
use crate::widget::title_bar::title_bar;

pub struct RepoDetailPage;

impl RepoDetailPage {
    pub fn view(state: &RepoDetailState) -> Element<'_, Message> {
        let header = title_bar(
            &state.repo_name,
            Message::RepoDetailBack,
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
                        .style(|_theme| text::Style { color: Some(colors::WARNING), ..Default::default() })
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
