use crate::ui::interaction::PressFeedbackExt;

use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::base::input::{InputEvent, InputState};
use gpui_kit::base::{DialogChangeReason, TestTextExt};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Task, Window, px,
};

use crate::device::{DeviceBackend, DeviceInfo, DeviceState};
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText, DeviceText, ShellText};
use crate::ui::state::LoadState;
use crate::ui::{button, dialog, input, list_row, metrics, scrollbar, table, theme, toast};

/// 记住的上次手动选择的设备序列号（settings 表键名）。
const LAST_DEVICE_KEY: &str = "last_device_serial";

mod apps;
mod disk;
mod files;
mod overview;
mod perf;
mod perf_detail;
mod props;

use apps::AppsTab;
use disk::DiskTab;
use files::FilesTab;
use overview::OverviewTab;
use perf::PerfTab;
use props::PropsTab;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Props,
    Disk,
    Files,
    Perf,
    Apps,
}

impl Tab {
    fn label(self) -> &'static str {
        match self {
            Tab::Overview => text::text(DeviceText::TabOverview),
            Tab::Props => text::text(DeviceText::TabProps),
            Tab::Disk => text::text(DeviceText::TabDisk),
            Tab::Files => text::text(DeviceText::TabFiles),
            Tab::Perf => text::text(DeviceText::TabPerf),
            Tab::Apps => text::text(DeviceText::TabApps),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Tab::Overview => "tab-overview",
            Tab::Props => "tab-props",
            Tab::Disk => "tab-disk",
            Tab::Files => "tab-files",
            Tab::Perf => "tab-perf",
            Tab::Apps => "tab-apps",
        }
    }
}

/// 断联汇聚的只读探针：任一刷新态为 `Failed` 时返回（当前设备序列号，错误文本）。
/// DevicePage 观察各 Tab 实体并据此做底层断联判定，Tab 的失败分支无需逐点埋线。
pub(super) trait DeviceFailure {
    fn device_failure(&self) -> Option<(String, String)>;
}

/// 设备页：当前设备的详情 Tab；设备列表迁入状态栏触发的设备选择模态弹窗。
pub struct DevicePage {
    backend: Arc<dyn DeviceBackend>,
    devices: LoadState<Vec<DeviceInfo>>,
    devices_generation: u64,
    devices_task: Option<Task<()>>,
    /// 断联核实去重：已用列表核实过的（设备序列号，失败文本）。
    gone_checked: Option<(String, String)>,
    selected: Option<String>,
    pending_device: Option<String>,
    search: Entity<InputState>,
    query: String,
    /// 设备选择弹窗是否打开（由 AppShell 跨页渲染）。
    dialog_open: bool,
    /// 启动后尚未拿到首个扫描结果：首个结果到达时尝试恢复记忆设备。
    remember_pending: bool,
    /// 原型演示态直达：一次性补选意图，下一次设备列表 Ready 时选中首台在线设备。
    preview_autoselect: bool,
    tab: Tab,
    overview: Entity<OverviewTab>,
    props: Entity<PropsTab>,
    disk: Entity<DiskTab>,
    files: Entity<FilesTab>,
    perf: Entity<PerfTab>,
    apps: Entity<AppsTab>,
    wifi_open: bool,
    wifi_input: Entity<InputState>,
    wifi_history: Vec<String>,
    wifi_history_task: Option<Task<()>>,
    wifi_connecting: bool,
    wifi_error: Option<String>,
    wifi_task: Option<Task<()>>,
    wifi_focus: FocusHandle,
    dialog_focus: FocusHandle,
    scroll: scrollbar::VerticalScroll,
    wifi_scroll: scrollbar::VerticalScroll,
}

