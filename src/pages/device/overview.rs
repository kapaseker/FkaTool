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

use crate::device::{DeviceBackend, DeviceProp, SignatureInfo, SignatureProgress};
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
    signature: LoadState<SignatureInfo>,
    generation: u64,
    task: Option<Task<()>>,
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
            signature: LoadState::Idle,
            generation: 0,
            task: None,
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
        self.task = None;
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
        cx.notify();

        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.overview_props(&serial).await })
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
        })
    }

    fn info_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> impl IntoElement {
        let head = panel::head(
            t,
            panel::title(text::text(DeviceText::DeviceInfoTitle), t),
            gpui::div(),
        );

        let body: Div = match &self.props {
            LoadState::Idle | LoadState::Loading => gpui::div()
                .p(px(14.))
                .child(table::skeleton(t, &[0.5, 0.7, 0.45, 0.6, 0.3])),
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
                            text::text(DeviceText::TransportWifi)
                        } else {
                            text::text(DeviceText::TransportUsb)
                        }
                    })
                    .unwrap_or("-");
                // 原型 .kv 行直接铺满面板体（行自带 12px 左右内边距）。
                let mut rows = gpui::div().flex().flex_col();
                for (label, value, mono) in [
                    ("型号", self.value("ro.product.model"), false),
                    ("序列号", self.value("ro.serialno"), true),
                    (
                        "Android 版本",
                        self.value("ro.build.version.release"),
                        false,
                    ),
                    ("处理器架构", self.value("ro.product.cpu.abi"), false),
                    ("系统版本类型", self.value("ro.build.type"), false),
                    ("系统版本标识", self.value("ro.build.fingerprint"), true),
                ] {
                    rows = rows.child(panel::kv(
                        label,
                        value.unwrap_or_else(|| "-".to_string()),
                        t,
                        mono,
                    ));
                }
                rows = rows.child(panel::kv(
                    text::text(DeviceText::TransportLabel),
                    transport.to_string(),
                    t,
                    false,
                ));
                rows
            }
        };

        panel::panel(t)
            .child(head)
            .child(body)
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
                    .font_family(t.mono.clone())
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
            .text_size(px(11.))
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
                    .font_family(t.mono.clone())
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

fn signature_row(
    label: &'static str,
    value: String,
    t: &theme::AppTokens,
    action: Option<AnyElement>,
) -> Div {
    // 原型 .sig-row：36px 行高、12px 内边距、分隔线；标签 64px 10px 弱色。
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
                .text_size(px(10.))
                .font_family(t.mono.clone())
                .text_color(t.text_weak)
                .child(label),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(11.))
                .font_family(t.mono.clone())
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

#[cfg(test)]
mod scroll_tests {
    use super::*;
    use gpui_kit::gpui::{Bounds, WindowBounds, WindowOptions, point, size};
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn signature_progress_states(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(1000.), px(800.)),
                    })),
                    ..Default::default()
                },
                cx,
                |_window, cx| {
                    let backend = Arc::new(crate::device::NativeDeviceBackend::new(Arc::new(
                        crate::db::Db::in_memory().unwrap(),
                    )));
                    cx.new(|_| OverviewTab::new(backend))
                },
            )
            .unwrap()
        });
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
        let (window, tab) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(1200.), px(260.)),
                    })),
                    ..Default::default()
                },
                cx,
                |_window, cx| {
                    let backend = Arc::new(crate::device::NativeDeviceBackend::new(Arc::new(
                        crate::db::Db::in_memory().unwrap(),
                    )));
                    cx.new(|_cx| OverviewTab::new(backend))
                },
            )
            .unwrap()
        });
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
