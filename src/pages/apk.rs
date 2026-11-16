use std::collections::HashMap;
use std::path::Path;

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, CursorStyle, DispatchPhase, Div, ElementId, Hsla,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, Render, ScrollHandle, StatefulInteractiveElement, Styled, Task, Window,
    point, px,
};

use crate::app::scroll_arrow;
use crate::platform;
use crate::platform::{ApkComponent, ApkManifest, PackagePermissionStatus};
use crate::resource::icons::Icon;
use crate::resource::strings;
use crate::ui::state::LoadState;
use crate::ui::{button, panel, table, theme, toast};

/// 当前设备上的权限授予状态；`Idle` 表示无设备或清单未就绪，不显示状态列。
#[derive(Default, Clone, PartialEq, Eq)]
enum GrantState {
    #[default]
    Idle,
    Loading,
    NotInstalled,
    Ready(HashMap<String, bool>),
    Failed(String),
}

/// APK 页：选择 APK + 签名信息 + 组件与入口 + 声明权限。
#[derive(Default)]
pub struct ApkPage {
    apk_path: Option<String>,
    signature: LoadState<(String, String)>,
    manifest: LoadState<ApkManifest>,
    grants: GrantState,
    device: Option<String>,
    generation: u64,
    task: Option<Task<()>>,
    grants_generation: u64,
    grants_task: Option<Task<()>>,
    /// APK 页内容滚动句柄，竖向自绘滚动条与它联动。
    scroll: ScrollHandle,
    /// 竖向滚动条滑块拖拽：`Some(抓取点在滑块内的纵向偏移，窗口像素)`。
    scroll_drag: Option<f32>,
    /// 内容是否高过视口，竖向滚动条的显示依据。在 prepaint 里按实测高度更新：
    /// `max_offset` 要到 paint 结束才写入句柄，渲染时读到的是上一帧的值，
    /// 内容加载完的那一帧会误判为「不溢出」，条带就永远补不出来。
    scroll_overflow: bool,
}

