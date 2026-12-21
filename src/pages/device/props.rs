use crate::ui::interaction::PressFeedbackExt;

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, ClickEvent, Context, Div, ElementId, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Task, Window, px,
};

use crate::device::{DeviceBackend, DevicePermission, DeviceProp};
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::{input, metrics, panel, scrollbar, select, table, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SubTab {
    Props,
    Permissions,
}

/// protectionLevel 过滤项：0 = 全部（DeviceText::ProtectionAll），其余为字面量。
const LEVEL_NAMES: [&str; 4] = ["normal", "dangerous", "signature", "privileged"];

fn levels() -> Vec<SharedString> {
    let mut options = vec![SharedString::from(text::text(DeviceText::ProtectionAll))];
    options.extend(LEVEL_NAMES.iter().map(|name| SharedString::from(*name)));
    options
}

/// 属性 Tab：属性 / 权限双视图 + 双搜索 + protectionLevel 过滤。
pub struct PropsTab {
    backend: Arc<dyn DeviceBackend>,
    serial: Option<String>,
    sub: SubTab,
    props: LoadState<Vec<DeviceProp>>,
    permissions: LoadState<Vec<DevicePermission>>,
    props_search: Entity<InputState>,
    permissions_search: Entity<InputState>,
    props_query: String,
    permissions_query: String,
    level: usize,
    level_open: bool,
    generation: u64,
    task: Option<Task<()>>,
    scroll: scrollbar::VerticalScroll,
}

impl PropsTab {
    pub fn new(
        backend: Arc<dyn DeviceBackend>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let props_search =
            cx.new(|cx| input::state(window, cx, text::text(DeviceText::PropSearchPlaceholder)));
        input::style(&props_search, cx);
        let permissions_search = cx.new(|cx| {
            input::state(
                window,
                cx,
                text::text(DeviceText::PermissionSearchPlaceholder),
            )
        });
        input::style(&permissions_search, cx);

        cx.subscribe(&props_search, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.props_query = this.props_search.read(cx).value().to_lowercase();
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(
            &permissions_search,
            |this, _input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.permissions_query =
                        this.permissions_search.read(cx).value().to_lowercase();
                    cx.notify();
                }
            },
        )
        .detach();

        Self {
            backend,
            serial: None,
            sub: SubTab::Props,
            props: LoadState::Idle,
            permissions: LoadState::Idle,
            props_search,
            permissions_search,
            props_query: String::new(),
            permissions_query: String::new(),
            level: 0,
            level_open: false,
            generation: 0,
            task: None,
            scroll: scrollbar::VerticalScroll::default(),
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        self.serial = Some(serial);
        self.sub = SubTab::Props;
        self.level = 0;
        self.level_open = false;
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        self.task = None;
        self.level_open = false;
    }

    /// 离屏测试桩：注入指定设备的属性刷新失败，触发 DevicePage 断联观察。
    #[cfg(test)]
    pub(super) fn fail_for_test(&mut self, serial: &str, error: &str, cx: &mut Context<Self>) {
        self.serial = Some(serial.into());
        self.props = LoadState::Failed(error.into());
        cx.notify();
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        self.props = LoadState::Loading;
        self.permissions = LoadState::Loading;
        cx.notify();

        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let (props, permissions) = cx
                .background_spawn(async move {
                    let props = backend.props(&serial).await;
                    (props, backend.permissions(&serial))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.props = match props {
                    Ok(props) => LoadState::Ready(props),
                    Err(error) => LoadState::Failed(error),
                };
                this.permissions = match permissions {
                    Ok(permissions) => LoadState::Ready(permissions),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn set_preview_search(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.props_search.update(cx, |input, cx| {
            input.set_value(query.to_string(), window, cx)
        });
        self.permissions_search.update(cx, |input, cx| {
            input.set_value(query.to_string(), window, cx)
        });
        self.props_query = query.to_lowercase();
        self.permissions_query = query.to_lowercase();
    }

    /// 原型 `.tabs` 子页签条：与主 Tab 条同款 30px 样式，放在面板头部之上。
    fn sub_tabs(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let mut bar = gpui::div()
            .flex()
            .items_center()
            .h(px(metrics::TAB_H))
            .px(px(12.))
            .gap(px(2.))
            .bg(t.table_head_bg)
            .border_b_1()
            .border_color(t.border);
        bar = bar.child(self.sub_button(SubTab::Props, text::text(DeviceText::TabProps), t, cx));
        bar.child(self.sub_button(
            SubTab::Permissions,
            text::text(DeviceText::TabPermissions),
            t,
            cx,
        ))
    }

    fn sub_button(
        &self,
        sub: SubTab,
        label: &'static str,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.sub == sub;
        let on_click = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            if this.sub == sub {
                return;
            }
            this.sub = sub;
            this.level_open = false;
            cx.notify();
        });
        gpui::div()
            .id(ElementId::from(match sub {
                SubTab::Props => "sub-props",
                SubTab::Permissions => "sub-permissions",
            }))
            .relative()
            .h_full()
            .px(px(12.))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(px(metrics::TEXT_MD))
            .font_family(t.sans.clone())
            .text_color(if active { t.primary } else { t.text_weak })
            .when(!active, |d| d.hover(|s| s.text_color(t.text_secondary)))
            .press_feedback(t.pressed)
            .on_click(on_click)
            .child(label)
            .when(active, |d| {
                d.child(
                    gpui::div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(-1.))
                        .h(px(2.))
                        .bg(t.primary),
                )
            })
            .into_any_element()
    }

    /// 原型 panel-head：左侧搜索（权限视图再带保护级别过滤），右侧计数。
    fn panel_head(&self, t: &theme::AppTokens, count: usize, cx: &mut Context<Self>) -> Div {
        let search = match self.sub {
            SubTab::Props => &self.props_search,
            SubTab::Permissions => &self.permissions_search,
        };

        let mut left = gpui::div().flex().items_center().gap(px(8.));
        left = left.child(gpui::div().w(px(260.)).child(input::field(
            "props-search",
            search,
            Some(Icon::Search),
            t,
            cx,
        )));
        if self.sub == SubTab::Permissions {
            left = left.child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(t.text_weak)
                    .child(text::text(DeviceText::FilterProtectionLevel)),
            );
            let weak = cx.entity().downgrade();
            let pick: select::Picker = Rc::new(move |index, _window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.level = index;
                    this.level_open = false;
                    cx.notify();
                });
            });
            let toggle = cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.level_open = !this.level_open;
                cx.notify();
            });
            let options = levels();
            left = left.child(select::dropdown(
                "level-dropdown",
                options[self.level].clone(),
                self.level_open,
                self.level,
                options,
                132.,
                t,
                toggle,
                pick,
            ));
        }

        panel::head(
            t,
            left,
            gpui::div().child(panel::meta(
                text::format(CommonText::ItemCount, &[("count", &count.to_string())]),
                t,
            )),
        )
    }

    fn props_rows(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows: Vec<AnyElement> = Vec::new();
        match &self.props {
            LoadState::Idle | LoadState::Loading => {
                rows.push(
                    table::skeleton(t, &[0.3, 0.5, 0.35, 0.6, 0.3, 0.5])
                        .px(px(metrics::PAD_X))
                        .into_any_element(),
                );
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                rows.push(
                    table::error(t, error.clone(), retry)
                        .px(px(metrics::PAD_X))
                        .into_any_element(),
                );
            }
            LoadState::Ready(props) => {
                let matched: Vec<&DeviceProp> = props
                    .iter()
                    .filter(|prop| prop.key.to_lowercase().contains(&self.props_query))
                    .collect();
                if matched.is_empty() {
                    rows.push(
                        table::hint(t, text::text(DeviceText::NoMatchingProps))
                            .px(px(metrics::PAD_X))
                            .into_any_element(),
                    );
                }
                for prop in matched {
                    rows.push(
                        table::row(t)
                            .child(table::td(Some(268.), false, true, prop.key.clone(), t))
                            .child(table::td(None, false, true, prop.value.clone(), t))
                            .into_any_element(),
                    );
                }
            }
        }
        rows
    }

    fn permission_rows(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows: Vec<AnyElement> = Vec::new();
        match &self.permissions {
            LoadState::Idle | LoadState::Loading => {
                rows.push(
                    table::skeleton(t, &[0.35, 0.3, 0.4, 0.25, 0.45])
                        .px(px(metrics::PAD_X))
                        .into_any_element(),
                );
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                rows.push(
                    table::error(t, error.clone(), retry)
                        .px(px(metrics::PAD_X))
                        .into_any_element(),
                );
            }
            LoadState::Ready(permissions) => {
                let level = self.level;
                let matched: Vec<&DevicePermission> = permissions
                    .iter()
                    .filter(|permission| {
                        permission
                            .name
                            .to_lowercase()
                            .contains(&self.permissions_query)
                    })
                    .filter(|permission| {
                        level == 0
                            || permission
                                .protection_level
                                .as_deref()
                                .map(|value| value.contains(LEVEL_NAMES[level - 1]))
                                .unwrap_or(false)
                    })
                    .collect();
                if matched.is_empty() {
                    rows.push(
                        table::hint(t, text::text(DeviceText::NoMatchingPermissions))
                            .px(px(metrics::PAD_X))
                            .into_any_element(),
                    );
                }
                for permission in matched {
                    rows.push(
                        table::row(t)
                            .child(table::td(None, false, true, permission.name.clone(), t))
                            .child(table::td(
                                Some(188.),
                                false,
                                true,
                                permission
                                    .protection_level
                                    .clone()
                                    .unwrap_or_else(|| "-".to_string()),
                                t,
                            ))
                            .into_any_element(),
                    );
                }
            }
        }
        rows
    }
}

