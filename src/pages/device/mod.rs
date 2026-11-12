use gpui_kit::gpui::{Context, IntoElement, Render, Window};

use crate::resource::strings;
use crate::ui::{panel, theme};

/// 设备页：S0 仅占位，S1 迁移设备列表与四个 Tab。
#[derive(Default)]
pub struct DevicePage;

impl DevicePage {
    pub fn new() -> Self {
        Self
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("device: activate");
        cx.notify();
    }

    pub fn on_deactivate(&mut self) {
        log::info!("device: deactivate");
    }
}

impl Render for DevicePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        panel::placeholder(&t, strings::WIP_PLACEHOLDER)
    }
}
