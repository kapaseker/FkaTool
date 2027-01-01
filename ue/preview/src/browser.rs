use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

use gpui_kit::AppContext;
use gpui_kit::gpui::{
    self, AnyWindowHandle, Application, ApplicationHandle, Context, Entity, IntoElement,
    ParentElement, Render, Styled, Task, Window, WindowOptions, px,
};
use gpui_kit::web::{CanvasFontFallback, WebBackendPreference, WebPlatform};
use wasm_bindgen::prelude::*;

use crate::{
    apk::example,
    apk_page::ApkPage,
    demo_apk::{ApkScenario, DemoApkBackend},
    demo_db::{DemoRepoBackend, Git, Manifest},
    demo_device::{DemoDeviceBackend, DetailScenario, OverviewScenario, Scenario},
    demo_launcher::DemoLauncherBackend,
    demo_update::DemoUpdateBackend,
    device_page::{DevicePage, Tab},
    repo::RepoPage,
    resource::{
        assets::Assets,
        icons::Icon,
        strings,
        text::{self, ShellText},
    },
    settings::SettingsPage,
    startup::StartupPage,
    ui::{
        self, metrics, rail,
        state::LoadState,
        status_bar, toast,
        tools::{ToolReport, ToolStatus, ToolsDialog},
    },
    update::{RetryKind, UpdateController, UpdateState},
};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = localStorage, js_name = getItem)]
    fn load_setting(key: &str) -> Result<Option<String>, JsValue>;
    #[wasm_bindgen(catch, js_namespace = localStorage, js_name = setItem)]
    fn save_setting(key: &str, value: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_namespace = location, js_name = reload)]
    pub(crate) fn restart();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Device,
    Startup,
    Apk,
    Repo,
    Settings,
}

struct BrowserFrame {
    page: Page,
    device: Entity<DevicePage>,
    repo: Entity<RepoPage>,
    startup: Entity<StartupPage>,
    apk: Entity<ApkPage>,
    settings: Entity<SettingsPage>,
    update: Entity<UpdateController>,
    tools: LoadState<ToolReport>,
    tools_dialog: ToolsDialog,
    tools_task: Option<Task<()>>,
}

impl BrowserFrame {
    fn refresh_tools(&mut self, cx: &mut Context<Self>) {
        self.tools = LoadState::Loading;
        cx.notify();
        self.tools_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let report = demo_tools();
                toast::success(window, cx, report.summary());
                this.tools = LoadState::Ready(report);
                cx.notify();
            });
        }));
    }

    fn switch_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == page {
            return;
        }
        match self.page {
            Page::Device => self.device.update(cx, |page, cx| page.on_deactivate(cx)),
            Page::Startup => self.startup.update(cx, |page, _| page.on_deactivate()),
            Page::Apk => self.apk.update(cx, |page, _| page.on_deactivate()),
            Page::Settings => {}
            Page::Repo => self.repo.update(cx, |page, _| page.on_deactivate()),
        }
        self.page = page;
        match page {
            Page::Device => self.device.update(cx, |page, cx| page.on_activate(cx)),
            Page::Startup => self.startup.update(cx, |page, cx| page.on_activate(cx)),
            Page::Apk => self.apk.update(cx, |page, cx| page.on_activate(cx)),
            Page::Settings => {}
            Page::Repo => self.repo.update(cx, |page, cx| page.on_activate(cx)),
        }
        cx.notify();
    }
}

