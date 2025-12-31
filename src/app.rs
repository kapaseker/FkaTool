use crate::gen_pass::screen::RandPass;
use crate::screen_message::ScreenMessage;
use iced::keyboard::key;
use iced::widget::column as iced_column;
use iced::widget::{button, scrollable, text};
use iced::{Element, event, keyboard};

use crate::gen_pass::screen::Message as RandPassMessage;
use crate::time_format::screen::{Message as TimeFormatMessage, TimeFormat};

/// Macro: Unified handling of screen messages
/// If the message is Back, call back(), otherwise call the screen's update
macro_rules! handle_screen_msg {
    ($self:ident, $msg:ident, $screen_field:ident) => {
        if $msg.is_back() {
            $self.back();
        } else {
            $self.$screen_field.as_mut().unwrap().update($msg);
        }
    };
}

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
            Message::RandomPass(pass_msg) => {
                handle_screen_msg!(self, pass_msg, rand_pass);
            }
            Message::TimeFormat(time_msg) => {
                handle_screen_msg!(self, time_msg, time_format);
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
        let mut subscriptions = vec![
            // 监听键盘事件
            event::listen_with(|event, _status, _| {
                if let iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::Escape),
                    ..
                }) = event
                {
                    Some(Message::Back)
                } else {
                    None
                }
            }),
        ];

        // Add TimeFormat subscription when on TimeFormat screen
        if let Some(time_format) = &self.time_format {
            subscriptions.push(time_format.subscription().map(Message::TimeFormat));
        }

        iced::Subscription::batch(subscriptions)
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
