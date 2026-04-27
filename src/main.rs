use fka_tool::app::App;
use fka_tool::resource::strings;

/// 配置窗口图标：尝试从资源路径加载并设置到窗口参数。
///
/// 入参：
/// - `settings`: 可变窗口配置对象，用于写入图标。
///
/// 出参：
/// - 无返回值。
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

/// 应用程序入口，初始化窗口参数并启动 Iced 事件循环。
///
/// 入参：
/// - 无。
///
/// 出参：
/// - `iced::Result`: 应用运行结果。
fn main() -> iced::Result {
    println!("{}", env!("CARGO_MANIFEST_DIR"));

    let builder = iced::application(App::default, App::update, App::view).title(strings::APP_TITLE);

    let mut settings = iced::window::Settings::default();
    setup_window_icon(&mut settings);

    builder
        .subscription(App::subscription)
        .window(settings)
        .run()
}
