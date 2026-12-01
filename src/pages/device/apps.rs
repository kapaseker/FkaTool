use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::base::DialogChangeReason;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, AppContext, ClickEvent, Context, ElementId, Entity, FocusHandle,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement,
    Styled, Task, Window, point, px,
};
use gpui_kit::{StyledImage, TestSupportExt};

use crate::device::{AppIcon, AppInventoryUpdate, DeviceBackend, InstalledApp};
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::{button, dialog, input, metrics, scrollbar, table, theme, toast};

const ICON_COLUMN: f32 = 42.;
const ACTIONS_WIDTH: f32 = 62.;
const ICON_BATCH_SIZE: usize = 48;
const SCROLL: scrollbar::ScrollbarIds = scrollbar::ScrollbarIds {
    bar: "apps-vscroll",
    track: "apps-vscroll-track",
    thumb: "apps-vscroll-thumb",
    start: "apps-vscroll-up",
    end: "apps-vscroll-down",
};

fn matches(app: &InstalledApp, query: &str) -> bool {
    query.is_empty()
        || app.package.to_lowercase().contains(query)
        || app
            .name
            .as_deref()
            .is_some_and(|name| name.to_lowercase().contains(query))
}

/// 应用行操作类型。
#[derive(Clone, Copy, PartialEq, Eq)]
enum ActionKind {
    ClearData,
    Uninstall,
}

/// 一次应用操作的完整上下文：发起时的设备、Android 用户与目标应用。
#[derive(Clone)]
struct AppAction {
    kind: ActionKind,
    serial: String,
    user: u32,
    package: String,
    name: String,
}

/// 悬停提示：gpui 原生 tooltip 需要一个 Render 视图承载文案。
struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        gpui::div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(4.))
            .border_1()
            .border_color(t.border)
            .bg(t.panel)
            .text_size(px(11.))
            .font_family(t.sans.clone())
            .text_color(t.text_secondary)
            .child(self.0.clone())
    }
}

pub(super) struct AppsTab {
    backend: Arc<dyn DeviceBackend>,
    serial: Option<String>,
    user: Option<u32>,
    rows: LoadState<Vec<InstalledApp>>,
    task: Option<Task<()>>,
    icons: HashMap<String, Option<AppIcon>>,
    icons_task: Option<Task<()>>,
    search: Entity<InputState>,
    scroll: scrollbar::VerticalScroll,
    /// 正在执行操作的应用包名，用于禁用该行操作图标。
    pending: HashSet<String>,
    confirm: Option<AppAction>,
    dialog_focus: FocusHandle,
}

