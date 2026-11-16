use std::sync::Arc;
use std::time::Duration;

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::base::DialogChangeReason;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, CursorStyle, DispatchPhase, Entity, FocusHandle,
    Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, ScrollHandle, StatefulInteractiveElement, Styled, Task,
    Window, point, px, relative, rgb,
};
use gpui_kit::gpui::prelude::FluentBuilder;

use crate::db::Db;
use crate::pages::{apk::ApkPage, device::DevicePage, repo::RepoPage, startup::StartupPage};
use crate::platform;
use crate::resource::{icons::Icon, strings};
use crate::ui::state::LoadState;
use crate::ui::{button, dialog, rail, status_bar, theme, title_bar, toast};

/// 常驻页面路由。无 NavStack，页内结构全部由各页面实体自己持有。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Device,
    Startup,
    Apk,
    Repo,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Device => strings::NAV_DEVICE,
            Page::Startup => strings::NAV_STARTUP,
            Page::Apk => strings::NAV_APK,
            Page::Repo => strings::NAV_REPO,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Device => Icon::Phone,
            Page::Startup => Icon::Rocket,
            Page::Apk => Icon::Shield,
            Page::Repo => Icon::Git,
        }
    }
}

impl Page {
    fn id(self) -> &'static str {
        match self {
            Page::Device => "rail-device",
            Page::Startup => "rail-startup",
            Page::Apk => "rail-apk",
            Page::Repo => "rail-repo",
        }
    }
}

pub struct ToolStatus {
    pub name: &'static str,
    pub ok: bool,
    pub path: String,
    /// 工具自报的版本号，探测不到时为 `None`（界面上显示 `-`）。
    pub version: Option<String>,
}

impl ToolStatus {
    /// 状态栏轮播用的一行文案：`adb 1.0.41`、缺失时 `git -`。
    fn label(&self) -> String {
        match &self.version {
            Some(version) => format!("{} {}", self.name, version),
            None => format!("{} -", self.name),
        }
    }
}

pub struct ToolReport {
    pub items: Vec<ToolStatus>,
}

impl ToolReport {
    fn detect() -> Self {
        let tools = [
            strings::TOOL_ADB,
            strings::TOOL_KEYTOOL,
            strings::TOOL_APKSIGNER,
            strings::TOOL_AAPT2,
            strings::TOOL_GIT,
        ];
        Self {
            items: tools.into_iter().map(probe_tool).collect(),
        }
    }

    fn adb_ok(&self) -> bool {
        self.items.first().map(|item| item.ok).unwrap_or(false)
    }
}

fn probe_tool(tool: &'static str) -> ToolStatus {
    // aapt2 常不在 PATH 上，走与解析清单相同的回退（PATH → apksigner 同目录），
    // 否则工具面板显示 ✗ 而 APK 清单实际可用。
    let path = if tool == strings::TOOL_AAPT2 {
        platform::aapt2_path()
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default()
    } else {
        match platform::new_command("cmd")
            .args(["/c", "where", tool])
            .output()
        {
            Ok(output) if output.status.success() => String::from_utf8_lossy(&output.stdout)
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_string(),
            _ => String::new(),
        }
    };
    let version = probe_version(tool, &path);
    ToolStatus {
        name: tool,
        ok: !path.is_empty(),
        path,
        version,
    }
}

/// 各工具自报版本的参数不同；`keytool` 自身没有版本开关，借 `-J-version` 让底层 JVM 输出。
fn version_args(tool: &str) -> Option<&'static [&'static str]> {
    match tool {
        "adb" => Some(&["version"]),
        "keytool" => Some(&["-J-version"]),
        "apksigner" => Some(&["version"]),
        "aapt2" => Some(&["version"]),
        "git" => Some(&["--version"]),
        _ => None,
    }
}