impl ApkPage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("apk: activate");
        cx.notify();
    }

    pub fn on_deactivate(&mut self) {
        log::info!("apk: deactivate");
        self.task = None;
        self.grants_task = None;
    }

    /// 当前设备变化时只重查授予状态，不重读 APK。
    pub fn set_device(&mut self, device: Option<String>, cx: &mut Context<Self>) {
        if self.device == device {
            return;
        }
        self.device = device;
        self.refresh_grants(cx);
        cx.notify();
    }

    /// ui-test 专用：跳过系统文件对话框直接读取指定路径。
    #[cfg(feature = "ui-test")]
    pub fn open_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.apk_path = Some(path.clone());
        self.read_file(path, cx);
    }

    /// ui-test 专用：注入清单与授予状态展示数据，用于真窗口核对面板排版。
    #[cfg(feature = "ui-test")]
    pub fn load_fixture(&mut self, cx: &mut Context<Self>) {
        self.apk_path = Some("E:\\FkaSamples\\demo-app-release.apk".into());
        self.signature = LoadState::Ready((
            "3f2c9a1d8b7e6f5a4c3d2e1f0a9b8c7d6e5f4a3b".into(),
            "9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b".into(),
        ));
        self.manifest = LoadState::Ready(ApkManifest {
            package: "com.example.demo".into(),
            application: Some("com.example.demo.DemoApp".into()),
            components: vec![
                ApkComponent {
                    kind: platform::ComponentKind::Activity,
                    name: "com.example.demo.MainActivity".into(),
                    exported: true,
                    entry: true,
                },
                ApkComponent {
                    kind: platform::ComponentKind::Activity,
                    name: "com.example.demo.SettingsActivity".into(),
                    exported: false,
                    entry: false,
                },
                ApkComponent {
                    kind: platform::ComponentKind::Service,
                    name: "com.example.demo.SyncService".into(),
                    exported: false,
                    entry: false,
                },
                ApkComponent {
                    kind: platform::ComponentKind::Receiver,
                    name: "com.example.demo.BootReceiver".into(),
                    exported: true,
                    entry: false,
                },
                ApkComponent {
                    kind: platform::ComponentKind::Provider,
                    name: "com.example.demo.DataProvider".into(),
                    exported: false,
                    entry: false,
                },
            ],
            permissions: {
                let mut permissions: Vec<String> = vec![
                    "android.permission.INTERNET".into(),
                    "android.permission.CAMERA".into(),
                    "android.permission.READ_PHONE_STATE".into(),
                    "com.example.demo.permission.SYNC".into(),
                ];
                // 真实 APK 的权限列表通常长于一屏，fixture 也铺这么长，才能核对竖向滚动条。
                permissions.extend(
                    (0..26).map(|index| format!("android.permission.EXTRA_{index:02}")),
                );
                permissions
            },
        });
        self.device = Some("emulator-5554".into());
        self.grants = GrantState::Ready(HashMap::from([
            ("android.permission.INTERNET".to_string(), true),
            ("android.permission.CAMERA".to_string(), false),
            ("android.permission.READ_PHONE_STATE".to_string(), true),
        ]));
        cx.notify();
    }

    fn pick_file(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .set_title(strings::SELECT_APK_FILE)
                        .add_filter(strings::FILE_FILTER_APK, &["apk"])
                        .pick_file()
                        .map(|path| path.to_string_lossy().to_string())
                })
                .await;
            let Some(path) = picked else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.apk_path = Some(path.clone());
                this.read_file(path, cx);
            });
        })
        .detach();
    }

    fn read_file(&mut self, path: String, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.signature = LoadState::Loading;
        self.manifest = LoadState::Loading;
        self.grants = GrantState::Idle;
        self.grants_generation += 1;
        self.grants_task = None;
        cx.notify();

        self.task = Some(cx.spawn(async move |this, cx| {
            let apk = Path::new(&path).to_path_buf();
            let signature = cx
                .background_spawn({
                    let apk = apk.clone();
                    async move { platform::get_apk_signature(&apk).map_err(|e| e.to_string()) }
                })
                .await;
            let manifest = cx
                .background_spawn(async move {
                    platform::read_apk_manifest(&apk).map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.signature = match signature {
                    Ok(signature) => LoadState::Ready(signature),
                    Err(error) => LoadState::Failed(error),
                };
                this.manifest = match manifest {
                    Ok(manifest) => LoadState::Ready(manifest),
                    Err(error) => LoadState::Failed(error),
                };
                this.refresh_grants(cx);
                cx.notify();
            });
        }));
    }

    fn refresh_grants(&mut self, cx: &mut Context<Self>) {
        self.grants_generation += 1;
        let generation = self.grants_generation;
        let Some(device) = self.device.clone() else {
            self.grants = GrantState::Idle;
            self.grants_task = None;
            return;
        };
        let Some(manifest) = self.manifest.ready() else {
            self.grants = GrantState::Idle;
            self.grants_task = None;
            return;
        };
        let package = manifest.package.clone();
        self.grants = GrantState::Loading;
        self.grants_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    platform::fetch_package_permissions(&device, &package).map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.grants_generation != generation {
                    return;
                }
                this.grants = match result {
                    Ok(PackagePermissionStatus::NotInstalled) => GrantState::NotInstalled,
                    Ok(PackagePermissionStatus::Installed(granted)) => GrantState::Ready(granted),
                    Err(error) => GrantState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.apk_path.clone() else {
            return;
        };
        self.read_file(path, cx);
    }

    // ---- 渲染 ----

    fn picker_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let head = panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(panel::title(strings::SELECT_APK_FILE, t))
                .child(panel::meta(strings::APK_FILTER_HINT, t)),
            gpui::div(),
        );

        let has_path = self.apk_path.is_some();
        let path_text = self
            .apk_path
            .clone()
            .unwrap_or_else(|| strings::APK_FILE_PLACEHOLDER.to_string());

        let body = gpui::div().p(px(14.)).child(
            gpui::div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    gpui::div()
                        .id("apk-path")
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .px(px(8.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(t.input_border)
                        .bg(t.input_bg)
                        .overflow_hidden()
                        .text_size(px(11.))
                        .font_family(t.mono.clone())
                        .text_color(if has_path {
                            t.text_secondary
                        } else {
                            t.text_placeholder
                        })
                        .text_ellipsis()
                        .child(path_text),
                )
                .child(probe(
                    "apk-pick",
                    button::secondary(
                        "apk-pick-button",
                        strings::SELECT_APK_FILE,
                        t,
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.pick_file(cx)),
                    )
                    .child(button::svg_icon(
                        Icon::Folder,
                        12.,
                        t.text_secondary,
                    )),
                )),
        );

        panel::panel(t).child(head).child(body)
    }

    fn signature_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.signature {
            LoadState::Idle => None,
            LoadState::Loading => Some(
                panel::panel(t)
                    .child(panel::head(
                        t,
                        panel::title(strings::APK_SIGNATURE_TITLE, t),
                        panel::meta(strings::TOOL_APKSIGNER, t),
                    ))
                    .child(
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .p(px(14.))
                            .child(
                                gpui::div()
                                    .text_size(px(11.))
                                    .font_family(t.mono.clone())
                                    .text_color(t.text_weak)
                                    .child(strings::READING_SIGNATURE),
                            )
                            .child(table::skeleton(t, &[0.62, 0.9, 0.84])),
                    )
                    .into_any_element(),
            ),
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.retry(cx));
                Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            panel::title(strings::APK_SIGNATURE_TITLE, t),
                            panel::meta(strings::TOOL_APKSIGNER, t),
                        ))
                        .child(
                            gpui::div()
                                .p(px(14.))
                                .child(table::error(t, error.clone(), retry)),
                        )
                        .into_any_element(),
                )
            }
            LoadState::Ready((sha1, sha256)) => {
                let path = self.apk_path.clone().unwrap_or_default();
                let meta = file_name(&path);

                let copy = |id: &'static str,
                            value: String,
                            t: &theme::AppTokens,
                            cx: &mut Context<Self>| {
                    let listener = cx.listener(move |_this, _: &ClickEvent, window, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value.clone()));
                        toast::success(window, cx, strings::COPIED);
                    });
                    button::icon_small(ElementId::from(id), Icon::Copy, t.text_weak, t, listener)
                };

                let rows = gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(14.))
                    .child(signature_row(
                        strings::APK_PATH_LABEL,
                        path.clone(),
                        t,
                        copy("apk-copy-path", path, t, cx).into_any_element(),
                    ))
                    .child(signature_row(
                        strings::SHA1_LABEL,
                        sha1.clone(),
                        t,
                        copy("apk-copy-sha1", sha1.clone(), t, cx).into_any_element(),
                    ))
                    .child(signature_row(
                        strings::SHA256_LABEL,
                        sha256.clone(),
                        t,
                        copy("apk-copy-sha256", sha256.clone(), t, cx).into_any_element(),
                    ));

                Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            panel::title(strings::APK_SIGNATURE_TITLE, t),
                            panel::meta(meta, t),
                        ))
                        .child(rows)
                        .into_any_element(),
                )
            }
        }
    }

    /// 组件与入口：三列表格（组件 / 类型 / 导出）。
    fn components_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let head = |meta: Div| {
            panel::head(
                t,
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(panel::title(strings::APK_COMPONENTS_TITLE, t))
                    .child(meta),
                gpui::div(),
            )
        };

        match &self.manifest {
            LoadState::Idle => None,
            LoadState::Loading => Some(
                panel::panel(t)
                    .child(head(panel::meta("AndroidManifest.xml", t)))
                    .child(
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .p(px(14.))
                            .child(
                                gpui::div()
                                    .text_size(px(11.))
                                    .font_family(t.mono.clone())
                                    .text_color(t.text_weak)
                                    .child(strings::READING_MANIFEST),
                            )
                            .child(table::skeleton(t, &[0.66, 0.9, 0.52])),
                    )
                    .into_any_element(),
            ),
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.retry(cx));
                Some(
                    panel::panel(t)
                        .child(head(panel::meta("AndroidManifest.xml", t)))
                        .child(
                            gpui::div()
                                .p(px(14.))
                                .child(table::error(t, error.clone(), retry)),
                        )
                        .into_any_element(),
                )
            }
            LoadState::Ready(manifest) => {
                let header = table::head(t)
                    .child(table::th(strings::COMPONENT_COL, None, false, true, t))
                    .child(table::th(
                        strings::COMPONENT_TYPE_COL,
                        Some(96.),
                        false,
                        false,
                        t,
                    ))
                    .child(table::th(
                        strings::COMPONENT_EXPORTED_COL,
                        Some(72.),
                        false,
                        false,
                        t,
                    ));

                let body = if manifest.components.is_empty() {
                    gpui::div()
                        .px(px(12.))
                        .child(table::hint(t, strings::NO_COMPONENTS))
                } else {
                    let mut body = gpui::div().flex().flex_col();
                    for (index, component) in manifest.components.iter().enumerate() {
                        body = body.child(component_row(index, component, t));
                    }
                    body
                };

                Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            gpui::div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(panel::title(strings::APK_COMPONENTS_TITLE, t))
                                .child(panel::meta(manifest.package.clone(), t)),
                            gpui::div(),
                        ))
                        .child(header)
                        .child(body)
                        .into_any_element(),
                )
            }
        }
    }

    /// 声明权限：权限列始终来自 APK；授予状态列只在设备侧查询就绪时出现。
    fn permissions_panel(
        &self,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let manifest = match &self.manifest {
            LoadState::Idle => return None,
            LoadState::Loading => {
                return Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            gpui::div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(panel::title(strings::APK_PERMISSIONS_TITLE, t))
                                .child(panel::meta("AndroidManifest.xml", t)),
                            gpui::div(),
                        ))
                        .child(
                            gpui::div()
                                .p(px(14.))
                                .child(table::skeleton(t, &[0.66, 0.9, 0.52])),
                        )
                        .into_any_element(),
                );
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.retry(cx));
                return Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            gpui::div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(panel::title(strings::APK_PERMISSIONS_TITLE, t))
                                .child(panel::meta("AndroidManifest.xml", t)),
                            gpui::div(),
                        ))
                        .child(
                            gpui::div()
                                .p(px(14.))
                                .child(table::error(t, error.clone(), retry)),
                        )
                        .into_any_element(),
                );
            }
            LoadState::Ready(manifest) => manifest,
        };

        let total = manifest.permissions.len();
        let granted = match &self.grants {
            GrantState::Ready(granted) => Some(granted),
            _ => None,
        };
        let (meta_text, meta_color) = match &self.grants {
            GrantState::Ready(granted) => {
                let count = manifest
                    .permissions
                    .iter()
                    .filter(|permission| granted.get(*permission).copied().unwrap_or(false))
                    .count();
                (
                    strings::PERMISSION_GRANTED_SUMMARY
                        .replacen("{}", &count.to_string(), 1)
                        .replacen("{}", &total.to_string(), 1),
                    t.text_faint,
                )
            }
            GrantState::NotInstalled => (strings::NOT_INSTALLED_ON_DEVICE.to_string(), t.warning),
            GrantState::Failed(error) => (error.clone(), t.error),
            GrantState::Idle | GrantState::Loading => (
                strings::PERMISSION_COUNT.replace("{}", &total.to_string()),
                t.text_faint,
            ),
        };

        let mut header = table::head(t).child(table::th(strings::PERMISSION_COL, None, false, true, t));
        if granted.is_some() {
            header = header.child(table::th(
                strings::PERMISSION_STATE_COL,
                Some(120.),
                false,
                false,
                t,
            ));
        }

        let body = if manifest.permissions.is_empty() {
            gpui::div()
                .px(px(12.))
                .child(table::hint(t, strings::NO_DECLARED_PERMISSIONS))
        } else {
            let mut body = gpui::div().flex().flex_col();
            for (index, permission) in manifest.permissions.iter().enumerate() {
                let mut row = table::row(t)
                    .id(ElementId::from(format!("apk-perm-{index}")))
                    .child(table::td(None, false, true, permission.clone(), t));
                if let Some(granted) = granted {
                    let is_granted = granted.get(permission).copied().unwrap_or(false);
                    row = row.child(
                        gpui::div()
                            .w(px(120.))
                            .flex_shrink_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .px(px(12.))
                            .child(if is_granted {
                                tag(
                                    ElementId::from(format!("apk-perm-tag-{index}")),
                                    strings::GRANTED,
                                    t.success_bg,
                                    t.success,
                                    t,
                                )
                            } else {
                                tag(
                                    ElementId::from(format!("apk-perm-tag-{index}")),
                                    strings::NOT_GRANTED,
                                    t.control_bg,
                                    t.text_dim,
                                    t,
                                )
                            }),
                    );
                }
                body = body.child(row.test_support());
            }
            body
        };

        Some(
            panel::panel(t)
                .child(panel::head(
                    t,
                    gpui::div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(panel::title(strings::APK_PERMISSIONS_TITLE, t))
                        .child(panel_meta(meta_text, meta_color, t)),
                    gpui::div(),
                ))
                .child(header)
                .child(body)
                .into_any_element(),
        )
    }

    /// 自绘竖向滚动条：`[▲][轨道+滑块][▼]`，钉在内容右侧、不随内容滚动。
    /// 1:1 对齐「工具可用性」弹窗的横向条（`app.rs` 的 `tools_scrollbar`）：
    /// 条带 10px、箭头 10px 见方、轨道 #14181c、滑块 4px 圆角且左右各留 1px、箭头步进 40px。
    fn scrollbar(&self, cx: &mut Context<Self>, t: &theme::AppTokens) -> AnyElement {
        let weak = cx.entity().downgrade();
        let (_track_top, _track_h, thumb_h, thumb_y) = self.scroll_geom();
        let off_y = f32::from(self.scroll.offset().y);
        let scrollable = f32::from(self.scroll.max_offset().y);
        let at_start = off_y >= 0.0;
        let at_end = off_y <= -scrollable;

        let on_up = {
            let weak = weak.clone();
            move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |this, cx| {
                    let cur = this.scroll.offset();
                    let ny = (f32::from(cur.y) + f32::from(VSCROLL_STEP)).min(0.0);
                    this.scroll.set_offset(point(cur.x, px(ny)));
                    cx.notify();
                });
            }
        };
        let on_down = {
            let weak = weak.clone();
            move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |this, cx| {
                    let cur = this.scroll.offset();
                    let ny = (f32::from(cur.y) - f32::from(VSCROLL_STEP))
                        .max(-f32::from(this.scroll.max_offset().y));
                    this.scroll.set_offset(point(cur.x, px(ny)));
                    cx.notify();
                });
            }
        };
        let on_thumb_down = {
            let weak = weak.clone();
            move |e: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |this, cx| {
                    let (track_top, _th, thumb_h, ty) = this.scroll_geom();
                    let grab = (f32::from(e.position.y) - track_top - ty).clamp(0.0, thumb_h);
                    this.scroll_drag = Some(grab);
                    cx.notify();
                });
            }
        };
        // 拖拽中的 move/up 走窗口级监听（对齐原型 thumb 的 setPointerCapture），
        // 理由同横向条：div 的 move/up 只在 hover 时分发，拖出条带会丢事件。
        let drag_listeners = gpui::canvas(
            |_, _, _| (),
            move |_, _, window, _cx| {
                let weak_move = weak.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _w, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let _ = weak_move.update(cx, |this, cx| {
                        let Some(grab) = this.scroll_drag else { return };
                        let (track_top, track_h, thumb_h, _ty) = this.scroll_geom();
                        let travel = (track_h - thumb_h).max(0.0);
                        let new_y = (f32::from(e.position.y) - track_top - grab).clamp(0.0, travel);
                        let progress = if travel > 0.0 { new_y / travel } else { 0.0 };
                        let scrollable = f32::from(this.scroll.max_offset().y);
                        let ny = -(progress * scrollable);
                        this.scroll.set_offset(point(px(0.), px(ny)));
                        cx.notify();
                    });
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, _w, cx| {
                    if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                        return;
                    }
                    let _ = weak.update(cx, |this, cx| {
                        if this.scroll_drag.take().is_some() {
                            cx.notify();
                        }
                    });
                });
            },
        );

        let track = gpui::div()
            .id("apk-scroll-track")
            .flex_1()
            .relative()
            .w(VSCROLL_W)
            .bg(t.hover)
            .child(
                gpui::div()
                    .id("apk-scroll-thumb")
                    .absolute()
                    .left(VSCROLL_INSET)
                    .right(VSCROLL_INSET)
                    .top(px(thumb_y))
                    .h(px(thumb_h))
                    .rounded(px(4.))
                    .bg(Hsla::from(gpui::rgb(0x39434d)))
                    .hover(|s| s.bg(Hsla::from(gpui::rgb(0x4d5966))))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, on_thumb_down)
                    .test_support(),
            );

        gpui::div()
            .id("apk-scrollbar")
            .flex_none()
            .w(VSCROLL_W)
            .ml(px(4.))
            .flex()
            .flex_col()
            .child(scroll_arrow(
                "apk-scroll-up",
                Icon::CaretUp,
                at_start,
                on_up,
                t,
            ))
            .child(track)
            .child(scroll_arrow(
                "apk-scroll-down",
                Icon::CaretDown,
                at_end,
                on_down,
                t,
            ))
            .child(drag_listeners)
            .test_support()
            .into_any_element()
    }

    /// 竖向滚动条几何（窗口像素）：(轨道顶沿 y, 轨道高, 滑块高, 滑块相对轨道顶沿偏移)。
    fn scroll_geom(&self) -> (f32, f32, f32, f32) {
        let b = self.scroll.bounds();
        let arrow = f32::from(VSCROLL_ARROW_H);
        let (track_h, thumb_h, thumb_y) = vertical_thumb(
            f32::from(b.size.height),
            f32::from(self.scroll.max_offset().y),
            f32::from(self.scroll.offset().y),
            arrow,
        );
        (f32::from(b.origin.y) + arrow, track_h, thumb_h, thumb_y)
    }
}

