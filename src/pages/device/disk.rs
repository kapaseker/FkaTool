use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::gpui::{
    self, AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Task, Window, px,
};

use crate::device::{DeviceBackend, DiskInfo};
use crate::resource::text::{self, DeviceText};
use crate::ui::state::LoadState;
use crate::ui::{metrics, panel, progress, scrollbar, table, theme};

const STORAGE_COLUMN_W: f32 = 88.;
const PERCENT_COLUMN_W: f32 = 220.;
const MOUNT_COLUMN_W: f32 = 196.;
const FILESYSTEM_COLUMN_W: f32 = 144.;

fn column_scale(viewport: f32) -> f32 {
    let available = viewport - metrics::RAIL_W - 2. * metrics::PAGE_PX - 2.;
    let columns = 3. * STORAGE_COLUMN_W + PERCENT_COLUMN_W + MOUNT_COLUMN_W;
    ((available - FILESYSTEM_COLUMN_W) / columns).clamp(0.55, 1.)
}

#[cfg(test)]
#[test]
fn disk_columns_leave_space_for_filesystem_at_minimum_width() {
    // 设备列迁入状态栏弹窗后，960 视口下各列无需收缩即容得下文件系统列。
    let scale = column_scale(960.);
    assert_eq!(scale, 1.);
    let used = (3. * STORAGE_COLUMN_W + PERCENT_COLUMN_W + MOUNT_COLUMN_W) * scale;
    let available = 960. - metrics::RAIL_W - 2. * metrics::PAGE_PX - 2.;
    assert!(available - used >= FILESYSTEM_COLUMN_W);
    assert_eq!(column_scale(1180.), 1.);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Filesystem,
    Size,
    Used,
    Available,
    Percent,
    MountedOn,
}

impl SortKey {
    fn label(self) -> &'static str {
        match self {
            SortKey::Filesystem => text::text(DeviceText::DiskFilesystem),
            SortKey::Size => text::text(DeviceText::DiskSize),
            SortKey::Used => text::text(DeviceText::DiskUsed),
            SortKey::Available => text::text(DeviceText::DiskAvailable),
            SortKey::Percent => text::text(DeviceText::DiskUsePercent),
            SortKey::MountedOn => text::text(DeviceText::DiskMountedOn),
        }
    }

    fn id(self) -> &'static str {
        match self {
            SortKey::Filesystem => "disk-sort-fs",
            SortKey::Size => "disk-sort-size",
            SortKey::Used => "disk-sort-used",
            SortKey::Available => "disk-sort-avail",
            SortKey::Percent => "disk-sort-percent",
            SortKey::MountedOn => "disk-sort-mounted",
        }
    }

    fn width(self, scale: f32) -> Option<f32> {
        match self {
            SortKey::Filesystem => None,
            SortKey::Size | SortKey::Used | SortKey::Available => Some(STORAGE_COLUMN_W * scale),
            SortKey::Percent => Some(PERCENT_COLUMN_W * scale),
            SortKey::MountedOn => Some(MOUNT_COLUMN_W * scale),
        }
    }

    fn right(self) -> bool {
        matches!(
            self,
            SortKey::Size | SortKey::Used | SortKey::Available | SortKey::Percent
        )
    }
}

/// 磁盘 Tab：df -h 六列 + 全列排序 + 使用率条。
pub struct DiskTab {
    backend: Arc<dyn DeviceBackend>,
    serial: Option<String>,
    disks: LoadState<Vec<DiskInfo>>,
    sort: Option<(SortKey, bool)>,
    generation: u64,
    task: Option<Task<()>>,
    scroll: scrollbar::VerticalScroll,
}

impl DiskTab {
    #[cfg(test)]
    pub(super) fn set_ready_for_test(&mut self, disks: Vec<DiskInfo>) {
        self.serial = Some("test-device".to_string());
        self.disks = LoadState::Ready(disks);
    }

    pub fn new(backend: Arc<dyn DeviceBackend>) -> Self {
        Self {
            backend,
            serial: None,
            disks: LoadState::Idle,
            sort: None,
            generation: 0,
            task: None,
            scroll: scrollbar::VerticalScroll::default(),
        }
    }