impl Render for BrowserFrame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = ui::theme::app(cx);
        let items = [
            (
                Page::Device,
                "rail-device",
                Icon::Phone,
                ShellText::NavDevice,
            ),
            (
                Page::Startup,
                "rail-startup",
                Icon::Rocket,
                ShellText::NavStartup,
            ),
            (Page::Apk, "rail-apk", Icon::Shield, ShellText::NavApk),
            (Page::Repo, "rail-repo", Icon::Git, ShellText::NavRepo),
        ];
        let mut rail_items = items
            .into_iter()
            .map(|(page, id, icon, label)| {
                rail::rail_item(
                    id,
                    icon,
                    text::text(label),
                    self.page == page,
                    &t,
                    cx.listener(move |this, _, _, cx| this.switch_page(page, cx)),
                )
                .into_any_element()
            })
            .collect::<Vec<_>>();
        rail_items.push(gpui::div().flex_1().into_any_element());
        rail_items.push(
            rail::rail_item(
                "rail-settings",
                Icon::Setting,
                text::text(ShellText::NavSettings),
                self.page == Page::Settings,
                &t,
                cx.listener(|this, _, _, cx| this.switch_page(Page::Settings, cx)),
            )
            .into_any_element(),
        );
        let navigation = rail::rail(rail_items, &t);
        let page = match self.page {
            Page::Device => self.device.clone().into_any_element(),
            Page::Startup => self.startup.clone().into_any_element(),
            Page::Apk => self.apk.clone().into_any_element(),
            Page::Settings => self.settings.clone().into_any_element(),
            Page::Repo => self.repo.clone().into_any_element(),
        };
        let badges = self
            .tools
            .ready()
            .map(ToolReport::badges)
            .unwrap_or_default();
        let (device_label, device_connected) = self.device.read(cx).status_bar_state();
        let device_dialogs = if self.page == Page::Device {
            Vec::new()
        } else {
            self.device.update(cx, |page, cx| page.dialogs(&t, cx))
        };
        let refresh = cx.listener(|frame, _, _, cx| frame.refresh_tools(cx));
        let tools_dialog = self.tools_dialog.render(
            &self.tools,
            &t,
            cx,
            |frame| &mut frame.tools_dialog,
            refresh,
        );
        let update_version = self
            .update
            .read(cx)
            .pending_version()
            .map(gpui::SharedString::from);
        let update_dialog = self.update.update(cx, |update, cx| update.dialog(&t, cx));
        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .text_size(gpui::px(metrics::TEXT_MD))
            .line_height(gpui::relative(metrics::TEXT_LINE_HEIGHT))
            .bg(t.bg)
            .font_family(t.sans.clone())
            .text_color(t.text)
            .child(
                gpui::div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(navigation)
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .overflow_hidden()
                            .child(page),
                    ),
            )
            .child(status_bar::status_bar(
                &t,
                &badges,
                status_bar::DeviceStatus {
                    label: device_label,
                    connected: device_connected,
                },
                cx.listener(|frame, _, window, cx| frame.tools_dialog.open(window, cx)),
                cx.listener(|frame, _, window, cx| {
                    frame
                        .device
                        .update(cx, |page, cx| page.open_dialog(window, cx));
                }),
                update_version,
                cx.listener(|frame, _, window, cx| {
                    frame
                        .update
                        .update(cx, |update, cx| update.open_install_dialog(window, cx));
                }),
            ))
            .children(device_dialogs)
            .children(tools_dialog)
            .children(update_dialog)
    }
}

fn demo_tools() -> ToolReport {
    ToolReport {
        items: [
            (
                strings::TOOL_ADB,
                Some("1.0.41"),
                "C:\\Android\\Sdk\\platform-tools\\adb.exe",
            ),
            (
                strings::TOOL_KEYTOOL,
                Some("21.0.10"),
                "C:\\Program Files\\Java\\jdk-21\\bin\\keytool.exe",
            ),
            (
                strings::TOOL_APKSIGNER,
                Some("35.0.0"),
                "C:\\Android\\Sdk\\build-tools\\35.0.0\\apksigner.bat",
            ),
            (strings::TOOL_AAPT2, None, ""),
            (
                strings::TOOL_GIT,
                Some("2.53.0"),
                "C:\\Program Files\\Git\\cmd\\git.exe",
            ),
        ]
        .into_iter()
        .map(|(name, version, path)| ToolStatus {
            name,
            ok: version.is_some(),
            version: version.map(str::to_owned),
            path: path.into(),
        })
        .collect(),
    }
}

struct PreviewPages {
    window: AnyWindowHandle,
    frame: Entity<BrowserFrame>,
    device: (Arc<DemoDeviceBackend>, Entity<DevicePage>),
    repo: (Arc<DemoRepoBackend>, Entity<RepoPage>),
    startup: (Arc<DemoLauncherBackend>, Entity<StartupPage>),
    apk: (Arc<DemoApkBackend>, Entity<ApkPage>),
}

thread_local! {
    static APP: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
    static PAGE: RefCell<Option<PreviewPages>> = const { RefCell::new(None) };
}

