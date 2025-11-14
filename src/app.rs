use crate::gen_pass::screen::RandPass;
use iced::keyboard::key;
use iced::widget::column as iced_column;
use iced::widget::{button, scrollable, text};
use iced::{Element, keyboard};

use crate::gen_pass::screen::Message as RandPassMessage;
use crate::time_format::screen::{Message as TimeFormatMessage, TimeFormat};

#[derive(Debug, Clone)]
pub enum Message {
    GoRand,
    GoTimeFormat,
    RandomPass(RandPassMessage),
    TimeFormat(TimeFormatMessage),
    Back,
}

#[derive(Debug, PartialEq)]
enum Screen {
    Main,
    RandPass,
    TimeFormat,
}

pub struct App {
    screen: Screen,
    rand_pass: Option<RandPass>,
    time_format: Option<TimeFormat>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::Main,
            time_format: None,
            rand_pass: None,
        }
    }
}

impl App {
    fn back(&mut self) {
        if self.screen == Screen::Main {
            return;
        }
        self.rand_pass = self.rand_pass.take();
        self.time_format = self.time_format.take();
        self.screen = Screen::Main;
    }

    pub fn update(&mut self, msg: Message) {
        match msg {
            Message::GoRand => {
                self.rand_pass = Some(RandPass::default());
                self.screen = Screen::RandPass;
            }
            Message::GoTimeFormat => {
                self.time_format = Some(TimeFormat::default());
                self.screen = Screen::TimeFormat;
            }
            Message::RandomPass(pass_msg) => match pass_msg {
                RandPassMessage::Exit => {
                    self.back();
                }
                _ => {
                    self.rand_pass.as_mut().unwrap().update(pass_msg);
                }
            },
            Message::TimeFormat(time_msg) => {
                self.time_format.as_mut().unwrap().update(time_msg);
            }
            Message::Back => {
                self.back();
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        match self.screen {
            Screen::Main => scrollable(iced_column![
                page_button("Generate Password", Message::GoRand),
                page_button("Time Format", Message::GoTimeFormat),
            ])
            .into(),
            Screen::RandPass => {
                let view = self.rand_pass.as_ref().unwrap().view();
                view.map(Message::RandomPass)
            }
            Screen::TimeFormat => {
                let view = self.time_format.as_ref().unwrap().view();
                view.map(Message::TimeFormat)
            }
        }
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        keyboard::on_key_press(|key, _modifiers| {
            if let keyboard::Key::Named(key::Named::Escape) = key {
                Some(Message::Back)
            } else {
                None
            }
        })
    }
}

fn page_button(title: &str, message: Message) -> Element<'_, Message> {
    iced::widget::button(text!("{}", title).width(iced::Length::Fill).center())
        .padding([20, 0])
        .width(iced::Length::Fill)
        .style(button::text)
        .on_press(message)
        .into()
}
