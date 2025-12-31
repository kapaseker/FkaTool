use crate::alias::{iced_column, iced_row};
use crate::screen_message::ScreenMessage;
use crate::widget::back_button;
use chrono::{DateTime, Local, TimeZone, Utc};
use chrono_tz::Tz;
use iced::widget::{container, scrollable, text, text_input};

/// 日期时间格式化字符串（不含毫秒）
const DATETIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";
/// 日期时间格式化字符串（含毫秒）
const DATETIME_FORMAT_MILLIS: &str = "%Y-%m-%d %H:%M:%S%.3f";

/// 时间戳有效范围的最小值（1970-01-01 00:00:00 UTC）
const MIN_SECONDS: u64 = 0;
/// 时间戳有效范围的最大值（约 2100-01-01 00:00:00 UTC）
const MAX_SECONDS: u64 = 4_102_444_800;
/// 用于区分毫秒和秒时间戳的阈值
const MILLIS_THRESHOLD: u64 = 1_000_000_000_000;

/// 解析后的时间戳信息
struct ParsedTimestamp {
    /// UTC 时间
    datetime: DateTime<Utc>,
    /// 是否为毫秒时间戳
    is_millis: bool,
}

impl ParsedTimestamp {
    /// 尝试解析时间戳，返回 None 表示无效
    fn parse(timestamp: u64) -> Option<Self> {
        let (seconds, nanos, is_millis) = if timestamp > MILLIS_THRESHOLD {
            // 毫秒时间戳
            let seconds = timestamp / 1000;
            let nanos = ((timestamp % 1000) * 1_000_000) as u32;
            (seconds, nanos, true)
        } else {
            // 秒时间戳
            (timestamp, 0, false)
        };

        // 验证秒数是否在合法范围内
        if !(MIN_SECONDS..=MAX_SECONDS).contains(&seconds) {
            return None;
        }

        DateTime::from_timestamp(seconds as i64, nanos).map(|datetime| Self { datetime, is_millis })
    }

    /// 根据时间戳类型格式化时间
    fn format<T: TimeZone>(&self, dt: &DateTime<T>) -> String
    where
        T::Offset: std::fmt::Display,
    {
        if self.is_millis {
            format_datetime_millis(dt)
        } else {
            format_datetime(dt)
        }
    }
}

/// 格式化 DateTime 为字符串（不含毫秒）
fn format_datetime<T: TimeZone>(dt: &DateTime<T>) -> String
where
    T::Offset: std::fmt::Display,
{
    dt.format(DATETIME_FORMAT).to_string()
}

/// 格式化 DateTime 为字符串（含毫秒）
fn format_datetime_millis<T: TimeZone>(dt: &DateTime<T>) -> String
where
    T::Offset: std::fmt::Display,
{
    dt.format(DATETIME_FORMAT_MILLIS).to_string()
}

/// 将时区偏移秒数格式化为 UTC 偏移字符串（如 "UTC+8" 或 "UTC-5"）
fn format_utc_offset(offset_seconds: i32) -> String {
    let offset_hours = offset_seconds / 3600;
    if offset_hours >= 0 {
        format!("UTC+{}", offset_hours)
    } else {
        format!("UTC{}", offset_hours)
    }
}

/// 创建时区信息行的 UI 元素
/// - city: 城市名称
/// - offset_str: UTC 偏移字符串
/// - formatted_time: 格式化后的时间
/// - time_width: 时间列的宽度
fn timezone_row<'a, Message: 'a>(
    city: &str,
    offset_str: &str,
    formatted_time: &str,
    time_width: u32,
) -> iced::widget::Row<'a, Message> {
    iced_row![
        // 城市名（右对齐）
        container(text(city.to_string()).size(14))
            .width(90)
            .align_x(iced::alignment::Horizontal::Right),
        // 时区偏移（左对齐）
        container(text(offset_str.to_string()).size(14))
            .width(60)
            .align_x(iced::alignment::Horizontal::Right),
        // 格式化时间（左对齐）
        container(text(formatted_time.to_string()).size(14))
            .width(time_width)
            .align_x(iced::alignment::Horizontal::Left),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center)
}

