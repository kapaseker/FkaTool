use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Element, Length};

use crate::app::StartupState;
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::list_item::{delete_confirm_buttons, list_item};
use crate::widget::overlay_sheet::overlay_sheet;
use crate::widget::title_bar::title_bar;

/// 启动器管理页，支持可执行程序的增删改与快速启动。
pub struct StartupPage;

impl StartupPage {
    /// 构建启动页视图，支持启动器的增删改与启动操作。
    ///
    /// 入参：
    /// - `state`: 启动页状态数据。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: 启动页对应的 UI 节点。
    pub fn view(state: &StartupState) -> Element<'_, Message> {
        let edit_action = {
            let mut opt = IconButtonOption::new(image::ICON_SETTING);
            opt.on_press(Message::StartupToggleEditMode);
            opt.tip(strings::TOOLTIP_EDIT_MODE);
            icon_button(opt)
        };
        let add_action = {
            let mut opt = IconButtonOption::new(image::ICON_ADD);
            opt.on_press(Message::StartupStartCreate);
            icon_button(opt)
        };
        let header = title_bar(
            strings::STARTUP_PAGE,
            Message::NavigateToHome,
            [edit_action, add_action],
        );

        let mut launchers_column = column![].spacing(dimens::SPACING_SMALL);

        for launcher in &state.launchers {
            let id = launcher.id;
            let path = launcher.path.clone();

            let mut actions: Vec<Element<'_, Message>> = Vec::new();
            if state.deleting_id == Some(id) {
                let [confirm, cancel] = delete_confirm_buttons(
                    Message::StartupDeleteLauncher(id),
                    Message::StartupCancelDelete,
                );
                actions.push(confirm);
                actions.push(cancel);
            } else if state.edit_mode {
                actions.push(
                    button(strings::EDIT)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::StartupEditLauncher(id))
                        .into(),
                );
                actions.push(
                    button(strings::DELETE)
                        .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                        .on_press(Message::StartupConfirmDelete(id))
                        .into(),
                );
            }

            let item = list_item(
                &launcher.name,
                &launcher.path,
                actions,
                Some(Message::StartupLaunchProgram(path)),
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
            text_input(strings::LAUNCHER_NAME_PLACEHOLDER, &state.input_name)
                .on_input(Message::StartupNameInputChanged)
                .padding(dimens::PADDING_SMALL),
            row![
                text_input(strings::LAUNCHER_PATH_PLACEHOLDER, &state.input_path)
                    .on_input(Message::StartupPathInputChanged)
                    .padding(dimens::PADDING_SMALL)
                    .width(Length::Fill),
                button(strings::SELECT_FILE)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(Message::StartupPickFile),
            ]
            .spacing(dimens::SPACING_MEDIUM),
            row![
                button(strings::SAVE)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(Message::StartupSaveLauncher),
                button(strings::CANCEL)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(Message::StartupCancelEdit),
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
