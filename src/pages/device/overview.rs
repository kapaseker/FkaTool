use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use gpui_kit::base::TestTextExt;
use gpui_kit::gpui::{
    self, AnyElement, ClickEvent, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, Task, Window, px,
};
use gpui_kit::{AppContext, TestSupportExt};

use crate::device::{DeviceBackend, DeviceProp, SignatureInfo, SignatureProgress, WifiInfo};
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::{button, metrics, panel, progress, scrollbar, table, theme, toast};

/// 签名"不确定进度"流光的循环周期：光点从轨道左端滑到右端一轮的时长。
/// 属循环动画周期，非过渡时长，故不复用 `metrics::ANIM_MS`。

/// 概览 Tab：设备信息、打开页面和系统签名。
pub struct OverviewTab {
    backend: Arc<dyn DeviceBackend>,
    serial: Option<String>,
    props: LoadState<Vec<DeviceProp>>,
    wifi: LoadState<WifiInfo>,
    signature: LoadState<SignatureInfo>,
    generation: u64,
    props_task: Option<Task<()>>,
    wifi_task: Option<Task<()>>,
    signature_task: Option<Task<()>>,
    signature_progress: SignatureProgress,
    progress_task: Option<Task<()>>,
    scroll: scrollbar::VerticalScroll,
}

