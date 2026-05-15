use iced::Task;
use iced::widget::{button, column, container, progress_bar, row, scrollable, stack, svg, text};
use iced::{Border, Element, Length, Theme};
use std::collections::HashSet;
use std::sync::Arc;

use crate::app::ViewModel;
use crate::db::Db;
use crate::platform::{RuntimeInfo, fetch_runtime_info, fetch_package_list, kill_process};
use crate::resource::{dimens, image, strings};
use crate::util::sort::SortDirection;
use crate::widget::gray_button::button_style_gray_bg;
use crate::widget::search_input::search_input;
use crate::widget::sort_header::sort_header;
use crate::widget::title_bar::title_bar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Pid,
    User,
    Cpu,
    Mem,
    Time,
    Args,
}

impl SortColumn {
    pub fn to_key(&self) -> &'static str {
        match self {
            Self::Pid => "pid",
            Self::User => "user",
            Self::Cpu => "cpu",
            Self::Mem => "mem",
            Self::Time => "time",
            Self::Args => "args",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "pid" => Some(Self::Pid),
            "user" => Some(Self::User),
            "cpu" => Some(Self::Cpu),
            "mem" => Some(Self::Mem),
            "time" => Some(Self::Time),
            "args" => Some(Self::Args),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct RuntimeState {
    pub device_serial: String,
    pub info: Option<RuntimeInfo>,
    pub loading: bool,
    pub status_message: Option<String>,
    pub refresh_interval: f64,
    pub proc_search_query: String,
    pub sort_column: SortColumn,
    pub sort_direction: SortDirection,
    pub packages: HashSet<String>,
    pub packages_loading: bool,
    pub kill_result: Option<Result<String, String>>,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self {
            device_serial: String::new(),
            info: None,
            loading: false,
            status_message: None,
            refresh_interval: 1.0,
            proc_search_query: String::new(),
            sort_column: SortColumn::Pid,
            sort_direction: SortDirection::Asc,
            packages: HashSet::new(),
            packages_loading: false,
            kill_result: None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum RuntimeMessage {
    Init { serial: String },
    RefreshTick,
    InfoLoaded(Result<RuntimeInfo, String>),
    IntervalChanged(f64),
    SearchChanged(String),
    SearchClear,
    SortChanged(SortColumn),
    PackagesLoaded(Result<HashSet<String>, String>),
    KillProcess(String),
    KillResult(Result<String, String>),
    GoToHome,
    GoToDevice,
}

impl ViewModel<RuntimeMessage> for RuntimeState {
    fn update(&mut self, msg: RuntimeMessage, db: &Arc<Db>) -> Task<RuntimeMessage> {
        match msg {
            RuntimeMessage::Init { serial } => {
                self.device_serial = serial.clone();
                self.info = None;
                self.loading = true;
                self.status_message = Some(strings::LOADING_RUNTIME_INFO.to_string());
                self.proc_search_query.clear();
                self.packages.clear();
                self.packages_loading = true;
                self.kill_result = None;

                if let Ok(Some(val)) = db.get_setting("runtime_refresh_interval")
                    && let Ok(interval) = val.parse::<f64>() {
                        self.refresh_interval = interval;
                    }

                if let Ok(Some(val)) = db.get_setting("runtime_proc_sort") {
                    let mut parts = val.splitn(2, ':');
                    let col = parts.next().unwrap_or("pid");
                    let dir = parts.next().unwrap_or("asc");
                    self.sort_column = SortColumn::from_key(col).unwrap_or(SortColumn::Pid);
                    self.sort_direction = SortDirection::from_key(dir).unwrap_or(SortDirection::Asc);
                } else {
                    self.sort_column = SortColumn::Pid;
                    self.sort_direction = SortDirection::Asc;
                }

                let serial_clone = serial.clone();
                Task::batch(vec![
                    Task::perform(
                        async move { fetch_runtime_info(&serial).map_err(|e| e.to_string()) },
                        RuntimeMessage::InfoLoaded,
                    ),
                    Task::perform(
                        async move { fetch_package_list(&serial_clone).map_err(|e| e.to_string()) },
                        RuntimeMessage::PackagesLoaded,
                    ),
                ])
            }
            RuntimeMessage::RefreshTick => {
                let serial = self.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                Task::perform(
                    async move { fetch_runtime_info(&serial).map_err(|e| e.to_string()) },
                    RuntimeMessage::InfoLoaded,
                )
            }
            RuntimeMessage::InfoLoaded(result) => {
                self.loading = false;
                match result {
                    Ok(info) => {
                        self.info = Some(info);
                        self.status_message = None;
                    }
                    Err(err) => {
                        self.info = None;
                        self.status_message = Some(err);
                    }
                }
                Task::none()
            }
            RuntimeMessage::IntervalChanged(interval) => {
                self.refresh_interval = interval;
                let _ = db.set_setting("runtime_refresh_interval", &interval.to_string());
                Task::none()
            }
            RuntimeMessage::SearchChanged(query) => {
                self.proc_search_query = query;
                Task::none()
            }
            RuntimeMessage::SearchClear => {
                self.proc_search_query.clear();
                Task::none()
            }
            RuntimeMessage::SortChanged(column) => {
                if self.sort_column == column {
                    self.sort_direction = self.sort_direction.toggle();
                } else {
                    self.sort_column = column;
                    self.sort_direction = SortDirection::Asc;
                }
                let key = format!("{}:{}", column.to_key(), self.sort_direction.to_key());
                let _ = db.set_setting("runtime_proc_sort", &key);
                Task::none()
            }
            RuntimeMessage::PackagesLoaded(result) => {
                self.packages_loading = false;
                match result {
                    Ok(packages) => {
                        self.packages = packages;
                    }
                    Err(_) => {
                        self.packages.clear();
                    }
                }
                Task::none()
            }
            RuntimeMessage::KillProcess(package_name) => {
                let serial = self.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                Task::perform(
                    async move {
                        kill_process(&serial, &package_name)
                            .map(|_| package_name)
                            .map_err(|e| e.to_string())
                    },
                    RuntimeMessage::KillResult,
                )
            }
            RuntimeMessage::KillResult(result) => {
                self.kill_result = Some(result);
                Task::none()
            }
            RuntimeMessage::GoToHome | RuntimeMessage::GoToDevice => Task::none(),
        }
    }
}

pub struct RuntimePage;

impl RuntimePage {
    pub fn view(state: &RuntimeState) -> Element<'_, RuntimeMessage> {
        let header = title_bar(
            strings::RUNTIME_INFO_TITLE,
            RuntimeMessage::GoToDevice,
            [
                interval_button(0.5, state.refresh_interval),
                interval_button(1.0, state.refresh_interval),
                interval_button(3.0, state.refresh_interval),
            ],
        );

        let mut content = column![].spacing(dimens::SPACING_LARGE);
        let mut search_el: Option<Element<'_, RuntimeMessage>> = None;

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
                        .size(dimens::TEXT_SIZE_DEFAULT)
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
                .size(dimens::TEXT_SIZE_DESC),
            ]
            .spacing(dimens::SPACING_SMALL);

            content = content.push(cpu_section);

            if info.mem_total_kb > 0 {
                let mem_usage =
                    (info.mem_used_kb as f64 / info.mem_total_kb as f64 * 100.0).clamp(0.0, 100.0) as f32;
                let mem_free =
                    (info.mem_free_kb as f64 / info.mem_total_kb as f64 * 100.0).clamp(0.0, 100.0);
                let mem_percent_text = format!("{:.1}%", mem_usage);

                let mem_section = column![
                    text(strings::MEM_USAGE_TITLE).size(dimens::RUNTIME_SECTION_TITLE_SIZE),
                    container(stack![
                        progress_bar(0.0..=100.0, mem_usage)
                            .girth(dimens::RUNTIME_PROGRESS_BAR_HEIGHT),
                        text(mem_percent_text)
                            .size(dimens::TEXT_SIZE_DEFAULT)
                            .center()
                            .width(Length::Fill)
                            .height(dimens::RUNTIME_PROGRESS_BAR_HEIGHT),
                    ])
                    .width(Length::Fill),
                    text(format!(
                        "{}: {:.1}% / {}: {:.1}%",
                        strings::MEM_USED_LABEL,
                        mem_usage,
                        strings::MEM_FREE_LABEL,
                        mem_free,
                    ))
                    .size(dimens::TEXT_SIZE_DESC),
                ]
                .spacing(dimens::SPACING_SMALL);

                content = content.push(mem_section);
            }

            if !info.processes.is_empty() {
                let query = state.proc_search_query.to_lowercase();

                search_el = Some(search_input(
                    strings::PROCESS_SEARCH_PLACEHOLDER,
                    &state.proc_search_query,
                    RuntimeMessage::SearchChanged,
                    RuntimeMessage::SearchClear,
                ));

                content = content.push(
                    text(strings::PROCESS_LIST_TITLE).size(dimens::RUNTIME_SECTION_TITLE_SIZE),
                );

                if let Some(result) = &state.kill_result {
                    let msg = match result {
                        Ok(pkg) => strings::KILL_PROCESS_SUCCESS.replace("{}", pkg),
                        Err(err) => strings::KILL_PROCESS_FAILED.replace("{}", err),
                    };
                    content = content.push(text(msg).size(dimens::TEXT_SIZE_DESC));
                }

                let proc_header = row![
                    sort_header(strings::PROCESS_TABLE_HEADER_PID, state.sort_column == SortColumn::Pid, state.sort_direction, Length::FillPortion(1), RuntimeMessage::SortChanged(SortColumn::Pid)),
                    sort_header(strings::PROCESS_TABLE_HEADER_USER, state.sort_column == SortColumn::User, state.sort_direction, Length::FillPortion(1), RuntimeMessage::SortChanged(SortColumn::User)),
                    sort_header(strings::PROCESS_TABLE_HEADER_CPU, state.sort_column == SortColumn::Cpu, state.sort_direction, Length::FillPortion(2), RuntimeMessage::SortChanged(SortColumn::Cpu)),
                    sort_header(strings::PROCESS_TABLE_HEADER_MEM, state.sort_column == SortColumn::Mem, state.sort_direction, Length::FillPortion(2), RuntimeMessage::SortChanged(SortColumn::Mem)),
                    sort_header(strings::PROCESS_TABLE_HEADER_TIME, state.sort_column == SortColumn::Time, state.sort_direction, Length::FillPortion(1), RuntimeMessage::SortChanged(SortColumn::Time)),
                    sort_header(strings::PROCESS_TABLE_HEADER_ARGS, state.sort_column == SortColumn::Args, state.sort_direction, Length::FillPortion(4), RuntimeMessage::SortChanged(SortColumn::Args)),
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
                            .size(dimens::TEXT_SIZE_DESC)
                            .center()
                            .width(Length::Fill)
                            .height(dimens::RUNTIME_PROC_PROGRESS_HEIGHT),
                    ])
                    .width(Length::FillPortion(2));

                    let mem_cell = container(stack![
                        progress_bar(0.0..=100.0, mem_val)
                            .girth(dimens::RUNTIME_PROC_PROGRESS_HEIGHT),
                        text(format!("{:.1}", proc.mem_percent))
                            .size(dimens::TEXT_SIZE_DESC)
                            .center()
                            .width(Length::Fill)
                            .height(dimens::RUNTIME_PROC_PROGRESS_HEIGHT),
                    ])
                    .width(Length::FillPortion(2));

                    let can_kill = !state.packages_loading && state.packages.contains(&proc.args);

                    let args_cell: Element<'_, RuntimeMessage> = if can_kill {
                        let handle = svg::Handle::from_memory(image::ICON_CLOSE.to_vec());
                        let kill_icon = svg::Svg::new(handle)
                            .width(dimens::KILL_ICON_SIZE)
                            .height(dimens::KILL_ICON_SIZE)
                            .style(|theme: &Theme, _status| svg::Style {
                                color: Some(theme.palette().text),
                            });
                        let kill_btn: Element<'_, RuntimeMessage> = button(kill_icon)
                            .padding(2)
                            .on_press(RuntimeMessage::KillProcess(proc.args.clone()))
                            .style(|_theme: &Theme, status| button_style_gray_bg(status, dimens::RADIUS_MINI, false))
                            .into();
                        row![
                            text(&proc.args)
                                .size(dimens::TEXT_SIZE_DESC),
                            kill_btn,
                        ]
                        .spacing(2)
                        .width(Length::FillPortion(4))
                        .align_y(iced::Alignment::Center)
                        .into()
                    } else {
                        text(&proc.args)
                            .size(dimens::TEXT_SIZE_DESC)
                            .width(Length::FillPortion(4))
                            .into()
                    };

                    let proc_row = row![
                        text(&proc.pid)
                            .size(dimens::TEXT_SIZE_DESC)
                            .width(Length::FillPortion(1)),
                        text(&proc.user)
                            .size(dimens::TEXT_SIZE_DESC)
                            .width(Length::FillPortion(1)),
                        cpu_cell,
                        mem_cell,
                        text(&proc.time)
                            .size(dimens::TEXT_SIZE_DESC)
                            .width(Length::FillPortion(1)),
                        args_cell,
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

fn interval_button<'a>(value: f64, current: f64) -> Element<'a, RuntimeMessage> {
    let label = if value == 0.5 {
        "0.5"
    } else if value == 1.0 {
        "1"
    } else {
        "3"
    };

    let is_selected = (current - value).abs() < f64::EPSILON;

    let btn = button(text(label).size(dimens::TEXT_SIZE_DEFAULT))
        .padding([
            dimens::BUTTON_PADDING_VERTICAL,
            dimens::BUTTON_PADDING_HORIZONTAL_SMALL,
        ])
        .style(move |theme: &Theme, _status| {
            if is_selected {
                button::Style {
                    background: Some(theme.palette().primary.into()),
                    border: Border {
                        radius: dimens::RADIUS_MINI.into(),
                        ..Border::default()
                    },
                    text_color: theme.palette().text,
                    ..button::Style::default()
                }
            } else {
                 button::Style {
                    text_color: theme.palette().text,
                    ..button::Style::default()
                }
            }
        });

    if is_selected {
        btn.into()
    } else {
        btn.on_press(RuntimeMessage::IntervalChanged(value)).into()
    }
}