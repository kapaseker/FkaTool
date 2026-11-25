use std::{collections::HashMap, sync::Arc, time::Duration};

use gpui_kit::base::{
    TestTextExt,
    input::{InputEvent, InputState},
};
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, Animation, AnimationExt, AnyElement, ClickEvent, Context, Entity, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Task,
    Transformation, Window, percentage, px,
};
use gpui_kit::{AppContext, TestSupportExt};

use crate::device::{DeviceBackend, DeviceFile};
use crate::resource::{
    icons::Icon,
    text::{self, DeviceText},
};
use crate::ui::{button, input, metrics, panel, scrollbar, table, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    Size,
    Modified,
}

struct Directory {
    path: String,
    entries: Vec<DeviceFile>,
    loaded: bool,
}

impl Default for Directory {
    fn default() -> Self {
        Self {
            path: "/".into(),
            entries: Vec::new(),
            loaded: false,
        }
    }
}

struct DirectoryFrame {
    directory: Directory,
    sort: (SortKey, bool),
    scroll: scrollbar::VerticalScroll,
}

struct DirectorySession {
    current: DirectoryFrame,
    ancestors: Vec<DirectoryFrame>,
}

pub struct FilesTab {
    backend: Arc<dyn DeviceBackend>,
    serial: Option<String>,
    directory: Directory,
    remembered: HashMap<String, DirectorySession>,
    ancestors: Vec<DirectoryFrame>,
    path_input: Entity<InputState>,
    input_value: Option<String>,
    error: Option<String>,
    loading: bool,
    generation: u64,
    task: Option<Task<()>>,
    sort: (SortKey, bool),
    scroll: scrollbar::VerticalScroll,
}

