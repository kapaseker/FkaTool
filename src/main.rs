use me_tool::app::App;

fn main() -> iced::Result {
    println!("Hello, world!");
    println!("{}", env!("CARGO_MANIFEST_DIR"));
    iced::application("MeTool", App::update, App::view).subscription(App::subscription).run()
}