impl OverviewTab {
    pub fn new(backend: Arc<dyn DeviceBackend>) -> Self {
        Self {
            backend,
            serial: None,
            props: LoadState::Idle,
            wifi: LoadState::Idle,
            signature: LoadState::Idle,
            generation: 0,
            props_task: None,
            wifi_task: None,
            signature_task: None,
            signature_progress: SignatureProgress::Preparing,
            progress_task: None,
            scroll: scrollbar::VerticalScroll::default(),
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        self.serial = Some(serial);
        self.signature = LoadState::Idle;
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        self.generation += 1;
        self.props_task = None;
        self.wifi_task = None;
        self.signature_task = None;
        self.progress_task = None;
        self.signature = LoadState::Idle;
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        self.props = LoadState::Loading;
        self.wifi = LoadState::Loading;
        cx.notify();

        let props_backend = self.backend.clone();
        let props_serial = serial.clone();
        self.props_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { props_backend.overview_props(&props_serial).await })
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

        let wifi_backend = self.backend.clone();
        self.wifi_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { wifi_backend.wifi_info(&serial).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.wifi = match result {
                    Ok(info) => LoadState::Ready(info),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    pub(super) fn fetch_signature(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        if matches!(self.signature, LoadState::Loading) {
            return;
        }
        self.signature = LoadState::Loading;
        self.signature_progress = SignatureProgress::Preparing;
        let latest = Arc::new(Mutex::new(SignatureProgress::Preparing));
        let updates = latest.clone();
        self.progress_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let progress = *updates.lock().unwrap();
                if this
                    .update(cx, |this, cx| {
                        if this.signature_progress != progress {
                            this.signature_progress = progress;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
        cx.notify();

        let backend = self.backend.clone();
        self.signature_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    backend
                        .framework_signature(
                            &serial,
                            Box::new(move |progress| {
                                *latest.lock().unwrap() = progress;
                            }),
                        )
                        .await
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.progress_task = None;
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
                .filter(|value| !value.is_empty())
        })
    }

    fn info_has_warning(&self) -> bool {
        const PROP_KEYS: [&str; 6] = [
            "ro.product.model",
            "ro.serialno",
            "ro.build.version.release",
            "ro.product.cpu.abi",
            "ro.build.type",
            "ro.build.fingerprint",
        ];
        let props_bad = match &self.props {
            LoadState::Failed(_) => true,
            LoadState::Ready(_) => PROP_KEYS.iter().any(|key| self.value(key).is_none()),
            _ => false,
        };
        let wifi_bad = match &self.wifi {
            LoadState::Failed(_) => true,
            LoadState::Ready(info) => info.ip.is_none() || info.mac.is_none(),
            _ => false,
        };
        props_bad || wifi_bad
    }

    fn info_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> impl IntoElement {
        let retry: AnyElement = if self.info_has_warning() {
            let on_retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
            button::tiny(
                "overview-info-retry",
                text::text(CommonText::Retry),
                t,
                on_retry,
            )
            .into_any_element()
        } else {
            gpui::div().into_any_element()
        };
        let head = panel::head(
            t,
            panel::title(text::text(DeviceText::DeviceInfoTitle), t),
            retry,
        );

        let transport = self
            .serial
            .as_deref()
            .map(|serial| {
                if serial.contains(':') {
                    text::text(DeviceText::TransportWifi)
                } else {
                    text::text(DeviceText::TransportUsb)
                }
            })
            .unwrap_or("-")
            .to_string();

        // 原型 .kv 行直接铺满面板体（行自带 12px 左右内边距）；每行标题常驻，值位独立走骨架/值/警告。
        let mut rows = gpui::div().flex().flex_col();
        for (id, label, value, mono) in [
            ("model", "型号", self.value("ro.product.model"), false),
            ("serial", "序列号", self.value("ro.serialno"), true),
            (
                "android",
                "Android 版本",
                self.value("ro.build.version.release"),
                false,
            ),
            ("abi", "处理器架构", self.value("ro.product.cpu.abi"), false),
            (
                "build-type",
                "系统版本类型",
                self.value("ro.build.type"),
                false,
            ),
            (
                "fingerprint",
                "系统版本标识",
                self.value("ro.build.fingerprint"),
                true,
            ),
        ] {
            let state = match &self.props {
                LoadState::Idle | LoadState::Loading => ValueSlot::Loading,
                LoadState::Failed(_) => ValueSlot::Warning(text::text(DeviceText::InfoRowFailed)),
                LoadState::Ready(_) => match value {
                    Some(value) => ValueSlot::Ready(value),
                    None => ValueSlot::Warning(text::text(DeviceText::InfoRowFailed)),
                },
            };
            rows = rows.child(info_kv_row(
                format!("overview-row-{id}"),
                label,
                state,
                t,
                mono,
            ));
        }
        rows = rows.child(panel::kv(
            text::text(DeviceText::TransportLabel),
            transport.clone().test_text(transport),
            t,
            false,
        ));

        let (wifi_slot, mac_slot) = match &self.wifi {
            LoadState::Idle | LoadState::Loading => (ValueSlot::Loading, ValueSlot::Loading),
            LoadState::Failed(_) => {
                let failed = text::text(DeviceText::InfoRowFailed);
                (ValueSlot::Warning(failed), ValueSlot::Warning(failed))
            }
            LoadState::Ready(info) => (
                match &info.ip {
                    Some(ip) => ValueSlot::Ready(ip.clone()),
                    None => ValueSlot::Warning(text::text(DeviceText::WifiDisconnected)),
                },
                match &info.mac {
                    Some(mac) => ValueSlot::Ready(mac.clone()),
                    None => ValueSlot::Warning(text::text(DeviceText::InfoRowFailed)),
                },
            ),
        };
        rows = rows.child(info_kv_row(
            "overview-row-wifi-ip".into(),
            text::text(DeviceText::WifiAddressLabel),
            wifi_slot,
            t,
            true,
        ));
        rows = rows.child(info_kv_row(
            "overview-row-wifi-mac".into(),
            text::text(DeviceText::MacAddressLabel),
            mac_slot,
            t,
            true,
        ));

        panel::panel(t)
            .child(head)
            .child(rows)
            .id("overview-device-info")
            .test_support()
    }

    fn open_page_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let title = text::text(DeviceText::OpenPageTitle);
        let head = panel::head(t, panel::title(title, t).test_text(title), gpui::div());
        let actions = [
            ("device-home", DeviceText::HomeKey, "KEYCODE_HOME"),
            (
                "device-settings",
                DeviceText::OpenSystemSettings,
                "settings",
            ),
            (
                "device-developer",
                DeviceText::OpenDeveloperOptions,
                "developer",
            ),
            ("device-wlan", DeviceText::OpenWlan, "wifi"),
            ("device-back", DeviceText::BackKey, "KEYCODE_BACK"),
        ];
        let buttons = actions.into_iter().map(|(id, label, action)| {
            let on_click = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.run_device_action(action, cx);
            });
            button::tiny(id, text::text(label), t, on_click)
        });

        panel::panel(t).child(head).child(
            gpui::div()
                .flex()
                .items_center()
                .gap(px(metrics::GAP_SM))
                .p(px(metrics::PAD))
                .children(buttons),
        )
    }

    fn run_device_action(&self, action: &'static str, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.action(&serial, action) })
                .await;
            if let Err(error) = result {
                let _ = this.update_in(cx, |_this, window, cx| toast::error(window, cx, error));
            }
        })
        .detach();
    }

    fn signature_progress_view(&self, t: &theme::AppTokens) -> Div {
        let (label, copied, total) = match self.signature_progress {
            SignatureProgress::Preparing => (DeviceText::SignaturePreparing, None, None),
            SignatureProgress::Pulling { copied, total } => {
                (DeviceText::SignaturePulling, Some(copied), total)
            }
            SignatureProgress::Parsing => (DeviceText::SignatureParsing, None, None),
        };
        let ratio = copied
            .zip(total)
            .filter(|(_, total)| *total > 0)
            .map(|(copied, total)| (copied as f64 / total as f64).clamp(0., 1.) as f32);
        let text = text::text(label);
        let mut heading = gpui::div()
            .flex()
            .justify_between()
            .items_center()
            .child(gpui::div().child(text.test_text(text)));
        if let Some(ratio) = ratio {
            let percent = format!("{:.0}%", (ratio * 100.).floor());
            heading = heading.child(
                gpui::div()
                    .font_family(t.sans.clone())
                    .child(percent.clone().test_text(percent)),
            );
        }
        let bar = if let Some(ratio) = ratio {
            progress::bar(t, ratio, t.primary).into_any_element()
        } else {
            progress::indeterminate(t, t.primary)
                .id("signature-progress-flow")
                .into_any_element()
        };
        let mut body = gpui::div()
            .id("signature-progress")
            .p(px(14.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .text_size(px(metrics::TEXT_SM))
            .text_color(t.text_weak)
            .child(heading)
            .child(bar);
        if let Some(copied) = copied {
            let copied = format!("{:.1}", copied as f64 / 1_000_000.);
            let detail = match total {
                Some(total) => text::format(
                    DeviceText::SignatureBytes,
                    &[
                        ("copied", &copied),
                        ("total", &format!("{:.1}", total as f64 / 1_000_000.)),
                    ],
                ),
                None => text::format(DeviceText::SignatureBytesUnknown, &[("copied", &copied)]),
            };
            body = body.child(
                gpui::div()
                    .font_family(t.sans.clone())
                    .child(detail.clone().test_text(detail)),
            );
        }
        gpui::div().child(body.test_support())
    }

    fn signature_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let fetching = matches!(self.signature, LoadState::Loading);
        let fetch = cx.listener(|this, _: &ClickEvent, _window, cx| this.fetch_signature(cx));
        let action = button::tiny_primary(
            "signature-fetch",
            if fetching {
                text::text(DeviceText::SignatureFetching)
            } else if self.signature.ready().is_some() {
                text::text(DeviceText::RefetchSignature)
            } else {
                text::text(DeviceText::GetSignature)
            },
            t,
            fetch,
        )
        .disabled(fetching);

        let head = panel::head(
            t,
            panel::title(text::text(DeviceText::SignatureTitle), t),
            action,
        );

        let body: Div = match &self.signature {
            LoadState::Idle => panel::empty(t, text::text(DeviceText::SignatureEmptyHint)),
            LoadState::Loading => self.signature_progress_view(t),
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
                        toast::success(window, cx, text::text(CommonText::Copied));
                    });
                    button::icon_small(ElementId::from(id), Icon::Copy, t.text_weak, t, listener)
                };

                // 原型 .sig-row 直接铺满面板体（行自带 12px 左右内边距）。
                let mut rows = gpui::div().flex().flex_col();
                rows = rows.child(signature_row(
                    text::text(CommonText::Sha1Label),
                    info.sha1.clone(),
                    t,
                    Some(copy_button("copy-sha1", info.sha1.clone(), t, cx).into_any_element()),
                ));
                rows = rows.child(signature_row(
                    text::text(CommonText::Sha256Label),
                    info.sha256.clone(),
                    t,
                    Some(copy_button("copy-sha256", info.sha256.clone(), t, cx).into_any_element()),
                ));
                rows
            }
        };

        panel::panel(t).child(head).child(body)
    }
}