impl FilesTab {
    pub fn new(
        backend: Arc<dyn DeviceBackend>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path_input = cx.new(|cx| input::state(window, cx, text::text(DeviceText::FilePath)));
        input::style(&path_input, cx);
        cx.subscribe_in(
            &path_input,
            window,
            |this, _, event: &InputEvent, _window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    let path = this.path_input.read(cx).value().to_string();
                    this.navigate(path, cx);
                }
            },
        )
        .detach();
        Self {
            backend,
            serial: None,
            directory: Directory::default(),
            remembered: HashMap::new(),
            ancestors: Vec::new(),
            path_input,
            input_value: None,
            error: None,
            loading: false,
            generation: 0,
            task: None,
            sort: (SortKey::Name, true),
            scroll: scrollbar::VerticalScroll::default(),
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        if self.serial.is_some() {
            self.on_deactivate();
        }
        if let Some(session) = self.remembered.remove(&serial) {
            self.restore_frame(session.current);
            self.ancestors = session.ancestors;
        }
        self.serial = Some(serial);
        self.input_value = Some(self.directory.path.clone());
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        self.generation += 1;
        self.task = None;
        self.loading = false;
        if let Some(serial) = self.serial.take() {
            let current = self.take_frame();
            let ancestors = std::mem::take(&mut self.ancestors);
            self.remembered
                .insert(serial, DirectorySession { current, ancestors });
        }
    }

    fn take_frame(&mut self) -> DirectoryFrame {
        DirectoryFrame {
            directory: std::mem::take(&mut self.directory),
            sort: std::mem::replace(&mut self.sort, (SortKey::Name, true)),
            scroll: std::mem::take(&mut self.scroll),
        }
    }

    fn restore_frame(&mut self, frame: DirectoryFrame) {
        self.directory = frame.directory;
        self.sort = frame.sort;
        self.scroll = frame.scroll;
    }

    fn cancel_load(&mut self) {
        self.generation += 1;
        self.task = None;
        self.loading = false;
        self.error = None;
    }

    #[cfg(feature = "ui-test")]
    pub(super) fn show_loading_for_test(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.task = None;
        self.loading = true;
        self.error = None;
        cx.notify();
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.cancel_load();
        self.load_directory(self.directory.path.clone(), cx);
    }

    fn navigate(&mut self, path: String, cx: &mut Context<Self>) {
        if self.serial.is_none() {
            return;
        }
        self.cancel_load();
        let Some(path) = normalize_path(&self.directory.path, &path) else {
            self.error = Some(text::text(DeviceText::FilesInvalidPath).into());
            cx.notify();
            return;
        };
        if self.directory.loaded && path == self.directory.path {
            self.input_value = Some(path);
            cx.notify();
            return;
        }
        if let Some(index) = self
            .ancestors
            .iter()
            .position(|frame| frame.directory.path == path)
        {
            let frame = self.ancestors.remove(index);
            self.ancestors.truncate(index);
            self.restore_frame(frame);
            self.input_value = Some(path);
            cx.notify();
            return;
        }
        self.load_directory(path, cx);
    }

    fn load_directory(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        let generation = self.generation;
        self.error = None;
        self.loading = true;
        cx.notify();
        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let requested = path.clone();
            let result = cx
                .background_spawn(async move { backend.files(&serial, &requested).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(entries) => {
                        if this.directory.path != path {
                            this.ancestors
                                .retain(|frame| is_ancestor(&frame.directory.path, &path));
                            if this.directory.loaded && is_ancestor(&this.directory.path, &path) {
                                let frame = this.take_frame();
                                this.sort = frame.sort;
                                this.ancestors.push(frame);
                            } else {
                                this.scroll = scrollbar::VerticalScroll::default();
                            }
                        }
                        this.directory = Directory {
                            path: path.clone(),
                            entries,
                            loaded: true,
                        };
                        this.input_value = Some(path);
                        this.error = None;
                    }
                    Err(error) => this.error = Some(error),
                }
                cx.notify();
            });
        }));
    }

    fn open_directory(&mut self, path: String, cx: &mut Context<Self>) {
        self.input_value = Some(path.clone());
        self.navigate(path, cx);
    }

    fn toggle_sort(&mut self, key: SortKey) {
        self.sort = (key, self.sort.0 != key || !self.sort.1);
    }

    fn sorted(&self) -> Vec<DeviceFile> {
        let mut entries = self.directory.entries.clone();
        let (key, ascending) = self.sort;
        entries.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| {
                let order = match key {
                    SortKey::Name => a.name.cmp(&b.name),
                    SortKey::Size if a.is_dir => std::cmp::Ordering::Equal,
                    SortKey::Size => a.size.cmp(&b.size),
                    SortKey::Modified => a.modified.cmp(&b.modified),
                }
                .then_with(|| a.name.cmp(&b.name));
                if ascending { order } else { order.reverse() }
            })
        });
        entries
    }
}

fn is_ancestor(parent: &str, path: &str) -> bool {
    parent != path
        && (parent == "/"
            || path
                .strip_prefix(parent)
                .is_some_and(|suffix| suffix.starts_with('/')))
}

fn normalize_path(current: &str, input: &str) -> Option<String> {
    if input.is_empty() || input.contains('\0') {
        return None;
    }
    let path = if input.starts_with('/') {
        input.to_owned()
    } else {
        format!("{current}/{input}")
    };
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some(format!("/{}", parts.join("/")))
}

