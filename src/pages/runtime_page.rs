use iced::widget::{button, column, container, progress_bar, row, scrollable, space, stack, svg, text};
use iced::{Alignment, Border, Element, Length, Theme};

use crate::app::{RuntimeState, SortColumn, SortDirection};
use crate::message::Message;
use crate::resource::dimens::{CLEAR_BTN_PADDING, RUNTIME_HEADER_PADDING};
use crate::resource::{dimens, image, strings};
use crate::widget::gray_button::button_style_gray_bg;
use crate::widget::search_input::search_input;
use crate::widget::title_bar::title_bar;

pub struct RuntimePage;

impl RuntimePage {
    pub fn view(state: &RuntimeState) -> Element<'_, Message> {
        let header = title_bar(
            strings::RUNTIME_INFO_TITLE,
            Message::NavigateToDevice,
            [
                interval_button(0.5, state.refresh_interval),
                interval_button(1.0, state.refresh_interval),
                interval_button(3.0, state.refresh_interval),
            ],
        );

        let mut content = column![].spacing(dimens::SPACING_LARGE);
        let mut search_el: Option<Element<'_, Message>> = None;

        if state.loading && state.info.is_none() {
            content = content.push(text(strings::LOADING_RUNTIME_INFO));
        } else if let Some(status) = &state.status_message {
            content = content.push(text(status));
        } else if let Some(info) = &state.info {
            let cpu_usage = (info.cpu_user + info.cpu_system).clamp(0.0, 100.0);
            let cpu_percent_text = format!("{:.1}%", cpu_usage);

            let cpu_section = column![
                text(strings::CPU_USAGE_TITLE).size(dimens::RUNTIME_SECTION_TITLE_SIZE),
                container(stack![
                    progress_bar(0.0..=100.0, cpu_usage)
                        .girth(dimens::RUNTIME_PROGRESS_BAR_HEIGHT),
                    text(cpu_percent_text)
                        .size(dimens::RUNTIME_CELL_TEXT_SIZE)
                        .center()
                        .width(Length::Fill)
                        .height(dimens::RUNTIME_PROGRESS_BAR_HEIGHT),
                ])
                .width(Length::Fill),
                text(format!(
                    "{}: {:.1}% / {}: {:.1}% / {}: {:.1}%",
                    strings::CPU_USER_LABEL,
                    info.cpu_user,
                    strings::CPU_SYSTEM_LABEL,
                    info.cpu_system,
                    strings::CPU_IDLE_LABEL,
                    info.cpu_idle,
                ))
                .size(dimens::RUNTIME_DETAIL_TEXT_SIZE),
            ]
            .spacing(dimens::SPACING_SMALL);

            content = content.push(cpu_section);

            if info.mem_total_kb > 0 {
                let mem_usage =
                    (info.mem_used_kb as f64 / info.mem_total_kb as f64 * 100.0).clamp(0.0, 100.0) as f32;
                let mem_percent_text = format!("{:.1}%", mem_usage);

                let mem_section = column![
                    text(strings::MEM_USAGE_TITLE).size(dimens::RUNTIME_SECTION_TITLE_SIZE),
                    container(stack![
                        progress_bar(0.0..=100.0, mem_usage)
                            .girth(dimens::RUNTIME_PROGRESS_BAR_HEIGHT),
                        text(mem_percent_text)
                            .size(dimens::RUNTIME_CELL_TEXT_SIZE)
                            .center()
                            .width(Length::Fill)
                            .height(dimens::RUNTIME_PROGRESS_BAR_HEIGHT),
                    ])
                    .width(Length::Fill),
                    text(format!(
                        "{}: {:.1}MB / {}: {:.1}MB",
                        strings::MEM_USED_LABEL,
                        info.mem_used_kb as f64 / 1024.0,
                        strings::MEM_TOTAL_LABEL,
                        info.mem_total_kb as f64 / 1024.0,
                    ))
                    .size(dimens::RUNTIME_DETAIL_TEXT_SIZE),
                ]
                .spacing(dimens::SPACING_SMALL);

                content = content.push(mem_section);
            }

            if !info.processes.is_empty() {
                let query = state.proc_search_query.to_lowercase();

                search_el = Some(search_input(
                    strings::PROCESS_SEARCH_PLACEHOLDER,
                    &state.proc_search_query,
                    |s| Message::RuntimeSearchChanged(s),
                    Message::RuntimeSearchClear,
                ));

                content = content.push(
                    text(strings::PROCESS_LIST_TITLE).size(dimens::RUNTIME_SECTION_TITLE_SIZE),
                );

                let proc_header = row![
                    sort_header(strings::PROCESS_TABLE_HEADER_PID, SortColumn::Pid, state, Length::FillPortion(1)),
                    sort_header(strings::PROCESS_TABLE_HEADER_USER, SortColumn::User, state, Length::FillPortion(1)),
                    sort_header(strings::PROCESS_TABLE_HEADER_CPU, SortColumn::Cpu, state, Length::FillPortion(2)),
                    sort_header(strings::PROCESS_TABLE_HEADER_MEM, SortColumn::Mem, state, Length::FillPortion(2)),
                    sort_header(strings::PROCESS_TABLE_HEADER_TIME, SortColumn::Time, state, Length::FillPortion(1)),
                    sort_header(strings::PROCESS_TABLE_HEADER_ARGS, SortColumn::Args, state, Length::FillPortion(4)),
                ]
                .spacing(dimens::SPACING_MEDIUM);
                content = content.push(proc_header);

                let mut filtered: Vec<_> = info
                    .processes
                    .iter()
                    .filter(|p| {
                        query.is_empty()
                            || p.pid.to_lowercase().contains(&query)
                            || p.args.to_lowercase().contains(&query)
                    })
                    .collect();

                filtered.sort_by(|a, b| {
                    use std::cmp::Ordering;
                    let ord = match state.sort_column {
                        SortColumn::Pid => {
                            let pa = a.pid.parse::<i32>().unwrap_or(0);
                            let pb = b.pid.parse::<i32>().unwrap_or(0);
                            pa.cmp(&pb)
                        }
                        SortColumn::User => a.user.cmp(&b.user),
                        SortColumn::Cpu => a.cpu_percent.partial_cmp(&b.cpu_percent).unwrap_or(Ordering::Equal),
                        SortColumn::Mem => a.mem_percent.partial_cmp(&b.mem_percent).unwrap_or(Ordering::Equal),
                        SortColumn::Time => a.time.cmp(&b.time),
                        SortColumn::Args => a.args.cmp(&b.args),
                    };
                    match state.sort_direction {
                        SortDirection::Asc => ord,
                        SortDirection::Desc => ord.reverse(),
                    }
                });

                for proc in &filtered {
                    let cpu_val = proc.cpu_percent.clamp(0.0, 100.0);
                    let mem_val = proc.mem_percent.clamp(0.0, 100.0);

                    let cpu_cell = container(stack![
                        progress_bar(0.0..=100.0, cpu_val)
                            .girth(dimens::RUNTIME_PROC_PROGRESS_HEIGHT),
                        text(format!("{:.1}", proc.cpu_percent))
                            .size(dimens::RUNTIME_PROC_CELL_TEXT_SIZE)
                            .center()
                            .width(Length::Fill)
                            .height(dimens::RUNTIME_PROC_PROGRESS_HEIGHT),
                    ])
                    .width(Length::FillPortion(2));

                    let mem_cell = container(stack![
                        progress_bar(0.0..=100.0, mem_val)
                            .girth(dimens::RUNTIME_PROC_PROGRESS_HEIGHT),
                        text(format!("{:.1}", proc.mem_percent))
                            .size(dimens::RUNTIME_PROC_CELL_TEXT_SIZE)
                            .center()
                            .width(Length::Fill)
                            .height(dimens::RUNTIME_PROC_PROGRESS_HEIGHT),
                    ])
                    .width(Length::FillPortion(2));

                    let proc_row = row![
                        text(&proc.pid)
                            .size(dimens::RUNTIME_PROC_CELL_TEXT_SIZE)
                            .width(Length::FillPortion(1)),
                        text(&proc.user)
                            .size(dimens::RUNTIME_PROC_CELL_TEXT_SIZE)
                            .width(Length::FillPortion(1)),
                        cpu_cell,
                        mem_cell,
                        text(&proc.time)
                            .size(dimens::RUNTIME_PROC_CELL_TEXT_SIZE)
                            .width(Length::FillPortion(1)),
                        text(&proc.args)
                            .size(dimens::RUNTIME_PROC_CELL_TEXT_SIZE)
                            .width(Length::FillPortion(4)),
                    ]
                    .spacing(dimens::SPACING_MEDIUM);
                    content = content.push(proc_row);
                }
            }
        } else {
            content = content.push(text(strings::NO_RUNTIME_INFO));
        }