impl Render for ApkPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);

        // 溢出判定来自 prepaint 的实测内容高度（见 `scroll_overflow` 字段注释）。
        let overflow = self.scroll_overflow;

        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(14.))
            .px(px(18.))
            .pb(px(18.))
            .child(
                gpui::div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(
                        gpui::div()
                            .on_children_prepainted({
                                let this = cx.entity().downgrade();
                                move |_, _window, cx| {
                                    let _ = this.update(cx, |this, cx| {
                                        let content_h = this
                                            .scroll
                                            .bounds_for_item(0)
                                            .map(|bounds| f32::from(bounds.size.height))
                                            .unwrap_or(0.0);
                                        let viewport_h =
                                            f32::from(this.scroll.bounds().size.height);
                                        let overflow = content_h > viewport_h + 0.5;
                                        if overflow != this.scroll_overflow {
                                            this.scroll_overflow = overflow;
                                            cx.notify();
                                        }
                                    });
                                }
                            })
                            .id("apk-scroll")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .test_support()
                            .child(
                                // 内容按自身高度撑开：默认 `flex_shrink: 1` 会把四块面板压进视口，
                                // 既不产生溢出（条带永不出现），「选择 APK」面板也会被压扁。
                                gpui::div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.))
                                    .flex_shrink_0()
                                    .child(self.picker_panel(&t, cx))
                                    .children(self.signature_panel(&t, cx))
                                    .children(self.components_panel(&t, cx))
                                    .children(self.permissions_panel(&t, cx)),
                            ),
                    )
                    .children(overflow.then(|| self.scrollbar(cx, &t))),
            )
    }
}