fn format_size(size: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = size as f64;
    let mut unit = 0;
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    if unit == 0 {
        format!("{size} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

impl Render for FilesTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(value) = self.input_value.take() {
            self.path_input
                .update(cx, |input, cx| input.set_value(value, window, cx));
        }
        let t = theme::app(cx);
        let mut head = table::head(&t);
        for (key, id, label, width, right) in [
            (
                SortKey::Name,
                "files-sort-name",
                DeviceText::FileName,
                None,
                false,
            ),
            (
                SortKey::Size,
                "files-sort-size",
                DeviceText::FileSize,
                Some(90.),
                true,
            ),
            (
                SortKey::Modified,
                "files-sort-modified",
                DeviceText::FileModified,
                Some(156.),
                false,
            ),
        ] {
            head = head.child(table::sort_th(
                id,
                text::text(label),
                width,
                right,
                false,
                (self.sort.0 == key).then_some(self.sort.1),
                &t,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.toggle_sort(key);
                    cx.notify();
                }),
            ));
        }
        head = head.child(table::th(
            text::text(DeviceText::FilePermissions),
            Some(116.),
            false,
            true,
            &t,
        ));
        let mut rows: Vec<AnyElement> = Vec::new();
        if self.directory.loaded && self.directory.path != "/" {
            let path = normalize_path(&self.directory.path, "..").unwrap();
            rows.push(
                table::row(&t)
                    .id("files-parent")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if event.click_count() == 2 {
                            this.open_directory(path.clone(), cx);
                        }
                    }))
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w(px(0.))
                            .px(px(metrics::PAD))
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .child(button::svg_icon(Icon::Folder, 14., t.primary))
                            .child(
                                gpui::div()
                                    .text_size(px(metrics::TEXT_MD))
                                    .text_color(t.text_secondary)
                                    .child(SharedString::from("..").test_text("..")),
                            ),
                    )
                    .child(table::td(Some(90.), true, true, "—", &t))
                    .child(table::td(Some(156.), false, true, "", &t))
                    .child(table::td(Some(116.), false, true, "", &t))
                    .test_support()
                    .into_any_element(),
            );
        }
        for entry in self.sorted() {
            let path = normalize_path(&self.directory.path, &entry.name).unwrap();
            let is_dir = entry.is_dir;
            rows.push(
                table::row(&t)
                    .id(SharedString::from(format!("files-entry-{}", entry.name)))
                    .when(is_dir, |row| row.cursor_pointer())
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if is_dir && event.click_count() == 2 {
                            this.open_directory(path.clone(), cx);
                        }
                    }))
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .px(px(metrics::PAD))
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .child(button::svg_icon(
                                if is_dir { Icon::Folder } else { Icon::File },
                                14.,
                                if is_dir { t.primary } else { t.text_weak },
                            ))
                            .child(
                                gpui::div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .text_ellipsis()
                                    .text_size(px(metrics::TEXT_MD))
                                    .text_color(t.text_secondary)
                                    .child(
                                        SharedString::from(entry.name.clone())
                                            .test_text(entry.name),
                                    ),
                            ),
                    )
                    .child(table::td(
                        Some(90.),
                        true,
                        true,
                        if is_dir {
                            "—".into()
                        } else {
                            format_size(entry.size)
                        },
                        &t,
                    ))
                    .child(table::td(Some(156.), false, true, entry.modified_text, &t))
                    .child(table::td(Some(116.), false, true, entry.permissions, &t))
                    .test_support()
                    .into_any_element(),
            );
        }
        gpui::div()
            .id("files-content")
            .relative()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .pt(px(metrics::PAGE_PT))
            .px(px(metrics::PAGE_PX))
            .pb(px(metrics::PAGE_PX))
            .child(
                panel::panel(&t)
                    .flex()
                    .flex_col()
                    .h_full()
                    .min_h(px(0.))
                    .child(
                        gpui::div()
                            .p(px(metrics::PAD))
                            .child(input::field(
                                "files-path",
                                &self.path_input,
                                Some(Icon::Folder),
                                &t,
                            ))
                            .children(self.error.as_ref().map(|error| {
                                gpui::div()
                                    .id("files-path-error")
                                    .pt(px(metrics::GAP_SM))
                                    .text_size(px(metrics::TEXT_SM))
                                    .text_color(t.error)
                                    .child(
                                        SharedString::from(error.clone()).test_text(error.clone()),
                                    )
                                    .test_support()
                            })),
                    )
                    .child(head)
                    .child(
                        gpui::div()
                            .id("files-directory-view")
                            .relative()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h(px(0.))
                            .child(
                                self.scroll.render(
                                    scrollbar::ScrollbarIds {
                                        bar: "files-scrollbar",
                                        track: "files-scroll-track",
                                        thumb: "files-scroll-thumb",
                                        start: "files-scroll-up",
                                        end: "files-scroll-down",
                                    },
                                    gpui::div()
                                        .id("files-scroll")
                                        .child(gpui::div().children(rows)),
                                    &t,
                                    cx,
                                ),
                            )
                            .children(
                                (!self.loading
                                    && self.directory.loaded
                                    && self.directory.entries.is_empty())
                                .then(|| {
                                    gpui::div()
                                        .id("files-empty-state")
                                        .absolute()
                                        .left_0()
                                        .right_0()
                                        .bottom_0()
                                        .top(px(if self.directory.path == "/" {
                                            0.
                                        } else {
                                            metrics::TABLE_ROW_H
                                        }))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            gpui::div()
                                                .id("files-empty-message")
                                                .font_family(t.sans.clone())
                                                .text_size(px(metrics::TEXT_SM))
                                                .text_color(t.text_faint)
                                                .child(
                                                    SharedString::from(text::text(
                                                        DeviceText::FilesEmpty,
                                                    ))
                                                    .test_text(text::text(DeviceText::FilesEmpty)),
                                                )
                                                .test_support(),
                                        )
                                        .test_support()
                                }),
                            )
                            .children(self.loading.then(|| loading_overlay(&t)))
                            .test_support(),
                    ),
            )
            .test_support()
    }
}