fn probe_version(tool: &'static str, path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    // aapt2 可能不在 PATH 上（由 `aapt2_path` 回退到 build-tools），直接执行探测到的路径；
    // 其余工具交给 cmd，兼容 `apksigner.bat` 这类批处理。
    let output = if tool == strings::TOOL_AAPT2 {
        platform::new_command(path)
            .args(version_args(tool)?)
            .output()
            .ok()?
    } else {
        platform::new_command("cmd")
            .args(["/c", tool])
            .args(version_args(tool)?)
            .output()
            .ok()?
    };
    if !output.status.success() {
        return None;
    }
    // keytool 借 JVM 打印版本，输出走 stderr；两个流都看一遍。
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    parse_version(&text)
}

/// 从版本输出里取第一个形如 `1.0.41` 的片段，兼容
/// `Android Debug Bridge version 1.0.41`、`java version "21.0.10"`、`git version 2.53.0.windows.1`。
fn parse_version(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        line.split_whitespace()
            .map(|token| token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.'))
            .find(|token| token.starts_with(|c: char| c.is_ascii_digit()) && token.contains('.'))
            .map(str::to_string)
    })
}

enum DialogKind {
    Tools,
}

pub struct AppShell {
    page: Page,
    tools: LoadState<ToolReport>,
    tools_generation: u64,
    missing_adb_notified: bool,
    dialog: Option<DialogKind>,
    dialog_focus: FocusHandle,
    device_page: Entity<DevicePage>,
    startup_page: Entity<StartupPage>,
    apk_page: Entity<ApkPage>,
    repo_page: Entity<RepoPage>,
    tools_task: Option<Task<()>>,
    /// 状态栏工具轮播的当前下标，每 3.2s 前进一格。
    rot_index: usize,
    /// 轮播过渡阶段：原型 180ms 淡出、换项、180ms 淡入。
    rot_phase: status_bar::RotPhase,
    _rot_task: Option<Task<()>>,
    /// 工具可用性弹窗的横向滚动条句柄。
    tools_scroll: ScrollHandle,
    /// 自绘滚动条滑块拖拽：`Some(抓取点在滑块内的横向偏移，窗口像素)`。
    tools_drag: Option<f32>,
    /// `--ui-test` 注入脚本句柄，丢弃即取消。
    _ui_test_task: Option<Task<()>>,
    _db: Arc<Db>,
}

