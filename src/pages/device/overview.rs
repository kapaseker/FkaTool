use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, ClickEvent, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Task, Window, px,
};
use gpui_kit::AppContext;

use crate::platform::{self, DeviceProp, SignatureInfo};
use crate::resource::{icons::Icon, strings};
use crate::ui::state::LoadState;
use crate::ui::{button, panel, table, theme, toast};

/// 概览 Tab：设备信息（getprop 节选）+ 系统签名。
pub struct OverviewTab {
    serial: Option<String>,
    props: LoadState<Vec<DeviceProp>>,
    signature: LoadState<SignatureInfo>,
    generation: u64,
    task: Option<Task<()>>,
    signature_task: Option<Task<()>>,
}

impl OverviewTab {
    pub fn new() -> Self {
        Self {
            serial: None,
            props: LoadState::Idle,
            signature: LoadState::Idle,
            generation: 0,
            task: None,
            signature_task: None,
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        self.serial = Some(serial);
        self.signature = LoadState::Idle;
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        self.task = None;
        self.signature_task = None;
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        self.props = LoadState::Loading;
        cx.notify();

        self.task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(
                    async move { platform::list_device_props(&serial).map_err(|e| e.to_string()) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.props = match result {
                    Ok(props) => LoadState::Ready(props),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn fetch_signature(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        if matches!(self.signature, LoadState::Loading) {
            return;
        }
        self.signature = LoadState::Loading;
        cx.notify();

        self.signature_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    platform::fetch_framework_signature(&serial).map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.signature = match result {
                    Ok(info) => LoadState::Ready(info),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn value(&self, key: &str) -> Option<String> {
        self.props.ready().and_then(|props| {
            props
                .iter()
                .find(|prop| prop.key == key)
                .map(|prop| prop.value.clone())
        })
    }

    fn info_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let head = panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(panel::title(strings::DEVICE_INFO_TITLE, t))
                .child(panel::meta(strings::DEVICE_INFO_META, t)),
            gpui::div(),
        );

        let body: Div = match &self.props {
            LoadState::Idle | LoadState::Loading => {
                gpui::div().p(px(14.)).child(table::skeleton(t, &[0.5, 0.7, 0.45, 0.6, 0.3]))
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                gpui::div()
                    .p(px(14.))
                    .child(table::error(t, error.clone(), retry))
            }
            LoadState::Ready(_) => {
                let transport = self
                    .serial
                    .as_deref()
                    .map(|serial| {
                        if serial.contains(':') {
                            strings::TRANSPORT_WIFI
                        } else {
                            strings::TRANSPORT_USB
                        }
                    })
                    .unwrap_or("-");
                let mut rows = gpui::div().flex().flex_col().p(px(14.));
                for (label, value) in [
                    ("model", self.value("ro.product.model")),
                    ("serialno", self.value("ro.serialno")),
                    ("release", self.value("ro.build.version.release")),
                    ("abi", self.value("ro.product.cpu.abi")),
                    ("build.type", self.value("ro.build.type")),
                    ("fingerprint", self.value("ro.build.fingerprint")),
                ] {
                    rows = rows.child(panel::kv(
                        label,
                        value.unwrap_or_else(|| "-".to_string()),
                        t,
                        true,
                    ));
                }
                rows = rows.child(panel::kv(
                    strings::DEVICE_INFO_TRANSPORT,
                    transport.to_string(),
                    t,
                    false,
                ));
                rows
            }
        };

        panel::panel(t).child(head).child(body)
    }

    fn signature_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let fetching = matches!(self.signature, LoadState::Loading);
        let fetch = cx.listener(|this, _: &ClickEvent, _window, cx| this.fetch_signature(cx));
        let action = button::tiny(
            "signature-fetch",
            if self.signature.ready().is_some() {
                "重新获取"
            } else {
                "获取设备签名"
            },
            t,
            fetch,
        );

        let head = panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(panel::title(strings::SYSTEM_SIGNATURE_TITLE, t))
                .when(fetching, |d| {
                    d.child(panel::meta(strings::REFRESHING_SIGNATURE, t))
                }),
            action,
        );

        let body: Div = match &self.signature {
            LoadState::Idle => gpui::div()
                .p(px(14.))
                .text_size(px(11.))
                .font_family(t.sans.clone())
                .text_color(t.text_faint)
                .child(strings::SIGNATURE_EMPTY_HINT),
            LoadState::Loading => {
                gpui::div().p(px(14.)).child(table::skeleton(t, &[0.8, 0.6, 0.6]))
            }
            LoadState::Failed(error) => {
                let retry =
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.fetch_signature(cx));
                gpui::div()
                    .p(px(14.))
                    .child(table::error(t, error.clone(), retry))
            }
            LoadState::Ready(info) => {
                let copy_button = |id: &'static str,
                                   value: String,
                                   t: &theme::AppTokens,
                                   cx: &mut Context<Self>| {
                    let listener = cx.listener(move |_this, _: &ClickEvent, window, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value.clone()));
                        toast::success(window, cx, strings::COPIED);
                    });
                    button::icon_small(
                        ElementId::from(id),
                        Icon::Copy,
                        t.text_weak,
                        t,
                        listener,
                    )
                };

                let mut rows = gpui::div().flex().flex_col().gap(px(8.)).p(px(14.));
                rows = rows.child(signature_row(
                    strings::PULL_PATH_LABEL,
                    info.pulled_apk_path.display().to_string(),
                    t,
                    None,
                ));
                rows = rows.child(signature_row(
                    strings::SHA1_LABEL,
                    info.sha1.clone(),
                    t,
                    Some(copy_button("copy-sha1", info.sha1.clone(), t, cx).into_any_element()),
                ));
                rows = rows.child(signature_row(
                    strings::SHA256_LABEL,
                    info.sha256.clone(),
                    t,
                    Some(
                        copy_button("copy-sha256", info.sha256.clone(), t, cx).into_any_element(),
                    ),
                ));
                rows
            }
        };

        panel::panel(t).child(head).child(body)
    }
}

fn signature_row(
    label: &'static str,
    value: String,
    t: &theme::AppTokens,
    action: Option<AnyElement>,
) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            gpui::div()
                .w(px(84.))
                .flex_shrink_0()
                .text_size(px(10.))
                .font_family(t.mono.clone())
                .text_color(t.text_faint)
                .child(label),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(11.))
                .font_family(t.mono.clone())
                .text_color(t.text_secondary)
                .child(value),
        )
        .children(action)
}

impl Render for OverviewTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        if self.serial.is_none() {
            return panel::centered(&t, strings::SELECT_DEVICE_FIRST).into_any_element();
        }
        gpui::div()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .id("overview-scroll")
            .overflow_y_scroll()
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .px(px(18.))
                    .py(px(14.))
                    .child(self.info_panel(&t, cx))
                    .child(self.signature_panel(&t, cx)),
            )
            .into_any_element()
    }
}