impl DevicePage {
    pub fn new(
        backend: Arc<dyn DeviceBackend>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search =
            cx.new(|cx| input::state(window, cx, text::text(DeviceText::SearchPlaceholder)));
        input::style(&search, cx);
        cx.subscribe(&search, |this, _input, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.query = this.search.read(cx).value().to_string();
                this.validate_pending_device();
                cx.notify();
            }
        })
        .detach();

        let wifi_input =
            cx.new(|cx| input::state(window, cx, text::text(DeviceText::WifiIpPlaceholder)));
        input::style(&wifi_input, cx);
        let page = Self {
            overview: cx.new(|_| OverviewTab::new(backend.clone())),
            props: cx.new(|cx| PropsTab::new(backend.clone(), window, cx)),
            disk: cx.new(|_| DiskTab::new(backend.clone())),
            files: cx.new(|cx| FilesTab::new(backend.clone(), window, cx)),
            perf: cx.new(|cx| PerfTab::new(backend.clone(), window, cx)),
            apps: cx.new(|cx| AppsTab::new(backend.clone(), window, cx)),
            backend,
            devices: LoadState::Idle,
            devices_generation: 0,
            devices_task: None,
            gone_checked: None,
            selected: None,
            pending_device: None,
            search,
            query: String::new(),
            dialog_open: false,
            remember_pending: true,
            preview_autoselect: false,
            tab: Tab::Overview,
            wifi_open: false,
            wifi_input,
            wifi_history: Vec::new(),
            wifi_history_task: None,
            wifi_connecting: false,
            wifi_error: None,
            wifi_task: None,
            wifi_focus: cx.focus_handle(),
            dialog_focus: cx.focus_handle(),
            scroll: scrollbar::VerticalScroll::default(),
            wifi_scroll: scrollbar::VerticalScroll::default(),
        };
        // 断联汇聚：Tab 刷新失败时错误文本已存于自身状态，这里统一观察并在
        // 命中后用设备列表核实存活（事件驱动，无定时器）。
        Self::watch_gone(&page.overview, cx);
        Self::watch_gone(&page.props, cx);
        Self::watch_gone(&page.disk, cx);
        Self::watch_gone(&page.files, cx);
        Self::watch_gone(&page.perf, cx);
        Self::watch_gone(&page.apps, cx);
        page
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("device: activate");
        self.load_wifi_history(cx);
        self.refresh_devices(cx);
        self.activate_tab(cx);
    }

    pub fn on_deactivate(&mut self, cx: &mut Context<Self>) {
        log::info!("device: deactivate");
        self.devices_task = None;
        self.stop_polling(cx);
    }

    /// 停止当前 Tab 的加载 / 轮询。切页与换设备都走这里。
    pub fn stop_polling(&mut self, cx: &mut Context<Self>) {
        match self.tab {
            Tab::Overview => self.overview.update(cx, |tab, _| tab.on_deactivate()),
            Tab::Props => self.props.update(cx, |tab, _| tab.on_deactivate()),
            Tab::Disk => self.disk.update(cx, |tab, _| tab.on_deactivate()),
            Tab::Files => self.files.update(cx, |tab, _| tab.on_deactivate()),
            Tab::Perf => self.perf.update(cx, |tab, cx| tab.on_deactivate(cx)),
            // Keep loading the current device's app names when browsing other tabs.
            Tab::Apps => {}
        }
    }

    fn activate_tab(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.selected.clone() else {
            return;
        };
        match self.tab {
            Tab::Overview => self
                .overview
                .update(cx, |tab, cx| tab.on_activate(serial, cx)),
            Tab::Props => self.props.update(cx, |tab, cx| tab.on_activate(serial, cx)),
            Tab::Disk => self.disk.update(cx, |tab, cx| tab.on_activate(serial, cx)),
            Tab::Files => self.files.update(cx, |tab, cx| tab.on_activate(serial, cx)),
            Tab::Perf => self.perf.update(cx, |tab, cx| tab.on_activate(serial, cx)),
            Tab::Apps => self.apps.update(cx, |tab, cx| tab.on_activate(serial, cx)),
        }
    }

    fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab == tab {
            return;
        }
        self.stop_polling(cx);
        self.tab = tab;
        self.activate_tab(cx);
        cx.notify();
    }

    #[cfg(feature = "ui-test")]
    pub fn show_files_loading_for_test(&mut self, cx: &mut Context<Self>) {
        self.files
            .update(cx, |tab, cx| tab.show_loading_for_test(cx));
    }

    /// 原型 Dock：直接切换设备页 Tab，供自动化验证使用。
    /// 未选设备时自动选中第一个在线设备，跳过 canvas 内的选择操作。
    #[cfg(target_arch = "wasm32")]
    pub fn preview_set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.selected.is_none()
            && let Some(device) = self.devices.ready().and_then(|devices| {
                devices
                    .iter()
                    .find(|device| device.state == DeviceState::Online)
            })
        {
            self.select_device(device.serial.clone(), cx);
        }
        self.set_tab(tab, cx);
    }

    #[cfg(target_arch = "wasm32")]
    pub fn preview_signature(&mut self, cx: &mut Context<Self>) {
        self.set_tab(Tab::Overview, cx);
        self.overview.update(cx, |tab, cx| {
            tab.on_deactivate();
            tab.fetch_signature(cx);
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub fn refresh_preview_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if self.tab == tab {
            if tab == Tab::Apps {
                self.apps.update(cx, |tab, cx| tab.reload(cx));
                return;
            }
            self.stop_polling(cx);
            self.activate_tab(cx);
        }
    }

    /// 原型 Dock 切换进程详情演示态：未打开则自动进入第一个应用进程的详情。
    #[cfg(target_arch = "wasm32")]
    pub fn preview_reload_perf_detail(&mut self, cx: &mut Context<Self>) {
        self.preview_set_tab(Tab::Perf, cx);
        self.perf
            .update(cx, |tab, cx| tab.preview_open_or_reload_detail(cx));
    }

    #[cfg(target_arch = "wasm32")]
    pub fn set_preview_file_drag(&mut self, hovering: bool, cx: &mut Context<Self>) {
        if hovering {
            if self.tab == Tab::Files {
                self.refresh_preview_tab(Tab::Files, cx);
            } else {
                self.set_tab(Tab::Files, cx);
            }
            if self.selected.is_none()
                && let Some(device) = self.devices.ready().and_then(|devices| {
                    devices
                        .iter()
                        .find(|device| device.state == DeviceState::Online)
                })
            {
                self.select_device(device.serial.clone(), cx);
            }
        }
        self.files
            .update(cx, |tab, cx| tab.set_preview_drop_hover(hovering, cx));
    }

    #[cfg(target_arch = "wasm32")]
    pub fn set_preview_property_search(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.props
            .update(cx, |tab, cx| tab.set_preview_search(query, window, cx));
    }

    /// 当前选中的设备序列号；未选择时为 None。
    pub fn selected_serial(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    /// 状态栏设备区域：文案（连接中/请连接设备/选择你的设备/序列号）与圆点是否亮绿。
    pub fn status_bar_state(&self) -> (SharedString, bool) {
        if let Some(serial) = &self.selected {
            return (serial.clone().into(), true);
        }
        let label = match &self.devices {
            LoadState::Idle | LoadState::Loading => text::text(ShellText::DeviceConnecting),
            LoadState::Failed(_) => text::text(ShellText::DeviceNone),
            LoadState::Ready(devices) if devices.is_empty() => text::text(ShellText::DeviceNone),
            LoadState::Ready(_) => text::text(ShellText::DeviceSelect),
        };
        (label.into(), false)
    }

    /// 观察单个 Tab 实体：任何 notify 后只读一次其失败探针，命中即处理。
    fn watch_gone<T: DeviceFailure + 'static>(tab: &Entity<T>, cx: &mut Context<Self>) {
        cx.observe(tab, |this, tab, cx| {
            let failure = tab.read(cx).device_failure();
            this.handle_tab_failure(failure, cx);
        })
        .detach();
    }

    /// 当前选中设备的刷新失败：不猜错误文本，立即用设备列表核实一次存活（事件驱动，无定时器），
    /// 由 apply_devices 依据权威结果决定去留——设备不在场或列表拉不到即清空选择，
    /// 业务性失败（权限、路径等）设备仍在列表则保留。同一（设备，错误）只核实一次，
    /// 防止 Failed 常驻态在后续 notify 时反复触发刷新。
    fn handle_tab_failure(&mut self, failure: Option<(String, String)>, cx: &mut Context<Self>) {
        let Some((serial, error)) = failure else {
            return;
        };
        // 只响应仍被选中的那台设备的失败；陈旧任务与其它设备一律忽略。
        if self.selected.as_deref() != Some(serial.as_str()) {
            return;
        }
        if self
            .gone_checked
            .as_ref()
            .is_some_and(|(s, e)| *s == serial && *e == error)
        {
            return;
        }
        log::info!("device: probe liveness after tab failure: {serial}");
        self.gone_checked = Some((serial, error));
        self.refresh_devices(cx);
    }

    fn select_device(&mut self, serial: String, cx: &mut Context<Self>) {
        // 再次点击已选中的设备不做任何处理；取消选择仅在设备离线时发生。
        if self.selected.as_deref() == Some(serial.as_str()) {
            return;
        }
        self.stop_polling(cx);
        self.apps.update(cx, |tab, _| tab.clear_device());
        // 手动点选 = 用户主动意愿：写入记忆，仅下次启动时用于自动恢复。
        self.backend.save_setting(LAST_DEVICE_KEY, &serial);
        self.selected = Some(serial);
        self.activate_tab(cx);
        cx.notify();
    }

    /// 原型演示态直达：下一次设备列表 Ready 时补选首台在线设备（一次性意图）。
    pub fn preview_autoselect_online(&mut self) {
        self.preview_autoselect = true;
    }

    /// 原型演示态直达：清空选中并驻留空态，后续列表刷新不自动补选，
    /// 直到再次置补选意图或用户在弹窗手动选择。
    pub fn preview_unselect_device(&mut self, cx: &mut Context<Self>) {
        self.preview_autoselect = false;
        if self.selected.take().is_some() {
            self.stop_polling(cx);
            self.apps.update(cx, |tab, _| tab.clear_device());
        }
        cx.notify();
    }

    pub fn refresh_devices(&mut self, cx: &mut Context<Self>) {
        self.devices_generation += 1;
        let generation = self.devices_generation;
        self.devices = LoadState::Loading;
        cx.notify();

        let backend = self.backend.clone();
        self.devices_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.devices().await })
                .await;
            let _ = this.update(cx, |this, cx| this.apply_devices(generation, result, cx));
        }));
    }

    fn apply_devices(
        &mut self,
        generation: u64,
        result: Result<Vec<DeviceInfo>, String>,
        cx: &mut Context<Self>,
    ) {
        if generation != self.devices_generation {
            return;
        }
        match result {
            Ok(devices) => {
                self.devices = LoadState::Ready(devices);
                // 已选设备掉线 / 被拔掉时清空，不自动补选其它设备。
                let keep = self
                    .selected
                    .as_deref()
                    .is_some_and(|serial| self.online_device(serial).is_some());
                if !keep && self.selected.is_some() {
                    self.stop_polling(cx);
                    self.apps.update(cx, |tab, _| tab.clear_device());
                    self.selected = None;
                }
                // 仅启动后的首个扫描结果尝试恢复记忆设备；不在场则不降级补选。
                if self.remember_pending {
                    self.remember_pending = false;
                    if self.selected.is_none() {
                        let remembered = self.backend.setting(LAST_DEVICE_KEY);
                        let hit = remembered
                            .as_deref()
                            .and_then(|serial| self.online_device(serial))
                            .map(|device| device.serial.clone());
                        if let Some(serial) = hit {
                            if self.dialog_open {
                                self.pending_device = Some(serial.clone());
                            }
                            self.selected = Some(serial);
                            self.activate_tab(cx);
                        }
                    }
                }
                // 原型演示态直达：消费一次性补选意图（真机无人置位，行为不变）。
                if self.preview_autoselect {
                    self.preview_autoselect = false;
                    if self.selected.is_none()
                        && let Some(device) = self.devices.ready().and_then(|list| {
                            list.iter()
                                .find(|device| device.state == DeviceState::Online)
                        })
                    {
                        let serial = device.serial.clone();
                        self.select_device(serial, cx);
                    }
                }
            }
            Err(error) => {
                self.remember_pending = false;
                self.devices = LoadState::Failed(error);
                self.stop_polling(cx);
                self.apps.update(cx, |tab, _| tab.clear_device());
                self.selected = None;
            }
        }
        self.validate_pending_device();
        cx.notify();
    }

    fn matches_search(device: &DeviceInfo, query: &str) -> bool {
        query.is_empty()
            || device.serial.to_lowercase().contains(query)
            || device
                .model
                .as_ref()
                .is_some_and(|model| model.to_lowercase().contains(query))
    }

    fn validate_pending_device(&mut self) {
        if !self.devices.is_loading()
            && let Some(serial) = &self.pending_device
            && self
                .online_device(serial)
                .is_none_or(|device| !Self::matches_search(device, &self.query.to_lowercase()))
        {
            self.pending_device = None;
        }
    }

    fn online_device(&self, serial: &str) -> Option<&DeviceInfo> {
        self.devices
            .ready()
            .and_then(|devices| devices.iter().find(|device| device.serial == serial))
            .filter(|device| device.state == DeviceState::Online)
    }

    fn online_count(&self) -> usize {
        self.devices
            .ready()
            .map(|devices| {
                devices
                    .iter()
                    .filter(|device| device.state == DeviceState::Online)
                    .count()
            })
            .unwrap_or(0)
    }

    #[cfg(feature = "ui-test")]
    pub(crate) fn search_state_for_test(&self, cx: &App) -> (String, String, Vec<String>) {
        let online = self
            .devices
            .ready()
            .into_iter()
            .flatten()
            .filter(|device| device.state == DeviceState::Online)
            .map(|device| device.serial.clone())
            .collect();
        (
            self.search.read(cx).value().to_string(),
            self.query.clone(),
            online,
        )
    }

    fn load_wifi_history(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        self.wifi_history_task = Some(cx.spawn(async move |this, cx| {
            let history = cx
                .background_spawn(async move { backend.wifi_history() })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.wifi_history = history.into_iter().rev().collect();
                cx.notify();
            });
        }));
    }

    // ---- 设备选择弹窗 ----

    /// 从状态栏或设备页空态打开：打开即刷新，保证列表是活的。
    pub fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog_open = true;
        self.pending_device = self.selected.clone();
        if !self.query.is_empty() {
            self.search
                .update(cx, |input, cx| input.set_value("", window, cx));
            self.query.clear();
        }
        window.focus(&self.dialog_focus, cx);
        self.refresh_devices(cx);
        cx.notify();
    }

    fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog_open = false;
        self.pending_device = None;
        cx.notify();
    }

    /// 供 AppShell 跨页叠加渲染的弹窗集合（设备选择在下、WiFi 在上）。
    pub fn dialogs(&mut self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = Vec::new();
        if let Some(element) = self.device_dialog(t, cx) {
            out.push(element);
        }
        if let Some(element) = self.wifi_dialog(t, cx) {
            out.push(element);
        }
        out
    }

    fn device_dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.dialog_open {
            return None;
        }
        let close = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, _window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| this.close_dialog(cx));
                }
            };
        let body = self.device_dialog_body(t, cx);
        let footer = self.device_dialog_footer(t, cx);
        Some(
            dialog::modal_sized(
                cx,
                text::text(DeviceText::SelectDevice),
                body,
                Some(footer),
                t,
                self.dialog_focus.clone(),
                close,
                on_open_change,
                px(480.),
                px(480.),
                "device-dialog-close",
            )
            .layer(0, !self.wifi_open)
            .into_any_element(),
        )
    }

    fn device_dialog_body(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> AnyElement {
        let refresh = cx.listener(|this, _: &ClickEvent, _window, cx| this.refresh_devices(cx));
        let open = cx.listener(|this, _: &ClickEvent, window, cx| this.open_wifi(window, cx));
        let status = if self.devices.is_loading() {
            text::text(DeviceText::LoadingDevices).to_string()
        } else {
            text::format(
                DeviceText::OnlineCount,
                &[("count", &self.online_count().to_string())],
            )
        };
        let head = gpui::div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(metrics::GAP_LG))
            .child(gpui::div().flex_1().min_w(px(0.)).child(input::field(
                "device-search",
                &self.search,
                Some(Icon::Search),
                t,
                cx,
            )))
            .child(button::icon_button(
                "device-refresh",
                Icon::Refresh,
                t,
                refresh,
            ))
            .child(button::secondary_icon(
                "device-wifi",
                Icon::Wifi,
                text::text(DeviceText::WifiTitle),
                t,
                open,
            ));
        gpui::div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .flex_col()
            .gap(px(metrics::GAP))
            .child(head)
            .child(
                gpui::div()
                    .flex_shrink_0()
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.sans.clone())
                    .text_color(t.text_secondary)
                    .child(SharedString::from(status.clone()).test_text(status)),
            )
            .child(self.device_list(t, cx))
            .into_any_element()
    }

    fn device_dialog_footer(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let confirm = cx.listener(|this, _: &ClickEvent, _window, cx| {
            if let Some(serial) = this.pending_device.take()
                && this.online_device(&serial).is_some()
            {
                this.select_device(serial, cx);
            }
            this.close_dialog(cx);
        });
        gpui::div().child(button::primary(
            "device-confirm",
            text::text(DeviceText::ConfirmSelection),
            t,
            confirm,
        ))
    }

    fn device_list(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let mut list = gpui::div().px(px(6.)).flex().flex_col().gap(px(2.));

        match &self.devices {
            LoadState::Idle | LoadState::Loading => {
                list = list.child(
                    table::skeleton(t, &[0.9, 0.6, 0.85, 0.5, 0.9, 0.65, 0.4]).px(px(metrics::GAP)),
                );
            }
            LoadState::Failed(error) => {
                let retry =
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.refresh_devices(cx));
                list = list.child(table::error(t, error.clone(), retry).px(px(metrics::GAP)));
            }
            LoadState::Ready(devices) => {
                let query = self.query.to_lowercase();
                let rows: Vec<&DeviceInfo> = devices
                    .iter()
                    .filter(|device| Self::matches_search(device, &query))
                    .collect();
                if rows.is_empty() {
                    if devices.is_empty() && query.is_empty() {
                        // 空态：文案已引导点击刷新按钮，无需额外的重新加载按钮。
                        list = list.child(
                            table::hint(t, text::text(DeviceText::NoConnectedDevice))
                                .px(px(metrics::GAP)),
                        );
                    } else {
                        list = list.child(
                            table::hint(t, text::text(DeviceText::NoMatchingDevices))
                                .px(px(metrics::GAP)),
                        );
                    }
                }
                for device in rows {
                    list = list.child(self.device_row(device, t, cx));
                }
            }
        }

        self.scroll.render(
            scrollbar::ScrollbarIds {
                bar: "device-scrollbar",
                track: "device-scroll-track",
                thumb: "device-scroll-thumb",
                start: "device-scroll-up",
                end: "device-scroll-down",
            },
            gpui::div().id("device-list").child(list),
            t,
            cx,
        )
    }

    fn device_row(
        &self,
        device: &DeviceInfo,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // 状态 chip：在线 success_bg/success，未授权 warning_bg/warning，其余 border_row/text_dim。
        let (status, chip_bg, chip_fg) = match device.state {
            DeviceState::Online => (
                text::text(DeviceText::StatusOnline),
                t.success_bg,
                t.success,
            ),
            DeviceState::Offline => (
                text::text(DeviceText::StatusOffline),
                t.border_row,
                t.text_dim,
            ),
            DeviceState::Unauthorized => (
                text::text(DeviceText::StatusUnauthorized),
                t.warning_bg,
                t.warning,
            ),
            DeviceState::Other => (
                text::text(DeviceText::StatusOffline),
                t.border_row,
                t.text_dim,
            ),
        };
        let disabled = device.state != DeviceState::Online;
        let current = self.selected.as_deref() == Some(device.serial.as_str());
        let selected = self.pending_device.as_deref() == Some(device.serial.as_str());
        let name = device
            .model
            .clone()
            .unwrap_or_else(|| device.serial.clone());

        let serial = device.serial.clone();
        let on_click = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.pending_device = Some(serial.clone());
            cx.notify();
        });

        // 弹窗紧凑行：list_row::row 上下内边距各 7px，内容 34px，总高约 48px。
        let content = gpui::div()
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(metrics::GAP_XS))
            .min_w(px(0.))
            .flex_1()
            .h(px(34.))
            .child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::GAP_SM))
                    .min_w(px(0.))
                    .child(
                        // 名字 +「当前」同容器：名字可截断，「当前」始终紧跟名字尾部。
                        gpui::div()
                            .flex()
                            .flex_1()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .min_w(px(0.))
                            .child(
                                gpui::div()
                                    .min_w(px(0.))
                                    .text_size(px(metrics::TEXT_MD))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .font_family(t.sans.clone())
                                    .text_color(t.text)
                                    .text_ellipsis()
                                    .child(name),
                            )
                            .when(current, |row| {
                                let label = text::text(DeviceText::CurrentDevice);
                                row.child(
                                    gpui::div()
                                        .flex_shrink_0()
                                        .text_size(px(metrics::TEXT_XS))
                                        .text_color(t.primary)
                                        .child(SharedString::from(label).test_text(label)),
                                )
                            }),
                    )
                    .child(
                        gpui::div()
                            .flex_shrink_0()
                            .h(px(metrics::CHIP_H))
                            .px(px(metrics::CHIP_PX))
                            .flex()
                            .items_center()
                            .rounded(px(metrics::RADIUS_SM))
                            .text_size(px(metrics::TEXT_XS))
                            .font_family(t.sans.clone())
                            .text_color(chip_fg)
                            .bg(chip_bg)
                            .child(SharedString::from(status).test_text(status)),
                    ),
            )
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_XS))
                    .font_family(t.sans.clone())
                    .text_color(t.text_faint)
                    .text_ellipsis()
                    .child(device.serial.clone()),
            );

        list_row::row(
            ElementId::from(format!("device-{}", device.serial)),
            selected,
            disabled,
            t,
            on_click,
            content,
        )
    }

    // ---- 主区 ----

    fn main_area(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<Div> {
        self.selected.as_ref()?;
        // 进程详情打开时占据整个主区（独立页面，无 Tab 条）。
        if self.tab == Tab::Perf && self.perf.read(cx).detail_open() {
            return Some(
                gpui::div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .child(self.perf.clone()),
            );
        }
        let content: AnyElement = match self.tab {
            Tab::Overview => self.overview.clone().into_any_element(),
            Tab::Props => self.props.clone().into_any_element(),
            Tab::Disk => self.disk.clone().into_any_element(),
            Tab::Files => self.files.clone().into_any_element(),
            Tab::Perf => self.perf.clone().into_any_element(),
            Tab::Apps => self.apps.clone().into_any_element(),
        };
        Some(
            gpui::div()
                .flex()
                .flex_col()
                .h_full()
                .w_full()
                .child(self.tabs_bar(t, cx))
                .child(gpui::div().flex_1().min_h(px(0.)).w_full().child(content)),
        )
    }

    fn tabs_bar(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        // 原型 .tabs：30px 条、底色 table_head_bg、1px 下边线，tab 间距 2px。
        let mut bar = gpui::div()
            .flex()
            .items_center()
            .h(px(metrics::TAB_H))
            .px(px(metrics::PAD))
            .gap(px(2.))
            .bg(t.table_head_bg)
            .border_b_1()
            .border_color(t.border);

        for tab in [
            Tab::Overview,
            Tab::Props,
            Tab::Disk,
            Tab::Files,
            Tab::Perf,
            Tab::Apps,
        ] {
            bar = bar.child(self.tab_button(tab, t, cx));
        }

        let actions = match self.tab {
            Tab::Props => self.tab_refresh("tab-refresh-props", t, cx, |this, cx| {
                this.props.update(cx, |tab, cx| tab.reload(cx))
            }),
            Tab::Disk => self.tab_refresh("tab-refresh-disk", t, cx, |this, cx| {
                this.disk.update(cx, |tab, cx| tab.reload(cx))
            }),
            Tab::Files => self.tab_refresh("tab-refresh-files", t, cx, |this, cx| {
                this.files.update(cx, |tab, cx| tab.reload(cx))
            }),
            Tab::Apps => self.tab_refresh("tab-refresh-apps", t, cx, |this, cx| {
                this.apps.update(cx, |tab, cx| tab.reload(cx))
            }),
            Tab::Overview | Tab::Perf => return bar,
        };

        bar.child(gpui::div().flex_1()).child(actions)
    }

    fn tab_button(&self, tab: Tab, t: &theme::AppTokens, cx: &mut Context<Self>) -> AnyElement {
        // 原型 .tab：30px 满高、左右 12px、12px 字；active 主色 + 2px 下划线压住条边线。
        let active = self.tab == tab;
        let on_click = cx.listener(move |this, _: &ClickEvent, _window, cx| this.set_tab(tab, cx));
        gpui::div()
            .id(ElementId::from(tab.id()))
            .relative()
            .h_full()
            .px(px(metrics::PAD))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(px(metrics::TEXT_MD))
            .font_family(t.sans.clone())
            .text_color(if active { t.primary } else { t.text_weak })
            .when(!active, |d| d.hover(|s| s.text_color(t.text_secondary)))
            .press_feedback(t.pressed)
            .on_click(on_click)
            .child(SharedString::from(tab.label()).test_text(tab.label()))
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
            .test_support()
            .into_any_element()
    }

    fn tab_refresh(
        &self,
        id: &'static str,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
        reload: fn(&mut Self, &mut Context<Self>),
    ) -> AnyElement {
        let listener = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            reload(this, cx);
        });
        button::icon_button(id, Icon::Refresh, t, listener).into_any_element()
    }

    // ---- WiFi 弹窗 ----

    pub fn open_wifi(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.wifi_task = None;
        self.wifi_open = true;
        self.wifi_error = None;
        self.wifi_connecting = false;
        window.focus(&self.wifi_focus, cx);
        cx.notify();
    }

    fn close_wifi(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.wifi_task = None;
        self.wifi_open = false;
        self.wifi_connecting = false;
        if self.dialog_open {
            window.focus(&self.dialog_focus, cx);
        }
        cx.notify();
    }

    fn wifi_dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.wifi_open {
            return None;
        }

        // 底栏对齐设备选择弹窗：正常态只有「连接」（取消与右上角 × 重复，已移除）；
        // 连接中/错误态整条隐藏。
        let footer = if self.wifi_connecting || self.wifi_error.is_some() {
            None
        } else {
            let ip = self.wifi_input.read(cx).value().to_string();
            let connect = cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.connect_wifi(ip.clone(), window, cx)
            });
            Some(gpui::div().child(button::primary(
                "wifi-connect",
                text::text(DeviceText::Connect),
                t,
                connect,
            )))
        };

        let body = self.wifi_body(t, cx);
        let close = cx.listener(|this, _: &ClickEvent, window, cx| this.close_wifi(window, cx));
        // Dialog 上下文把 Enter 绑定为 Confirm（默认直接关弹窗）；这里改为等价于点击
        // 「连接」，返回 false 阻止 Confirm 的默认关闭，弹窗由连接流程自行收口。
        let entity = cx.entity().clone();
        let on_confirm = move |_event: &ClickEvent, window: &mut Window, cx: &mut App| -> bool {
            let ip = entity.read(cx).wifi_input.read(cx).value().to_string();
            entity.update(cx, |this, cx| this.connect_wifi(ip, window, cx));
            false
        };
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| this.close_wifi(window, cx));
                }
            };

        Some(
            dialog::modal(
                cx,
                text::text(DeviceText::WifiTitle),
                body,
                footer,
                t,
                self.wifi_focus.clone(),
                close,
                on_open_change,
            )
            .layer(1, true)
            .on_ok(on_confirm)
            .into_any_element(),
        )
    }

    fn wifi_body(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        // 原型 .ph 连接中态：整个 body 换成居中占位。
        if self.wifi_connecting {
            let address = self.wifi_input.read(cx).value().to_string();
            return wifi_placeholder(t)
                .flex_1()
                .min_h(px(0.))
                .child(text::text(DeviceText::Connecting))
                .child(wifi_placeholder_detail(t, t.text_dim).child(address));
        }

        // 原型 .ph.err 错误态：alert 图标 + 标题 + 详情 + 重试回表单。
        if let Some(error) = self.wifi_error.clone() {
            let back = cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.wifi_error = None;
                cx.notify();
            });
            return wifi_placeholder(t)
                .flex_1()
                .min_h(px(0.))
                .child(button::svg_icon(Icon::Alert, 22., t.error))
                .child(text::text(DeviceText::ErrAdbConnectFailed))
                .child(wifi_placeholder_detail(t, t.text_faint).child(error))
                .child(button::tiny(
                    "wifi-retry",
                    text::text(CommonText::Retry),
                    t,
                    back,
                ));
        }

        // 正常态：设备 IP 输入框整行（「连接」移到底栏）+ 历史 IP 描边条目。
        // flex_1 + min_h 0：弹窗到达 max_h 时收缩传导到历史滚动区，条目多时出滚动条。
        let mut body = gpui::div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .gap(px(12.));
        body = body
            .child(field_label(text::text(DeviceText::WifiIpLabel), t))
            .child(input::field("wifi-ip", &self.wifi_input, None, t, cx))
            .child(field_label(text::text(DeviceText::WifiHistoryTitle), t));
        if self.wifi_history.is_empty() {
            let empty_text = text::text(DeviceText::WifiHistoryEmpty);
            body = body.child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(t.text_dim)
                    .child(SharedString::from(empty_text).test_text(empty_text)),
            );
        } else {
            let mut hist = gpui::div().flex().flex_col().gap(px(4.));
            for (index, address) in self.wifi_history.iter().enumerate() {
                let value = address.clone();
                let listener = cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.wifi_input.update(cx, |state, cx| {
                        state.set_value(value.clone(), window, cx);
                    });
                });
                let entry = gpui::div()
                    .id(ElementId::from(format!("wifi-history-{}", index)))
                    .test_support()
                    .flex_1()
                    .min_w(px(0.))
                    .h_full()
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(t.text_weak)
                    .cursor_pointer()
                    .hover(|s| s.text_color(t.text_secondary))
                    .press_feedback(t.pressed)
                    .on_click(listener)
                    .child(button::svg_icon(Icon::Wifi, 13., t.text_weak))
                    .child(
                        gpui::div()
                            .text_size(px(11.))
                            .font_family(t.sans.clone())
                            .text_ellipsis()
                            .child(address.clone()),
                    );
                let address = address.clone();
                let delete = cx.listener(move |this, _: &ClickEvent, window, cx| {
                    match this.backend.delete_wifi_address(&address) {
                        Ok(()) => this.load_wifi_history(cx),
                        Err(error) => toast::error(
                            window,
                            cx,
                            text::format(DeviceText::WifiDeleteFailed, &[("error", &error)]),
                        ),
                    }
                });
                hist = hist.child(
                    gpui::div()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .h(px(26.))
                        .rounded(px(3.))
                        .border_1()
                        .border_color(t.input_border)
                        .bg(t.input_bg)
                        .hover(|s| s.border_color(t.control_border_hover))
                        .pr(px(4.))
                        .child(entry)
                        .child(button::icon_small(
                            ElementId::from(format!("wifi-delete-{index}")),
                            Icon::Trash,
                            t.error,
                            t,
                            delete,
                        )),
                );
            }
            body = body.child(self.wifi_scroll.render(
                scrollbar::ScrollbarIds {
                    bar: "wifi-scrollbar",
                    track: "wifi-scroll-track",
                    thumb: "wifi-scroll-thumb",
                    start: "wifi-scroll-up",
                    end: "wifi-scroll-down",
                },
                gpui::div().id("wifi-history-list").child(hist),
                t,
                cx,
            ));
        }
        body
    }

    pub fn connect_wifi(&mut self, ip: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.wifi_connecting {
            return;
        }
        if ip.trim().is_empty() {
            // 原型：空 IP 仅 toast 提示，停留在表单态。
            toast::error(window, cx, text::text(DeviceText::ErrWifiIpEmpty));
            return;
        }

        self.wifi_connecting = true;
        self.wifi_error = None;
        cx.notify();
        window.focus(&self.wifi_focus, cx);

        let target = ip.trim().to_string();
        let backend = self.backend.clone();
        self.wifi_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.connect_wifi(&target).await })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.wifi_connecting = false;
                match result {
                    Ok(address) => {
                        this.wifi_open = false;
                        if this.dialog_open {
                            window.focus(&this.dialog_focus, cx);
                        }
                        toast::success(
                            window,
                            cx,
                            text::format(DeviceText::WifiConnected, &[("address", &address)]),
                        );
                        this.refresh_devices(cx);
                        this.load_wifi_history(cx);
                    }
                    Err(error) => {
                        this.wifi_error = Some(error);
                    }
                }
                cx.notify();
            });
        }));
    }
}