fn signature_row(
    label: &'static str,
    value: String,
    t: &theme::AppTokens,
    action: AnyElement,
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
                .overflow_hidden()
                .text_size(px(11.))
                .font_family(t.mono.clone())
                .text_color(t.text_secondary)
                .text_ellipsis()
                .child(value),
        )
        .child(action)
}

/// 组件表一行：组件名（入口加琥珀 tag）+ 类型 tag + 导出「是/否」。
fn component_row(index: usize, component: &ApkComponent, t: &theme::AppTokens) -> AnyElement {
    let mut name = gpui::div()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(12.))
        .overflow_hidden()
        .child(
            gpui::div()
                .min_w(px(0.))
                .overflow_hidden()
                .text_size(px(11.))
                .font_family(t.mono.clone())
                .text_color(t.text_secondary)
                .text_ellipsis()
                .child(component.name.clone()),
        );
    if component.entry {
        name = name.child(tag(
            ElementId::from(format!("apk-comp-entry-{index}")),
            strings::COMPONENT_ENTRY_TAG,
            t.warning_bg,
            t.primary,
            t,
        ));
    }

    let kind = gpui::div()
        .w(px(96.))
        .flex_shrink_0()
        .h_full()
        .flex()
        .items_center()
        .px(px(12.))
        .child(tag(
            ElementId::from(format!("apk-comp-kind-{index}")),
            component.kind.label(),
            t.control_bg,
            t.text_weak,
            t,
        ));

    let exported = gpui::div()
        .w(px(72.))
        .flex_shrink_0()
        .h_full()
        .flex()
        .items_center()
        .px(px(12.))
        .text_size(px(11.))
        .font_family(t.mono.clone())
        .text_color(if component.exported {
            t.text_secondary
        } else {
            t.text_dim
        })
        .child(if component.exported {
            strings::EXPORTED_YES
        } else {
            strings::EXPORTED_NO
        });

    table::row(t)
        .id(ElementId::from(format!("apk-comp-{index}")))
        .child(name)
        .child(kind)
        .child(exported)
        .test_support()
        .into_any_element()
}

