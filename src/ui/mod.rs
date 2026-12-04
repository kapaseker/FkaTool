pub mod button;
pub mod dialog;
pub mod input;
pub mod interaction;
pub mod list_row;
pub mod metrics;
pub mod panel;
pub mod progress;
pub mod rail;
pub mod scrollbar;
pub mod select;
pub mod state;
pub mod status_bar;
pub mod switch;
pub mod table;
pub mod theme;
pub mod title_bar;
pub mod toast;
pub mod tools;

use gpui_kit::gpui::App;

/// UI 层初始化：设计 token + Root 层 toast 宿主。
pub fn init(cx: &mut App) {
    theme::init(cx);
    toast::init(cx);
}
