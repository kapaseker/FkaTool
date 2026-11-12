use gpui_kit::gpui::{Context, IntoElement, Render, Window};

use crate::resource::strings;
use crate::ui::{panel, theme};

/// 启动页：S2 迁移启动器列表与执行。
#[derive(Default)]
pub struct StartupPage;

impl StartupPage {
    pub fn new() -> Self {
        Self
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("startup: activate");
        cx.notify();
    }

    pub fn on_deactivate(&mut self) {
        log::info!("startup: deactivate");
    }
}

impl Render for StartupPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        panel::placeholder(&t, strings::WIP_PLACEHOLDER)
    }
}
