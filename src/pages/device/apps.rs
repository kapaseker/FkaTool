use std::{collections::HashMap, sync::Arc};

use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::gpui::{
    self, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, Styled, Task, Window, point, px,
};
use gpui_kit::{StyledImage, TestSupportExt};

use crate::device::{AppIcon, AppInventoryUpdate, DeviceBackend, InstalledApp};
use crate::resource::icons::Icon;
use crate::resource::text::{self, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::{button, input, metrics, scrollbar, table, theme};

const ICON_COLUMN: f32 = 42.;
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

pub(super) struct AppsTab {
    backend: Arc<dyn DeviceBackend>,
    serial: Option<String>,
    rows: LoadState<Vec<InstalledApp>>,
    task: Option<Task<()>>,
    icons: HashMap<String, Option<AppIcon>>,
    icons_task: Option<Task<()>>,
    search: Entity<InputState>,
    scroll: scrollbar::VerticalScroll,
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
            rows: LoadState::Idle,
            task: None,
            icons: HashMap::new(),
            icons_task: None,
            search,
            scroll: scrollbar::VerticalScroll::default(),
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
        self.rows = LoadState::Idle;
    }

    #[cfg(test)]
    pub(super) fn show_rows_for_test(&mut self) {
        self.task = None;
        self.apply_inventory(AppInventoryUpdate::Packages(vec![
            "android".into(),
            "com.android.settings".into(),
        ]));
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
            AppInventoryUpdate::Packages(packages) => {
                self.rows = LoadState::Ready(
                    packages
                        .into_iter()
                        .map(|package| InstalledApp {
                            package,
                            name: None,
                        })
                        .collect(),
                );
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
                            .child(table::td(None, false, true, row.package.as_str(), &t)),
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
                    )),
            )
            .child(self.scroll.render(SCROLL, body, &t, cx))
    }
}
