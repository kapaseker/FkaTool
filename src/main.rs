use me_tool::app::App;

/// Setup window icon
/// Try to load icon file from the specified path and set it to window settings
fn setup_window_icon(settings: &mut iced::window::Settings) {
    let icon_path = format!(
        "{}/assets/icon/app/icon_app.png",
        env!("CARGO_MANIFEST_DIR")
    );
    if let Ok(icon) = iced::window::icon::from_file(&icon_path) {
        settings.icon = Some(icon);
    } else {
        println!("Warning: Failed to load icon from: {}", icon_path);
    }
}

fn main() -> iced::Result {
    println!("{}", env!("CARGO_MANIFEST_DIR"));

    let builder = iced::application(App::default, App::update, App::view).title("MeTool");

    let mut settings = iced::window::Settings::default();
    setup_window_icon(&mut settings);

    builder
        .subscription(App::subscription)
        .window(settings)
        .run()
}