/// 小 tag：18px 高、10px 字，颜色由调用方给出（复用工具可用性弹窗的 tag 观感）。
fn tag(
    id: ElementId,
    label: &'static str,
    bg: Hsla,
    color: Hsla,
    t: &theme::AppTokens,
) -> AnyElement {
    gpui::div()
        .id(id)
        .aria_label(label)
        .h(px(18.))
        .px(px(6.))
        .rounded(px(3.))
        .flex()
        .items_center()
        .flex_shrink_0()
        .bg(bg)
        .text_size(px(10.))
        .font_family(t.sans.clone())
        .text_color(color)
        .child(label)
        .test_support()
        .into_any_element()
}

/// 权限面板头说明：颜色随授予状态变化（未安装警告色、查询失败错误色）。
fn panel_meta(text: String, color: Hsla, t: &theme::AppTokens) -> AnyElement {
    gpui::div()
        .id("apk-perm-meta")
        .aria_label(text.clone())
        .text_size(px(10.))
        .font_family(t.mono.clone())
        .text_color(color)
        .child(text)
        .test_support()
        .into_any_element()
}

/// 路径末段，用作签名面板头说明；无分隔符时原样返回。
fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
        .to_string()
}

/// `Button` 不满足 `test_support` 的 Element 约束，用同尺寸容器包一层供 ui-test 定位。
fn probe(id: &'static str, element: impl IntoElement) -> impl IntoElement {
    gpui::div().id(id).child(element).test_support()
}