    pub fn on_activate(&mut self, serial: String, cx: &mut Context<Self>) {
        self.serial = Some(serial);
        self.sort = None;
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        self.task = None;
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(serial) = self.serial.clone() else {
            return;
        };
        self.generation += 1;
        let generation = self.generation;
        self.disks = LoadState::Loading;
        cx.notify();

        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.disks(&serial).await })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.disks = match result {
                    Ok(disks) => LoadState::Ready(disks),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn toggle_sort(&mut self, key: SortKey) {
        self.sort = match self.sort {
            Some((current, ascending)) if current == key => Some((key, !ascending)),
            _ => Some((key, true)),
        };
    }

    fn sorted(&self, disks: &[DiskInfo]) -> Vec<DiskInfo> {
        let mut rows = disks.to_vec();
        if let Some((key, ascending)) = self.sort {
            rows.sort_by(|a, b| {
                let ordering = match key {
                    SortKey::Filesystem => a.filesystem.cmp(&b.filesystem),
                    SortKey::MountedOn => a.mounted_on.cmp(&b.mounted_on),
                    SortKey::Size => parse_size(&a.size).total_cmp(&parse_size(&b.size)),
                    SortKey::Used => parse_size(&a.used).total_cmp(&parse_size(&b.used)),
                    SortKey::Available => {
                        parse_size(&a.available).total_cmp(&parse_size(&b.available))
                    }
                    SortKey::Percent => {
                        parse_percent(&a.use_percent).total_cmp(&parse_percent(&b.use_percent))
                    }
                };
                if ascending {
                    ordering
                } else {
                    ordering.reverse()
                }
            });
        }
        rows
    }
}

fn parse_size(text: &str) -> f64 {
    let text = text.trim();
    let (number, scale) = match text.chars().last() {
        Some('K') | Some('k') => (&text[..text.len().saturating_sub(1)], 1024.0),
        Some('M') | Some('m') => (&text[..text.len().saturating_sub(1)], 1024.0 * 1024.0),
        Some('G') | Some('g') => (
            &text[..text.len().saturating_sub(1)],
            1024.0 * 1024.0 * 1024.0,
        ),
        Some('T') | Some('t') => (
            &text[..text.len().saturating_sub(1)],
            1024.0 * 1024.0 * 1024.0 * 1024.0,
        ),
        _ => (text, 1.0),
    };
    number.parse::<f64>().unwrap_or(0.0) * scale
}

fn parse_percent(text: &str) -> f64 {
    text.trim()
        .trim_end_matches('%')
        .parse::<f64>()
        .unwrap_or(0.0)
}

fn percent_color(percent: f64, t: &theme::AppTokens) -> gpui::Hsla {
    if percent >= 95. {
        t.error
    } else if percent >= 80. {
        t.warning
    } else {
        t.primary
    }
}

