use iced::widget::{button, column, container, row, scrollable, svg, text, text_input};
use iced::{Element, Length, Theme};

use crate::app::StartupState;
use crate::message::Message;
use crate::resource::dimens;
use crate::resource::strings;

/// 启动页视图构建器。
pub struct StartupPage;

const BACK_ICON_PATH: &str =
    concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icon/icon_back.svg");

impl StartupPage {
    /// 构建启动页视图，支持启动器的增删改与启动操作。
    ///
    /// 入参：
    /// - `state`: 启动页状态数据。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: 启动页对应的 UI 节点。
    pub fn view(state: &StartupState) -> Element<'_, Message> {
        let back_icon = svg::Svg::from_path(BACK_ICON_PATH)
            .width(dimens::ICON_SIZE)
            .height(dimens::ICON_SIZE)
            .style(|theme: &Theme, status| {
                let color = match status {
                    svg::Status::Hovered => {
                        theme.extended_palette().primary.strong.color
                    }
                    svg::Status::Idle => theme.palette().text,
                };

                svg::Style { color: Some(color) }
            });

        let header = row![
            button(back_icon)
                .padding(dimens::PADDING_SMALL)
                .on_press(Message::NavigateToHome),
            text(strings::STARTUP_PAGE).size(dimens::STARTUP_TITLE_TEXT_SIZE),
            container(text("")).width(Length::Fill),
            button(text("+"))
                .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                .on_press(Message::StartupStartCreate),
        ]
        .spacing(dimens::SPACING_XL)
        .align_y(iced::Alignment::Center);

        let mut launchers_column = column![].spacing(dimens::SPACING_LARGE);

        for launcher in &state.launchers {
            let id = launcher.id;
            let path = launcher.path.clone();
            let row_content = row![
                column![
                    text(&launcher.name).size(dimens::LAUNCHER_TITLE_TEXT_SIZE),
                    text(&launcher.path)
                        .size(dimens::LAUNCHER_SUBTITLE_TEXT_SIZE)
                        .style(text::secondary),
                ]
                .width(Length::Fill),
                button(strings::LAUNCH)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(Message::StartupLaunchProgram(path)),
                button(strings::EDIT)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(Message::StartupEditLauncher(id)),
                button(strings::DELETE)
                    .padding([dimens::BUTTON_PADDING_VERTICAL, dimens::BUTTON_PADDING_HORIZONTAL])
                    .on_press(Message::StartupDeleteLauncher(id)),
            ]
            .spacing(dimens::SPACING_MEDIUM)
            .align_y(iced::Alignment::Center);

            launchers_column =
                launchers_column.push(container(row_content).padding(dimens::PADDING_SMALL));
        }

        let form = column![
            text(if state.editing_id.is_some() {
                strings::EDIT_LAUNCHER
            } else {
                strings::ADD_LAUNCHER
            })
            .size(dimens::SECTION_TITLE_TEXT_SIZE),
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

        let mut content = column![
            header,
            scrollable(launchers_column).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_XL)
        .padding(dimens::PADDING_LARGE);

        if state.editor_open {
            content = content.push(container(form).style(container::bordered_box));
        }

        content.into()
    }
}