/// 竖向滚动条尺寸：与「工具可用性」横向条同一套参数，只是方向不同——
/// 条带 10px、端头箭头 10px 见方、滑块左右各留 1px、箭头步进 40px。
const VSCROLL_W: Pixels = px(10.);
const VSCROLL_ARROW_H: Pixels = px(10.);
const VSCROLL_INSET: Pixels = px(1.);
const VSCROLL_STEP: Pixels = px(40.);

/// 竖向滚动条滑块几何：视口高、可滚动距离、当前偏移 → (轨道高, 滑块高, 滑块偏移)。
/// 与横向条算法一致：滑块高 = 轨道高 × 视口 / 内容高，最短 24px，两端留出移动距离。
fn vertical_thumb(viewport_h: f32, scrollable: f32, off_y: f32, arrow: f32) -> (f32, f32, f32) {
    let track_h = (viewport_h - arrow * 2.0).max(0.0);
    let content_h = viewport_h + scrollable;
    let frac = if content_h > 0.0 {
        (viewport_h / content_h).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let thumb_h = (track_h * frac).max(24.0).min(track_h);
    let travel = (track_h - thumb_h).max(0.0);
    let progress = if scrollable > 0.0 {
        (-off_y / scrollable).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (track_h, thumb_h, progress * travel)
}

#[cfg(test)]
mod tests {
    use super::{ApkPage, GrantState, file_name};
    use crate::platform::{ApkComponent, ApkManifest, ComponentKind};
    use crate::ui::state::LoadState;
    use gpui_kit::TestAppContext;
    use gpui_kit::gpui::{point, px};
    use gpui_kit::test::{TestQueryExt, TestWindowExt};
    use std::collections::HashMap;

    #[test]
    fn file_name_from_windows_and_posix_paths() {
        assert_eq!(file_name("E:\\FkaSamples\\demo.apk"), "demo.apk");
        assert_eq!(file_name("E:/FkaSamples/demo.apk"), "demo.apk");
        assert_eq!(file_name("demo.apk"), "demo.apk");
    }

    #[test]
    fn vertical_thumb_tracks_scroll_position() {
        // 无溢出：滑块铺满轨道、不移动。
        let (track, thumb, y) = super::vertical_thumb(400.0, 0.0, 0.0, 10.0);
        assert_eq!((track, thumb, y), (380.0, 380.0, 0.0));
        // 视口 400、内容 800：滑块占轨道一半，滚到底贴住轨道末端。
        let (track, thumb, y) = super::vertical_thumb(400.0, 400.0, 0.0, 10.0);
        assert_eq!((track, thumb, y), (380.0, 190.0, 0.0));
        let (_, _, y) = super::vertical_thumb(400.0, 400.0, -400.0, 10.0);
        assert_eq!(y, 190.0);
        // 内容长到滑块不足 24px 时保底 24px。
        let (_, thumb, _) = super::vertical_thumb(400.0, 7000.0, 0.0, 10.0);
        assert_eq!(thumb, 24.0);
    }

    fn manifest() -> ApkManifest {
        ApkManifest {
            package: "com.example.demo".into(),
            application: None,
            components: vec![
                ApkComponent {
                    kind: ComponentKind::Activity,
                    name: "com.example.demo.MainActivity".into(),
                    exported: true,
                    entry: true,
                },
                ApkComponent {
                    kind: ComponentKind::Activity,
                    name: "com.example.demo.SettingsActivity".into(),
                    exported: false,
                    entry: false,
                },
                ApkComponent {
                    kind: ComponentKind::Service,
                    name: "com.example.demo.SyncService".into(),
                    exported: false,
                    entry: false,
                },
            ],
            permissions: vec![
                "android.permission.INTERNET".into(),
                "android.permission.CAMERA".into(),
                "com.example.demo.permission.SYNC".into(),
            ],
        }
    }

    fn page(grants: GrantState) -> ApkPage {
        ApkPage {
            apk_path: Some("E:\\demo.apk".into()),
            manifest: LoadState::Ready(manifest()),
            grants,
            ..Default::default()
        }
    }

    fn long_manifest() -> ApkManifest {
        let mut manifest = manifest();
        manifest.permissions = (0..80)
            .map(|index| format!("android.permission.PERM_{index:02}"))
            .collect();
        manifest
    }

    fn long_page() -> ApkPage {
        ApkPage {
            apk_path: Some("E:\\demo.apk".into()),
            manifest: LoadState::Ready(long_manifest()),
            grants: GrantState::Idle,
            ..Default::default()
        }
    }

    #[gpui_kit::test]
    fn scrollbar_appears_when_content_overflows(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (view, cx) = cx.add_window_view(|_, _| long_page());
        cx.update(|window, cx| {
            // 首帧测量并补一次通知，第二帧才画出条带。
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("apk-scrollbar").is_some(), "缺少条带");
            assert!(window.try_find("apk-scroll-thumb").is_some(), "缺少滑块");
            // 溢出时「选择 APK」行不能被压缩：按钮仍是 30px 高。
            assert_eq!(f32::from(window.find("apk-pick").bounds().size.height), 30.0);
            assert!(view.read(cx).scroll.max_offset().y > px(0.));
            // 滚动生效：偏移不会被夹回 0。
            view.update(cx, |page, _| {
                page.scroll.set_offset(point(px(0.), px(-200.)));
            });
            window.render_frame(cx);
            assert_eq!(f32::from(view.read(cx).scroll.offset().y), -200.0);
        });
    }

    #[gpui_kit::test]
    fn scrollbar_arrows_step_offset(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (view, cx) = cx.add_window_view(|_, _| long_page());
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            window.click("apk-scroll-down", cx);
            assert_eq!(f32::from(view.read(cx).scroll.offset().y), -40.0);
            window.click("apk-scroll-up", cx);
            assert_eq!(f32::from(view.read(cx).scroll.offset().y), 0.0);
        });
    }

    #[gpui_kit::test]
    fn scrollbar_appears_after_content_loads(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        // 先只有「选择 APK」面板，清单随后加载：内容变化后必须自己补出条带。
        let (view, cx) = cx.add_window_view(|_, _| ApkPage {
            apk_path: Some("E:\\demo.apk".into()),
            ..Default::default()
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("apk-scrollbar").is_none());
            view.update(cx, |page, cx| {
                page.manifest = LoadState::Ready(long_manifest());
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("apk-scrollbar").is_some(), "加载内容后缺少条带");
        });
    }

    #[gpui_kit::test]
    fn scrollbar_hides_when_content_fits(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| page(GrantState::Idle));
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("apk-scrollbar").is_none());
        });
    }

    #[gpui_kit::test]
    fn components_panel_lists_rows_and_entry_tag(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| page(GrantState::Idle));
        cx.update(|window, cx| {
            window.render_frame(cx);
            for index in 0..3 {
                assert!(
                    window.try_find(format!("apk-comp-{index}")).is_some(),
                    "missing component row {index}"
                );
            }
            assert!(window.try_find("apk-comp-3").is_none());
            assert_eq!(window.find_all_by_label("入口").len(), 1);
        });
    }

    #[gpui_kit::test]
    fn permissions_panel_without_device_hides_state_column(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| page(GrantState::Idle));
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("apk-perm-meta").label(), Some("3 项"));
            assert!(window.find_all_by_label("已授予").is_empty());
            assert!(window.find_all_by_label("未授予").is_empty());
        });
    }

    #[gpui_kit::test]
    fn permissions_panel_shows_not_installed(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| page(GrantState::NotInstalled));
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("apk-perm-meta").label(),
                Some("未在该设备安装")
            );
            assert!(window.find_all_by_label("已授予").is_empty());
            assert!(window.find_all_by_label("未授予").is_empty());
        });
    }

    #[gpui_kit::test]
    fn permissions_panel_tags_follow_device_grants(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let granted = HashMap::from([
            ("android.permission.INTERNET".to_string(), true),
            ("android.permission.CAMERA".to_string(), false),
        ]);
        let (_view, cx) = cx.add_window_view(|_, _| page(GrantState::Ready(granted)));
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("apk-perm-meta").label(), Some("已授予 1 / 3"));
            assert_eq!(window.find_all_by_label("已授予").len(), 1);
            // CAMERA 显式未授予 + SYNC 未出现在设备段，均按未授予。
            assert_eq!(window.find_all_by_label("未授予").len(), 2);
        });
    }
}