enum ValueSlot {
    Loading,
    Ready(String),
    Warning(&'static str),
}

fn info_kv_row(
    id: String,
    label: &'static str,
    slot: ValueSlot,
    t: &theme::AppTokens,
    mono: bool,
) -> AnyElement {
    let value: AnyElement = match slot {
        ValueSlot::Loading => {
            let skeleton_id = format!("{id}-skeleton");
            gpui::div()
                .id(skeleton_id)
                .flex()
                .items_center()
                .w_full()
                .child(table::skeleton_bar(t, 0.32))
                .test_support()
                .into_any_element()
        }
        ValueSlot::Ready(value) => value.clone().test_text(value).into_any_element(),
        ValueSlot::Warning(label) => {
            let warning_id = format!("{id}-warning");
            gpui::div()
                .id(warning_id)
                .flex()
                .items_center()
                .gap(px(metrics::GAP_XS))
                .text_size(px(metrics::TEXT_SM))
                .text_color(t.warning)
                .child(button::svg_icon(Icon::Alert, 13., t.warning))
                .child(label.test_text(label))
                .test_support()
                .into_any_element()
        }
    };
    panel::kv(label, value, t, mono)
        .id(id)
        .test_support()
        .into_any_element()
}

fn signature_row(
    label: &'static str,
    value: String,
    t: &theme::AppTokens,
    action: Option<AnyElement>,
) -> Div {
    // 原型 .sig-row：36px 行高、12px 内边距、分隔线；标签 64px 弱色。
    gpui::div()
        .flex()
        .items_center()
        .h(px(36.))
        .px(px(12.))
        .gap(px(10.))
        .border_b_1()
        .border_color(t.border_row)
        .child(
            gpui::div()
                .w(px(64.))
                .flex_shrink_0()
                .text_size(px(metrics::TEXT_XS))
                .font_family(t.sans.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(metrics::TEXT_SM))
                .font_family(t.sans.clone())
                .text_color(t.text_secondary)
                .text_ellipsis()
                .child(value),
        )
        .children(action)
}

impl Render for OverviewTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        if self.serial.is_none() {
            return panel::centered(&t, text::text(DeviceText::SelectDeviceFirst))
                .into_any_element();
        }
        let viewport = gpui::div().id("overview-scroll").child(
            gpui::div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .pt(px(metrics::PAGE_PT))
                .px(px(metrics::PAGE_PX))
                .pb(px(metrics::PAGE_PX))
                .child(self.info_panel(&t, cx))
                .child(self.open_page_panel(&t, cx))
                .child(self.signature_panel(&t, cx)),
        );
        self.scroll
            .render(
                scrollbar::ScrollbarIds {
                    bar: "overview-scrollbar",
                    track: "overview-scroll-track",
                    thumb: "overview-scroll-thumb",
                    start: "overview-scroll-up",
                    end: "overview-scroll-down",
                },
                viewport,
                &t,
                cx,
            )
            .h_full()
            .into_any_element()
    }
}