/// 原型 .field label：10px text_weak。
fn field_label(label: &'static str, t: &theme::AppTokens) -> Div {
    gpui::div()
        .text_size(px(10.))
        .font_family(t.sans.clone())
        .text_color(t.text_weak)
        .child(SharedString::from(label).test_text(label))
}

/// 原型 .ph：居中竖排占位列，11px text_weak。
fn wifi_placeholder(t: &theme::AppTokens) -> Div {
    gpui::div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .py(px(36.))
        .text_size(px(11.))
        .font_family(t.sans.clone())
        .text_color(t.text_weak)
}

/// 占位列中的 mono 详情行。
fn wifi_placeholder_detail(t: &theme::AppTokens, color: gpui::Hsla) -> Div {
    gpui::div()
        .text_size(px(11.))
        .font_family(t.sans.clone())
        .text_color(color)
}

impl DevicePage {
    /// 未选中设备时的页级空态：提示 + 打开设备选择弹窗的引导按钮。
    fn empty_state(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let open = cx.listener(|this, _: &ClickEvent, window, cx| this.open_dialog(window, cx));
        gpui::div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(metrics::GAP_XL))
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_MD))
                    .font_family(t.sans.clone())
                    .text_color(t.text_faint)
                    .child(text::text(DeviceText::SelectDeviceFirst)),
            )
            .child(button::primary(
                "device-pick",
                text::text(DeviceText::SelectDevice),
                t,
                open,
            ))
    }
}

