use iced::widget::{center, container, text_input};
use crate::alias::iced_column;

#[derive(Debug, PartialEq, Clone)]
pub enum Message {
    InputChanged(String),
}

pub struct TimeFormat {
    time_input: String,
    time: u64,
}

impl Default for TimeFormat {
    fn default() -> Self {
        TimeFormat {
            time_input: "".to_string(),
            time: 0,
        }
    }
}

impl TimeFormat {
    pub fn view(&self) -> iced::Element<'_, Message> {
        iced_column![self.time_input(),].into()
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::InputChanged(time) => {
                self.time_input = time.clone();
                self.time = time.parse::<u64>().unwrap_or(0u64);
            }
        }
    }

    fn time_input(&self) -> iced::Element<'_, Message> {
        let input = text_input("Unix Time Stamp", &self.time_input)
            .width(200)
            .on_input(Message::InputChanged);

        container(input).center_x(iced::Length::Fill).into()
    }
}
