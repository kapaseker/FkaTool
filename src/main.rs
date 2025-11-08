use iced::Element;
use me_tool::gen_pass::screen::RandPass;

#[derive(Debug, Clone)]
enum Message {
    GO_RAND,
    RandomPass(me_tool::gen_pass::screen::Message),
}

enum Screen {
    Main,
    RandPass,
}

struct App {
    screen: Screen,
    rand_pass: Option<RandPass>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::Main,
            rand_pass: None,
        }
    }
}

impl App {
    fn back(&mut self) {
        self.rand_pass = self.rand_pass.take();
        self.screen = Screen::Main;
    }

    fn update(&mut self, msg: Message) {
        match msg {
            Message::GO_RAND => {
                self.rand_pass = Some(RandPass::default());
                self.screen = Screen::RandPass;
            }
            Message::RandomPass(pass_msg) => match pass_msg {
                me_tool::gen_pass::screen::Message::Exit => {
                    self.back();
                }
                _ => {
                    self.rand_pass.as_mut().unwrap().update(pass_msg);
                }
            },
        }
    }

    fn view(&self) -> Element<'_, Message> {
        match self.screen {
            Screen::Main => {
                iced::widget::button("Random Pass")
                    .on_press(Message::GO_RAND)
                    .into()
                // column![].into()
            }
            Screen::RandPass => {
                let view = self.rand_pass.as_ref().unwrap().view();
                view.map(Message::RandomPass)
            }
        }

        // if let Some(rand_pass) = &self.rand_pass {
        //     rand_pass.view();
        // } else {
        // }
        // std::convert::Into::<Element<Message>>::into();
    }
}

fn main() -> iced::Result {
    println!("Hello, world!");
    println!("{}", env!("CARGO_MANIFEST_DIR"));
    iced::application("Me Tool", App::update, App::view).run()
}
