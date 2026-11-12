use gpui_kit::gpui::{Context, IntoElement, Render, Window};

use crate::resource::strings;
use crate::ui::{panel, theme};

/// 仓库页：S4/S5 迁移 Repo 列表、详情与内联 git status。
#[derive(Default)]
pub struct RepoPage;

impl RepoPage {
    pub fn new() -> Self {
        Self
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("repo: activate");
        cx.notify();
    }

    pub fn on_deactivate(&mut self) {
        log::info!("repo: deactivate");
    }
}

impl Render for RepoPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        panel::placeholder(&t, strings::WIP_PLACEHOLDER)
    }
}
