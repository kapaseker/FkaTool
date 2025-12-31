use crate::alias::iced_column;
use crate::screen_message::ScreenMessage;
use crate::widget::back_button;
use iced::widget::{container, text_input, text};
use chrono::{DateTime, Local};

#[derive(Debug, Clone, PartialEq)]
enum TimestampType {
    Seconds,
    Milliseconds,
    Invalid,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Message {
    InputChanged(String),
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
    timestamp_type: TimestampType,
}

impl Default for TimeFormat {
    fn default() -> Self {
        TimeFormat {
            time_input: "".to_string(),
            time: 0,
            formatted_time: "".to_string(),
            timestamp_type: TimestampType::Invalid,
        }
    }
}

impl TimeFormat {
    pub fn view(&self) -> iced::Element<'_, Message> {
        iced_column![
            back_button(Message::Back),
            self.time_input(),
            self.timestamp_type_display(),
            self.formatted_time_display(),
        ]
        .into()
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::InputChanged(time) => {
                self.time_input = time.clone();
                if let Ok(timestamp) = time.parse::<u64>() {
                    self.time = timestamp;
                    let (formatted, timestamp_type) = self.format_timestamp(timestamp);
                    self.formatted_time = formatted;
                    self.timestamp_type = timestamp_type;
                } else {
                    self.time = 0;
                    self.formatted_time = "".to_string();
                    self.timestamp_type = TimestampType::Invalid;
                }
            }
            _ => {}
        }
    }

    fn time_input(&self) -> iced::Element<'_, Message> {
        let input = text_input("Enter Unix Timestamp", &self.time_input)
            .width(200)
            .on_input(Message::InputChanged);

        container(input).center_x(iced::Length::Fill).into()
    }

    fn timestamp_type_display(&self) -> iced::Element<'_, Message> {
        let type_text = match &self.timestamp_type {
            TimestampType::Seconds => "Type: Seconds",
            TimestampType::Milliseconds => "Type: Milliseconds",
            TimestampType::Invalid => {
                if self.time_input.is_empty() {
                    ""
                } else {
                    "Type: Invalid"
                }
            }
        };

        if type_text.is_empty() {
            container(text("")).into()
        } else {
            container(text(type_text).size(14))
                .center_x(iced::Length::Fill)
                .padding([5, 20])
                .into()
        }
    }

    fn formatted_time_display(&self) -> iced::Element<'_, Message> {
        let display_text = if self.formatted_time.is_empty() {
            "Please enter a timestamp".to_string()
        } else {
            self.formatted_time.clone()
        };

        let time_text = text(display_text)
            .size(16);

        container(time_text)
            .center_x(iced::Length::Fill)
            .padding(20)
            .into()
    }

    fn format_timestamp(&self, timestamp: u64) -> (String, TimestampType) {
        // Determine timestamp type and validate
        // Unix epoch starts from 1970-01-01 00:00:00 UTC
        // Reasonable range: 1970-01-01 to 2100-01-01
        // Seconds: 0 to ~4,102,444,800 (2100-01-01)
        // Milliseconds: 0 to ~4,102,444,800,000
        
        const MIN_SECONDS: u64 = 0; // 1970-01-01 00:00:00 UTC
        const MAX_SECONDS: u64 = 4_102_444_800; // 2100-01-01 00:00:00 UTC (approximate)
        
        // Try as milliseconds first if timestamp is large enough
        if timestamp > 1_000_000_000_000 {
            // Likely milliseconds
            let seconds = timestamp / 1000;
            let nanos = ((timestamp % 1000) * 1_000_000) as u32;
            
            // Validate: seconds should be in reasonable range
            if seconds >= MIN_SECONDS && seconds <= MAX_SECONDS {
                if let Some(dt) = DateTime::from_timestamp(seconds as i64, nanos) {
                    let local_dt: DateTime<Local> = dt.with_timezone(&Local);
                    let formatted = local_dt.format("%Y-%m-%d %H:%M:%S%.3f").to_string();
                    return (formatted, TimestampType::Milliseconds);
                }
            }
            return ("Invalid timestamp (out of range)".to_string(), TimestampType::Invalid);
        } else {
            // Likely seconds
            if timestamp >= MIN_SECONDS && timestamp <= MAX_SECONDS {
                if let Some(dt) = DateTime::from_timestamp(timestamp as i64, 0) {
                    let local_dt: DateTime<Local> = dt.with_timezone(&Local);
                    let formatted = local_dt.format("%Y-%m-%d %H:%M:%S%.3f").to_string();
                    return (formatted, TimestampType::Seconds);
                }
            }
            return ("Invalid timestamp (out of range)".to_string(), TimestampType::Invalid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timestamp_detection() {
        let time_format = TimeFormat::default();
        
        // Test seconds timestamp (current time ~2025)
        let (_, type1) = time_format.format_timestamp(1725801825);
        assert_eq!(type1, TimestampType::Seconds);
        
        // Test milliseconds timestamp
        let (_, type2) = time_format.format_timestamp(1725801825000);
        assert_eq!(type2, TimestampType::Milliseconds);
        
        // Test invalid timestamp (too large)
        let (_, type3) = time_format.format_timestamp(99999999999999);
        assert_eq!(type3, TimestampType::Invalid);
        
        // Test edge case: exactly at threshold
        let (_, type4) = time_format.format_timestamp(1_000_000_000_001);
        assert_eq!(type4, TimestampType::Milliseconds);
        
        // Test valid seconds timestamp at boundary
        let (_, type5) = time_format.format_timestamp(1_000_000_000);
        assert_eq!(type5, TimestampType::Seconds);
        
        // Test epoch start
        let (_, type6) = time_format.format_timestamp(0);
        assert_eq!(type6, TimestampType::Seconds);
    }
}
