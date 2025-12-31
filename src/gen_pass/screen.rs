use crate::alias::{iced_column, iced_row};
use crate::gen_pass::gen_pass_process::process_gen_pass;
use crate::screen_message::ScreenMessage;
use crate::widget::back_button;
use iced::alignment::Vertical;
use iced::widget::text;
use iced::widget::{button, center, checkbox};

#[derive(Debug, Clone)]
pub enum Message {
    Generate,
    Copy,
    ToggleUppercase(bool),
    ToggleLowercase(bool),
    ToggleNumber(bool),
    ToggleSymbol(bool),
    ChangeLen(u8),
    Back,
}

impl ScreenMessage for Message {
    fn is_back(&self) -> bool {
        matches!(self, Message::Back)
    }
}

const LEN_MIN: u8 = 8;
const LEN_MAX: u8 = 64;

pub struct RandPass {
    pass_word: String,
    score: u8,
    len: u8,
    uppercase: bool,
    lowercase: bool,
    number: bool,
    symbol: bool,
}

impl Default for RandPass {
    fn default() -> Self {
        Self {
            pass_word: String::new(),
            score: 0,
            len: LEN_MIN,
            uppercase: true,
            lowercase: true,
            number: true,
            symbol: true,
        }
    }
}

impl RandPass {
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Generate => {
                let password = process_gen_pass(
                    self.len,
                    self.lowercase,
                    self.uppercase,
                    self.number,
                    self.symbol,
                )
                .unwrap_or("".to_string());

                let score = zxcvbn::zxcvbn(&password, &[]).score();

                self.pass_word = password;
                self.score = score.into();
            }
            Message::Copy => {
                let _ = iced::clipboard::write::<String>(self.pass_word.clone());
                println!("Copied! ");
            }
            Message::ToggleUppercase(value) => {
                self.uppercase = value;
            }
            Message::ToggleLowercase(value) => {
                self.lowercase = value;
            }
            Message::ToggleNumber(value) => {
                self.number = value;
            }
            Message::ToggleSymbol(value) => {
                self.symbol = value;
            }
            Message::ChangeLen(len) => {
                self.len = len;
            }
            _ => {
                println!("{:?}", message);
            }
        }
    }
    pub fn view(&self) -> iced::Element<'_, Message> {
        let main_view = iced_column![
            back_button(Message::Back),
            center(
                iced_column![
                    self.password_text(),
                    self.score_text(),
                    self.type_check_box(),
                    self.len_slider(),
                    self.operations_button(),
                ]
                .spacing(20),
            )
        ];
        main_view.into()
    }

    fn operations_button(&self) -> iced::Element<'_, Message> {
        iced_row![
            button("Generate").on_press(Message::Generate),
            // Space::with_width(100),
            // button("Copy").on_press(Message::Copy),
        ]
        .into()
    }

    fn password_text(&self) -> iced::Element<'_, Message> {
        iced_column![text("Password").size(14), text(&self.pass_word),].into()
    }

    fn score_text(&self) -> iced::Element<'_, Message> {
        let score_text = if self.pass_word.is_empty() {
            text("".to_string())
        } else {
            text(self.score.to_string())
        };

        iced_column![
            text("Security Score(higher is better)").size(14),
            score_text,
        ]
        .into()
    }

    fn type_check_box(&self) -> iced::Element<'_, Message> {
        iced_row![
            iced_row![
                checkbox(self.uppercase).on_toggle(Message::ToggleUppercase),
                text("Uppercase")
            ]
            .spacing(8),
            iced_row![
                checkbox(self.lowercase).on_toggle(Message::ToggleLowercase),
                text("Lowercase")
            ]
            .spacing(8),
            iced_row![
                checkbox(self.number).on_toggle(Message::ToggleNumber),
                text("Number")
            ]
            .spacing(8),
            iced_row![
                checkbox(self.symbol).on_toggle(Message::ToggleSymbol),
                text("Symbol")
            ]
            .spacing(8),
        ]
        .spacing(16)
        .into()
    }

    fn len_slider(&self) -> iced::Element<'_, Message> {
        iced_row![
            iced::widget::slider(LEN_MIN..=LEN_MAX, self.len, Message::ChangeLen).width(200),
            text(format!("Password Len: {}", self.len)),
        ]
        .spacing(12)
        .align_y(Vertical::Center)
        .into()
    }
}
