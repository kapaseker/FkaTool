use iced::widget::{column, container, progress_bar, row, scrollable, space, stack, text};
use iced::{Element, Length};

use crate::app::DiskState;
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::widget::icon_button::{icon_button, IconButtonOption};

pub struct DiskPage;

impl DiskPage {
    pub fn view(state: &DiskState) -> Element<'_, Message> {
        let mut refresh_option = IconButtonOption::new(image::ICON_REFRESH);
        refresh_option
            .tip(strings::TOOLTIP_REFRESH)
            .on_press(Message::DeviceLoadDiskInfo);
        let refresh_button = icon_button(refresh_option);

        let header = row![
            {
                let mut opt = IconButtonOption::new(image::ICON_BACK);
                opt.on_press(Message::NavigateToDevice);
                icon_button(opt)
            },
            text(strings::DISK_INFO_TITLE).size(dimens::TEXT_SIZE_TITLE),
            space::horizontal(),
            refresh_button,
        ]
        .spacing(dimens::SPACING_MEDIUM)
        .align_y(iced::Alignment::Center);

        let mut content = column![].spacing(dimens::SPACING_SMALL);

        if state.loading {
            content = content.push(text(strings::LOADING_DISK_INFO));
        } else if let Some(status) = &state.status_message {
            content = content.push(text(status));
        } else if state.disks.is_empty() {
            content = content.push(text(strings::NO_DISK_INFO));
        } else {
            let header_row = row![
                text(strings::DISK_FILESYSTEM)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .width(Length::FillPortion(3)),
                text(strings::DISK_SIZE)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .width(Length::FillPortion(1)),
                text(strings::DISK_USED)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .width(Length::FillPortion(1)),
                text(strings::DISK_AVAILABLE)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .width(Length::FillPortion(1)),
                text(strings::DISK_USE_PERCENT)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .width(Length::FillPortion(2)),
                text(strings::DISK_MOUNTED_ON)
                    .size(dimens::TEXT_SIZE_DEFAULT)
                    .width(Length::FillPortion(2)),
            ]
            .spacing(dimens::SPACING_MEDIUM);
            content = content.push(header_row);

            for disk in &state.disks {
                let percent = disk
                    .use_percent
                    .trim_end_matches('%')
                    .parse::<f32>()
                    .unwrap_or(0.0);

                let usage_cell = container(stack![
                    progress_bar(0.0..=100.0, percent)
                        .girth(dimens::DISK_PROGRESS_BAR_HEIGHT),
                    text(&disk.use_percent)
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .center()
                        .width(Length::Fill)
                        .height(dimens::DISK_PROGRESS_BAR_HEIGHT),
                ])
                .width(Length::FillPortion(2));

                let data_row = row![
                    text(&disk.filesystem)
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .width(Length::FillPortion(3)),
                    text(&disk.size)
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .width(Length::FillPortion(1)),
                    text(&disk.used)
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .width(Length::FillPortion(1)),
                    text(&disk.available)
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .width(Length::FillPortion(1)),
                    usage_cell,
                    text(&disk.mounted_on)
                        .size(dimens::TEXT_SIZE_DEFAULT)
                        .width(Length::FillPortion(2)),
                ]
                .spacing(dimens::SPACING_MEDIUM);
                content = content.push(data_row);
            }
        }

        column![
            header,
            scrollable(content).height(Length::Fill),
        ]
        .spacing(dimens::SPACING_MEDIUM)
        .padding(dimens::PADDING_LARGE)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}
