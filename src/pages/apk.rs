use gpui_kit::gpui::{Context, IntoElement, Render, Window};

use crate::resource::strings;
use crate::ui::{panel, theme};

/// APK 页：S3 迁移 APK 签名信息读取。
#[derive(Default)]
pub struct ApkPage;

impl ApkPage {
    pub fn new() -> Self {
        Self
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("apk: activate");
        cx.notify();
    }

    pub fn on_deactivate(&mut self) {
        log::info!("apk: deactivate");
    }
}

impl Render for ApkPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        panel::placeholder(&t, strings::WIP_PLACEHOLDER)
    }
}
