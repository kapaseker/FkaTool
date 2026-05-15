#![windows_subsystem = "windows"]

use fka_tool::app::App;
use fka_tool::db::Db;
use fka_tool::resource::{image, strings};
use log::{debug, warn};
use std::sync::Arc;

/// 从资源目录加载应用图标并设置到窗口配置中。
///
/// 入参：
/// - `settings`: 待修改的窗口配置。
///
/// 出参：
/// - 无（直接修改 `settings.icon`）。
fn setup_window_icon(settings: &mut iced::window::Settings) {
    if let Ok(icon) = iced::window::icon::from_file_data(image::APP_ICON_APP, None) {
        settings.icon = Some(icon);
    } else {
        warn!("Failed to load icon from embedded data");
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
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();

    debug!("CARGO_MANIFEST_DIR: {}", env!("CARGO_MANIFEST_DIR"));

    let db = Arc::new(Db::new().unwrap());

    let builder = iced::application(
        move || App::new(Arc::clone(&db)),
        App::update,
        App::view,
    ).title(strings::APP_TITLE);

    let mut settings = iced::window::Settings::default();
    setup_window_icon(&mut settings);

    builder
        .subscription(App::subscription)
        .window(settings)
        .run()
}