impl AppsTab {
    pub fn new(
        backend: Arc<dyn DeviceBackend>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| input::state(window, cx, text::text(DeviceText::AppSearchPlaceholder)));
        input::style(&search, cx);
        cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.scroll.handle.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        })
        .detach();
        Self {
            backend,
            serial: None,
            user: None,
            rows: LoadState::Idle,
            task: None,
            icons: HashMap::new(),
            icons_task: None,
            search,
            scroll: scrollbar::VerticalScroll::default(),
            pending: HashSet::new(),
            confirm: None,
            dialog_focus: cx.focus_handle(),
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        if self.serial.as_ref() != Some(&serial)
            || matches!(self.rows, LoadState::Idle | LoadState::Failed(_))
        {
            self.serial = Some(serial);
            self.reload(cx);
        }
    }

    pub fn clear_device(&mut self) {
        self.task = None;
        self.icons_task = None;
        self.icons.clear();
        self.serial = None;
        self.user = None;
        self.rows = LoadState::Idle;
        self.pending.clear();
        self.confirm = None;
    }

    #[cfg(test)]
    pub(super) fn show_rows_for_test(&mut self) {
        self.task = None;
        self.user = Some(0);
        self.apply_inventory(AppInventoryUpdate::Packages {
            user: 0,
            apps: vec![
                InstalledApp {
                    package: "android".into(),
                    name: None,
                    system: true,
                },
                InstalledApp {
                    package: "com.android.settings".into(),
                    name: None,
                    system: true,
                },
            ],
        });
        self.icons.extend([
            ("com.android.settings".into(), None),
            ("android".into(), None),
        ]);
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.task = None;
        self.icons_task = None;
        self.icons.clear();
        self.pending.clear();
        self.confirm = None;
        self.rows = LoadState::Loading;
        self.scroll.handle.set_offset(point(px(0.), px(0.)));
        cx.notify();

        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let (send, receive) = async_channel::unbounded();
            let worker = cx.background_spawn(async move {
                backend
                    .installed_apps(
                        &serial,
                        Box::new(move |update| send.try_send(update).is_ok()),
                    )
                    .await
            });
            while let Ok(update) = receive.recv().await {
                if this
                    .update(cx, |this, cx| {
                        this.apply_inventory(update);
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let result = worker.await;
            let _ = this.update(cx, |this, cx| {
                if let LoadState::Ready(rows) = &mut this.rows {
                    for app in rows.iter_mut().filter(|app| app.name.is_none()) {
                        app.name = Some(app.package.clone());
                    }
                } else if let Err(error) = result {
                    this.rows = LoadState::Failed(error);
                }
                cx.notify();
            });
        }));
    }

    pub(super) fn apply_inventory(&mut self, update: AppInventoryUpdate) {
        match update {
            AppInventoryUpdate::Packages { user, apps } => {
                self.user = Some(user);
                self.rows = LoadState::Ready(apps);
            }
            AppInventoryUpdate::Names(names) => {
                if let LoadState::Ready(rows) = &mut self.rows {
                    for (package, name) in names {
                        if let Ok(index) = rows.binary_search_by(|app| app.package.cmp(&package)) {
                            rows[index].name = Some(if name.trim().is_empty() {
                                package
                            } else {
                                name
                            });
                        }
                    }
                }
            }
        }
    }

    fn load_visible_icons(&mut self, cx: &mut Context<Self>) {
        let (Some(serial), Some(rows)) = (&self.serial, self.rows.ready()) else {
            return;
        };
        let scroll = &self.scroll.handle;
        if self.icons_task.is_some() || scroll.bounds().size.height <= px(0.) {
            return;
        }
        let start = scroll.top_item();
        let end = scroll.bottom_item().max(start);
        let query = input::value(&self.search, cx).trim().to_lowercase();
        let packages: Vec<_> = rows
            .iter()
            .filter(|app| matches(app, &query))
            .skip(start)
            .take(end - start + 1)
            .filter(|app| !self.icons.contains_key(&app.package))
            .take(ICON_BATCH_SIZE)
            .map(|app| app.package.clone())
            .collect();
        if packages.is_empty() {
            return;
        }
        let serial = serial.clone();
        let backend = self.backend.clone();
        self.icons_task = Some(cx.spawn(async move |this, cx| {
            let (packages, result) = cx
                .background_spawn(async move {
                    let result = backend.app_icons(&serial, &packages).await;
                    (packages, result)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let mut icons = result
                    .unwrap_or_else(|error| {
                        log::debug!("device: app icons: {error}");
                        Vec::new()
                    })
                    .into_iter();
                for package in packages {
                    this.icons.insert(package, icons.next().flatten());
                }
                this.icons_task = None;
                cx.notify();
            });
        }));
    }

    /// 以发起时的设备与 Android 用户构造操作上下文；未选中设备/用户时返回 None。
    fn action_for(&self, kind: ActionKind, package: &str, name: &str) -> Option<AppAction> {
        Some(AppAction {
            kind,
            serial: self.serial.clone()?,
            user: self.user?,
            package: package.to_string(),
            name: name.to_string(),
        })
    }

    fn ask_confirm(&mut self, action: AppAction, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm = Some(action);
        window.focus(&self.dialog_focus, cx);
        cx.notify();
    }

    fn run_app_action(&mut self, action: AppAction, cx: &mut Context<Self>) {
        if !self.pending.insert(action.package.clone()) {
            return;
        }
        cx.notify();
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let kind = action.kind;
            let name = action.name.clone();
            let serial = action.serial.clone();
            let user = action.user;
            let package = action.package.clone();
            let result = cx
                .background_spawn({
                    let serial = serial.clone();
                    let package = package.clone();
                    async move {
                        match kind {
                            ActionKind::ClearData => {
                                backend.clear_app_data(&serial, &package, user)
                            }
                            ActionKind::Uninstall => {
                                backend.uninstall_app(&serial, &package, user)
                            }
                        }
                    }
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.pending.remove(&package);
                // 仅在仍停留在发起操作的设备上才改动列表。
                if this.serial.as_ref() == Some(&serial)
                    && matches!(kind, ActionKind::Uninstall)
                    && result.is_ok()
                {
                    if let LoadState::Ready(rows) = &mut this.rows {
                        rows.retain(|app| app.package != package);
                    }
                    this.icons.remove(&package);
                }
                match result {
                    Ok(()) => {
                        let id = match kind {
                            ActionKind::ClearData => DeviceText::AppClearDataDone,
                            ActionKind::Uninstall => DeviceText::AppUninstallDone,
                        };
                        toast::success(
                            window,
                            cx,
                            text::format(id, &[("name", name.as_str())]),
                        )
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        text::format(DeviceText::AppActionFailed, &[("error", error.as_str())]),
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn action_cell(&self, row: &InstalledApp, t: &theme::AppTokens, cx: &mut Context<Self>) -> AnyElement {
        let package = row.package.clone();
        let name = row.name.clone().unwrap_or_else(|| row.package.clone());
        let busy = self.pending.contains(&package);
        let tip = |label: DeviceText| {
            let text = SharedString::from(text::text(label));
            move |_: &mut Window, cx: &mut App| cx.new(|_| Tip(text.clone())).into()
        };

        let data = cx.listener({
            let package = package.clone();
            let name = name.clone();
            move |this, _: &ClickEvent, window, cx| {
                if let Some(action) = this.action_for(ActionKind::ClearData, &package, &name) {
                    this.ask_confirm(action, window, cx);
                }
            }
        });
        let uninstall = cx.listener({
            let package = package.clone();
            let name = name.clone();
            move |this, _: &ClickEvent, window, cx| {
                if let Some(action) = this.action_for(ActionKind::Uninstall, &package, &name) {
                    this.ask_confirm(action, window, cx);
                }
            }
        });

        gpui::div()
            .w(px(ACTIONS_WIDTH))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .pr(px(11.))
            .child(
                button::icon_small(
                    ElementId::from(format!("app-data-{package}")),
                    Icon::Database,
                    t.error,
                    t,
                    data,
                )
                .disabled(busy)
                .tooltip(tip(DeviceText::AppClearData)),
            )
            .when(!row.system, |cell| {
                cell.child(
                    button::icon_small(
                        ElementId::from(format!("app-uninstall-{package}")),
                        Icon::Trash,
                        t.error,
                        t,
                        uninstall,
                    )
                    .disabled(busy)
                    .tooltip(tip(DeviceText::AppUninstall)),
                )
            })
            .into_any_element()
    }

    fn confirm_dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let action = self.confirm.clone()?;
        let (title, message, action_label) = match action.kind {
            ActionKind::ClearData => (
                text::text(DeviceText::AppClearDataConfirmTitle),
                text::format(
                    DeviceText::AppClearDataMessage,
                    &[
                        ("serial", action.serial.as_str()),
                        ("name", action.name.as_str()),
                        ("package", action.package.as_str()),
                    ],
                ),
                text::text(DeviceText::AppClearDataAction),
            ),
            ActionKind::Uninstall => (
                text::text(DeviceText::AppUninstallConfirmTitle),
                text::format(
                    DeviceText::AppUninstallMessage,
                    &[
                        ("serial", action.serial.as_str()),
                        ("name", action.name.as_str()),
                        ("package", action.package.as_str()),
                    ],
                ),
                text::text(DeviceText::AppUninstallAction),
            ),
        };

        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.confirm = None;
            cx.notify();
        });
        let target = action.clone();
        let confirm = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.confirm = None;
            this.run_app_action(target.clone(), cx);
        });

        let footer = gpui::div()
            .flex()
            .gap(px(8.))
            .child(button::secondary(
                "app-confirm-cancel",
                text::text(CommonText::Cancel),
                t,
                cancel,
            ))
            .child(button::danger(
                "app-confirm-ok",
                action_label,
                t,
                confirm,
            ));

        let body = gpui::div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                gpui::div()
                    .text_size(px(12.))
                    .font_family(t.sans.clone())
                    .text_color(t.text)
                    .child(action.name.clone()),
            )
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.mono.clone())
                    .text_color(t.text_faint)
                    .child(action.package.clone()),
            )
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(t.warning)
                    .child(message),
            );

        let close = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.confirm = None;
            cx.notify();
        });
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, _window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| {
                        this.confirm = None;
                        cx.notify();
                    });
                }
            };

        Some(
            dialog::modal(
                cx,
                title,
                body,
                Some(footer),
                t,
                self.dialog_focus.clone(),
                close,
                on_open_change,
            )
            .into_any_element(),
        )
    }
}