impl Render for PropsTab {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        if self.serial.is_none() {
            return panel::centered(&t, text::text(DeviceText::SelectDeviceFirst))
                .into_any_element();
        }

        let count = match self.sub {
            SubTab::Props => self
                .props
                .ready()
                .map(|props| {
                    props
                        .iter()
                        .filter(|prop| prop.key.to_lowercase().contains(&self.props_query))
                        .count()
                })
                .unwrap_or(0),
            SubTab::Permissions => self
                .permissions
                .ready()
                .map(|permissions| {
                    let level = self.level;
                    permissions
                        .iter()
                        .filter(|permission| {
                            permission
                                .name
                                .to_lowercase()
                                .contains(&self.permissions_query)
                                && (level == 0
                                    || permission
                                        .protection_level
                                        .as_deref()
                                        .map(|value| value.contains(LEVEL_NAMES[level - 1]))
                                        .unwrap_or(false))
                        })
                        .count()
                })
                .unwrap_or(0),
        };

        let rows: Vec<AnyElement> = match self.sub {
            SubTab::Props => self.props_rows(&t, cx),
            SubTab::Permissions => self.permission_rows(&t, cx),
        };
        let key_head = match self.sub {
            SubTab::Props => text::text(DeviceText::PropKeyLabel),
            SubTab::Permissions => text::text(DeviceText::PermissionNameLabel),
        };
        let value_head = match self.sub {
            SubTab::Props => text::text(DeviceText::PropValueLabel),
            SubTab::Permissions => text::text(DeviceText::PermissionProtectionLevel),
        };