        let mut layout = column![header].spacing(dimens::SPACING_MEDIUM);
        if let Some(si) = search_el {
            layout = layout.push(si);
        }
        layout
            .push(scrollable(content).height(Length::Fill))
            .padding(dimens::PADDING_LARGE)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn interval_button<'a>(value: f64, current: f64) -> Element<'a, Message> {
    let label = if value == 0.5 {
        "0.5"
    } else if value == 1.0 {
        "1"
    } else {
        "3"
    };

    let is_selected = (current - value).abs() < f64::EPSILON;

    let btn = button(text(label).size(dimens::RUNTIME_CELL_TEXT_SIZE))
        .padding([
            dimens::BUTTON_PADDING_VERTICAL,
            dimens::BUTTON_PADDING_HORIZONTAL_SMALL,
        ])
        .style(move |_theme: &Theme, _status| {
            if is_selected {
                button::Style {
                    background: Some(iced::Background::Color(iced::Color::from_rgb(
                        0.3, 0.5, 0.8,
                    ))),
                    text_color: iced::Color::WHITE,
                    ..button::Style::default()
                }
            } else {
                button::Style::default()
            }
        });

    if is_selected {
        btn.into()
    } else {
        btn.on_press(Message::RuntimeIntervalChanged(value)).into()
    }
}

fn sort_header<'a>(
    label: &'a str,
    column: SortColumn,
    state: &'a RuntimeState,
    width: Length,
) -> Element<'a, Message> {
    let is_active = state.sort_column == column;

    let icon: Element<'a, Message> = if is_active {
        let icon_path = match state.sort_direction {
            SortDirection::Asc => image::ICON_SORT_UP,
            SortDirection::Desc => image::ICON_SORT_DOWN,
        };
        svg::Svg::from_path(icon_path)
            .width(dimens::RUNTIME_SORT_ICON_SIZE)
            .height(dimens::RUNTIME_SORT_ICON_SIZE)
            .style(|theme: &Theme, _status| svg::Style {
                color: Some(theme.palette().text),
            })
            .into()
    } else {
        space().width(dimens::RUNTIME_SORT_ICON_SIZE).height(dimens::RUNTIME_SORT_ICON_SIZE).into()
    };

    button(
        row![text(label).size(dimens::RUNTIME_PROC_HEADER_SIZE), icon]
            .align_y(Alignment::Center)
            .spacing(2),
    )
    .padding(RUNTIME_HEADER_PADDING)
    .width(width)
    .style(move |theme: &Theme, status: button::Status| {
        if is_active {
            let mut style = button_style_gray_bg(status, CLEAR_BTN_PADDING);
            style.text_color = theme.palette().text;
            style
        } else {
            button::Style {
                text_color: theme.palette().text,
                border: Border {
                    radius: CLEAR_BTN_PADDING.into(),
                    ..Border::default()
                },
                ..button::Style::default()
            }
        }
    })
    .on_press(Message::RuntimeSortChanged(column))
    .into()
}