fn loading_overlay(t: &theme::AppTokens) -> impl IntoElement {
    gpui::div()
        .id("files-loading-overlay")
        .absolute()
        .inset_0()
        .occlude()
        .bg(t.panel)
        .flex()
        .items_center()
        .justify_center()
        .child(
            gpui::div()
                .id("files-loading-status")
                .flex()
                .flex_col()
                .items_center()
                .gap(px(metrics::PAD))
                .child(
                    gpui::div()
                        .id("files-loading-spinner")
                        .size(px(32.))
                        .child(
                            gpui::svg()
                                .path(Icon::Loading.path())
                                .size_full()
                                .text_color(t.primary)
                                .with_animation(
                                    "files-loading-spin",
                                    Animation::new(Duration::from_millis(900)).repeat(),
                                    |svg, delta| {
                                        svg.with_transformation(Transformation::rotate(percentage(
                                            delta,
                                        )))
                                    },
                                ),
                        )
                        .test_support(),
                )
                .child(
                    gpui::div()
                        .font_family(t.sans.clone())
                        .text_size(px(metrics::TEXT_MD))
                        .text_color(t.text_secondary)
                        .child(
                            SharedString::from(text::text(DeviceText::FilesLoading))
                                .test_text(text::text(DeviceText::FilesLoading)),
                        ),
                )
                .test_support(),
        )
        .test_support()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::*;
    use gpui_kit::gpui::InputEvent as _;
    use gpui_kit::gpui::{
        AnyWindowHandle, App, Bounds, MouseButton, MouseDownEvent, MouseUpEvent, WindowBounds,
        WindowOptions, point, size,
    };
    use gpui_kit::test::TestWindowExt;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Backend {
        requests: Mutex<Vec<(String, String)>>,
    }
    impl DeviceBackend for Backend {
        fn files<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
            self.requests
                .lock()
                .unwrap()
                .push((serial.into(), path.into()));
            Box::pin(async move {
                match path {
                    "/missing" => Err("目录不存在".into()),
                    "/denied" => Err("权限不足".into()),
                    "/pending" => std::future::pending().await,
                    "/empty" => Ok(Vec::new()),
                    "/long" => Ok((0..200)
                        .map(|i| file(&format!("folder-{i:03}"), true, 0, i))
                        .collect()),
                    _ => Ok(vec![
                        file("z-dir", true, 0, 0),
                        file(".hidden", false, 200, 1),
                        file("a.txt", false, 10, 2),
                    ]),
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
            _: crate::device::SignatureReporter,
        ) -> DeviceTask<'a, SignatureInfo> {
            unimplemented!()
        }
        fn disks<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DiskInfo>> {
            unimplemented!()
        }
        fn runtime<'a>(&self, _: &'a str) -> DeviceTask<'a, RuntimeInfo> {
            unimplemented!()
        }
        fn load_packages(&self, _: &str) -> Result<(), String> {
            unimplemented!()
        }
        fn kill_process(&self, _: &str, _: &str) -> Result<(), String> {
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
        fn setting(&self, _: &str) -> Option<String> {
            unimplemented!()
        }
        fn save_setting(&self, _: &str, _: &str) {
            unimplemented!()
        }
    }

    fn file(name: &str, is_dir: bool, size: u64, modified: i64) -> DeviceFile {
        DeviceFile {
            name: name.into(),
            is_dir,
            size,
            modified,
            modified_text: "2026-11-25 10:00:00".into(),
            permissions: if is_dir { "drwxr-xr-x" } else { "-rw-r--r--" }.into(),
        }
    }

    fn setup(
        cx: &mut gpui_kit::TestAppContext,
    ) -> (AnyWindowHandle, Entity<FilesTab>, Arc<Backend>) {
        let backend = Arc::new(Backend::default());
        let (window, tab) = cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
            gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(720.), px(500.)),
                    })),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| FilesTab::new(backend.clone(), window, cx)),
            )
            .unwrap()
        });
        cx.update(|cx| tab.update(cx, |tab, cx| tab.on_activate("one".into(), cx)));
        cx.run_until_parked();
        (window, tab, backend)
    }

    fn drive<R>(
        cx: &mut gpui_kit::TestAppContext,
        window: AnyWindowHandle,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            f(window, cx)
        })
        .unwrap()
    }

    fn double_click(window: &mut Window, id: &'static str, cx: &mut App) {
        let position = window.find(id).bounds().center();
        window.dispatch_event(
            MouseDownEvent {
                position,
                button: MouseButton::Left,
                click_count: 2,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                position,
                button: MouseButton::Left,
                click_count: 2,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    }

    #[test]
    fn paths_and_sizes() {
        assert_eq!(
            normalize_path("/sdcard/Download", "../DCIM/./"),
            Some("/sdcard/DCIM".into())
        );
        assert_eq!(normalize_path("/", "../../"), Some("/".into()));
        assert_eq!(normalize_path("/", ""), None);
        assert_eq!(normalize_path("/", "bad\0path"), None);
        assert_eq!(
            normalize_path("/", " 文件 ' 名.txt "),
            Some("/ 文件 ' 名.txt ".into())
        );
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(2048), "2.0 KiB");
    }

    #[gpui_kit::test]
    fn navigation_errors_and_device_memory(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-parent").is_none());
            assert!(window.try_find("files-entry-.hidden").is_some());
            assert_eq!(tab.read(cx).path_input.read(cx).value().as_ref(), "/");
            window.click("files-entry-z-dir", cx);
            assert_eq!(tab.read(cx).directory.path, "/");
            double_click(window, "files-entry-z-dir", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/z-dir");
            assert!(window.try_find("files-parent").is_some());
            window.click("files-path", cx);
            window.press("ctrl-a", cx);
            window.input("/missing", cx);
            window.press("enter", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/z-dir");
            assert_eq!(
                tab.read(cx).path_input.read(cx).value().as_ref(),
                "/missing"
            );
            assert!(window.try_find("files-path-error").is_some());
            assert!(window.try_find("files-entry-a.txt").is_some());
            double_click(window, "files-parent", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/");
            assert!(window.try_find("files-parent").is_none());
            double_click(window, "files-entry-a.txt", cx);
            tab.update(cx, |tab, cx| tab.open_directory("/empty".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-parent").is_some());
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::FilesEmpty)
            ));
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/");
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("one".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/empty")
        });
        assert!(
            backend
                .requests
                .lock()
                .unwrap()
                .contains(&("one".into(), "/missing".into()))
        );
    }

    #[gpui_kit::test]
    fn parent_restores_row_135_without_reading_and_reentry_loads_again(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/long".into(), cx))
        });
        cx.run_until_parked();
        let offset = point(px(0.), px(-130. * metrics::TABLE_ROW_H));
        drive(cx, window, |window, cx| {
            window.click("files-sort-size", cx);
            tab.read(cx).scroll.handle.set_offset(offset);
            window.render_frame(cx);
            double_click(window, "files-entry-folder-135", cx);
            assert!(tab.read(cx).loading);
        });
        cx.run_until_parked();
        let count = backend.requests.lock().unwrap().len();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/long/folder-135");
            window.click("files-sort-modified", cx);
            double_click(window, "files-parent", cx);
            assert_eq!(tab.read(cx).directory.path, "/long");
            assert!(!tab.read(cx).loading);
            assert!(window.try_find("files-loading-overlay").is_none());
            assert!(tab.read(cx).sort == (SortKey::Size, true));
            assert_eq!(tab.read(cx).scroll.handle.offset(), offset);
            assert_eq!(backend.requests.lock().unwrap().len(), count);
            tab.update(cx, |tab, cx| tab.reload(cx));
            assert!(tab.read(cx).loading);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).scroll.handle.offset(), offset);
            assert_eq!(tab.read(cx).ancestors.len(), 1);
            double_click(window, "files-entry-folder-135", cx);
            assert!(tab.read(cx).loading);
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/long/folder-135");
            assert_eq!(tab.read(cx).scroll.handle.offset().y, px(0.));
        });
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/long/folder-135")
                .count(),
            2
        );
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/long")
                .count(),
            2
        );
    }

    #[gpui_kit::test]
    fn direct_ancestor_return_pops_children_and_cancels_pending_navigation(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (window, tab, backend) = setup(cx);
        for path in ["/a", "/a/b", "/a/b/c"] {
            drive(cx, window, |_, cx| {
                tab.update(cx, |tab, cx| tab.open_directory(path.into(), cx))
            });
            cx.run_until_parked();
        }
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/pending".into(), cx))
        });
        cx.run_until_parked();
        let count = backend.requests.lock().unwrap().len();
        drive(cx, window, |window, cx| {
            window.click("files-path", cx);
            window.press("ctrl-a", cx);
            window.input("/a", cx);
            window.press("enter", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/a");
            assert_eq!(tab.read(cx).ancestors.len(), 1);
            assert!(!tab.read(cx).loading);
            assert!(window.try_find("files-loading-overlay").is_none());
            assert_eq!(backend.requests.lock().unwrap().len(), count);
            tab.update(cx, |tab, cx| tab.open_directory("/a/b".into(), cx));
        });
        cx.run_until_parked();
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/a/b")
                .count(),
            2
        );
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/missing".into(), cx))
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/a/b");
            assert_eq!(tab.read(cx).ancestors.len(), 2);
            tab.update(cx, |tab, cx| tab.open_directory("/ab".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).ancestors.len(), 1);
            tab.update(cx, |tab, cx| tab.open_directory("/a".into(), cx));
            assert!(
                tab.read(cx).loading,
                "a popped directory must be fetched again"
            );
        });
        cx.run_until_parked();
        assert_eq!(
            backend
                .requests
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, path)| path == "/a")
                .count(),
            2
        );
    }

    #[gpui_kit::test]
    fn directory_stacks_are_separate_per_device(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, backend) = setup(cx);
        for path in ["/a", "/a/b"] {
            drive(cx, window, |_, cx| {
                tab.update(cx, |tab, cx| tab.open_directory(path.into(), cx))
            });
            cx.run_until_parked();
        }
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            })
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| tab.open_directory("/other".into(), cx))
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("one".into(), cx);
            })
        });
        cx.run_until_parked();
        let count = backend.requests.lock().unwrap().len();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/a/b");
            double_click(window, "files-parent", cx);
            assert_eq!(tab.read(cx).directory.path, "/a");
            assert!(!tab.read(cx).loading);
            assert_eq!(backend.requests.lock().unwrap().len(), count);
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert_eq!(tab.read(cx).directory.path, "/other");
            assert_eq!(tab.read(cx).ancestors.len(), 1);
        });
    }

    #[gpui_kit::test]
    fn empty_message_is_centered_below_parent(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        for path in ["/", "/empty"] {
            drive(cx, window, |window, cx| {
                tab.update(cx, |tab, cx| {
                    tab.directory.path = path.into();
                    tab.directory.entries.clear();
                    cx.notify();
                });
                window.render_frame(cx);
                let region = window.find("files-directory-view").bounds();
                let empty = window.find("files-empty-state").bounds();
                let message = window.find("files-empty-message").bounds();
                let parent_height = if path == "/" {
                    px(0.)
                } else {
                    px(metrics::TABLE_ROW_H)
                };
                assert_eq!(empty.origin.y, region.origin.y + parent_height);
                assert_eq!(empty.size.height, region.size.height - parent_height);
                assert!((message.center().x - empty.center().x).abs() < px(1.));
                assert!((message.center().y - empty.center().y).abs() < px(1.));
                if path != "/" {
                    let parent = window.find("files-parent").bounds();
                    assert!(parent.origin.y + parent.size.height <= empty.origin.y);
                    double_click(window, "files-parent", cx);
                }
            });
        }
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert_eq!(tab.read(cx).directory.path, "/");
            assert!(window.try_find("files-empty-state").is_none());
        });
    }

    #[gpui_kit::test]
    fn loading_stays_in_directory_view_and_keeps_path_available(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        drive(cx, window, |window, cx| {
            tab.update(cx, |tab, cx| {
                tab.directory.entries = (0..100)
                    .map(|i| file(&format!("file-{i}"), false, i, 0))
                    .collect();
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            tab.read(cx)
                .scroll
                .handle
                .set_offset(point(px(0.), px(-1500.)));
            window.render_frame(cx);
            assert!(tab.read(cx).scroll.handle.offset().y < px(0.));
            tab.update(cx, |tab, cx| tab.open_directory("/pending".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            let content = window.find("files-directory-view").bounds();
            let overlay = window.find("files-loading-overlay").bounds();
            let status = window.find("files-loading-status").bounds();
            assert_eq!(overlay, content);
            let address = window.find("files-path").bounds();
            let header = window.find("files-sort-size").bounds();
            assert!(address.origin.y + address.size.height <= overlay.origin.y);
            assert!(header.origin.y + header.size.height <= overlay.origin.y);
            assert!((status.center().x - overlay.center().x).abs() < px(1.));
            assert!((status.center().y - overlay.center().y).abs() < px(1.));
            assert!(window.find("files-loading-spinner").bounds().size.height >= px(32.));
            let sort = tab.read(cx).sort;
            window.click("files-sort-size", cx);
            assert!(
                tab.read(cx).sort != sort,
                "the header stays available while loading"
            );
            window.click("files-path", cx);
            window.press("ctrl-a", cx);
            window.input("/missing", cx);
            window.press("enter", cx);
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(window.try_find("files-loading-overlay").is_none());
            assert!(window.try_find("files-path-error").is_some());
            assert_eq!(tab.read(cx).directory.entries.len(), 100);
            assert!(tab.read(cx).scroll.handle.offset().y < px(0.));
        });
    }

    #[gpui_kit::test]
    fn sorting_and_cancelled_loading(cx: &mut gpui_kit::TestAppContext) {
        let (window, tab, _) = setup(cx);
        drive(cx, window, |window, cx| {
            assert_eq!(
                tab.read(cx)
                    .sorted()
                    .iter()
                    .map(|f| f.name.as_str())
                    .collect::<Vec<_>>(),
                ["z-dir", ".hidden", "a.txt"]
            );
            window.click("files-sort-size", cx);
            assert_eq!(tab.read(cx).sorted()[1].name, "a.txt");
            window.click("files-sort-size", cx);
            assert_eq!(tab.read(cx).sorted()[0].name, "z-dir");
            assert_eq!(tab.read(cx).sorted()[1].name, ".hidden");
            window.click("files-sort-modified", cx);
            assert_eq!(tab.read(cx).sorted()[1].modified, 1);
            tab.update(cx, |tab, cx| tab.open_directory("/pending".into(), cx));
        });
        cx.run_until_parked();
        drive(cx, window, |window, cx| {
            assert!(tab.read(cx).loading);
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                text::text(DeviceText::FilesLoading)
            ));
            tab.update(cx, |tab, cx| {
                tab.on_deactivate();
                tab.on_activate("two".into(), cx);
            });
        });
        cx.run_until_parked();
        drive(cx, window, |_, cx| {
            assert!(!tab.read(cx).loading);
            assert_eq!(tab.read(cx).serial.as_deref(), Some("two"));
            assert_eq!(tab.read(cx).directory.path, "/");
        });
    }
}