#[wasm_bindgen]
pub fn start() {
    console_error_panic_hook::set_once();
    gpui_kit::platform::web_init();
    let platform = WebPlatform::new_with_backend_and_font_fallback(
        false,
        WebBackendPreference::Auto,
        CanvasFontFallback::EmojiAndCjk,
    );
    let handle = Application::with_platform(Rc::new(platform))
        .with_assets(Assets)
        .run_embedded(move |cx| {
            // MiSans 由共用 ui::init 内嵌注册，预览无需加载外部字体。
            let repo_backend = Arc::new(DemoRepoBackend::default());
            let mut device_backend = DemoDeviceBackend::default();
            device_backend.executor = Some(cx.background_executor().clone());
            let device_backend = Arc::new(device_backend);
            let startup_backend = Arc::new(DemoLauncherBackend::default());
            let apk_backend = Arc::new(DemoApkBackend::new(cx.background_executor().clone()));
            repo_backend.set_populated(true);
            startup_backend.set_populated(true);
            // 0.13 起 open_window 异步：窗口在后续循环轮次打开，故在 spawn 中
            // await 后再写入 PAGE，`ready()` 会自然等到窗口就绪。
            cx.spawn(async move |cx| {
                let (rb, db, sb, ab) = (
                    repo_backend.clone(),
                    device_backend.clone(),
                    startup_backend.clone(),
                    apk_backend.clone(),
                );
                let task = cx.update(|cx| {
                    gpui_kit::init(cx);
                    ui::init(cx);
                    gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                        let update = cx.new(|cx| {
                            UpdateController::new(std::sync::Arc::new(DemoUpdateBackend), cx)
                        });
                        let settings = cx.new(|cx| {
                            let saved = load_setting("fkatool.theme").ok().flatten();
                            SettingsPage::new(
                                saved.as_deref(),
                                |mode| save_setting("fkatool.theme", mode).is_ok(),
                                update.clone(),
                                window,
                                cx,
                            )
                        });
                        let device = cx.new(|cx| DevicePage::new(db.clone(), window, cx));
                        let repo = cx.new(|cx| RepoPage::new(rb.clone(), window, cx));
                        let startup = cx.new(|cx| StartupPage::new(sb.clone(), window, cx));
                        let apk = cx.new(|_| ApkPage::new(ab.clone()));
                        device.update(cx, |page, cx| page.on_activate(cx));
                        // 原型打开即进入正常页面：首个列表结果到达时补选首台在线设备。
                        device.update(cx, |page, _| page.preview_autoselect_online());
                        cx.new(|cx| {
                            cx.observe(&device, |this: &mut BrowserFrame, page, cx| {
                                let serial = page.read(cx).selected_serial().map(str::to_owned);
                                this.apk.update(cx, |page, cx| page.set_device(serial, cx));
                                cx.notify();
                            })
                            .detach();
                            BrowserFrame {
                                page: Page::Device,
                                settings,
                                update,
                                device,
                                repo,
                                startup,
                                apk,
                                tools: LoadState::Ready(demo_tools()),
                                tools_dialog: ToolsDialog::new(cx),
                                tools_task: None,
                            }
                        })
                    })
                })
                .await
                .expect("open preview window");
                let (window, frame) = task;
                cx.update(|cx| {
                    let pages = frame.read(cx);
                    PAGE.with_borrow_mut(|slot| {
                        *slot = Some(PreviewPages {
                            window,
                            frame: frame.clone(),
                            device: (device_backend, pages.device.clone()),
                            repo: (repo_backend, pages.repo.clone()),
                            startup: (startup_backend, pages.startup.clone()),
                            apk: (apk_backend, pages.apk.clone()),
                        })
                    });
                });
            })
            .detach();
        });
    APP.with_borrow_mut(|slot| *slot = Some(handle));
}

#[wasm_bindgen]
pub fn ready() -> bool {
    PAGE.with_borrow(Option::is_some)
}

#[wasm_bindgen]
pub fn show_toast(scenario: &str) {
    use toast::{TaskResult, TaskToast};

    with_preview(|pages, cx| {
        let _ = cx.update_window(pages.window, |_, window, cx| {
            let (result, title, detail, failures) = match scenario {
                "success" => return toast::success(window, cx, "已复制设备序列号"),
                "error" => return toast::error(window, cx, "连接失败，请检查设备地址"),
                "info" => return toast::info(window, cx, "正在刷新设备列表"),
                "done" => (
                    TaskResult::Success,
                    "推送完成",
                    "emulator-5554 · 成功 3 项，失败 0 项",
                    vec![],
                ),
                "failed" => (
                    TaskResult::Error,
                    "推送完成",
                    "emulator-5554 · 成功 1 项，失败 2 项",
                    vec!["report.pdf：权限不足".into(), "notes.txt：设备离线".into()],
                ),
                "cancelled" => (
                    TaskResult::Cancelled,
                    "已取消",
                    "emulator-5554 · 已推送 1/3 项",
                    vec![],
                ),
                _ => return,
            };
            if let Some(task) = TaskToast::start_indeterminate(window, cx, title, detail) {
                task.finish(result, title, detail, failures, cx);
            }
        });
    });
}

