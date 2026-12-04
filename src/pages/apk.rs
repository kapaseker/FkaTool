use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, ElementId, Hsla, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, StatefulInteractiveElement, Styled, Task,
    Window, px,
};

#[cfg(feature = "ui-test")]
use crate::apk::example;
use crate::apk::{ApkBackend, ApkComponent, ApkManifest, PackagePermissionStatus, Signature};
use crate::resource::icons::Icon;
use crate::resource::strings;
use crate::resource::text::{self, ApkText, CommonText, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::{button, metrics, panel, scrollbar, table, theme, toast};

/// 签名行键列宽（原型 `.sig-key` w64）。
const SIG_KEY_W: f32 = 64.;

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
pub struct ApkPage {
    backend: Arc<dyn ApkBackend>,
    apk_path: Option<String>,
    signature: LoadState<Signature>,
    manifest: LoadState<ApkManifest>,
    grants: GrantState,
    device: Option<String>,
    installing: bool,
    generation: u64,
    task: Option<Task<()>>,
    grants_generation: u64,
    grants_task: Option<Task<()>>,
    /// APK 页内容滚动句柄，竖向自绘滚动条与它联动。
    scroll: ScrollHandle,
    /// 竖向滚动条滑块拖拽：`Some(抓取点在滑块内的纵向偏移，窗口像素)`。
    scroll_drag: scrollbar::DragState,
    /// 内容是否高过视口，竖向滚动条的显示依据。在 prepaint 里按实测高度更新：
    /// `max_offset` 要到 paint 结束才写入句柄，渲染时读到的是上一帧的值，
    /// 内容加载完的那一帧会误判为「不溢出」，条带就永远补不出来。
    scroll_overflow: bool,
}

impl ApkPage {
    pub fn new(backend: Arc<dyn ApkBackend>) -> Self {
        Self {
            backend,
            apk_path: None,
            signature: LoadState::Idle,
            manifest: LoadState::Idle,
            grants: GrantState::Idle,
            device: None,
            installing: false,
            generation: 0,
            task: None,
            grants_generation: 0,
            grants_task: None,
            scroll: ScrollHandle::default(),
            scroll_drag: scrollbar::DragState::default(),
            scroll_overflow: false,
        }
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("apk: activate");
        if self.task.is_none() && matches!(self.signature, LoadState::Loading) {
            self.retry(cx);
        } else if self.grants_task.is_none() && self.grants == GrantState::Loading {
            self.refresh_grants(cx);
        }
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

    pub fn open_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.apk_path = Some(path.clone());
        self.read_file(path, cx);
    }

    /// ui-test 专用：注入清单与授予状态展示数据，用于真窗口核对面板排版。
    #[cfg(feature = "ui-test")]
    pub fn load_fixture(&mut self, cx: &mut Context<Self>) {
        self.apk_path = Some(example::PATH.into());
        self.signature = LoadState::Ready(example::signature());
        self.manifest = LoadState::Ready(example::manifest());
        self.device = Some(example::DEVICE.into());
        self.grants = GrantState::Ready(example::permissions());
        cx.notify();
    }

    fn pick_file(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async move { backend.pick_file() })
                .await;
            let Some(path) = picked else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.open_path(path, cx));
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

        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let (signature, manifest) = cx
                .background_spawn(async move {
                    let signature = backend.signature(&path).await;
                    (signature, backend.manifest(&path))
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
        let backend = self.backend.clone();
        self.grants_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.permissions(&device, &package) })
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

    fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.installing {
            return;
        }
        let (Some(serial), Some(path)) = (self.device.clone(), self.apk_path.clone()) else {
            return;
        };
        self.installing = true;
        let detail = gpui::SharedString::from(format!("{} · {}", serial, file_name(&path)));
        let toast = toast::TaskToast::start_indeterminate(
            window,
            cx,
            text::text(DeviceText::InstallingApk),
            detail.clone(),
        );
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let target = serial.clone();
            let result = cx
                .background_spawn(async move { backend.install(&target, &path).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.installing = false;
                let (status, title, errors) = match result {
                    Ok(()) => {
                        if this.device.as_ref() == Some(&serial) {
                            this.refresh_grants(cx);
                        }
                        (
                            toast::TaskResult::Success,
                            DeviceText::ApkInstalled,
                            Vec::new(),
                        )
                    }
                    Err(error) => (
                        toast::TaskResult::Error,
                        DeviceText::ApkInstallFailed,
                        vec![error.into()],
                    ),
                };
                if let Some(toast) = toast {
                    toast.finish(status, text::text(title), detail, errors, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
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
                .gap(px(metrics::GAP_SM))
                .child(panel::title(text::text(ApkText::SelectApkFile), t))
                .child(panel::meta(text::text(ApkText::FilterHint), t)),
            gpui::div(),
        );

        let has_path = self.apk_path.is_some();
        let path_text = self
            .apk_path
            .clone()
            .unwrap_or_else(|| text::text(ApkText::FilePlaceholder).to_string());

        // 原型 `.panel-body` padding 12 + `.field-row` gap 8；路径框 `.input` h30。
        let body = gpui::div().p(px(metrics::PAD)).child(
            gpui::div()
                .flex()
                .items_center()
                .gap(px(metrics::GAP))
                .child(
                    gpui::div()
                        .id("apk-path")
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(metrics::CONTROL_H))
                        .flex()
                        .items_center()
                        .px(px(metrics::GAP))
                        .rounded(px(metrics::RADIUS))
                        .border_1()
                        .border_color(t.input_border)
                        .bg(t.input_bg)
                        .overflow_hidden()
                        .text_size(px(metrics::TEXT_SM))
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
                    button::secondary_icon(
                        "apk-pick-button",
                        Icon::Folder,
                        text::text(ApkText::SelectApk),
                        t,
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.pick_file(cx)),
                    ),
                ))
                .children(has_path.then(|| {
                    probe(
                        "apk-install",
                        button::secondary_icon(
                            "apk-install-button",
                            Icon::Download,
                            text::text(if self.installing {
                                ApkText::Installing
                            } else {
                                ApkText::Install
                            }),
                            t,
                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.install(window, cx)
                            }),
                        )
                        .disabled(self.device.is_none() || self.installing),
                    )
                })),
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
                        panel::title(text::text(ApkText::SignatureTitle), t),
                        panel::meta(strings::TOOL_APKSIGNER, t),
                    ))
                    .child(
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap(px(metrics::GAP_LG))
                            .p(px(metrics::PAD))
                            .child(
                                gpui::div()
                                    .text_size(px(metrics::TEXT_SM))
                                    .font_family(t.mono.clone())
                                    .text_color(t.text_weak)
                                    .child(text::text(ApkText::ReadingSignature)),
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
                            panel::title(text::text(ApkText::SignatureTitle), t),
                            panel::meta(strings::TOOL_APKSIGNER, t),
                        ))
                        .child(gpui::div().p(px(metrics::PAD_X)).child(table::error(
                            t,
                            error.clone(),
                            retry,
                        )))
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
                        toast::success(window, cx, text::text(CommonText::Copied));
                    });
                    button::icon_small(ElementId::from(id), Icon::Copy, t.text_weak, t, listener)
                };

                // 原型 `.sig-row`：整幅行高 36、左右 12、行间下边线（末行无），容器无内边距。
                let rows = gpui::div()
                    .flex()
                    .flex_col()
                    .child(signature_row(
                        text::text(ApkText::PathLabel),
                        path.clone(),
                        t,
                        copy("apk-copy-path", path, t, cx).into_any_element(),
                        false,
                    ))
                    .child(signature_row(
                        text::text(CommonText::Sha1Label),
                        sha1.clone(),
                        t,
                        copy("apk-copy-sha1", sha1.clone(), t, cx).into_any_element(),
                        false,
                    ))
                    .child(signature_row(
                        text::text(CommonText::Sha256Label),
                        sha256.clone(),
                        t,
                        copy("apk-copy-sha256", sha256.clone(), t, cx).into_any_element(),
                        true,
                    ));

                Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            panel::title(text::text(ApkText::SignatureTitle), t),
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
        let head = || {
            panel::head(
                t,
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::GAP_SM))
                    .child(panel::title(text::text(ApkText::ComponentsTitle), t)),
                gpui::div(),
            )
        };

        match &self.manifest {
            LoadState::Idle => None,
            LoadState::Loading => Some(
                panel::panel(t)
                    .child(head())
                    .child(
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap(px(metrics::GAP_LG))
                            .p(px(metrics::PAD))
                            .child(
                                gpui::div()
                                    .text_size(px(metrics::TEXT_SM))
                                    .font_family(t.mono.clone())
                                    .text_color(t.text_weak)
                                    .child(text::text(ApkText::ReadingManifest)),
                            )
                            .child(table::skeleton(t, &[0.66, 0.9, 0.52])),
                    )
                    .into_any_element(),
            ),
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.retry(cx));
                Some(
                    panel::panel(t)
                        .child(head())
                        .child(gpui::div().p(px(metrics::PAD_X)).child(table::error(
                            t,
                            error.clone(),
                            retry,
                        )))
                        .into_any_element(),
                )
            }
            LoadState::Ready(manifest) => {
                let header = table::head(t)
                    .child(table::th(
                        text::text(ApkText::ComponentCol),
                        None,
                        false,
                        true,
                        t,
                    ))
                    .child(table::th(
                        text::text(ApkText::TypeCol),
                        Some(96.),
                        false,
                        false,
                        t,
                    ))
                    .child(table::th(
                        text::text(ApkText::ExportedCol),
                        Some(72.),
                        false,
                        false,
                        t,
                    ));

                let body = if manifest.components.is_empty() {
                    gpui::div()
                        .px(px(metrics::PAD))
                        .child(table::hint(t, text::text(ApkText::NoComponents)))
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
                                .gap(px(metrics::GAP_SM))
                                .child(panel::title(text::text(ApkText::ComponentsTitle), t))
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
                                .gap(px(metrics::GAP_SM))
                                .child(panel::title(text::text(ApkText::PermissionsTitle), t)),
                            gpui::div(),
                        ))
                        .child(
                            // 原型 814 行：加载态除骨架外还有一行核对提示。
                            gpui::div()
                                .flex()
                                .flex_col()
                                .gap(px(metrics::GAP_LG))
                                .p(px(metrics::PAD))
                                .child(
                                    gpui::div()
                                        .id("apk-perms-loading")
                                        .aria_label(text::text(ApkText::ReadingGrants))
                                        .text_size(px(metrics::TEXT_SM))
                                        .font_family(t.mono.clone())
                                        .text_color(t.text_weak)
                                        .child(text::text(ApkText::ReadingGrants))
                                        .test_support(),
                                )
                                .child(table::skeleton(t, &[0.7, 0.88, 0.58])),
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
                                .gap(px(metrics::GAP_SM))
                                .child(panel::title(text::text(ApkText::PermissionsTitle), t)),
                            gpui::div(),
                        ))
                        .child(gpui::div().p(px(metrics::PAD_X)).child(table::error(
                            t,
                            error.clone(),
                            retry,
                        )))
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
                    text::format(
                        ApkText::GrantedSummary,
                        &[
                            ("granted", &count.to_string()),
                            ("total", &total.to_string()),
                        ],
                    ),
                    t.text_faint,
                )
            }
            GrantState::NotInstalled => (text::text(ApkText::NotInstalled).to_string(), t.warning),
            GrantState::Failed(error) => (error.clone(), t.error),
            GrantState::Idle | GrantState::Loading => (
                text::format(ApkText::PermissionCount, &[("count", &total.to_string())]),
                t.text_faint,
            ),
        };

        let mut header = table::head(t).child(table::th(
            text::text(ApkText::PermissionCol),
            None,
            false,
            true,
            t,
        ));
        if granted.is_some() {
            header = header.child(table::th(
                text::text(ApkText::StateCol),
                Some(120.),
                false,
                false,
                t,
            ));
        }

        let body = if manifest.permissions.is_empty() {
            gpui::div()
                .px(px(metrics::PAD))
                .child(table::hint(t, text::text(ApkText::NoPermissions)))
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
                            .px(px(metrics::PAD))
                            .child(if is_granted {
                                tag(
                                    ElementId::from(format!("apk-perm-tag-{index}")),
                                    text::text(ApkText::Granted),
                                    t.success_bg,
                                    t.success,
                                    t,
                                )
                            } else {
                                tag(
                                    ElementId::from(format!("apk-perm-tag-{index}")),
                                    text::text(ApkText::NotGranted),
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
                        .gap(px(metrics::GAP_SM))
                        .child(panel::title(text::text(ApkText::PermissionsTitle), t))
                        .child(panel_meta(meta_text, meta_color, t)),
                    gpui::div(),
                ))
                .child(header)
                .child(body)
                .into_any_element(),
        )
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
            .pt(px(metrics::PAGE_PT))
            .px(px(metrics::PAGE_PX))
            .pb(px(metrics::PAGE_PX))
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
                                    .gap(px(metrics::GAP_XL))
                                    .flex_shrink_0()
                                    .child(self.picker_panel(&t, cx))
                                    .children(self.signature_panel(&t, cx))
                                    .children(self.components_panel(&t, cx))
                                    .children(self.permissions_panel(&t, cx)),
                            ),
                    )
                    .children(overflow.then(|| {
                        let weak = cx.entity().downgrade();
                        let notify: Rc<dyn Fn(&mut App)> = Rc::new(move |cx: &mut App| {
                            let _ = weak.update(cx, |_, cx| cx.notify());
                        });
                        scrollbar::scrollbar(
                            scrollbar::ScrollbarIds {
                                bar: "apk-scrollbar",
                                track: "apk-scroll-track",
                                thumb: "apk-scroll-thumb",
                                start: "apk-scroll-up",
                                end: "apk-scroll-down",
                            },
                            scrollbar::Axis::Vertical,
                            &self.scroll,
                            self.scroll_drag.clone(),
                            notify,
                            &t,
                        )
                    })),
            )
    }
}

