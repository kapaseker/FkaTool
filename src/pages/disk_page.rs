use iced::widget::{column, container, progress_bar, row, scrollable, stack, text};
use iced::{Element, Length};

use crate::app::{DiskSortColumn, DiskState};
use crate::message::Message;
use crate::resource::{dimens, image, strings};
use crate::util::sort::SortDirection;
use crate::widget::icon_button::{icon_button, IconButtonOption};
use crate::widget::sort_header::sort_header;
use crate::widget::title_bar::title_bar;

/// 磁盘信息页，展示设备各分区使用情况并支持排序。
pub struct DiskPage;

impl DiskPage {
    /// 构建磁盘信息页视图，包含表头排序与分区列表。
    ///
    /// 入参：
    /// - `state`: 磁盘页状态数据。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: 磁盘页对应的 UI 节点。
    pub fn view(state: &DiskState) -> Element<'_, Message> {
        let mut refresh_option = IconButtonOption::new(image::ICON_REFRESH);
        refresh_option
            .tip(strings::TOOLTIP_REFRESH)
            .on_press(Message::DeviceLoadDiskInfo);
        let refresh_button = icon_button(refresh_option);

        let header = title_bar(
            strings::DISK_INFO_TITLE,
            Message::NavigateToDevice,
            [refresh_button],
        );

        let mut content = column![].spacing(dimens::SPACING_SMALL);

        if state.loading {
            content = content.push(text(strings::LOADING_DISK_INFO));
        } else if let Some(status) = &state.status_message {
            content = content.push(text(status));
        } else if state.disks.is_empty() {
            content = content.push(text(strings::NO_DISK_INFO));
        } else {
            let header_row = row![
                sort_header(strings::DISK_FILESYSTEM, state.sort_column == DiskSortColumn::Filesystem, state.sort_direction, Length::FillPortion(3), Message::DiskSortChanged(DiskSortColumn::Filesystem)),
                sort_header(strings::DISK_SIZE, state.sort_column == DiskSortColumn::Size, state.sort_direction, Length::FillPortion(1), Message::DiskSortChanged(DiskSortColumn::Size)),
                sort_header(strings::DISK_USED, state.sort_column == DiskSortColumn::Used, state.sort_direction, Length::FillPortion(1), Message::DiskSortChanged(DiskSortColumn::Used)),
                sort_header(strings::DISK_AVAILABLE, state.sort_column == DiskSortColumn::Available, state.sort_direction, Length::FillPortion(1), Message::DiskSortChanged(DiskSortColumn::Available)),
                sort_header(strings::DISK_USE_PERCENT, state.sort_column == DiskSortColumn::UsePercent, state.sort_direction, Length::FillPortion(2), Message::DiskSortChanged(DiskSortColumn::UsePercent)),
                sort_header(strings::DISK_MOUNTED_ON, state.sort_column == DiskSortColumn::MountedOn, state.sort_direction, Length::FillPortion(2), Message::DiskSortChanged(DiskSortColumn::MountedOn)),
            ]
            .spacing(dimens::SPACING_MEDIUM);
            content = content.push(header_row);

            let mut disks: Vec<_> = state.disks.iter().collect();
            disks.sort_by(|a, b| {
                use std::cmp::Ordering;
                let ord = match state.sort_column {
                    DiskSortColumn::Filesystem => a.filesystem.cmp(&b.filesystem),
                    DiskSortColumn::Size => a.size.cmp(&b.size),
                    DiskSortColumn::Used => a.used.cmp(&b.used),
                    DiskSortColumn::Available => a.available.cmp(&b.available),
                    DiskSortColumn::UsePercent => {
                        let pa = a.use_percent.trim_end_matches('%').parse::<f32>().unwrap_or(0.0);
                        let pb = b.use_percent.trim_end_matches('%').parse::<f32>().unwrap_or(0.0);
                        pa.partial_cmp(&pb).unwrap_or(Ordering::Equal)
                    }
                    DiskSortColumn::MountedOn => a.mounted_on.cmp(&b.mounted_on),
                };
                match state.sort_direction {
                    SortDirection::Asc => ord,
                    SortDirection::Desc => ord.reverse(),
                }
            });

            for disk in &disks {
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
                ]);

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
                    usage_cell.width(Length::FillPortion(2)),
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
