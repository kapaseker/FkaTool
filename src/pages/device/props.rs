use std::rc::Rc;

use gpui_kit::AppContext;
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, ClickEvent, Context, Div, ElementId, Entity, InteractiveElement, IntoElement,
    ParentElement, Render, Stateful, StatefulInteractiveElement, Styled, Task, Window, px,
};

use crate::platform::{self, DevicePermission, DeviceProp};
use crate::resource::{icons::Icon, strings};
use crate::ui::state::LoadState;
use crate::ui::{input, panel, select, table, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SubTab {
    Props,
    Permissions,
}

const LEVELS: [&str; 5] = [
    strings::PROTECTION_ALL,
    "normal",
    "dangerous",
    "signature",
    "privileged",
];

/// 属性 Tab：属性 / 权限双视图 + 双搜索 + protectionLevel 过滤。
pub struct PropsTab {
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
}

impl PropsTab {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let props_search = cx.new(|cx| input::state(window, cx, strings::PROP_SEARCH_PLACEHOLDER));
        input::style(&props_search, cx);
        let permissions_search =
            cx.new(|cx| input::state(window, cx, strings::PERMISSION_SEARCH_PLACEHOLDER));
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

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        self.props = LoadState::Loading;
        self.permissions = LoadState::Loading;
        cx.notify();

        self.task = Some(cx.spawn(async move |this, cx| {
            let serial_for_props = serial.clone();
            let props = cx
                .background_spawn(async move {
                    platform::list_device_props(&serial_for_props).map_err(|e| e.to_string())
                })
                .await;
            let permissions = cx
                .background_spawn(async move {
                    platform::list_device_permissions(&serial).map_err(|e| e.to_string())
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

    fn sub_button(
        &self,
        sub: SubTab,
        label: &'static str,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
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
            .h(px(24.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(3.))
            .cursor_pointer()
            .when(active, |d| d.bg(t.selected))
            .when(!active, |d| d.hover(|s| s.bg(t.hover)))
            .on_click(on_click)
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(if active { t.text } else { t.text_weak })
                    .child(label),
            )
    }

    fn panel_head(&self, t: &theme::AppTokens, count: usize, cx: &mut Context<Self>) -> Div {
        let search = match self.sub {
            SubTab::Props => &self.props_search,
            SubTab::Permissions => &self.permissions_search,
        };

        let mut right = gpui::div().flex().items_center().gap(px(8.));
        right = right.child(
            gpui::div()
                .text_size(px(10.))
                .font_family(t.mono.clone())
                .text_color(t.text_faint)
                .child(strings::ITEM_COUNT.replace("{}", &count.to_string())),
        );
        right = right.child(gpui::div().w(px(200.)).child(input::field(
            "props-search",
            search,
            Some(Icon::Search),
            t,
        )));
        if self.sub == SubTab::Permissions {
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
            right = right.child(select::dropdown(
                "level-dropdown",
                LEVELS[self.level],
                self.level_open,
                self.level,
                LEVELS.to_vec(),
                132.,
                t,
                toggle,
                pick,
            ));
        }

        panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(self.sub_button(SubTab::Props, strings::TAB_PROPS, t, cx))
                .child(self.sub_button(SubTab::Permissions, strings::TAB_PERMISSIONS, t, cx)),
            right,
        )
    }

    fn props_rows(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut rows: Vec<AnyElement> = Vec::new();
        match &self.props {
            LoadState::Idle | LoadState::Loading => {
                rows.push(table::skeleton(t, &[0.3, 0.5, 0.35, 0.6, 0.3, 0.5]).into_any_element());
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                rows.push(table::error(t, error.clone(), retry).into_any_element());
            }
            LoadState::Ready(props) => {
                let matched: Vec<&DeviceProp> = props
                    .iter()
                    .filter(|prop| prop.key.to_lowercase().contains(&self.props_query))
                    .collect();
                if matched.is_empty() {
                    rows.push(table::hint(t, strings::NO_MATCHING_PROPS).into_any_element());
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
                rows.push(table::skeleton(t, &[0.35, 0.3, 0.4, 0.25, 0.45]).into_any_element());
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                rows.push(table::error(t, error.clone(), retry).into_any_element());
            }
            LoadState::Ready(permissions) => {
                let level = LEVELS[self.level];
                let matched: Vec<&DevicePermission> = permissions
                    .iter()
                    .filter(|permission| {
                        permission
                            .name
                            .to_lowercase()
                            .contains(&self.permissions_query)
                    })
                    .filter(|permission| {
                        level == strings::PROTECTION_ALL
                            || permission
                                .protection_level
                                .as_deref()
                                .map(|value| value.contains(level))
                                .unwrap_or(false)
                    })
                    .collect();
                if matched.is_empty() {
                    rows.push(table::hint(t, strings::NO_MATCHING_PERMISSIONS).into_any_element());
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
            return panel::centered(&t, strings::SELECT_DEVICE_FIRST).into_any_element();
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
                    let level = LEVELS[self.level];
                    permissions
                        .iter()
                        .filter(|permission| {
                            permission
                                .name
                                .to_lowercase()
                                .contains(&self.permissions_query)
                                && (level == strings::PROTECTION_ALL
                                    || permission
                                        .protection_level
                                        .as_deref()
                                        .map(|value| value.contains(level))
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
            SubTab::Props => strings::PROP_KEY_LABEL,
            SubTab::Permissions => strings::PERMISSION_NAME_LABEL,
        };
        let value_head = match self.sub {
            SubTab::Props => strings::PROP_VALUE_LABEL,
            SubTab::Permissions => strings::PERMISSION_PROTECTION_LEVEL,
        };

        gpui::div()
            .h_full()
            .w_full()
            .p(px(18.))
            .py(px(14.))
            .child(
                panel::panel(&t)
                    .h_full()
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
                        gpui::div()
                            .id("props-scroll")
                            .flex_1()
                            .min_h(px(0.))
                            .overflow_y_scroll()
                            .children(rows),
                    ),
            )
            .into_any_element()
    }
}