// Representative cities and their timezones
const TIMEZONE_CITIES: &[(&str, &str)] = &[
    ("Los Angeles", "America/Los_Angeles"),
    ("New York", "America/New_York"),
    ("London", "Europe/London"),
    ("Paris", "Europe/Paris"),
    ("Moscow", "Europe/Moscow"),
    ("Dubai", "Asia/Dubai"),
    ("Singapore", "Asia/Singapore"),
    ("Tokyo", "Asia/Tokyo"),
    ("Sydney", "Australia/Sydney"),
];

#[derive(Debug, PartialEq, Clone)]
pub enum Message {
    InputChanged(String),
    Tick,
    Back,
}

impl ScreenMessage for Message {
    fn is_back(&self) -> bool {
        matches!(self, Message::Back)
    }
}

pub struct TimeFormat {
    time_input: String,
    time: u64,
    formatted_time: String,
    is_valid: bool, // 标记时间戳是否合法
    // Current time display
    current_timestamp: i64,
    current_formatted_time: String,
}

impl Default for TimeFormat {
    fn default() -> Self {
        let now = Utc::now();
        let local_now: DateTime<Local> = now.with_timezone(&Local);
        TimeFormat {
            time_input: "".to_string(),
            time: 0,
            formatted_time: "".to_string(),
            is_valid: false,
            current_timestamp: now.timestamp(),
            current_formatted_time: format_datetime(&local_now),
        }
    }
}

impl TimeFormat {
    pub fn view(&self) -> iced::Element<'_, Message> {
        let content = iced_column![
            back_button(Message::Back),
            self.current_time_display(),
            self.time_input(),
            self.formatted_time_display(),
            self.timezone_display(),
        ];