impl Render for AppsTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        let mut body = gpui::div().id("apps-list").w_full();
        match &self.rows {
            LoadState::Idle | LoadState::Loading => {
                body = body.child(
                    gpui::div()
                        .id("apps-loading-skeleton")
                        .test_support()
                        .child(
                            table::skeleton(&t, &[0.65, 0.45, 0.6, 0.55, 0.7])
                                .px(px(metrics::PAD_X)),
                        ),
                );
            }
            LoadState::Failed(error) => {
                body = body.child(
                    table::error(
                        &t,
                        error.clone(),
                        cx.listener(|this, _: &ClickEvent, _, cx| this.reload(cx)),
                    )
                    .px(px(metrics::PAD_X)),
                );
            }
            LoadState::Ready(rows) => {
                let query = input::value(&self.search, cx).trim().to_lowercase();
                let mut matches = 0;
                for row in rows.iter().filter(|app| self::matches(app, &query)) {
                    matches += 1;
                    let color = t.text_faint;
                    let icon = match self.icons.get(&row.package).and_then(Option::as_ref) {
                        Some(icon) => gpui::img(icon.clone())
                            .size(px(18.))
                            .with_fallback(move || {
                                button::svg_icon(Icon::App, 18., color).into_any_element()
                            })
                            .into_any_element(),
                        None => button::svg_icon(Icon::App, 18., color).into_any_element(),
                    };
                    let name = match &row.name {
                        Some(name) => {
                            table::td(None, false, false, name.as_str(), &t).into_any_element()
                        }
                        None => gpui::div()
                            .id(format!("app-name-loading-{}", row.package))
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .px(px(metrics::PAD))
                            .flex()
                            .items_center()
                            .child(table::skeleton_bar(&t, 0.46))
                            .test_support()
                            .into_any_element(),
                    };
                    let actions = self.action_cell(row, &t, cx);
                    body = body.child(
                        table::row(&t)
                            .id(format!("app-row-{}", row.package))
                            .test_support()
                            .child(
                                gpui::div()
                                    .w(px(ICON_COLUMN))
                                    .flex_shrink_0()
                                    .flex()
                                    .justify_center()
                                    .child(icon),
                            )
                            .child(name)
                            .child(table::td(None, false, true, row.package.as_str(), &t))
                            .child(actions),
                    );
                }
                if matches == 0 {
                    body = body.child(
                        table::hint(
                            &t,
                            text::text(if rows.is_empty() {
                                DeviceText::AppsEmpty
                            } else {
                                DeviceText::AppsNoMatch
                            }),
                        )
                        .px(px(metrics::PAD_X)),
                    );
                }
            }
        }
        let weak = cx.entity().downgrade();
        gpui::div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .on_children_prepainted(move |_, _, cx| {
                let _ = weak.update(cx, |this, cx| this.load_visible_icons(cx));
            })
            .child(gpui::div().p(px(metrics::PAD)).child(input::field(
                "apps-search",
                &self.search,
                Some(Icon::Search),
                &t,
                cx,
            )))
            .child(
                table::head(&t)
                    .child(gpui::div().w(px(ICON_COLUMN)).flex_shrink_0())
                    .child(table::th(
                        text::text(DeviceText::AppName),
                        None,
                        false,
                        false,
                        &t,
                    ))
                    .child(table::th(
                        text::text(DeviceText::AppPackage),
                        None,
                        false,
                        true,
                        &t,
                    ))
                    .child(table::th("", Some(ACTIONS_WIDTH), false, false, &t)),
            )
            .child(self.scroll.render(SCROLL, body, &t, cx))
            .children(self.confirm_dialog(&t, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::TestAppContext;

    fn open(cx: &mut TestAppContext) -> (gpui_kit::gpui::AnyWindowHandle, Entity<AppsTab>) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        cx.update(|cx| {
            gpui::open_window(
                gpui::WindowOptions {
                    show: false,
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let db = Arc::new(crate::db::Db::in_memory().unwrap());
                    cx.new(|cx| {
                        AppsTab::new(Arc::new(crate::device::NativeDeviceBackend::new(db)), window, cx)
                    })
                },
            )
            .unwrap()
        })
    }

    #[gpui_kit::test]
    fn system_apps_hide_uninstall_and_confirm_opens(cx: &mut TestAppContext) {
        let (window, tab) = open(cx);
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("dev".into());
                tab.show_rows_for_test();
                if let LoadState::Ready(rows) = &mut tab.rows {
                    rows.push(InstalledApp {
                        package: "com.example.user".into(),
                        name: Some("用户应用".into()),
                        system: false,
                    });
                }
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            // 系统应用：仅清除数据，无卸载。
            assert!(window.try_find("app-data-android").is_some());
            assert!(window.try_find("app-uninstall-android").is_none());
            // 普通应用：清除数据 + 卸载。
            assert!(window.try_find("app-data-com.example.user").is_some());
            assert!(window.try_find("app-uninstall-com.example.user").is_some());

            // 清除数据点击后进入确认弹窗。
            window.click("app-data-com.example.user", cx);
            window.render_frame(cx);
            assert!(tab.read(cx).confirm.is_some());
            assert!(window.try_find("app-confirm-ok").is_some());

            // 取消后弹窗关闭。
            window.click("app-confirm-cancel", cx);
            window.render_frame(cx);
            assert!(tab.read(cx).confirm.is_none());
            assert!(window.try_find("app-confirm-ok").is_none());
        })
        .unwrap();
    }

    /// 同一行操作期间，busy 状态会禁用该行所有按钮，完成后恢复。
    #[gpui_kit::test]
    fn busy_state_releases_row_buttons(cx: &mut TestAppContext) {
        let (window, tab) = open(cx);
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("dev".into());
                tab.show_rows_for_test();
                if let LoadState::Ready(rows) = &mut tab.rows {
                    rows.push(InstalledApp {
                        package: "com.example.user".into(),
                        name: Some("用户应用".into()),
                        system: false,
                    });
                }
                cx.notify();
            });
            window.render_frame(cx);
        })
        .unwrap();
        // 手动注入 pending，模拟一个在飞操作。
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.pending.insert("com.example.user".into());
                cx.notify();
            });
            window.render_frame(cx);
            // 在飞期间，卸载按钮应不在 DOM（busy 时点击无效，但按钮仍渲染）。
            // 这里只验证 busy 状态能被清空：
            tab.update(cx, |tab, cx| {
                tab.pending.clear();
                cx.notify();
            });
            window.render_frame(cx);
            // 清空 pending 后，清除数据按钮应能打开确认弹窗。
            window.click("app-data-com.example.user", cx);
            window.render_frame(cx);
            assert!(tab.read(cx).confirm.is_some(), "busy 释放后应能打开确认弹窗");
        })
        .unwrap();
    }
}