#[wasm_bindgen]
pub fn set_device_scenario(scope: &str, state: &str) {
    if scope == "unplug" {
        let on = state == "on";
        with_preview(|pages, cx| {
            let (backend, page) = &pages.device;
            *backend.unplugged.lock().unwrap() = on;
            if on {
                // 模拟拔线：强刷属性 Tab，失败后由 DevicePage 用设备列表核实并纠正状态栏。
                page.update(cx, |page, cx| {
                    page.preview_set_tab(Tab::Props, cx);
                    page.refresh_preview_tab(Tab::Props, cx);
                });
            } else {
                page.update(cx, |page, cx| page.refresh_devices(cx));
            }
        });
        return;
    }
    if scope == "overview" {
        let scenario = match state {
            "normal" => OverviewScenario::Normal,
            "loading" => OverviewScenario::Loading,
            "error" => OverviewScenario::Error,
            "wifi-disconnected" => OverviewScenario::WifiDisconnected,
            "partial-error" => OverviewScenario::PartialError,
            _ => return,
        };
        with_preview(|pages, cx| {
            let (backend, page) = &pages.device;
            *backend.overview.lock().unwrap() = scenario;
            pages
                .frame
                .update(cx, |frame, cx| frame.switch_page(Page::Device, cx));
            page.update(cx, |page, cx| {
                page.preview_set_tab(Tab::Overview, cx);
                page.refresh_preview_tab(Tab::Overview, cx);
            });
        });
        return;
    }
    if scope == "runtime-detail" {
        let scenario = match state {
            "normal" => DetailScenario::Normal,
            "loading" => DetailScenario::Loading,
            "error" => DetailScenario::Error,
            "gone" => DetailScenario::Gone,
            "sparse" => DetailScenario::Sparse,
            _ => return,
        };
        with_preview(|pages, cx| {
            let (backend, page) = &pages.device;
            *backend.detail.lock().unwrap() = scenario;
            backend.reset_detail_tick();
            pages
                .frame
                .update(cx, |frame, cx| frame.switch_page(Page::Device, cx));
            page.update(cx, |page, cx| page.preview_reload_perf_detail(cx));
        });
        return;
    }
    let scenario = match state {
        "normal" | "nomatch" | "transfer-error" | "names-loading" | "drag-in" | "unselected" => {
            Scenario::Normal
        }
        "loading" | "connecting" => Scenario::Loading,
        "empty" => Scenario::Empty,
        "error" => Scenario::Error,
        _ => return,
    };
    with_preview(|pages, cx| {
        let (backend, page) = &pages.device;
        if scope == "files" {
            *backend.transfer_failure.lock().unwrap() = state == "transfer-error";
            if state == "drag-in" {
                *backend.files.lock().unwrap() = scenario;
                pages.frame.update(cx, |frame, cx| frame.switch_page(Page::Device, cx));
                page.update(cx, |page, cx| page.set_preview_file_drag(true, cx));
                return;
            }
            page.update(cx, |page, cx| page.set_preview_file_drag(false, cx));
        }
        if scope == "apps" {
            *backend.app_names_loading.lock().unwrap() = state == "names-loading";
        }
        if scope == "device" {
            *backend.devices.lock().unwrap() = scenario;
            // 正常 = 列表有设备且自动选中首台在线；未选中 = 驻留「请先选择设备」空态。
            match state {
                "normal" => page.update(cx, |page, _| page.preview_autoselect_online()),
                "unselected" => page.update(cx, |page, cx| page.preview_unselect_device(cx)),
                _ => {}
            }
            page.update(cx, |page, cx| page.refresh_devices(cx));
            return;
        }
        if scope == "signature" {
            *backend.signature.lock().unwrap() = scenario;
            pages
                .frame
                .update(cx, |frame, cx| frame.switch_page(Page::Device, cx));
            page.update(cx, |page, cx| page.preview_signature(cx));
            return;
        }
        if scope == "wifi" {
            *backend.wifi.lock().unwrap() = scenario;
            pages
                .frame
                .update(cx, |frame, cx| frame.switch_page(Page::Device, cx));
            let _ = cx.update_window(pages.window, |_, window, cx| {
                page.update(cx, |page, cx| {
                    page.open_wifi(window, cx);
                    if state != "normal" {
                        page.connect_wifi("192.168.1.36:5555".into(), window, cx);
                    }
                });
            });
            return;
        }
        let (state_slot, tab) = match scope {
            "props" => (&backend.props, Tab::Props),
            "disk" => (&backend.disks, Tab::Disk),
            "files" => (&backend.files, Tab::Files),
            "runtime" => (&backend.runtime, Tab::Perf),
            "apps" => (&backend.apps, Tab::Apps),
            _ => return,
        };
        *state_slot.lock().unwrap() = scenario;
        let _ = cx.update_window(pages.window, |_, window, cx| {
            page.update(cx, |page, cx| {
                if tab == Tab::Props {
                    page.set_preview_property_search(
                        if state == "nomatch" {
                            "不存在的属性"
                        } else {
                            ""
                        },
                        window,
                        cx,
                    );
                }
                // 演示态直达：未选设备时自动选中第一台在线设备，跳过设备弹窗。
                page.preview_set_tab(tab, cx);
                page.refresh_preview_tab(tab, cx);
            });
        });
    });
}

