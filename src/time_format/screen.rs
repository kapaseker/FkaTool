use crate::alias::iced_column;
use crate::screen_message::ScreenMessage;
use crate::widget::back_button;
use iced::widget::{container, text_input};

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
        iced_column![
            back_button(Message::Back),
            self.time_input(),
        ]
        .into()
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::InputChanged(time) => {
                self.time_input = time.clone();
                self.time = time.parse::<u64>().unwrap_or(0u64);
            }
            _ => {}
        }
    }

    fn time_input(&self) -> iced::Element<'_, Message> {
        let input = text_input("Unix Time Stamp", &self.time_input)
            .width(200)
            .on_input(Message::InputChanged);

        container(input).center_x(iced::Length::Fill).into()
    }
}