impl Render for DevicePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);

        let right: AnyElement = match &self.devices {
            // 已选中设备时列表刷新不影响详情区：Loading 期间维持详情展示，
            // 设备掉线由 apply_devices 置空选择后自然回到骨架屏 / 空态。
            LoadState::Loading | LoadState::Idle if self.selected.is_none() => {
                let mut content = gpui::div().flex().flex_col().p(px(18.));
                content = content.child(table::skeleton(&t, &[0.4, 0.9, 0.9, 0.7, 0.6]));
                content.into_any_element()
            }
            LoadState::Failed(error) => {
                let retry =
                    cx.listener(|this, _: &ClickEvent, _window, cx| this.refresh_devices(cx));
                gpui::div()
                    .p(px(18.))
                    .child(table::error(&t, error.clone(), retry))
                    .into_any_element()
            }
            _ => match self.main_area(&t, cx) {
                Some(area) => area.into_any_element(),
                None => self.empty_state(&t, cx).into_any_element(),
            },
        };

        gpui::div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .child(right)
            .children(self.dialogs(&t, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{DevicePage, LAST_DEVICE_KEY};
    use crate::db::Db;
    use crate::device::{DeviceInfo, DeviceState, DiskInfo, NativeDeviceBackend};
    use crate::resource::text::{self, DeviceText, ShellText, has, rendered_texts};
    use crate::ui::state::LoadState;
    use gpui_kit::AppContext;
    use gpui_kit::TestAppContext;
    use gpui_kit::gpui::{
        AnyWindowHandle, App, Bounds, Entity, Point, Size, Window, WindowBounds, WindowOptions, px,
    };
    use gpui_kit::test::TestWindowExt;
    use std::sync::Arc;

    fn device(serial: &str) -> DeviceInfo {
        DeviceInfo {
            serial: serial.into(),
            state: DeviceState::Online,
            model: None,
        }
    }

    fn offline_device(serial: &str) -> DeviceInfo {
        DeviceInfo {
            serial: serial.into(),
            state: DeviceState::Offline,
            model: None,
        }
    }

    /// 带 Root 插件层的测试窗口：toast / dialog 需要 `window.root::<Root>()`。
    fn open_page(cx: &mut TestAppContext, db: Arc<Db>) -> (AnyWindowHandle, Entity<DevicePage>) {
        crate::test_window::open_test_window(
            cx,
            Some(Size {
                width: px(1200.),
                height: px(800.),
            }),
            |window, cx| {
                cx.new(|cx| DevicePage::new(Arc::new(NativeDeviceBackend::new(db)), window, cx))
            },
        )
    }

    fn drive<R>(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        cx.update_window(window, |_, window, cx| f(window, cx))
            .expect("update test window")
    }

    fn setup(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<DevicePage>) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = Arc::new(Db::in_memory().unwrap());
        open_page(cx, db)
    }

    #[gpui_kit::test]
    fn selection_is_manual_and_clears_when_device_is_gone(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = Arc::new(Db::in_memory().unwrap());
        let (page, cx) = cx.add_window_view(|window, cx| {
            DevicePage::new(Arc::new(NativeDeviceBackend::new(db)), window, cx)
        });

        // 刷新后保持无选择，即使有在线设备（无记忆时不自动选中）。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
        });
        cx.update(|window, cx| window.render_frame(cx));
        cx.update(|_, cx| assert_eq!(page.read(cx).selected_serial(), None));

        cx.update(|window, cx| window.click("device-emulator-5554", cx));
        cx.update(|window, cx| {
            assert_eq!(page.read(cx).selected_serial(), None);
            assert_eq!(
                page.read(cx).pending_device.as_deref(),
                Some("emulator-5554")
            );
            assert!(page.read(cx).dialog_open);
            window.render_frame(cx);
            window.click("device-confirm", cx);
            assert_eq!(page.read(cx).selected_serial(), Some("emulator-5554"));
            assert!(!page.read(cx).dialog_open);
        });

        // 选中后设备从列表消失 → 清空，不自动切到其它设备。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.apply_devices(0, Ok(vec![device("emulator-5556")]), cx);
            });
        });
        cx.update(|_, cx| assert_eq!(page.read(cx).selected_serial(), None));
    }

    /// 原型演示态直达：补选意图在列表 Ready 时选中首台在线设备；「未选中」驻留空态。
    #[gpui_kit::test]
    fn preview_autoselect_picks_first_online_and_unselect_stays(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = Arc::new(Db::in_memory().unwrap());
        let (page, cx) = cx.add_window_view(|window, cx| {
            DevicePage::new(Arc::new(NativeDeviceBackend::new(db)), window, cx)
        });

        cx.update(|_, cx| {
            page.update(cx, |page, _| page.preview_autoselect_online());
            page.update(cx, |page, cx| {
                page.apply_devices(
                    0,
                    Ok(vec![
                        offline_device("off-1"),
                        device("online-1"),
                        device("online-2"),
                    ]),
                    cx,
                );
            });
            // 跳过离线设备，补选首台在线。
            assert_eq!(page.read(cx).selected_serial(), Some("online-1"));

            // 未选中：清空选择并驻留，后续列表刷新不再补选。
            page.update(cx, |page, cx| page.preview_unselect_device(cx));
            assert_eq!(page.read(cx).selected_serial(), None);
            page.update(cx, |page, cx| {
                page.apply_devices(0, Ok(vec![device("online-1")]), cx);
            });
            assert_eq!(page.read(cx).selected_serial(), None);

            // 再点「正常」重新置意图：恢复补选。
            page.update(cx, |page, _| page.preview_autoselect_online());
            page.update(cx, |page, cx| {
                page.apply_devices(0, Ok(vec![device("online-1")]), cx);
            });
            assert_eq!(page.read(cx).selected_serial(), Some("online-1"));
        });
    }

    #[gpui_kit::test]
    fn manual_selection_is_remembered_and_restored_on_next_startup(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = Arc::new(Db::in_memory().unwrap());
        db.set_setting(LAST_DEVICE_KEY, "device-b").unwrap();
        let (page, cx) = cx.add_window_view(|window, cx| {
            DevicePage::new(Arc::new(NativeDeviceBackend::new(db.clone())), window, cx)
        });

        // 首个扫描结果：记忆设备在线 → 自动选中，无需点击。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.apply_devices(0, Ok(vec![device("device-a"), device("device-b")]), cx);
            });
        });
        cx.update(|_, cx| assert_eq!(page.read(cx).selected_serial(), Some("device-b")));

        // 取消、刷新和失效都不应把候选写入记忆。
        cx.update(|window, cx| {
            let devices = || Ok(vec![device("device-a"), device("device-b")]);
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, devices(), cx);
            });
            window.render_frame(cx);
            assert!(has(
                &rendered_texts(window),
                text::text(DeviceText::CurrentDevice)
            ));
            window.click("device-device-a", cx);
            window.render_frame(cx);
            window.click("device-dialog-close", cx);
            assert!(!page.read(cx).dialog_open);
            assert!(page.read(cx).pending_device.is_none());
            assert_eq!(page.read(cx).selected_serial(), Some("device-b"));

            page.update(cx, |page, cx| {
                page.open_dialog(window, cx);
                page.devices_task = None;
                page.apply_devices(page.devices_generation, devices(), cx);
                assert_eq!(page.pending_device.as_deref(), Some("device-b"));
            });
            window.render_frame(cx);
            window.click("device-device-a", cx);
            page.update(cx, |page, cx| {
                let generation = page.devices_generation;
                page.apply_devices(generation, devices(), cx);
                assert_eq!(page.pending_device.as_deref(), Some("device-a"));
                page.apply_devices(
                    generation,
                    Ok(vec![offline_device("device-a"), device("device-b")]),
                    cx,
                );
                assert!(page.pending_device.is_none());
                page.apply_devices(generation, devices(), cx);
            });
            window.render_frame(cx);
            window.click("device-device-a", cx);
            assert_eq!(
                db.get_setting(LAST_DEVICE_KEY).unwrap().as_deref(),
                Some("device-b")
            );
            window.render_frame(cx);
            window.click("device-confirm", cx);
            assert_eq!(page.read(cx).selected_serial(), Some("device-a"));
        });
        assert_eq!(
            db.get_setting(LAST_DEVICE_KEY).unwrap().as_deref(),
            Some("device-a")
        );

        // 记忆设备不在场：不降级补选其它设备。
        let (page2, cx) = cx.add_window_view(|window, cx| {
            DevicePage::new(Arc::new(NativeDeviceBackend::new(db.clone())), window, cx)
        });
        cx.update(|_, cx| {
            page2.update(cx, |page, cx| {
                page.apply_devices(0, Ok(vec![device("device-b")]), cx);
            });
        });
        cx.update(|_, cx| assert_eq!(page2.read(cx).selected_serial(), None));
    }

    #[gpui_kit::test]
    fn status_bar_state_follows_scan_and_selection(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let db = Arc::new(Db::in_memory().unwrap());
        let (page, cx) = cx.add_window_view(|window, cx| {
            DevicePage::new(Arc::new(NativeDeviceBackend::new(db)), window, cx)
        });

        // 启动未扫描：连接中。
        cx.update(|_, cx| {
            let (label, online) = page.read(cx).status_bar_state();
            assert_eq!(label.as_ref(), text::text(ShellText::DeviceConnecting));
            assert!(!online);
        });

        // 扫描为空：请连接设备。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| page.apply_devices(0, Ok(vec![]), cx));
            let (label, _) = page.read(cx).status_bar_state();
            assert_eq!(label.as_ref(), text::text(ShellText::DeviceNone));
        });

        // 有设备未选中：选择你的设备。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx)
            });
            let (label, _) = page.read(cx).status_bar_state();
            assert_eq!(label.as_ref(), text::text(ShellText::DeviceSelect));
        });

        // 选中后：序列号 + 亮绿点。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.select_device("emulator-5554".into(), cx)
            });
            let (label, online) = page.read(cx).status_bar_state();
            assert_eq!(label.as_ref(), "emulator-5554");
            assert!(online);
        });
    }

    #[gpui_kit::test]
    fn tab_failure_probes_device_list_and_clears_status_bar(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        // 选中设备（直接写状态，避免触发真实 adb 抓取），设备列表停留在陈旧 Ready 数据。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
                page.selected = Some("emulator-5554".into());
            });
        });
        drive(cx, window, |_, cx| {
            assert!(page.read(cx).status_bar_state().1);
        });

        // 非选中设备报失败（陈旧任务）：不触发列表核实。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.props.update(cx, |tab, cx| {
                    tab.fail_for_test("other-device", "error: device not found", cx)
                });
            });
        });
        drive(cx, window, |_, cx| {
            page.update(cx, |page, _| assert!(page.devices_task.is_none()));
            assert_eq!(page.read(cx).selected_serial(), Some("emulator-5554"));
        });

        // 选中设备报失败（adb 真实断联格式：serial 夹在 device 与 not found 之间）：
        // 仍触发一次列表核实，核实结果为设备不在场 → 清空选择、状态栏灭灯。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.props.update(cx, |tab, cx| {
                    tab.fail_for_test(
                        "emulator-5554",
                        "读取设备属性失败: adb.exe: device 'emulator-5554' not found",
                        cx,
                    )
                });
            });
        });
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                assert!(page.devices_task.is_some());
                // 取消真实抓取任务，直接应用「设备不在列表」的结果。
                page.devices_task = None;
                let generation = page.devices_generation;
                page.apply_devices(generation, Ok(vec![]), cx);
            });
            let (label, connected) = page.read(cx).status_bar_state();
            assert!(!connected);
            assert_eq!(page.read(cx).selected_serial(), None);
            assert_eq!(label.as_ref(), text::text(ShellText::DeviceNone));
        });

        // 同一（设备，错误）只核实一次：重新选中后再次同样失败，不重复拉列表。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.selected = Some("emulator-5554".into());
                page.props.update(cx, |tab, cx| {
                    tab.fail_for_test(
                        "emulator-5554",
                        "读取设备属性失败: adb.exe: device 'emulator-5554' not found",
                        cx,
                    )
                });
            });
        });
        drive(cx, window, |_, cx| {
            page.update(cx, |page, _| assert!(page.devices_task.is_none()));
        });

        // 业务性失败（设备仍在列表）：核实一次但保留选择，状态栏保持亮灯。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.props.update(cx, |tab, cx| {
                    tab.fail_for_test("emulator-5554", "读取目录失败：权限不足", cx)
                });
            });
        });
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                assert!(page.devices_task.is_some());
                page.devices_task = None;
                let generation = page.devices_generation;
                page.apply_devices(generation, Ok(vec![device("emulator-5554")]), cx);
            });
            let (label, connected) = page.read(cx).status_bar_state();
            assert!(connected);
            assert_eq!(label.as_ref(), "emulator-5554");
        });
    }

    #[gpui_kit::test]
    fn detail_tabs_survive_device_list_refresh(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
        });
        drive(cx, window, |window, cx| {
            window.render_frame(cx);
            window.click("device-emulator-5554", cx);
            window.render_frame(cx);
            window.click("device-confirm", cx);
            window.render_frame(cx);
        });

        // 列表刷新中（弹窗点刷新只会进入 Loading）：详情区维持 Tab 展示，不回落骨架屏。
        drive(cx, window, |window, cx| {
            page.update(cx, |page, _| page.devices = LoadState::Loading);
            window.render_frame(cx);
            assert!(window.try_find("tab-overview").is_some());
        });
    }

    #[gpui_kit::test]
    fn main_tabs_use_device_text_labels(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
        });
        let texts = drive(cx, window, |window, cx| {
            window.render_frame(cx);
            window.click("device-emulator-5554", cx);
            window.render_frame(cx);
            window.click("device-confirm", cx);
            window.render_frame(cx);
            rendered_texts(window)
        });
        for want in [
            text::text(DeviceText::TabOverview),
            text::text(DeviceText::TabProps),
            text::text(DeviceText::TabDisk),
            text::text(DeviceText::TabFiles),
            text::text(DeviceText::TabPerf),
            text::text(DeviceText::TabApps),
        ] {
            assert!(has(&texts, want), "缺少 Tab 文字 {want:?}：{texts:?}");
        }
    }

    #[gpui_kit::test]
    fn apps_tab_shows_skeleton_and_filters_by_name_or_package(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |window, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("test-device")]), cx);
            });
            window.render_frame(cx);
            window.click("device-test-device", cx);
            window.render_frame(cx);
            window.click("device-confirm", cx);
            window.render_frame(cx);
            window.click("tab-apps", cx);
            window.render_frame(cx);
            assert!(window.try_find("apps-loading-skeleton").is_some());
            assert!(window.try_find("tab-refresh-apps").is_some());

            let apps = page.read(cx).apps.clone();
            apps.update(cx, |tab, cx| {
                tab.show_rows_for_test();
                cx.notify();
            });
            window.render_frame(cx);
            assert!(window.try_find("app-row-android").is_some());
            assert!(window.try_find("app-row-com.android.settings").is_some());
            assert!(window.try_find("apps-loading-skeleton").is_none());
            assert!(window.try_find("app-name-loading-android").is_some());
            assert!(
                window
                    .try_find("app-name-loading-com.android.settings")
                    .is_some()
            );

            window.click("apps-search", cx);
            window.input("COM.ANDROID", cx);
            window.render_frame(cx);
            assert!(window.try_find("app-row-android").is_none());
            assert!(
                window
                    .try_find("app-name-loading-com.android.settings")
                    .is_some()
            );
            window.press("ctrl-a", cx);
            window.press("backspace", cx);

            apps.update(cx, |tab, cx| {
                tab.apply_inventory(crate::device::AppInventoryUpdate::Names(vec![
                    ("com.example.added".into(), "新应用".into()),
                    ("com.android.settings".into(), "设置".into()),
                ]));
                cx.notify();
            });
            window.render_frame(cx);
            assert!(window.try_find("app-name-loading-android").is_some());
            assert!(
                window
                    .try_find("app-name-loading-com.android.settings")
                    .is_none()
            );
            let texts = rendered_texts(window);
            assert!(!has(&texts, "读取中…"), "{texts:?}");
            assert!(has(&texts, "设置"), "{texts:?}");
            assert!(!has(&texts, "新应用"), "{texts:?}");

            window.click("apps-search", cx);
            for query in ["设置", "COM.ANDROID"] {
                window.press("ctrl-a", cx);
                window.input(query, cx);
                window.render_frame(cx);
                assert!(window.try_find("app-row-android").is_none());
                assert!(window.try_find("app-row-com.android.settings").is_some());
            }
        });
    }

    #[gpui_kit::test]
    fn open_page_buttons_follow_device_info_in_overview(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |window, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
            window.render_frame(cx);
            window.click("device-emulator-5554", cx);
            window.render_frame(cx);
            window.click("device-confirm", cx);
            window.render_frame(cx);

            let info = window.find("overview-device-info").bounds();
            let texts = rendered_texts(window);
            assert!(has(&texts, "打开页面"));
            let buttons = [
                ("device-home", "桌面"),
                ("device-settings", "设置"),
                ("device-developer", "开发者选项"),
                ("device-wlan", "WLAN"),
                ("device-back", "返回"),
            ];
            let mut previous_x = info.origin.x;
            for (id, label) in buttons {
                let bounds = window.find(id).bounds();
                assert!(has(&texts, label));
                assert!(bounds.origin.y >= info.bottom());
                assert!(bounds.origin.x > previous_x);
                previous_x = bounds.origin.x;
            }

            window.click("tab-disk", cx);
            window.render_frame(cx);
            for (id, _) in buttons {
                assert!(window.try_find(id).is_none());
            }
        });
    }

    #[gpui_kit::test]
    fn device_rows_and_empty_states_use_device_text(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        // 在线 + 离线设备：状态 chip 文字来自 DeviceText。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(
                    0,
                    Ok(vec![device("emulator-5554"), offline_device("1A2B3C4D")]),
                    cx,
                );
            });
        });
        let texts = drive(cx, window, |window, cx| {
            window.render_frame(cx);
            rendered_texts(window)
        });
        assert!(
            has(&texts, text::text(DeviceText::StatusOnline)),
            "缺少在线 chip：{texts:?}"
        );
        assert!(
            has(&texts, text::text(DeviceText::StatusOffline)),
            "缺少离线 chip：{texts:?}"
        );

        // 无设备且无过滤词：空态文案引导点击刷新，不再提供独立的重新加载按钮。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| page.apply_devices(0, Ok(vec![]), cx));
        });
        let (texts, reload) = drive(cx, window, |window, cx| {
            window.render_frame(cx);
            (
                rendered_texts(window),
                window.try_find("device-reload").is_some(),
            )
        });
        assert!(
            has(&texts, text::text(DeviceText::NoConnectedDevice)),
            "缺少无设备空态：{texts:?}"
        );
        assert!(!reload, "无设备空态不应再有重新加载按钮");

        // 有设备但过滤词无匹配：另一条空态文案。
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.query = "zzz".to_string();
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
        });
        let texts = drive(cx, window, |window, cx| {
            window.render_frame(cx);
            rendered_texts(window)
        });
        assert!(
            has(&texts, text::text(DeviceText::NoMatchingDevices)),
            "缺少无匹配空态：{texts:?}"
        );
    }

    #[gpui_kit::test]
    fn wifi_success_saves_and_refreshes_history_but_failure_does_not(cx: &mut TestAppContext) {
        use crate::demo_device::{DemoDeviceBackend, Scenario};
        use crate::device::DeviceBackend;

        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let backend = Arc::new(DemoDeviceBackend::default());
        let (window, page) = crate::test_window::open_test_window(cx, None, |window, cx| {
            cx.new(|cx| DevicePage::new(backend.clone(), window, cx))
        });
        cx.run_until_parked();

        for address in ["192.168.1.90", "192.168.1.91:5556", "192.168.1.91:5556"] {
            drive(cx, window, |window, cx| {
                page.update(cx, |page, cx| {
                    page.open_wifi(window, cx);
                    page.wifi_input.update(cx, |input, cx| {
                        input.set_value(address, window, cx);
                    });
                });
                window.render_frame(cx);
                window.click("wifi-connect", cx);
            });
            cx.run_until_parked();
            drive(cx, window, |window, cx| {
                assert!(!page.read(cx).wifi_open);
                page.update(cx, |page, cx| page.open_wifi(window, cx));
                window.render_frame(cx);
                assert_eq!(
                    page.read(cx).wifi_history[0],
                    backend.wifi_history().last().unwrap().as_str()
                );
                window.click("wifi-history-0", cx);
                assert_eq!(
                    page.read(cx).wifi_input.read(cx).value().as_str(),
                    page.read(cx).wifi_history[0]
                );
            });
        }
        let history = backend.wifi_history();
        assert_eq!(history.len(), 14);
        assert_eq!(&history[12..], ["192.168.1.90:5555", "192.168.1.91:5556"]);
        let mut expected = history.clone();
        expected.reverse();
        drive(cx, window, |_, cx| {
            assert_eq!(page.read(cx).wifi_history, expected);
        });

        drive(cx, window, |window, cx| {
            window.render_frame(cx);
            window.click("wifi-delete-1", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(page.read(cx).wifi_open);
            assert_eq!(
                page.read(cx).wifi_input.read(cx).value().as_str(),
                "192.168.1.91:5556"
            );
            // 删除的是第 2 条「192.168.1.90:5555」，其余顺序保持倒序。
            let mut after_delete = expected.clone();
            assert_eq!(after_delete.remove(1), "192.168.1.90:5555");
            assert_eq!(page.read(cx).wifi_history, after_delete);
            window.render_frame(cx);
            window.click("wifi-history-1", cx);
            assert_eq!(
                page.read(cx).wifi_input.read(cx).value().as_str(),
                after_delete[1]
            );
        });

        let before = backend.wifi_history();
        *backend.wifi.lock().unwrap() = Scenario::Error;
        drive(cx, window, |window, cx| {
            page.update(cx, |page, cx| {
                page.connect_wifi("192.168.1.99:5555".into(), window, cx);
            });
        });
        cx.run_until_parked();
        assert_eq!(backend.wifi_history(), before);
        drive(cx, window, |_, cx| {
            assert!(page.read(cx).wifi_open);
            assert!(page.read(cx).wifi_error.is_some());
            assert!(
                !page
                    .read(cx)
                    .wifi_history
                    .iter()
                    .any(|address| address == "192.168.1.99:5555")
            );
        });
    }

    /// 历史条目展示不设条数上限：超出弹窗高度时整列表可滚动并出现滚动条。
    #[gpui_kit::test]
    fn wifi_history_shows_all_entries_with_scrollbar_on_overflow(cx: &mut TestAppContext) {
        use crate::demo_device::DemoDeviceBackend;

        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let backend = Arc::new(DemoDeviceBackend::default());
        let (window, page) = crate::test_window::open_test_window(cx, None, |window, cx| {
            cx.new(|cx| DevicePage::new(backend.clone(), window, cx))
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            // 离屏根视图不走 on_activate，手动触发一次历史加载。
            page.update(cx, |page, cx| page.load_wifi_history(cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            page.update(cx, |page, cx| page.open_wifi(window, cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            // 演示样本 12 条即超出弹窗可视高度（约 7 条），无需再额外连接。
            assert_eq!(page.read(cx).wifi_history.len(), 12);
            window.render_frame(cx);
            window.render_frame(cx);
            // 第 4 条及最末条均渲染，无 take(3) 截断。
            assert!(window.try_find("wifi-history-3").is_some());
            assert!(window.try_find("wifi-history-11").is_some());
            // 内容超出弹窗可用高度，滚动条出现。
            assert!(window.try_find("wifi-scrollbar").is_some());
        });
    }

    /// IP 输入框内按 Enter 等价于点击「连接」：触发连接并在成功后关闭弹窗。
    #[gpui_kit::test]
    fn wifi_enter_in_input_triggers_connect(cx: &mut TestAppContext) {
        use crate::demo_device::DemoDeviceBackend;
        use crate::device::DeviceBackend;

        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let backend = Arc::new(DemoDeviceBackend::default());
        let (window, page) = crate::test_window::open_test_window(cx, None, |window, cx| {
            cx.new(|cx| DevicePage::new(backend.clone(), window, cx))
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            page.update(cx, |page, cx| {
                page.open_wifi(window, cx);
                page.wifi_input.update(cx, |input, cx| {
                    input.set_value("192.168.1.90", window, cx);
                    input.focus(window, cx);
                });
            });
            window.render_frame(cx);
            window.press("enter", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert!(
                !page.read(cx).wifi_open,
                "Enter 应触发连接并在成功后关闭弹窗"
            );
            assert_eq!(
                backend.wifi_history().last().unwrap().as_str(),
                "192.168.1.90:5555"
            );
        });
    }

    #[gpui_kit::test]
    fn wifi_dialog_texts_come_from_device_text(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
        });
        let texts = drive(cx, window, |window, cx| {
            window.render_frame(cx);
            window.click("device-wifi", cx);
            window.render_frame(cx);
            window.click("wifi-connect", cx); // 空 IP → toast 报错
            window.render_frame(cx);
            rendered_texts(window)
        });
        for want in [
            text::text(DeviceText::WifiTitle),
            text::text(DeviceText::WifiIpLabel),
            text::text(DeviceText::WifiHistoryTitle),
            text::text(DeviceText::WifiHistoryEmpty),
            text::text(DeviceText::Connect),
            text::text(DeviceText::ErrWifiIpEmpty),
        ] {
            assert!(has(&texts, want), "缺少 WiFi 弹窗文字 {want:?}：{texts:?}");
        }
    }

    #[gpui_kit::test]
    fn disk_table_headers_use_device_text(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
        });
        drive(cx, window, |window, cx| {
            window.render_frame(cx);
            window.click("device-emulator-5554", cx);
            window.render_frame(cx);
            window.click("device-confirm", cx);
            window.render_frame(cx);
            window.click("tab-disk", cx);
        });
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.disk.update(cx, |tab, cx| {
                    tab.set_ready_for_test(vec![DiskInfo {
                        filesystem: "/dev/block/dm-0".to_string(),
                        size: "116G".to_string(),
                        used: "92G".to_string(),
                        available: "24G".to_string(),
                        use_percent: "80%".to_string(),
                        mounted_on: "/data".to_string(),
                    }]);
                    cx.notify();
                });
            });
        });
        let texts = drive(cx, window, |window, cx| {
            window.render_frame(cx);
            rendered_texts(window)
        });
        for want in [
            text::text(DeviceText::DiskFilesystem),
            text::text(DeviceText::DiskSize),
            text::text(DeviceText::DiskUsed),
            text::text(DeviceText::DiskAvailable),
            text::text(DeviceText::DiskUsePercent),
            text::text(DeviceText::DiskMountedOn),
        ] {
            assert!(has(&texts, want), "缺少磁盘表头 {want:?}：{texts:?}");
        }
    }

    #[test]
    fn refresh_interval_label_formats_seconds() {
        assert_eq!(
            text::format(DeviceText::SecondsFmt, &[("secs", "1")]),
            "1 秒"
        );
    }

    #[gpui_kit::test]
    fn stacked_wifi_close_does_not_hit_device_dialog(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |_, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(0, Ok(vec![device("emulator-5554")]), cx);
            });
        });
        drive(cx, window, |window, cx| {
            window.render_frame(cx);
            window.click("device-wifi", cx);
            window.render_frame(cx);
            assert!(page.read(cx).wifi_open, "WiFi 弹窗应已打开");
            assert!(window.try_find("dialog-0").is_some());
            assert!(window.try_find("dialog-1").is_some());
            assert!(page.read(cx).wifi_focus.is_focused(window));
        });

        // WiFi 弹窗的 ×（dialog-close）只关 WiFi，不得路由到下层设备弹窗。
        drive(cx, window, |window, cx| {
            window.render_frame(cx);
            window.click("dialog-close", cx);
            window.render_frame(cx);
            assert!(!page.read(cx).wifi_open, "WiFi 弹窗应已关闭");
            assert!(page.read(cx).dialog_open, "设备弹窗不应被误关");
            assert!(page.read(cx).dialog_focus.is_focused(window));
        });
    }

    #[gpui_kit::test]
    fn clearing_device_search_restores_all_online_rows(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |window, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(
                    0,
                    Ok(vec![device("usb-device"), device("10.0.0.2:5555")]),
                    cx,
                );
            });
            window.render_frame(cx);
            window.click("device-usb-device", cx);
            assert_eq!(page.read(cx).pending_device.as_deref(), Some("usb-device"));
            window.click("device-search", cx);
            window.input("10.0.0.2:5555", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(page.read(cx).query, "10.0.0.2:5555");
            assert!(page.read(cx).pending_device.is_none());
            assert!(window.try_find("device-usb-device").is_none());
            window.find("device-10.0.0.2:5555");
            window.click("input-clear", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(page.read(cx).search.read(cx).value().is_empty());
            assert!(
                page.read(cx).query.is_empty(),
                "清空输入框必须同步清空过滤条件"
            );
            assert!(page.read(cx).pending_device.is_none());
            window.find("device-usb-device");
            window.find("device-10.0.0.2:5555");
            assert_eq!(page.read(cx).online_count(), 2);
        });
    }

    #[gpui_kit::test]
    fn device_list_scrollbar_tracks_filtered_rows(cx: &mut TestAppContext) {
        let (window, page) = setup(cx);
        drive(cx, window, |window, cx| {
            page.update(cx, |page, cx| {
                page.dialog_open = true;
                page.apply_devices(
                    0,
                    Ok((0..100).map(|i| device(&format!("fixture-{i}"))).collect()),
                    cx,
                );
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("device-scrollbar").is_some());
            window.click("device-scroll-down", cx);
            assert!(page.read(cx).scroll.handle.offset().y < px(0.));
            page.update(cx, |page, cx| {
                page.query = "fixture-99".into();
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("device-scrollbar").is_none());
        });
    }
}
