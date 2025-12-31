use me_tool::app::App;

fn main() -> iced::Result {
    println!("Hello, world!");
    println!("{}", env!("CARGO_MANIFEST_DIR"));
    iced::application(App::default, App::update, App::view)
        .title("MeTool")
        .subscription(App::subscription)
        .run()
}