impl AppShell {
    pub fn new(
        db: Arc<Db>,
        ui_test: Option<&'static crate::ui_test::Scenario>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _ui_test_task = ui_test.and_then(|scenario| crate::ui_test::run(scenario, window, cx));
        let mut this = Self {
            page: Page::Device,
            tools: LoadState::Idle,
            tools_generation: 0,
            missing_adb_notified: false,
            dialog: None,
            dialog_focus: cx.focus_handle(),
            device_page: cx.new(|cx| DevicePage::new(db.clone(), window, cx)),
            startup_page: cx.new(|cx| StartupPage::new(db.clone(), window, cx)),
            apk_page: cx.new(|_| ApkPage::new()),
            repo_page: cx.new(|cx| RepoPage::new(db.clone(), window, cx)),
            tools_task: None,
            rot_index: 0,
            rot_phase: status_bar::RotPhase::Idle,
            _rot_task: None,
            tools_scroll: ScrollHandle::new(),
            tools_drag: None,
            _ui_test_task,
            _db: db,
        };
        this.device_page.update(cx, |page, cx| page.on_activate(cx));
        // 设备页的选中行是全局唯一「当前设备」：变化时同步给 APK 页。
        let initial_device = this
            .device_page
            .read(cx)
            .selected_serial()
            .map(str::to_string);
        this.apk_page
            .update(cx, |page, cx| page.set_device(initial_device, cx));
        cx.observe(&this.device_page, |this, page, cx| {
            let serial = page.read(cx).selected_serial().map(str::to_string);
            this.apk_page.update(cx, |page, cx| page.set_device(serial, cx));
            cx.notify();
        })
        .detach();
        this.refresh_tools(false, cx);
        // 轮播按原型的 3.2s 周期：先 180ms 淡出，换项后再留 3.02s 淡入态。
        this._rot_task = Some(cx.spawn(async move |this, cx| {
            let mut delay = Duration::from_millis(3200);
            loop {
                cx.background_executor().timer(delay).await;
                if this
                    .update(cx, |this, cx| {
                        this.rot_phase = status_bar::RotPhase::FadingOut;
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(180))
                    .await;
                if this
                    .update(cx, |this, cx| {
                        this.rot_index += 1;
                        this.rot_phase = status_bar::RotPhase::FadingIn;
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                delay = Duration::from_millis(3020);
            }
        }));
        this
    }

    fn switch_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if page == self.page {
            return;
        }
        match self.page {
            Page::Device => self.device_page.update(cx, |page, _| page.on_deactivate()),
            Page::Startup => self.startup_page.update(cx, |page, _| page.on_deactivate()),
            Page::Apk => self.apk_page.update(cx, |page, _| page.on_deactivate()),
            Page::Repo => self.repo_page.update(cx, |page, _| page.on_deactivate()),
        }
        self.page = page;
        match page {
            Page::Device => self.device_page.update(cx, |page, cx| page.on_activate(cx)),
            Page::Startup => self
                .startup_page
                .update(cx, |page, cx| page.on_activate(cx)),
            Page::Apk => self.apk_page.update(cx, |page, cx| page.on_activate(cx)),
            Page::Repo => self.repo_page.update(cx, |page, cx| page.on_activate(cx)),
        }
        cx.notify();
    }

    /// ui-test 专用：绕过系统文件对话框，直接让 APK 页读取指定路径。
    #[cfg(feature = "ui-test")]
    pub fn open_apk_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.apk_page
            .update(cx, |page, cx| page.open_path(path, cx));
    }

    /// ui-test 专用：往 APK 页注入清单与授予状态展示数据。
    #[cfg(feature = "ui-test")]
    pub fn open_apk_fixture(&mut self, cx: &mut Context<Self>) {
        self.apk_page.update(cx, |page, cx| page.load_fixture(cx));
    }

    /// ui-test 专用：直接打开工具可用性弹窗（不经过焦点宿主）。
    #[cfg(feature = "ui-test")]
    pub fn open_tools_for_test(&mut self, cx: &mut Context<Self>) {
        self.dialog = Some(DialogKind::Tools);
        cx.notify();
    }

    /// ui-test 专用：直接进入仓库详情壳。
    #[cfg(feature = "ui-test")]
    pub fn open_repo_detail(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        self.repo_page
            .update(cx, |page, cx| page.open_detail(name, path, cx));
    }

    /// 探测工具链；generation 保证只接受最新一次结果。
    /// `notify` 为真时（弹窗里点「刷新」）完成后 toast 一行汇总，与原型一致。
    fn refresh_tools(&mut self, notify: bool, cx: &mut Context<Self>) {
        self.tools_generation += 1;
        let generation = self.tools_generation;
        self.tools = LoadState::Loading;
        cx.notify();

        self.tools_task = Some(cx.spawn(async move |this, cx| {
            let report = cx.background_spawn(async { ToolReport::detect() }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.tools_generation != generation {
                    return;
                }
                let adb_missing = !report.adb_ok();
                let summary = format!(
                    "{}{}",
                    strings::TOOLS_DETECTED,
                    report
                        .items
                        .iter()
                        .map(|item| format!(
                            "{}{}",
                            item.name,
                            if item.ok {
                                strings::INSTALLED
                            } else {
                                strings::NOT_INSTALLED
                            }
                        ))
                        .collect::<Vec<_>>()
                        .join(" · ")
                );
                this.tools = LoadState::Ready(report);
                cx.notify();
                if notify {
                    toast::success(window, cx, summary);
                }
                if adb_missing && !this.missing_adb_notified {
                    this.missing_adb_notified = true;
                    toast::error(window, cx, strings::ERR_ADB_MISSING);
                }
            });
        }));
    }

