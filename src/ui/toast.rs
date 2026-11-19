use std::time::Duration;

use gpui_kit::base::{Root, RootPlugin, TestTextExt};
use gpui_kit::gpui::{
    self, App, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, px,
};

use super::metrics::{GAP, GAP_LG, PAD, RADIUS, TEXT_SM, TEXT_XS};
use super::theme::{AppTokens, app};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Success,
    Error,
    /// design-spec §4 状态四色之「进行中/信息」（原型 `.toast.info`）。
    Info,
}

struct Message {
    id: u64,
    kind: ToastKind,
    text: SharedString,
}

/// 挂在 Root 层右下角的轻量 toast 栈，5 秒后自动消失。
#[derive(Default)]
pub struct ToastHost {
    items: Vec<Message>,
    next_id: u64,
}

impl ToastHost {
    fn push(&mut self, kind: ToastKind, text: SharedString, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Message { id, kind, text });
        cx.notify();

        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = this.update(cx, |host, cx| {
                host.items.retain(|m| m.id != id);
                cx.notify();
            });
        })
        .detach();
    }
}

impl RootPlugin for ToastHost {}

impl Render for ToastHost {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = app(cx);
        gpui::div()
            .absolute()
            .bottom(px(40.))
            .right(px(18.))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .w(px(340.))
            .children(self.items.iter().map(|m| toast_row(m, &t)))
    }
}

fn toast_row(message: &Message, t: &AppTokens) -> gpui::Div {
    let accent = match message.kind {
        ToastKind::Success => t.success,
        ToastKind::Error => t.error,
        ToastKind::Info => t.info,
    };

    gpui::div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .px(px(PAD))
        .py(px(GAP_LG))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(accent.alpha(0.35))
        .bg(t.panel)
        .shadow(t.shadow_lg.clone())
        .child(gpui::div().w(px(2.)).h(px(14.)).rounded_full().bg(accent))
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_secondary)
                .child(message.text.clone().test_text(message.text.clone())),
        )
        .child(
            gpui::div()
                .text_size(px(TEXT_XS))
                .font_family(t.mono.clone())
                .text_color(accent)
                .child(match message.kind {
                    ToastKind::Success => "OK",
                    ToastKind::Error => "ERR",
                    ToastKind::Info => "INFO",
                }),
        )
}

pub fn init(cx: &mut App) {
    Root::register_plugin::<ToastHost>(cx, |_window, _cx| ToastHost::default());
}

pub fn success(window: &mut Window, cx: &mut App, text: impl Into<SharedString>) {
    emit(window, cx, ToastKind::Success, text.into());
}

pub fn error(window: &mut Window, cx: &mut App, text: impl Into<SharedString>) {
    emit(window, cx, ToastKind::Error, text.into());
}

pub fn info(window: &mut Window, cx: &mut App, text: impl Into<SharedString>) {
    emit(window, cx, ToastKind::Info, text.into());
}

fn emit(window: &mut Window, cx: &mut App, kind: ToastKind, text: SharedString) {
    // 未挂 Root 的窗口（如离屏测试窗口）没有 toast 宿主，跳过而非 panic。
    if window.root::<Root>().flatten().is_none() {
        return;
    }
    Root::update(window, cx, |root, _window, cx| {
        if let Some(host) = root.plugin::<ToastHost>() {
            host.update(cx, |host, cx| host.push(kind, text, cx));
        }
    });
}
