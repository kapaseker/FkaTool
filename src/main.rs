#![cfg_attr(windows, windows_subsystem = "windows")]

use std::sync::Arc;

use fka_tool::app::AppShell;
use fka_tool::db::Db;
use fka_tool::resource::assets::Assets;
use fka_tool::resource::text;
use fka_tool::resource::text::ShellText;
use fka_tool::ui;
use gpui_kit::gpui::{
    Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use gpui_kit::{AppContext, application, init, open_window};

fn window_options() -> WindowOptions {
    WindowOptions {
        #[cfg(target_os = "linux")]
        app_id: Some("fkatool".into()),
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(120.), px(80.)),
            size(px(1180.), px(760.)),
        ))),
        window_min_size: Some(size(px(960.), px(640.))),
        titlebar: Some(TitlebarOptions {
            title: Some(text::text(ShellText::AppTitle).into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        ..Default::default()
    }
}

fn main() {
    env_logger::init();
    let db = Arc::new(Db::new().expect("failed to open data.db"));
    let ui_test = fka_tool::ui_test::scenario_from_args();

    application().with_assets(Assets).run(move |cx| {
        init(cx);
        ui::init(cx);

        open_window(window_options(), cx, {
            let db = db.clone();
            move |window, cx| cx.new(|cx| AppShell::new(db, ui_test, window, cx))
        })
        .detach_and_log_err(cx);

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
}