/// 签名行（原型 `.sig-row`）：键列 64px 弱色，值等宽省略号，末行无下边线。
fn signature_row(
    label: &'static str,
    value: String,
    t: &theme::AppTokens,
    action: AnyElement,
    last: bool,
) -> Div {
    let row = gpui::div()
        .flex()
        .items_center()
        .h(px(metrics::SIG_ROW_H))
        .gap(px(metrics::GAP_LG))
        .px(px(metrics::PAD));
    let row = if last {
        row
    } else {
        row.border_b_1().border_color(t.border_row)
    };
    row.child(
        gpui::div()
            .w(px(SIG_KEY_W))
            .flex_shrink_0()
            .text_size(px(metrics::TEXT_XS))
            .font_family(t.mono.clone())
            .text_color(t.text_weak)
            .child(label),
    )
    .child(
        gpui::div()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .text_size(px(metrics::TEXT_SM))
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
        .gap(px(metrics::GAP_SM))
        .px(px(metrics::PAD))
        .overflow_hidden()
        .child(
            gpui::div()
                .min_w(px(0.))
                .overflow_hidden()
                .text_size(px(metrics::TEXT_SM))
                .font_family(t.mono.clone())
                .text_color(t.text_secondary)
                .text_ellipsis()
                .child(component.name.clone()),
        );
    if component.entry {
        name = name.child(tag(
            ElementId::from(format!("apk-comp-entry-{index}")),
            text::text(ApkText::EntryTag),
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
        .px(px(metrics::PAD))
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
        .px(px(metrics::PAD))
        .text_size(px(metrics::TEXT_SM))
        .font_family(t.mono.clone())
        .text_color(if component.exported {
            t.text_secondary
        } else {
            t.text_dim
        })
        .child(if component.exported {
            text::text(ApkText::ExportedYes)
        } else {
            text::text(ApkText::ExportedNo)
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
        .px(px(metrics::GAP_SM))
        .rounded(px(metrics::RADIUS_SM))
        .flex()
        .items_center()
        .flex_shrink_0()
        .bg(bg)
        .text_size(px(metrics::TEXT_XS))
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
        .text_size(px(metrics::TEXT_XS))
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

#[cfg(test)]
mod tests {
    use super::{ApkPage, GrantState, file_name};
    use crate::apk::{ApkComponent, ApkManifest, ComponentKind, NativeApkBackend};
    use crate::ui::state::LoadState;
    use gpui_kit::gpui::{self, WindowOptions, point, px};
    use gpui_kit::test::{TestQueryExt, TestWindowExt};
    use gpui_kit::{AppContext, TestAppContext};
    use std::collections::HashMap;
    use std::sync::Arc;

    impl Default for ApkPage {
        fn default() -> Self {
            Self::new(Arc::new(NativeApkBackend))
        }
    }

    struct InstallBackend {
        executor: gpui::BackgroundExecutor,
        calls: std::sync::Mutex<Vec<(String, String)>>,
        fail: std::sync::atomic::AtomicBool,
    }

    impl crate::apk::ApkBackend for InstallBackend {
        fn install<'a>(&self, serial: &'a str, path: &'a str) -> crate::apk::InstallTask<'a> {
            self.calls
                .lock()
                .unwrap()
                .push((serial.into(), path.into()));
            let executor = self.executor.clone();
            let fail = self.fail.load(std::sync::atomic::Ordering::Relaxed);
            Box::pin(async move {
                executor.timer(std::time::Duration::from_secs(2)).await;
                if fail {
                    Err("INSTALL_FAILED_INVALID_APK".into())
                } else {
                    Ok(())
                }
            })
        }
        fn pick_file(&self) -> Option<String> {
            None
        }
        fn signature<'a>(&self, _: &'a str) -> crate::apk::SignatureTask<'a> {
            unimplemented!()
        }
        fn manifest(&self, _: &str) -> Result<ApkManifest, String> {
            unimplemented!()
        }
        fn permissions(
            &self,
            _: &str,
            _: &str,
        ) -> Result<crate::apk::PackagePermissionStatus, String> {
            Ok(crate::apk::PackagePermissionStatus::Installed(
                HashMap::new(),
            ))
        }
    }

    #[gpui_kit::test]
    fn install_uses_original_target_and_reports_results(cx: &mut TestAppContext) {
        let backend = Arc::new(InstallBackend {
            executor: cx.executor().clone(),
            calls: Default::default(),
            fail: false.into(),
        });
        let (window, view) = cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
            gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| ApkPage::new(backend.clone())),
            )
            .unwrap()
        });
        let drive = |cx: &mut TestAppContext| {
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                assert!(window.try_find("apk-install-button").is_some());
                window.click("apk-install-button", cx);
            })
            .unwrap();
        };
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("apk-install-button").is_none());
            assert!(window.try_find("apk-install").is_none());
        })
        .unwrap();
        cx.update(|cx| view.update(cx, |page, _| page.apk_path = Some("E:\\demo.apk".into())));
        drive(cx); // No device.
        assert!(backend.calls.lock().unwrap().is_empty());
        cx.update(|cx| view.update(cx, |page, _| page.device = Some("one".into())));
        drive(cx);
        cx.run_until_parked();
        drive(cx); // Busy button cannot submit twice.
        cx.run_until_parked();
        assert_eq!(
            *backend.calls.lock().unwrap(),
            [("one".into(), "E:\\demo.apk".into())]
        );
        cx.update(|cx| {
            view.update(cx, |page, _| {
                page.device = Some("two".into());
                page.apk_path = Some("E:\\other.apk".into());
                page.on_deactivate();
            })
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(!view.read(cx).installing);
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                crate::resource::text::text(crate::resource::text::DeviceText::ApkInstalled)
            ));
        })
        .unwrap();
        backend
            .fail
            .store(true, std::sync::atomic::Ordering::Relaxed);
        drive(cx);
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            assert!(!view.read(cx).installing);
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                "INSTALL_FAILED_INVALID_APK"
            ));
        })
        .unwrap();
    }

    #[test]
    fn file_name_from_windows_and_posix_paths() {
        assert_eq!(file_name("E:\\FkaSamples\\demo.apk"), "demo.apk");
        assert_eq!(file_name("E:/FkaSamples/demo.apk"), "demo.apk");
        assert_eq!(file_name("demo.apk"), "demo.apk");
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
            assert_eq!(
                f32::from(window.find("apk-pick").bounds().size.height),
                30.0
            );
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
            assert!(
                window.try_find("apk-scrollbar").is_some(),
                "加载内容后缺少条带"
            );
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
    fn permissions_panel_loading_shows_grants_hint(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        // 原型 814 行：声明权限面板加载态除骨架外还有一行提示文字。
        let (_view, cx) = cx.add_window_view(|_, _| ApkPage {
            apk_path: Some("E:\\demo.apk".into()),
            manifest: LoadState::Loading,
            ..Default::default()
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("apk-perms-loading").label(),
                Some("正在核对权限授予状态...")
            );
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
            assert_eq!(window.find("apk-perm-meta").label(), Some("未在该设备安装"));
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
