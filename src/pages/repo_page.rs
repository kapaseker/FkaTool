use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Element, Length};

use crate::app::RepoState;
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::list_item::{delete_confirm_buttons, list_item};
use crate::widget::overlay_sheet::overlay_sheet;
use crate::widget::title_bar::title_bar;

/// Repo 管理页，支持 Git 仓库目录的增删改与快速访问。
pub struct RepoPage;

impl RepoPage {
    /// 构建 Repo 管理页视图，支持 Repo 的增删改操作。
    ///
    /// 入参：
    /// - `state`: Repo 页状态数据。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: Repo 页对应的 UI 节点。
    pub fn view(state: &RepoState) -> Element<'_, Message> {
        let edit_action = {
            let mut opt = IconButtonOption::new(image::ICON_SETTING);
            opt.on_press(Message::RepoToggleEditMode);
            opt.tip(strings::TOOLTIP_EDIT_MODE);
            icon_button(opt)
        };
        let add_action = {
            let mut opt = IconButtonOption::new(image::ICON_ADD);
            opt.on_press(Message::RepoStartCreate);
            icon_button(opt)
        };
        let header = title_bar(
            strings::REPO_PAGE,
            Message::NavigateToHome,
            [edit_action, add_action],
        );

        let mut repos_column = column![].spacing(dimens::SPACING_SMALL);

        for repo in &state.repos {
            let id = repo.id;
            let path = repo.path.clone();

            let mut actions: Vec<Element<'_, Message>> = Vec::new();
            if state.deleting_id == Some(id) {
                let [confirm, cancel] = delete_confirm_buttons(
                    Message::RepoDeleteRepo(id),
                    Message::RepoCancelDelete,
                );
                actions.push(confirm);
                actions.push(cancel);
            } else if state.edit_mode {
                actions.push(
                    button(strings::EDIT)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::RepoEditRepo(id))
                        .into(),
                );
                actions.push(
                    button(strings::DELETE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::RepoConfirmDelete(id))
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
                    Some(Message::NavigateToRepoDetail { id, name: repo.name.clone(), path })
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
                text_input(strings::REPO_NAME_PLACEHOLDER, &state.input_name)
                    .on_input(Message::RepoNameInputChanged)
                    .padding(dimens::PADDING_SMALL),
                row![
                    text_input(strings::REPO_PATH_PLACEHOLDER, &state.input_path)
                        .on_input(Message::RepoPathInputChanged)
                        .padding(dimens::PADDING_SMALL)
                        .width(Length::Fill),
                    button(strings::SELECT_FOLDER)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::RepoPickFolder),
                ]
                .spacing(dimens::SPACING_MEDIUM),
                row![
                    button(strings::SAVE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::RepoSaveRepo),
                    button(strings::CANCEL)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::RepoCancelEdit),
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