impl super::DeviceFailure for OverviewTab {
    fn device_failure(&self) -> Option<(String, String)> {
        let serial = self.serial.clone()?;
        let error = match (&self.props, &self.wifi, &self.signature) {
            (LoadState::Failed(error), _, _)
            | (_, LoadState::Failed(error), _)
            | (_, _, LoadState::Failed(error)) => error.clone(),
            _ => return None,
        };
        Some((serial, error))
    }
}

#[cfg(test)]
mod scroll_tests {
    use super::*;
    use gpui_kit::gpui::size;
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn signature_progress_states(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(
            cx,
            Some(size(px(1000.), px(800.))),
            |_window, cx| {
                let backend = Arc::new(crate::device::NativeDeviceBackend::new(Arc::new(
                    crate::db::Db::in_memory().unwrap(),
                )));
                cx.new(|_| OverviewTab::new(backend))
            },
        );
        cx.update_window(window, |_, window, cx| {
            for (progress, label, percent) in [
                (
                    SignatureProgress::Preparing,
                    DeviceText::SignaturePreparing,
                    None,
                ),
                (
                    SignatureProgress::Pulling {
                        copied: 24_800_000,
                        total: Some(40_000_000),
                    },
                    DeviceText::SignaturePulling,
                    Some("62%"),
                ),
                (
                    SignatureProgress::Pulling {
                        copied: 1_000_000,
                        total: None,
                    },
                    DeviceText::SignaturePulling,
                    None,
                ),
                (
                    SignatureProgress::Parsing,
                    DeviceText::SignatureParsing,
                    None,
                ),
            ] {
                tab.update(cx, |tab, cx| {
                    tab.serial = Some("fixture".into());
                    tab.props = LoadState::Ready(vec![]);
                    tab.signature = LoadState::Loading;
                    tab.signature_progress = progress;
                    cx.notify();
                });
                window.render_frame(cx);
                window.render_frame(cx);
                assert!(window.try_find("signature-progress").is_some());
                assert!(
                    gpui_kit::base::test_support::texts(window)
                        .iter()
                        .any(|t| t.text() == text::text(label))
                );
                assert!(
                    gpui_kit::base::test_support::texts(window)
                        .iter()
                        .any(|t| t.text() == text::text(DeviceText::SignatureFetching))
                );
                if let Some(percent) = percent {
                    assert!(
                        gpui_kit::base::test_support::texts(window)
                            .iter()
                            .any(|t| t.text() == percent)
                    );
                    assert!(
                        gpui_kit::base::test_support::texts(window)
                            .iter()
                            .any(|t| t.text() == "已传输 24.8 / 40.0 MB")
                    );
                }
                window.click("signature-fetch", cx);
                assert!(tab.read(cx).signature_task.is_none());
            }
            tab.update(cx, |tab, cx| {
                tab.signature = LoadState::Ready(SignatureInfo {
                    sha1: "sha1".into(),
                    sha256: "sha256".into(),
                    pulled_apk_path: "fixture.apk".into(),
                });
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("signature-progress").is_none());
            assert!(
                gpui_kit::base::test_support::texts(window)
                    .iter()
                    .any(|t| t.text() == text::text(DeviceText::RefetchSignature))
            );
            tab.update(cx, |tab, cx| {
                tab.signature = LoadState::Failed("fixture error".into());
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("signature-progress").is_none());
            tab.update(cx, |tab, _| tab.on_deactivate());
            assert!(matches!(tab.read(cx).signature, LoadState::Idle));
            assert!(tab.read(cx).progress_task.is_none());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn vertical_scrollbar_tracks_content(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(
            cx,
            Some(size(px(1200.), px(260.))),
            |_window, cx| {
                let backend = Arc::new(crate::device::NativeDeviceBackend::new(Arc::new(
                    crate::db::Db::in_memory().unwrap(),
                )));
                cx.new(|_cx| OverviewTab::new(backend))
            },
        );
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("fixture".into());
                tab.props = LoadState::Ready(vec![]);
                tab.signature = LoadState::Idle;
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("overview-scrollbar").is_some());
            window.click("overview-scroll-down", cx);
            assert!(tab.read(cx).scroll.handle.offset().y < px(0.));

            tab.update(cx, |tab, cx| {
                tab.serial = None;
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("overview-scrollbar").is_none());
        })
        .unwrap();
    }
}

#[cfg(test)]
mod info_tests {
    use super::*;
    use crate::device::*;
    use gpui_kit::gpui::{Entity, size};
    use gpui_kit::test::TestWindowExt;
    use std::collections::VecDeque;

    type PropsResult = Result<Vec<DeviceProp>, String>;
    type WifiResult = Result<WifiInfo, String>;

    #[derive(Default)]
    struct StreamBackend {
        props_rx: std::sync::Mutex<VecDeque<async_channel::Receiver<PropsResult>>>,
        wifi_rx: std::sync::Mutex<VecDeque<async_channel::Receiver<WifiResult>>>,
    }

    impl DeviceBackend for StreamBackend {
        fn overview_props<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
            let rx = self.props_rx.lock().unwrap().pop_front();
            Box::pin(async move {
                match rx {
                    Some(rx) => rx.recv().await.unwrap(),
                    None => std::future::pending().await,
                }
            })
        }

        fn wifi_info<'a>(&self, _: &'a str) -> DeviceTask<'a, WifiInfo> {
            let rx = self.wifi_rx.lock().unwrap().pop_front();
            Box::pin(async move {
                match rx {
                    Some(rx) => rx.recv().await.unwrap(),
                    None => std::future::pending().await,
                }
            })
        }

        fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>> {
            unimplemented!()
        }
        fn props<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
            unimplemented!()
        }
        fn permissions(&self, _: &str) -> Result<Vec<DevicePermission>, String> {
            unimplemented!()
        }
        fn framework_signature<'a>(
            &self,
            _: &'a str,
            _: SignatureReporter,
        ) -> DeviceTask<'a, SignatureInfo> {
            unimplemented!()
        }
        fn disks<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DiskInfo>> {
            unimplemented!()
        }
        fn installed_apps<'a>(&self, _: &'a str, _: AppInventoryReporter) -> DeviceTask<'a, ()> {
            unimplemented!()
        }
        fn app_icons<'a>(
            &self,
            _: &'a str,
            _: &'a [String],
        ) -> DeviceTask<'a, Vec<Option<AppIcon>>> {
            unimplemented!()
        }
        fn files<'a>(&self, _: &'a str, _: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
            unimplemented!()
        }
        fn pick_local_files(&self) -> Vec<String> {
            unimplemented!()
        }
        fn pick_local_folders(&self) -> Vec<String> {
            unimplemented!()
        }
        fn pick_local_destination(&self) -> Option<String> {
            unimplemented!()
        }
        fn file_access<'a>(
            &self,
            _: &'a str,
            _: &'a str,
            _: Option<&'a str>,
        ) -> DeviceTask<'a, crate::device::FileAccess> {
            unreachable!()
        }
        fn transfer_file<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: &'a str,
            _: crate::device::FileOperation,
            _: bool,
        ) -> DeviceTask<'a, crate::device::FileOutcome> {
            unreachable!()
        }
        fn delete_file<'a>(&self, _: &'a str, _: &'a str, _: bool) -> DeviceTask<'a, ()> {
            unreachable!()
        }
        fn create_dir<'a>(&self, _: &'a str, _: &'a str) -> DeviceTask<'a, ()> {
            unreachable!()
        }
        fn install_apk<'a>(&self, _: &'a str, _: &'a str) -> DeviceTask<'a, ()> {
            unimplemented!()
        }
        fn push_files<'a>(
            &self,
            _: &'a str,
            _: &'a str,
            _: Vec<String>,
            _: TransferReporter,
            _: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            unimplemented!()
        }
        fn pull_files<'a>(
            &self,
            _: &'a str,
            _: Vec<PullSource>,
            _: &'a str,
            _: TransferReporter,
            _: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            unimplemented!()
        }
        fn runtime<'a>(&self, _: &'a str) -> DeviceTask<'a, RuntimeInfo> {
            unimplemented!()
        }
        fn process_apps(&self, _: &str) -> Result<ProcessApps, String> {
            unimplemented!()
        }
        fn restart_process(&self, _: &str, _: &ProcessInfo) -> Result<RestartOutcome, String> {
            unimplemented!()
        }
        fn kill_process(&self, _: &str, _: &ProcessInfo) -> Result<StopOutcome, String> {
            unimplemented!()
        }
        fn process_detail<'a>(
            &self,
            _: &'a str,
            _: &'a ProcessInfo,
        ) -> DeviceTask<'a, Option<ProcessDetail>> {
            unimplemented!()
        }
        fn clear_app_data(&self, _: &str, _: &str, _: u32) -> Result<(), String> {
            unimplemented!()
        }
        fn uninstall_app(&self, _: &str, _: &str, _: u32) -> Result<(), String> {
            unimplemented!()
        }
        fn action(&self, _: &str, _: &str) -> Result<(), String> {
            unimplemented!()
        }
        fn connect_wifi<'a>(&self, _: &'a str) -> DeviceTask<'a, String> {
            unimplemented!()
        }
        fn wifi_history(&self) -> Vec<String> {
            unimplemented!()
        }
        fn delete_wifi_address(&self, _: &str) -> Result<(), String> {
            unimplemented!()
        }
        fn setting(&self, _: &str) -> Option<String> {
            unimplemented!()
        }
        fn save_setting(&self, _: &str, _: &str) {}
    }

    fn sample_props() -> Vec<DeviceProp> {
        [
            ("ro.product.model", "Pixel 7"),
            ("ro.serialno", "emulator-5554"),
            ("ro.build.version.release", "17"),
            ("ro.product.cpu.abi", "arm64-v8a"),
            ("ro.build.type", "user"),
            ("ro.build.fingerprint", "google/panther:17"),
        ]
        .into_iter()
        .map(|(key, value)| DeviceProp {
            key: key.into(),
            value: value.into(),
        })
        .collect()
    }

    fn open_tab(
        cx: &mut gpui_kit::TestAppContext,
        backend: Arc<StreamBackend>,
    ) -> (gpui_kit::gpui::AnyWindowHandle, Entity<OverviewTab>) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        crate::test_window::open_test_window(
            cx,
            Some(size(px(1100.), px(800.))),
            move |_window, cx| cx.new(move |_| OverviewTab::new(backend)),
        )
    }

    fn texts(window: &Window) -> Vec<String> {
        crate::resource::text::rendered_texts(window)
    }

    fn has_text(window: &Window, want: &str) -> bool {
        texts(window).iter().any(|t| t == want)
    }

    #[gpui_kit::test]
    fn info_rows_render_titles_skeletons_and_warnings_independently(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let backend = Arc::new(StreamBackend::default());
        let (window, tab) = open_tab(cx, backend);
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("192.168.1.36:5555".into());
                tab.props = LoadState::Loading;
                tab.wifi = LoadState::Loading;
                cx.notify();
            });
            window.render_frame(cx);
            assert!(window.try_find("overview-row-wifi-ip").is_some());
            assert!(window.try_find("overview-row-wifi-mac").is_some());
            // 传输方式不等 adb，序列号含 ':' 直接显示 WiFi
            assert!(has_text(window, "WiFi"));
            assert!(window.try_find("overview-row-model-skeleton").is_some());
            assert!(window.try_find("overview-row-wifi-ip-skeleton").is_some());
            assert!(window.try_find("overview-row-wifi-mac-skeleton").is_some());
            assert!(window.try_find("overview-info-retry").is_none());

            // getprop 先回来：6 行出值，WiFi 两行继续显示自己的骨架
            tab.update(cx, |tab, cx| {
                tab.props = LoadState::Ready(sample_props());
                cx.notify();
            });
            window.render_frame(cx);
            assert!(has_text(window, "Pixel 7"));
            assert!(window.try_find("overview-row-model-skeleton").is_none());
            assert!(window.try_find("overview-row-wifi-ip-skeleton").is_some());
            assert!(window.try_find("overview-info-retry").is_none());

            // WiFi 未连接：IP 行警告，MAC 行有兜底值正常显示
            tab.update(cx, |tab, cx| {
                tab.wifi = LoadState::Ready(WifiInfo {
                    ip: None,
                    mac: Some("aa:bb:cc:dd:ee:ff".into()),
                });
                cx.notify();
            });
            window.render_frame(cx);
            assert!(window.try_find("overview-row-wifi-ip-warning").is_some());
            assert!(has_text(window, text::text(DeviceText::WifiDisconnected)));
            assert!(window.try_find("overview-row-wifi-mac-warning").is_none());
            assert!(has_text(window, "aa:bb:cc:dd:ee:ff"));
            assert!(window.try_find("overview-info-retry").is_some());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn reload_streams_groups_and_retry_reruns_failed_state(cx: &mut gpui_kit::TestAppContext) {
        let backend = Arc::new(StreamBackend::default());
        let (props_tx1, props_rx1) = async_channel::bounded(1);
        let (wifi_tx1, wifi_rx1) = async_channel::bounded(1);
        backend.props_rx.lock().unwrap().push_back(props_rx1);
        backend.wifi_rx.lock().unwrap().push_back(wifi_rx1);

        let (window, tab) = open_tab(cx, backend.clone());
        cx.update_window(window, |_, _, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("emulator-5554".into());
                tab.reload(cx);
            });
        })
        .unwrap();

        // WiFi 组先返回（IP 拿不到但 MAC 有）：WiFi 行先出结果，属性行仍在骨架
        wifi_tx1
            .try_send(Ok(WifiInfo {
                ip: None,
                mac: Some("02:15:b2:00:00:00".into()),
            }))
            .unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(has_text(window, "02:15:b2:00:00:00"));
            assert!(window.try_find("overview-row-wifi-ip-warning").is_some());
            assert!(window.try_find("overview-row-model-skeleton").is_some());
        })
        .unwrap();

        // getprop 返回失败：6 属性行警告，WiFi MAC 保持正常，出现重试按钮
        props_tx1.try_send(Err("boom".into())).unwrap();
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("overview-row-model-warning").is_some());
            assert!(has_text(window, text::text(DeviceText::InfoRowFailed)));
            assert!(has_text(window, "02:15:b2:00:00:00"));

            // 点击重试：所有行回到单行骨架，重跑全部组
            window.click("overview-info-retry", cx);
            window.render_frame(cx);
            assert!(window.try_find("overview-row-model-skeleton").is_some());
            assert!(window.try_find("overview-row-wifi-mac-skeleton").is_some());
        })
        .unwrap();
        drop((props_tx1, wifi_tx1));
    }
}
