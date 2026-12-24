use std::{rc::Rc, time::Duration};

use gpui_kit::TestSupportExt;
use gpui_kit::base::{Root, RootPlugin, TestTextExt};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, App, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, deferred,
    px,
};

use crate::resource::{
    icons::Icon,
    text::{self, CommonText, DeviceText},
};

use super::metrics::{
    GAP, GAP_LG, GAP_SM, PAD, PAGE_PX, RADIUS, STATUS_H, TEXT_LINE_HEIGHT, TEXT_SM, TEXT_XS,
};
use super::theme::{AppTokens, app};
use super::{button, progress};

#[derive(Clone, Copy)]
enum ToastKind {
    Success,
    Error,
    Info,
}

pub(crate) enum TaskResult {
    Success,
    Error,
    Cancelled,
}

enum Content {
    Brief,
    Pending {
        detail: SharedString,
        cancel: Rc<dyn Fn()>,
    },
    Indeterminate {
        detail: SharedString,
    },
    Progress {
        detail: SharedString,
        ratio: f32,
        cancel_label: SharedString,
        cancel: Rc<dyn Fn()>,
        cancelling: bool,
    },
    Result {
        detail: SharedString,
        failures: Vec<SharedString>,
        seconds: Option<u64>,
    },
}

struct Message {
    id: u64,
    kind: ToastKind,
    title: SharedString,
    content: Content,
}

const DISPLAY_SECS: u64 = 5;
const TOAST_STACK_PAD: f32 = 8.;
/// 绘制优先级需压过所有浮层：Dialog 为 10+layer、popup 为 100、tooltip 为 200。
const TOAST_PRIORITY: usize = 300;

/// 挂在窗口 Root 层右下角的通知栈。
#[derive(Default)]
pub struct ToastHost {
    items: Vec<Message>,
    next_id: u64,
    scroll: ScrollHandle,
}

impl ToastHost {
    fn push(
        &mut self,
        kind: ToastKind,
        title: SharedString,
        content: Content,
        scroll_to_bottom: bool,
        cx: &mut Context<Self>,
    ) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.items.push(Message {
            id,
            kind,
            title,
            content,
        });
        if scroll_to_bottom {
            self.scroll.scroll_to_bottom();
        }
        cx.notify();
        id
    }

    fn remove(&mut self, id: u64, cx: &mut Context<Self>) {
        self.items.retain(|message| message.id != id);
        cx.notify();
    }

    fn expire(&mut self, id: u64, countdown: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            if countdown {
                for remaining in (1..DISPLAY_SECS).rev() {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if !this
                        .update(cx, |host, cx| {
                            let Some(Message {
                                content: Content::Result { seconds, .. },
                                ..
                            }) = host.items.iter_mut().find(|message| message.id == id)
                            else {
                                return false;
                            };
                            *seconds = Some(remaining);
                            cx.notify();
                            true
                        })
                        .unwrap_or(false)
                    {
                        return;
                    }
                }
            }
            let delay = if countdown { 1 } else { DISPLAY_SECS };
            cx.background_executor()
                .timer(Duration::from_secs(delay))
                .await;
            let _ = this.update(cx, |host, cx| host.remove(id, cx));
        })
        .detach();
    }
}

impl RootPlugin for ToastHost {}

impl Render for ToastHost {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = app(cx);
        // 延迟绘制并抬高优先级：普通绘制会被 Dialog 的 deferred 浮层盖住，
        // 导致弹窗内的操作报错（如空 IP）时 toast 藏在遮罩后面不可见。
        deferred(
            gpui::div()
                .id("toast-stack")
                .line_height(gpui::relative(TEXT_LINE_HEIGHT))
                .absolute()
                .bottom(px(STATUS_H + PAGE_PX - TOAST_STACK_PAD))
                .right(px(PAGE_PX - TOAST_STACK_PAD))
                .max_h((window.viewport_size().height - px(48.)).max(px(0.)))
                .max_w((window.viewport_size().width - px(20.)).max(px(0.)))
                .p(px(TOAST_STACK_PAD))
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .flex()
                .flex_col()
                .gap(px(GAP))
                .w(px(356.))
                .children(self.items.iter().map(|m| toast_row(m, &t, cx))),
        )
        .with_priority(TOAST_PRIORITY)
    }
}

