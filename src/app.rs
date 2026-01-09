use crate::gen_pass::screen::RandPass;
use crate::resource::strings;
use crate::screen_message::ScreenMessage;
use iced::widget::column as iced_column;
use iced::widget::{button, center, container, mouse_area, opaque, scrollable, stack, text};
use iced::{Element, Task, color, event};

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
    EnterPressed,
    ConfirmExit,
    CancelExit,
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
    show_exit_dialog: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::Main,
            time_format: None,
            rand_pass: None,
            show_exit_dialog: false,
        }
    }
}

impl App {
    fn back(&mut self) {
        if self.screen == Screen::Main {
            return;
        }
        // Only clear the active screen
        match self.screen {
            Screen::RandPass => {
                self.rand_pass = None;
            }
            Screen::TimeFormat => {
                self.time_format = None;
            }
            Screen::Main => {}
        }
        self.screen = Screen::Main;
    }

    /// Handle exit confirmation - unified logic for both button click and Enter key
    fn handle_exit(&self) -> Task<Message> {
        if self.show_exit_dialog {
            iced::exit()
        } else {
            Task::none()
        }
    }

    pub fn update(&mut self, msg: Message) -> Task<Message> {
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
                // If exit dialog is showing, close it
                if self.show_exit_dialog {
                    self.show_exit_dialog = false;
                } else if self.screen == Screen::Main {
                    // On main screen, show exit dialog
                    self.show_exit_dialog = true;
                } else {
                    // On other screens, go back
                    self.back();
                }
            }
            Message::ConfirmExit | Message::EnterPressed => {
                return self.handle_exit();
            }
            Message::CancelExit => {
                self.show_exit_dialog = false;
            }
        }
        Task::none()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = match self.screen {
            Screen::Main => scrollable(iced_column![
                page_button(strings::BUTTON_GENERATE_PASSWORD, Message::GoRand),
                page_button(strings::BUTTON_TIME_FORMAT, Message::GoTimeFormat),
            ])
            .into(),
            Screen::RandPass => {
                self.rand_pass
                    .as_ref()
                    .unwrap()
                    .view()
                    .map(Message::RandomPass)
            }
            Screen::TimeFormat => {
                self.time_format
                    .as_ref()
                    .unwrap()
                    .view()
                    .map(Message::TimeFormat)
            }
        };

        // If exit dialog is showing, overlay it on top of the content
        if self.show_exit_dialog {
            stack![content, exit_dialog()]
                .width(iced::Length::Fill)
                .height(iced::Length::Fill)
                .into()
        } else {
            content
        }
    }

    pub fn subscription(&self) -> iced::Subscription<Message> {
        let mut subscriptions = vec![
            // Listen for keyboard events
            event::listen_with(handle_keyboard_event),
        ];

        // Add TimeFormat subscription when on TimeFormat screen
        if let Some(time_format) = &self.time_format {
            subscriptions.push(time_format.subscription().map(Message::TimeFormat));
        }

        iced::Subscription::batch(subscriptions)
    }
}

/// Handle keyboard events - must be a function pointer (not a closure)
fn handle_keyboard_event(
    event: iced::Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    if let iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Named(key_name),
        ..
    }) = event
    {
        match key_name {
            iced::keyboard::key::Named::Escape => Some(Message::Back),
            iced::keyboard::key::Named::Enter => Some(Message::EnterPressed),
            _ => None,
        }
    } else {
        None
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

/// Custom outlined button style
fn button_outlined(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::primary(theme, status);

    button::Style {
        background: Some(iced::Background::Color(iced::Color::TRANSPARENT)),
        border: iced::Border {
            color: match status {
                button::Status::Active | button::Status::Pressed => palette.primary.strong.color,
                button::Status::Hovered => palette.primary.base.color,
                button::Status::Disabled => palette.primary.weak.color,
            },
            width: 1.0,
            radius: base.border.radius,
        },
        ..base
    }
}

/// Create a dialog button with consistent styling
fn dialog_button<'a>(
    label: &'a str,
    message: Message,
    style: fn(&iced::Theme, button::Status) -> button::Style,
) -> Element<'a, Message> {
    button(text(label).center().width(80))
        .padding([10, 20])
        .style(style)
        .on_press(message)
        .into()
}

/// Exit confirmation dialog
fn exit_dialog<'a>() -> Element<'a, Message> {
    // Semi-transparent background overlay
    let overlay = container(
        iced_column![
            text(strings::EXIT_DIALOG_TITLE).size(18),
            iced::widget::row![
                dialog_button(strings::EXIT_DIALOG_CANCEL, Message::CancelExit, button_outlined),
                dialog_button(strings::EXIT_DIALOG_CONFIRM, Message::ConfirmExit, button::danger),
            ]
            .spacing(20)
        ]
        .spacing(20)
        .align_x(iced::Alignment::Center),
    );

    opaque(mouse_area(
        center(overlay)
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(color!(0x000000, 0.5))),
                ..Default::default()
            }),
    ))
}