    /// 打开弹窗并把焦点交给弹窗宿主，否则 Esc 无法路由到 Dialog 上下文。
    fn open_tools_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialog = Some(DialogKind::Tools);
        window.focus(&self.dialog_focus, cx);
        cx.notify();
    }

    fn close_tools_listener(
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(|this, _, _, cx| {
            this.dialog = None;
            this.tools_drag = None;
            cx.notify();
        })
    }

    fn render_tools_dialog(&self, cx: &mut Context<Self>, t: &theme::AppTokens) -> AnyElement {
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, _window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| {
                        this.dialog = None;
                        this.tools_drag = None;
                        cx.notify();
                    });
                }
            };
        let refresh = cx.listener(|this, _, _window, cx| {
            this.refresh_tools(true, cx);
        });

        let close = Self::close_tools_listener(cx);
        let footer = gpui::div()
            .flex()
            .gap(px(8.))
            .child(probe(
                "tools-refresh",
                button::secondary_icon(
                    "tools-refresh-button",
                    Icon::Refresh,
                    strings::REFRESH,
                    t,
                    refresh,
                ),
            ))
            .child(probe(
                "tools-close",
                button::secondary(
                    "tools-close-button",
                    strings::CLOSE,
                    t,
                    Self::close_tools_listener(cx),
                ),
            ));

        let body = self.tools_body(cx, t);
        dialog::modal(
            cx,
            strings::TOOLS_TITLE,
            body,
            footer,
            t,
            self.dialog_focus.clone(),
            close,
            on_open_change,
        )
        .into_any_element()
    }

    fn tools_body(&self, cx: &mut Context<Self>, t: &theme::AppTokens) -> AnyElement {
        let content = match &self.tools {
            // 原型：#toolRows 宽 max-content、最小撑满弹窗；列宽随该列最宽的内容增长。
            LoadState::Ready(report) => tool_columns(report, t),
            LoadState::Loading | LoadState::Idle => hint(strings::TOOLS_LOADING, t),
            LoadState::Failed(message) => hint(message, t),
        };

        // 溢出判定：`max_offset` 是非负的「可滚动距离」（gpui-fast 语义），> 0 即内容宽于视口。
        // 读取会注册响应式依赖，布局完成后自动触发二次渲染补出条带。
        let overflow =
            matches!(self.tools, LoadState::Ready(_)) && self.tools_scroll.max_offset().x > px(0.);

        let scroll = gpui::div()
            .id("tools-scroll")
            .flex()
            .items_start()
            .overflow_x_scroll()
            .track_scroll(&self.tools_scroll)
            .child(content);

        let strip = overflow.then(|| self.tools_scrollbar(cx, t));

        gpui::div()
            .relative()
            .flex()
            .flex_col()
            .when(overflow, |d| d.pb(SCROLL_STRIP_H + SCROLL_GAP))
            .child(scroll)
            .children(strip)
            .into_any_element()
    }

    /// 自绘横向滚动条：`[◀][轨道+滑块][▶]`（箭头为 SVG 实心三角），
    /// 绝对钉在滚动容器底部、不随内容滚动，
    /// 1:1 对齐原型 `.hscroll`（CSS 自绘：条带 10px、箭头 10px、轨道 #14181c、滑块 4px 圆角）。
    fn tools_scrollbar(&self, cx: &mut Context<Self>, t: &theme::AppTokens) -> AnyElement {
        let weak = cx.entity().downgrade();
        let (_track_left, _track_w, thumb_w, thumb_x) = self.scroll_track_geom();
        let off_x = f32::from(self.tools_scroll.offset().x);
        let scrollable = f32::from(self.tools_scroll.max_offset().x);
        let at_start = off_x >= 0.0;
        let at_end = off_x <= -scrollable;

        let on_left = {
            let weak = weak.clone();
            move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |this, cx| {
                    let cur = this.tools_scroll.offset();
                    let nx = (f32::from(cur.x) + f32::from(SCROLL_STEP)).min(0.0);
                    this.tools_scroll.set_offset(point(px(nx), cur.y));
                    cx.notify();
                });
            }
        };
        let on_right = {
            let weak = weak.clone();
            move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |this, cx| {
                    let cur = this.tools_scroll.offset();
                    let nx = (f32::from(cur.x) - f32::from(SCROLL_STEP))
                        .max(-f32::from(this.tools_scroll.max_offset().x));
                    this.tools_scroll.set_offset(point(px(nx), cur.y));
                    cx.notify();
                });
            }
        };
        let on_thumb_down = {
            let weak = weak.clone();
            move |e: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
                let _ = weak.update(cx, |this, cx| {
                    let (track_left, _tw, thumb_w, tx) = this.scroll_track_geom();
                    let grab = (f32::from(e.position.x) - track_left - tx).clamp(0.0, thumb_w);
                    this.tools_drag = Some(grab);
                    cx.notify();
                });
            }
        };
        // 拖拽中的 move/up 走窗口级监听（对齐原型 thumb 的 setPointerCapture）：
        // div 的 on_mouse_move/on_mouse_up 只在 is_hovered（即 10px 条带内）时分发——
        // 拖出条带丢事件=卡顿，条带外松手 tools_drag 泄漏=hover 即拖。
        // on_mouse_event 只能在 paint 阶段调用，借 0 尺寸 canvas 挂进去；
        // 未拖拽时闭包内短路，代价可忽略。
        let drag_listeners = gpui::canvas(
            |_, _, _| (),
            move |_, _, window, _cx| {
                let weak_move = weak.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, _w, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let _ = weak_move.update(cx, |this, cx| {
                        let Some(grab) = this.tools_drag else { return };
                        let (track_left, track_w, thumb_w, _tx) = this.scroll_track_geom();
                        let travel = (track_w - thumb_w).max(0.0);
                        let new_x = (f32::from(e.position.x) - track_left - grab).clamp(0.0, travel);
                        let progress = if travel > 0.0 { new_x / travel } else { 0.0 };
                        let scrollable = f32::from(this.tools_scroll.max_offset().x);
                        let nx = -(progress * scrollable);
                        this.tools_scroll.set_offset(point(px(nx), px(0.)));
                        cx.notify();
                    });
                });
                window.on_mouse_event(move |e: &MouseUpEvent, phase, _w, cx| {
                    if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                        return;
                    }
                    let _ = weak.update(cx, |this, cx| {
                        if this.tools_drag.take().is_some() {
                            cx.notify();
                        }
                    });
                });
            },
        );

        let track = gpui::div()
            .id("tools-track")
            .flex_1()
            .relative()
            .h(SCROLL_STRIP_H)
            .bg(t.hover)
            .child(
                gpui::div()
                    .id("tools-thumb")
                    .absolute()
                    .top(SCROLL_THUMB_INSET)
                    .bottom(SCROLL_THUMB_INSET)
                    .left(px(thumb_x))
                    .w(px(thumb_w))
                    .rounded(px(4.))
                    .bg(Hsla::from(rgb(0x39434d)))
                    .hover(|s| s.bg(Hsla::from(rgb(0x4d5966))))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, on_thumb_down)
                    .test_support(),
            );

        gpui::div()
            .id("tools-scrollbar")
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(SCROLL_STRIP_H)
            .flex()
            .items_center()
            .child(scroll_arrow(
                "tools-scroll-left",
                Icon::CaretLeft,
                at_start,
                on_left,
                t,
            ))
            .child(track)
            .child(scroll_arrow(
                "tools-scroll-right",
                Icon::CaretRight,
                at_end,
                on_right,
                t,
            ))
            .child(drag_listeners)
            .into_any_element()
    }

    /// 滚动条几何（窗口像素，f32）：(轨道左沿 x, 轨道宽, 滑块宽, 滑块相对轨道左沿偏移)。
    fn scroll_track_geom(&self) -> (f32, f32, f32, f32) {
        let b = self.tools_scroll.bounds();
        let vw = f32::from(b.size.width);
        let scrollable = f32::from(self.tools_scroll.max_offset().x);
        let off_x = f32::from(self.tools_scroll.offset().x);
        let content_w = vw + scrollable;
        let arrow = f32::from(SCROLL_ARROW_W);
        let track_w = (vw - arrow * 2.0).max(0.0);
        let frac = if content_w > 0.0 {
            (vw / content_w).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let thumb_w = (track_w * frac).max(24.0).min(track_w);
        let travel = (track_w - thumb_w).max(0.0);
        let progress = if scrollable > 0.0 {
            (-off_x / scrollable).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (f32::from(b.origin.x) + arrow, track_w, thumb_w, progress * travel)
    }
}

/// 自绘横向滚动条尺寸：1:1 对齐原型 `.hscroll` CSS 自绘实现——
/// 条带 10px、端头箭头 10px 见方、轨道铺满条带、滑块上下各留 1px、箭头步进 40px。
const SCROLL_STRIP_H: Pixels = px(10.);
const SCROLL_ARROW_W: Pixels = px(10.);
const SCROLL_THUMB_INSET: Pixels = px(1.);
const SCROLL_STEP: Pixels = px(40.);
/// 原型 `.tool-scroll` 的 padding-bottom：末行与条带之间的间隙。
const SCROLL_GAP: Pixels = px(4.);

/// 滚动条端头箭头按钮（10×10，横竖两向通用）：禁用态置灰且不可点，可点态 hover 提亮。
/// 箭头用 SVG 实心三角（`Icon::CaretLeft/Right`）而非 `◀` 字形——
/// 字形墨迹随回退字体在 6~8px 下浮动，实测 6px 只有 2px 高。
pub(crate) fn scroll_arrow(
    id: &'static str,
    icon: Icon,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    t: &theme::AppTokens,
) -> AnyElement {
    let color = if disabled { t.text_dim } else { t.text_faint };
    let base = gpui::div()
        .id(id)
        .flex_none()
        .w(SCROLL_ARROW_W)
        .h(SCROLL_STRIP_H)
        .flex()
        .items_center()
        .justify_center()
        .bg(t.panel)
        // 图标盒 10px = 箭头格宽，三角墨迹约占盒内 5×5.6px，对齐原型实测墨迹。
        .child(button::svg_icon(icon, 10., color));
    if disabled {
        base.test_support().into_any_element()
    } else {
        base.hover(|s| s.bg(t.hover))
            .cursor(CursorStyle::PointingHand)
            .on_click(on_click)
            .test_support()
            .into_any_element()
    }
}

/// 三列各自纵向排列：列宽随该列最宽的内容（标签 / 版本 / 路径），
/// 行底边由各列同一行的单元格拼成，整行仍随滚动容器横向展开。
fn tool_columns(report: &ToolReport, t: &theme::AppTokens) -> gpui::Div {
    let last = report.items.len().saturating_sub(1);
    let mut tags = gpui::div().flex().flex_col().flex_none();
    let mut versions = gpui::div().flex().flex_col().flex_none();
    let mut paths = gpui::div().flex().flex_col().flex_none();
    for (index, item) in report.items.iter().enumerate() {
        let bottom = index != last;
        tags = tags.child(tag_cell(item, bottom, t));
        versions = versions.child(version_cell(item, bottom, t));
        paths = paths.child(path_cell(item, bottom, t));
    }
    gpui::div()
        .flex()
        .items_start()
        .flex_none()
        .min_w(relative(1.))
        .child(tags)
        .child(versions)
        .child(paths)
}

/// 单元格：行高 28（含 1px 分隔线），最后一行不画线。
fn tool_cell(bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    let cell = gpui::div()
        .h(px(28.))
        .flex()
        .items_center()
        .border_color(t.border_row);
    if bottom { cell.border_b_1() } else { cell }
}

fn tag_cell(item: &ToolStatus, bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    let (chip_bg, chip_fg, mark) = if item.ok {
        (t.success_bg, t.success, strings::INSTALLED)
    } else {
        (t.error_bg, t.error, strings::NOT_INSTALLED)
    };

    tool_cell(bottom, t).pl(px(10.)).pr(px(10.)).child(
        gpui::div()
            .h(px(18.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(3.))
            .bg(chip_bg)
            .text_size(px(10.))
            .font_family(t.sans.clone())
            .text_color(chip_fg)
            .child(format!("{}{}", item.name, mark)),
    )
}

fn version_cell(item: &ToolStatus, bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    tool_cell(bottom, t).pr(px(10.)).child(
        gpui::div()
            .whitespace_nowrap()
            .text_size(px(11.))
            .font_family(t.mono.clone())
            .text_color(t.text_weak)
            .child(match &item.version {
                Some(version) => format!("v{version}"),
                None => "—".to_string(),
            }),
    )
}

fn path_cell(item: &ToolStatus, bottom: bool, t: &theme::AppTokens) -> gpui::Div {
    tool_cell(bottom, t).pr(px(10.)).child(
        gpui::div()
            .whitespace_nowrap()
            .text_size(px(11.))
            .font_family(t.mono.clone())
            .text_color(t.text_faint)
            .child(if item.ok {
                item.path.clone()
            } else {
                "-".to_string()
            }),
    )
}

fn hint(text: &str, t: &theme::AppTokens) -> gpui::Div {
    gpui::div()
        .py(px(10.))
        .text_size(px(11.))
        .font_family(t.sans.clone())
        .text_color(t.text_faint)
        .child(text.to_string())
}

/// `Button` 不满足 `test_support` 的 Element 约束，用同尺寸容器包一层供 ui-test 定位。
fn probe(id: &'static str, element: impl IntoElement) -> impl IntoElement {
    gpui::div().id(id).child(element).test_support()
}

impl gpui::Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);

        let page_view: AnyElement = match self.page {
            Page::Device => self.device_page.clone().into_any_element(),
            Page::Startup => self.startup_page.clone().into_any_element(),
            Page::Apk => self.apk_page.clone().into_any_element(),
            Page::Repo => self.repo_page.clone().into_any_element(),
        };

        let rail_view = rail::rail(
            [Page::Device, Page::Startup, Page::Apk, Page::Repo]
                .into_iter()
                .map(|page| {
                    rail::rail_item(
                        page.id(),
                        page.icon(),
                        page.label(),
                        self.page == page,
                        &t,
                        cx.listener(move |this, _, _, cx| this.switch_page(page, cx)),
                    )
                    .into_any_element()
                })
                .collect::<Vec<_>>(),
            &t,
        );

        let badges: Vec<status_bar::ToolBadge> = match &self.tools {
            LoadState::Ready(report) => report
                .items
                .iter()
                .map(|item| status_bar::ToolBadge {
                    label: item.label().into(),
                    ok: item.ok,
                })
                .collect(),
            _ => Vec::new(),
        };

        let device = self
            .device_page
            .read(cx)
            .selected_serial()
            .map(str::to_string);

        let tools_dialog = self
            .dialog
            .is_some()
            .then(|| self.render_tools_dialog(cx, &t));

        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.bg)
            .child(title_bar::title_bar(&t))
            .child(
                gpui::div()
                    .flex()
                    .flex_1()
                    .min_h(px(0.))
                    .child(rail_view)
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .overflow_hidden()
                            .child(page_view),
                    ),
            )
            .child(status_bar::status_bar(
                &t,
                &badges,
                self.rot_index,
                self.rot_phase,
                device.as_deref(),
                cx.listener(|this, _, window, cx| this.open_tools_dialog(window, cx)),
            ))
            .children(tools_dialog)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn parse_version_from_known_outputs() {
        let cases = [
            ("Android Debug Bridge version 1.0.41", Some("1.0.41")),
            (
                "java version \"21.0.10\" 2026-01-20 LTS",
                Some("21.0.10"),
            ),
            ("0.9", Some("0.9")),
            ("git version 2.53.0.windows.1", Some("2.53.0.windows.1")),
            ("", None),
        ];
        for (output, expected) in cases {
            assert_eq!(parse_version(output).as_deref(), expected, "output: {output}");
        }
    }
}