fn toast_row(message: &Message, t: &AppTokens, cx: &Context<ToastHost>) -> impl IntoElement {
    let accent = match message.kind {
        ToastKind::Success => t.success,
        ToastKind::Error => t.error,
        ToastKind::Info => t.info,
    };
    let id = message.id;
    let header = gpui::div()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(gpui::div().w(px(2.)).h(px(14.)).rounded_full().bg(accent))
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(TEXT_SM))
                .text_color(t.text_secondary)
                .child(message.title.clone().test_text(message.title.clone())),
        )
        .child(
            gpui::div()
                .text_size(px(TEXT_XS))
                .font_family(t.sans.clone())
                .text_color(accent)
                .child(match message.kind {
                    ToastKind::Success => "OK",
                    ToastKind::Error => "ERR",
                    ToastKind::Info => "INFO",
                }),
        );
    let body = match &message.content {
        Content::Brief => header.into_any_element(),
        Content::Pending { detail, cancel } => {
            let cancel = cancel.clone();
            gpui::div()
                .id("toast-pending")
                .flex()
                .flex_col()
                .gap(px(GAP_SM))
                .child(header)
                .child(
                    gpui::div()
                        .flex()
                        .items_center()
                        .gap(px(GAP_SM))
                        .child(
                            gpui::div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(px(TEXT_XS))
                                .text_color(t.text_weak)
                                .child(detail.clone().test_text(detail.clone())),
                        )
                        .child(button::tiny_danger_icon(
                            ("toast-remove", id),
                            Icon::Close,
                            text::text(CommonText::Cancel),
                            t,
                            cx.listener(move |host, _, _, cx| {
                                cancel();
                                host.remove(id, cx);
                            }),
                        )),
                )
                .test_support()
                .into_any_element()
        }
        Content::Indeterminate { detail } => gpui::div()
            .id("toast-indeterminate-progress")
            .flex()
            .flex_col()
            .gap(px(GAP_SM))
            .child(header)
            .child(
                gpui::div()
                    .text_size(px(TEXT_XS))
                    .text_color(t.text_weak)
                    .child(detail.clone().test_text(detail.clone())),
            )
            .child(progress::indeterminate(t, accent))
            .test_support()
            .into_any_element(),
        Content::Progress {
            detail,
            ratio,
            cancel_label,
            cancel,
            cancelling,
        } => {
            let cancel = cancel.clone();
            gpui::div()
                .id("toast-progress")
                .flex()
                .flex_col()
                .gap(px(GAP_SM))
                .child(header)
                .child(
                    gpui::div()
                        .flex()
                        .items_center()
                        .gap(px(GAP_SM))
                        .child(
                            gpui::div()
                                .flex_1()
                                .min_w(px(0.))
                                .text_size(px(TEXT_XS))
                                .text_color(t.text_weak)
                                .child(detail.clone().test_text(detail.clone())),
                        )
                        .child(
                            button::tiny_danger_icon(
                                "toast-cancel",
                                Icon::Close,
                                cancel_label.clone(),
                                t,
                                cx.listener(move |host, _, _, cx| {
                                    if let Some(Message {
                                        content: Content::Progress { cancelling, .. },
                                        ..
                                    }) = host.items.iter_mut().find(|message| message.id == id)
                                    {
                                        *cancelling = true;
                                        cancel();
                                        cx.notify();
                                    }
                                }),
                            )
                            .disabled(*cancelling),
                        ),
                )
                .child(progress::bar(t, *ratio, accent))
                .test_support()
                .into_any_element()
        }
        Content::Result {
            detail,
            failures,
            seconds,
        } => {
            gpui::div()
                .id("toast-result")
                .flex()
                .flex_col()
                .gap(px(GAP_SM))
                .child(header)
                .child(
                    gpui::div()
                        .flex()
                        .items_center()
                        .gap(px(GAP_SM))
                        .text_size(px(TEXT_XS))
                        .text_color(t.text_weak)
                        .child(
                            gpui::div()
                                .flex_1()
                                .child(detail.clone().test_text(detail.clone())),
                        )
                        .children(seconds.map(|seconds| {
                            let label = SharedString::from(format!("{seconds}s"));
                            gpui::div()
                                .font_family(t.sans.clone())
                                .child(label.clone().test_text(label))
                        }))
                        .child(button::tiny(
                            "toast-close",
                            text::text(CommonText::Close),
                            t,
                            cx.listener(move |host, _, _, cx| host.remove(id, cx)),
                        )),
                )
                .when(!failures.is_empty(), |el| {
                    el.child(
                        gpui::div()
                            .id("toast-failures")
                            .max_h(px(120.))
                            .overflow_y_scroll()
                            .text_size(px(TEXT_XS))
                            .text_color(t.text_weak)
                            .children(failures.iter().map(|line| {
                                gpui::div().child(line.clone().test_text(line.clone()))
                            })),
                    )
                })
                .test_support()
                .into_any_element()
        }
    };
    gpui::div()
        .id(("toast", id))
        .flex_shrink_0()
        .px(px(PAD))
        .py(px(GAP_LG))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(accent.alpha(0.35))
        .bg(t.panel)
        .shadow(t.shadow_lg.clone())
        .font_family(t.sans.clone())
        .child(body)
        .test_support()
}