        gpui::div()
            .h_full()
            .w_full()
            .pt(px(metrics::PAGE_PT))
            .px(px(metrics::PAGE_PX))
            .pb(px(metrics::PAGE_PX))
            .child(
                panel::panel(&t)
                    .h_full()
                    .child(self.sub_tabs(&t, cx))
                    .child(self.panel_head(&t, count, cx))
                    .child(
                        table::head(&t)
                            .child(table::th(
                                key_head,
                                match self.sub {
                                    SubTab::Props => Some(268.),
                                    SubTab::Permissions => None,
                                },
                                false,
                                true,
                                &t,
                            ))
                            .child(table::th(
                                value_head,
                                match self.sub {
                                    SubTab::Props => None,
                                    SubTab::Permissions => Some(188.),
                                },
                                false,
                                true,
                                &t,
                            )),
                    )
                    .child(
                        self.scroll.render(
                            scrollbar::ScrollbarIds {
                                bar: "props-scrollbar",
                                track: "props-scroll-track",
                                thumb: "props-scroll-thumb",
                                start: "props-scroll-up",
                                end: "props-scroll-down",
                            },
                            gpui::div()
                                .id("props-scroll")
                                .child(gpui::div().children(rows)),
                            &t,
                            cx,
                        ),
                    ),
            )
            .into_any_element()
    }
}

impl super::DeviceFailure for PropsTab {
    fn device_failure(&self) -> Option<(String, String)> {
        let serial = self.serial.clone()?;
        let error = match (&self.props, &self.permissions) {
            (LoadState::Failed(error), _) | (_, LoadState::Failed(error)) => error.clone(),
            _ => return None,
        };
        Some((serial, error))
    }
}

#[cfg(test)]
mod scroll_tests {
    use super::*;
    use gpui_kit::gpui::{Bounds, WindowBounds, WindowOptions, point, size};
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn vertical_scrollbar_tracks_content(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, tab) = crate::test_window::open_test_window(
            cx,
            Some(size(px(1200.), px(260.))),
            |window, cx| {
                let backend = Arc::new(crate::device::NativeDeviceBackend::new(Arc::new(
                    crate::db::Db::in_memory().unwrap(),
                )));
                cx.new(|cx| PropsTab::new(backend, window, cx))
            },
        );
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("fixture".into());
                tab.props = LoadState::Ready(
                    (0..100)
                        .map(|i| DeviceProp {
                            key: format!("prop.{i}"),
                            value: "value".into(),
                        })
                        .collect(),
                );
                tab.permissions = LoadState::Ready(
                    (0..100)
                        .map(|i| DevicePermission {
                            name: format!("permission.{i}"),
                            package: "android".into(),
                            label: None,
                            description: None,
                            protection_level: None,
                        })
                        .collect(),
                );
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("props-scrollbar").is_some());
            window.click("props-scroll-down", cx);
            assert!(tab.read(cx).scroll.handle.offset().y < px(0.));

            tab.update(cx, |tab, cx| {
                tab.sub = SubTab::Permissions;
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("props-scrollbar").is_some());

            tab.update(cx, |tab, cx| {
                tab.props = LoadState::Ready(vec![]);
                tab.permissions = LoadState::Ready(vec![]);
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("props-scrollbar").is_none());
        })
        .unwrap();
    }
}