/// 原型验证辅助：直接切换设备页 Tab（overview/props/disk/files/perf/apps）。
#[wasm_bindgen]
pub fn set_device_tab(tab: &str) {
    let target = match tab {
        "overview" => Tab::Overview,
        "props" => Tab::Props,
        "disk" => Tab::Disk,
        "files" => Tab::Files,
        "perf" => Tab::Perf,
        "apps" => Tab::Apps,
        _ => return,
    };
    with_preview(|pages, cx| {
        let (backend, page) = &pages.device;
        let _ = backend;
        pages
            .frame
            .update(cx, |frame, cx| frame.switch_page(Page::Device, cx));
        page.update(cx, |page, cx| page.preview_set_tab(target, cx));
    });
}

#[wasm_bindgen]
pub fn set_startup_populated(populated: bool) {
    with_preview(|pages, cx| {
        let (backend, page) = &pages.startup;
        backend.set_populated(populated);
        page.update(cx, |page, cx| page.on_activate(cx));
    });
}

#[wasm_bindgen]
pub fn set_apk(scenario: &str) {
    let scenario = match scenario {
        "normal" => ApkScenario::Normal,
        "loading" => ApkScenario::Loading,
        "error" => ApkScenario::Error,
        _ => return,
    };
    with_preview(|pages, cx| {
        let (backend, page) = &pages.apk;
        backend.set_scenario(scenario);
        page.update(cx, |page, cx| page.open_path(example::PATH.into(), cx));
    });
}

#[wasm_bindgen]
pub fn set_populated(populated: bool) {
    update_page(|backend, page, cx| {
        backend.set_populated(populated);
        page.on_activate(cx);
    });
}

#[wasm_bindgen]
pub fn set_manifest(scenario: &str) {
    let scenario = match scenario {
        "normal" => Manifest::Normal,
        "loading" => Manifest::Loading,
        "scan" => Manifest::Scanning,
        "missing" => Manifest::Missing,
        "error" => Manifest::Failed,
        _ => return,
    };
    update_page(|backend, page, cx| {
        backend.set_manifest(scenario);
        page.refresh_manifest(cx);
    });
}

#[wasm_bindgen]
pub fn set_git(scenario: &str) {
    let scenario = match scenario {
        "loading" => Git::Loading,
        "clean" => Git::Clean,
        "dirty" => Git::Dirty,
        _ => return,
    };
    update_page(|backend, page, cx| {
        backend.set_git(scenario);
        page.refresh_git_status(cx);
    });
}

#[wasm_bindgen]
pub fn set_update_scenario(state: &str) {
    let state = match state {
        "idle" => UpdateState::Idle,
        "checking" => UpdateState::Checking,
        "uptodate" => UpdateState::UpToDate,
        "downloading" => UpdateState::Downloading {
            version: "0.3.0".into(),
            ratio: Some(0.45),
        },
        "ready" => UpdateState::Ready {
            version: "0.3.0".into(),
        },
        "installing" => UpdateState::Installing {
            version: "0.3.0".into(),
        },
        "failed" => UpdateState::Failed {
            message: "GitHub 返回 HTTP 403".into(),
            retry: RetryKind::Check,
        },
        _ => return,
    };
    with_preview(|pages, cx| {
        pages.frame.update(cx, |frame, cx| {
            frame.switch_page(Page::Settings, cx);
            frame
                .update
                .update(cx, |update, cx| update.preview_set_state(state, cx));
        });
    });
}

fn update_page(update: impl FnOnce(&DemoRepoBackend, &mut RepoPage, &mut Context<RepoPage>)) {
    with_preview(|pages, cx| {
        let (backend, page) = &pages.repo;
        page.update(cx, |page, cx| update(backend, page, cx));
    });
}

fn with_preview(update: impl FnOnce(&PreviewPages, &mut gpui::App)) {
    PAGE.with_borrow(|slot| {
        if let Some(pages) = slot {
            APP.with_borrow(|app| {
                app.as_ref().unwrap().update(|cx| update(pages, cx));
            });
        }
    });
}