#[derive(Clone)]
pub(crate) struct TaskToast {
    host: WeakEntity<ToastHost>,
    id: u64,
}

impl TaskToast {
    pub(crate) fn start_pending(
        window: &mut Window,
        cx: &mut App,
        detail: impl Into<SharedString>,
        cancel: impl Fn() + 'static,
    ) -> Option<Self> {
        Self::start_with(
            window,
            cx,
            text::text(DeviceText::TransferPending).into(),
            Content::Pending {
                detail: detail.into(),
                cancel: Rc::new(cancel),
            },
            false,
        )
    }

    pub(crate) fn begin_progress(
        &self,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        cancel_label: impl Into<SharedString>,
        cancel: impl Fn() + 'static,
        cx: &mut App,
    ) {
        let _ = self.host.update(cx, |host, cx| {
            if let Some(message) = host.items.iter_mut().find(|message| message.id == self.id) {
                message.kind = ToastKind::Info;
                message.title = title.into();
                message.content = Content::Progress {
                    detail: detail.into(),
                    ratio: 0.,
                    cancel_label: cancel_label.into(),
                    cancel: Rc::new(cancel),
                    cancelling: false,
                };
                cx.notify();
            }
        });
    }

    pub(crate) fn start_indeterminate(
        window: &mut Window,
        cx: &mut App,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Option<Self> {
        Self::start_with(
            window,
            cx,
            title.into(),
            Content::Indeterminate {
                detail: detail.into(),
            },
            true,
        )
    }

    fn start_with(
        window: &mut Window,
        cx: &mut App,
        title: SharedString,
        content: Content,
        scroll_to_bottom: bool,
    ) -> Option<Self> {
        let host = host(window, cx)?;
        let id = host.update(cx, |host, cx| {
            host.push(ToastKind::Info, title, content, scroll_to_bottom, cx)
        });
        Some(Self {
            host: host.downgrade(),
            id,
        })
    }

    pub(crate) fn progress(&self, detail: impl Into<SharedString>, ratio: f32, cx: &mut App) {
        let _ = self.host.update(cx, |host, cx| {
            if let Some(Message {
                content:
                    Content::Progress {
                        detail: text,
                        ratio: value,
                        ..
                    },
                ..
            }) = host.items.iter_mut().find(|message| message.id == self.id)
            {
                *text = detail.into();
                *value = ratio;
                cx.notify();
            }
        });
    }

    pub(crate) fn finish(
        self,
        result: TaskResult,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
        failures: Vec<SharedString>,
        cx: &mut App,
    ) {
        let _ = self.host.update(cx, |host, cx| {
            let Some(message) = host.items.iter_mut().find(|message| message.id == self.id) else {
                return;
            };
            let countdown = matches!(result, TaskResult::Success);
            message.kind = match result {
                TaskResult::Success => ToastKind::Success,
                TaskResult::Error => ToastKind::Error,
                TaskResult::Cancelled => ToastKind::Info,
            };
            message.title = title.into();
            message.content = Content::Result {
                detail: detail.into(),
                failures,
                seconds: countdown.then_some(DISPLAY_SECS),
            };
            cx.notify();
            if countdown {
                host.expire(self.id, true, cx);
            }
        });
    }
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

fn host(window: &mut Window, cx: &App) -> Option<Entity<ToastHost>> {
    window
        .root::<Root>()
        .flatten()?
        .read(cx)
        .plugin::<ToastHost>()
}

fn emit(window: &mut Window, cx: &mut App, kind: ToastKind, text: SharedString) {
    if let Some(host) = host(window, cx) {
        host.update(cx, |host, cx| {
            let id = host.push(kind, text, Content::Brief, true, cx);
            host.expire(id, false, cx);
        });
    }
}