        scrollable(content).into()
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::InputChanged(time) => {
                self.time_input = time.clone();
                if let Ok(timestamp) = time.parse::<u64>() {
                    self.time = timestamp;
                    // 先验证时间戳是否合法
                    self.is_valid = self.is_valid_timestamp(timestamp);
                    if self.is_valid {
                        // 如果合法，格式化时间
                        self.formatted_time = self.format_timestamp(timestamp);
                    } else {
                        // 如果不合法，设置错误信息
                        self.formatted_time = "Invalid timestamp".to_string();
                    }
                } else {
                    self.time = 0;
                    self.formatted_time = "".to_string();
                    self.is_valid = false;
                }
            }
            Message::Tick => {
                let now = Utc::now();
                let local_now: DateTime<Local> = now.with_timezone(&Local);
                self.current_timestamp = now.timestamp();
                self.current_formatted_time = format_datetime(&local_now);
            }
            _ => {}
        }
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        iced::time::every(std::time::Duration::from_secs(1)).map(|_| Message::Tick)
    }

    fn current_time_display(&self) -> iced::Element<'_, Message> {
        let timestamp_text = text(format!("{}", self.current_timestamp)).size(18);
        let formatted_text = text(&self.current_formatted_time).size(18);

        let row = iced_row![timestamp_text, formatted_text,]
            .align_y(iced::Alignment::Center)
            .spacing(12);

        container(row)
            .center_x(iced::Length::Fill)
            .padding([15, 20])
            .into()
    }

    fn time_input(&self) -> iced::Element<'_, Message> {
        let input = text_input("Enter Unix Timestamp", &self.time_input)
            .width(200)
            .on_input(Message::InputChanged);

        container(input).center_x(iced::Length::Fill).into()
    }

    fn formatted_time_display(&self) -> iced::Element<'_, Message> {
        if self.formatted_time.is_empty() {
            let time_text = text("Please enter a timestamp").size(16);
            return container(time_text)
                .center_x(iced::Length::Fill)
                .padding(20)
                .into();
        }

        // 如果时间戳不合法，直接显示错误信息
        if !self.is_valid {
            let error_text = text(&self.formatted_time).size(16);
            return container(error_text)
                .center_x(iced::Length::Fill)
                .padding(20)
                .into();
        }

        // 解析时间戳
        let Some(parsed) = ParsedTimestamp::parse(self.time) else {
            return container(text("Invalid timestamp")).into();
        };

        // 转换到本地时区并格式化
        let local_time: DateTime<Local> = parsed.datetime.with_timezone(&Local);
        let formatted = parsed.format(&local_time);

        // 获取本地时区偏移量
        use chrono::Offset;
        let offset_seconds = local_time.offset().fix().local_minus_utc();
        let offset_str = format_utc_offset(offset_seconds);

        // 获取 IANA 时区名称并提取城市名
        let city_name = iana_time_zone::get_timezone()
            .ok()
            .and_then(|tz| {
                // 从 "Asia/Shanghai" 提取 "Shanghai"，并将 "_" 替换为空格
                tz.split('/').last().map(|s| s.replace('_', " "))
            })
            .unwrap_or_else(|| "Local".to_string());

        let row = timezone_row(&city_name, &offset_str, &formatted, 200);

        container(row)
            .center_x(iced::Length::Fill)
            .padding(20)
            .into()
    }

    fn timezone_display(&self) -> iced::Element<'_, Message> {
        // 无有效时间或不合法时间戳时不显示
        if self.formatted_time.is_empty() || !self.is_valid {
            return container(text("")).into();
        }

        // 解析时间戳
        let Some(parsed) = ParsedTimestamp::parse(self.time) else {
            return container(text("")).into();
        };

        let rows: Vec<iced::Element<'_, Message>> = TIMEZONE_CITIES
            .iter()
            .filter_map(|(city, tz_str)| {
                let tz: Tz = tz_str.parse().ok()?;
                let local_time = parsed.datetime.with_timezone(&tz);
                let formatted = parsed.format(&local_time);

                // 计算 UTC 偏移
                use chrono::Offset;
                let offset_seconds = local_time.offset().fix().local_minus_utc();
                let offset_str = format_utc_offset(offset_seconds);

                let row = timezone_row(city, &offset_str, &formatted, 160);
                Some(container(row).center_x(iced::Length::Fill).into())
            })
            .collect();

        let column = iced::widget::Column::with_children(rows).spacing(8);

        container(column)
            .center_x(iced::Length::Fill)
            .padding([10, 20])
            .into()
    }

    /// 验证时间戳是否合法
    fn is_valid_timestamp(&self, timestamp: u64) -> bool {
        ParsedTimestamp::parse(timestamp).is_some()
    }

    /// 格式化时间戳为本地时间字符串
    fn format_timestamp(&self, timestamp: u64) -> String {
        ParsedTimestamp::parse(timestamp)
            .map(|parsed| {
                let local_dt: DateTime<Local> = parsed.datetime.with_timezone(&Local);
                parsed.format(&local_dt)
            })
            .unwrap_or_else(|| "Invalid timestamp".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timestamp_format() {
        let time_format = TimeFormat::default();

        // Test seconds timestamp (current time ~2025)
        let result1 = time_format.format_timestamp(1725801825);
        assert!(!result1.contains("Invalid"));

        // Test milliseconds timestamp
        let result2 = time_format.format_timestamp(1725801825000);
        assert!(!result2.contains("Invalid"));

        // Test invalid timestamp (too large)
        let result3 = time_format.format_timestamp(99999999999999);
        assert_eq!(result3, "Invalid timestamp");

        // Test edge case: exactly at threshold
        let result4 = time_format.format_timestamp(1_000_000_000_001);
        assert!(!result4.contains("Invalid"));

        // Test valid seconds timestamp at boundary
        let result5 = time_format.format_timestamp(1_000_000_000);
        assert!(!result5.contains("Invalid"));

        // Test epoch start
        let result6 = time_format.format_timestamp(0);
        assert!(!result6.contains("Invalid"));
    }
}