impl Render for DiskTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        if self.serial.is_none() {
            return panel::centered(&t, text::text(DeviceText::SelectDeviceFirst))
                .into_any_element();
        }

        let scale = column_scale(f32::from(window.viewport_size().width));
        let mut head = table::head(&t);
        for key in [
            SortKey::Filesystem,
            SortKey::Size,
            SortKey::Used,
            SortKey::Available,
            SortKey::Percent,
            SortKey::MountedOn,
        ] {
            let listener = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.toggle_sort(key);
                cx.notify();
            });
            let sorted = match self.sort {
                Some((current, ascending)) if current == key => Some(ascending),
                _ => None,
            };
            head = head.child(table::sort_th(
                key.id(),
                key.label(),
                key.width(scale),
                key.right(),
                true,
                sorted,
                &t,
                listener,
            ));
        }

        let mut body: Vec<AnyElement> = Vec::new();
        match &self.disks {
            LoadState::Idle | LoadState::Loading => {
                body.push(
                    table::skeleton(&t, &[0.8, 0.5, 0.7, 0.4, 0.9, 0.6])
                        .px(px(metrics::PAD_X))
                        .into_any_element(),
                );
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                body.push(
                    table::error(&t, error.clone(), retry)
                        .px(px(metrics::PAD_X))
                        .into_any_element(),
                );
            }
            LoadState::Ready(disks) => {
                if disks.is_empty() {
                    body.push(
                        table::hint(&t, text::text(DeviceText::NoDisk))
                            .px(px(metrics::PAD_X))
                            .into_any_element(),
                    );
                }
                for disk in self.sorted(disks) {
                    let percent = parse_percent(&disk.use_percent);
                    let color = percent_color(percent, &t);
                    body.push(
                        table::row(&t)
                            .child(table::td(
                                SortKey::Filesystem.width(scale),
                                false,
                                true,
                                disk.filesystem.clone(),
                                &t,
                            ))
                            .child(table::td(
                                SortKey::Size.width(scale),
                                true,
                                true,
                                disk.size.clone(),
                                &t,
                            ))
                            .child(table::td(
                                SortKey::Used.width(scale),
                                true,
                                true,
                                disk.used.clone(),
                                &t,
                            ))
                            .child(table::td(
                                SortKey::Available.width(scale),
                                true,
                                true,
                                disk.available.clone(),
                                &t,
                            ))
                            .child(
                                gpui::div()
                                    .w(px(PERCENT_COLUMN_W * scale))
                                    .h_full()
                                    .px(px(12.))
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(gpui::div().flex_1().child(progress::bar(
                                        &t,
                                        (percent / 100.) as f32,
                                        color,
                                    )))
                                    .child(
                                        gpui::div()
                                            .w(px(38.))
                                            .text_size(px(11.))
                                            .font_family(t.mono.clone())
                                            .text_color(color)
                                            .child(disk.use_percent.clone()),
                                    ),
                            )
                            .child(table::td(
                                SortKey::MountedOn.width(scale),
                                false,
                                true,
                                disk.mounted_on.clone(),
                                &t,
                            ))
                            .into_any_element(),
                    );
                }
            }
        }

        gpui::div()
            .h_full()
            .w_full()
            .pt(px(metrics::PAGE_PT))
            .px(px(metrics::PAGE_PX))
            .pb(px(metrics::PAGE_PX))
            .child(
                panel::panel(&t)
                    .h_full()
                    .child(panel::head(
                        &t,
                        panel::title(text::text(DeviceText::DiskInfoTitle), &t),
                        gpui::div(),
                    ))
                    .child(head)
                    .child(
                        self.scroll.render(
                            scrollbar::ScrollbarIds {
                                bar: "disk-scrollbar",
                                track: "disk-scroll-track",
                                thumb: "disk-scroll-thumb",
                                start: "disk-scroll-up",
                                end: "disk-scroll-down",
                            },
                            gpui::div()
                                .id("disk-scroll")
                                .child(gpui::div().children(body)),
                            &t,
                            cx,
                        ),
                    ),
            )
            .into_any_element()
    }
}

impl super::DeviceFailure for DiskTab {
    fn device_failure(&self) -> Option<(String, String)> {
        let LoadState::Failed(error) = &self.disks else {
            return None;
        };
        Some((self.serial.clone()?, error.clone()))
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
            |_window, cx| {
                let backend = Arc::new(crate::device::NativeDeviceBackend::new(Arc::new(
                    crate::db::Db::in_memory().unwrap(),
                )));
                cx.new(|_cx| DiskTab::new(backend))
            },
        );
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |tab, cx| {
                tab.serial = Some("fixture".into());
                tab.disks = LoadState::Ready(
                    (0..100)
                        .map(|i| DiskInfo {
                            filesystem: format!("/dev/block/{i}"),
                            size: "100G".into(),
                            used: "40G".into(),
                            available: "60G".into(),
                            use_percent: "40%".into(),
                            mounted_on: format!("/data/{i}"),
                        })
                        .collect(),
                );
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("disk-scrollbar").is_some());
            window.click("disk-scroll-down", cx);
            assert!(tab.read(cx).scroll.handle.offset().y < px(0.));

            tab.update(cx, |tab, cx| {
                tab.disks = LoadState::Ready(vec![]);
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("disk-scrollbar").is_none());
        })
        .unwrap();
    }
}
