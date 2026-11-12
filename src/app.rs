use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::base::DialogChangeReason;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Entity, FocusHandle, IntoElement, ParentElement,
    Styled, Task, Window, px,
};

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
    let path = match platform::new_command("cmd")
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
    };
    ToolStatus {
        name: tool,
        ok: !path.is_empty(),
        path,
    }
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
            _ui_test_task,
            _db: db,
        };
        this.device_page.update(cx, |page, cx| page.on_activate(cx));
        this.refresh_tools(cx);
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

    /// ui-test 专用：直接进入仓库详情壳。
    #[cfg(feature = "ui-test")]
    pub fn open_repo_detail(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        self.repo_page
            .update(cx, |page, cx| page.open_detail(name, path, cx));
    }

    /// 探测工具链；generation 保证只接受最新一次结果。
    fn refresh_tools(&mut self, cx: &mut Context<Self>) {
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
                this.tools = LoadState::Ready(report);
                cx.notify();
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
                        cx.notify();
                    });
                }
            };
        let refresh = cx.listener(|this, _, window, cx| {
            toast::success(window, cx, strings::TOOLS_REFRESHED);
            this.refresh_tools(cx);
        });

        let close = Self::close_tools_listener(cx);
        let footer = gpui::div()
            .flex()
            .gap(px(8.))
            .child(button::secondary(
                "tools-close",
                strings::CLOSE,
                t,
                Self::close_tools_listener(cx),
            ))
            .child(button::primary(
                "tools-refresh",
                strings::REFRESH,
                t,
                refresh,
            ));

        dialog::modal(
            cx,
            strings::TOOLS_TITLE,
            self.tools_body(t),
            footer,
            t,
            self.dialog_focus.clone(),
            close,
            on_open_change,
        )
        .into_any_element()
    }

    fn tools_body(&self, t: &theme::AppTokens) -> gpui::Div {
        let mut body = gpui::div().flex().flex_col();
        match &self.tools {
            LoadState::Ready(report) => {
                for item in &report.items {
                    body = body.child(tool_row(item, t));
                }
            }
            LoadState::Loading | LoadState::Idle => {
                body = body.child(hint(strings::TOOLS_LOADING, t));
            }
            LoadState::Failed(message) => {
                body = body.child(hint(message, t));
            }
        }
        body
    }
}

fn tool_row(item: &ToolStatus, t: &theme::AppTokens) -> gpui::Div {
    gpui::div()
        .flex()
        .items_center()
        .gap(px(10.))
        .py(px(6.))
        .child(
            gpui::div()
                .w(px(84.))
                .text_size(px(12.))
                .font_family(t.mono.clone())
                .text_color(t.text)
                .child(item.name.to_string()),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(10.))
                .font_family(t.mono.clone())
                .text_color(if item.ok { t.text_faint } else { t.text_dim })
                .text_ellipsis()
                .child(if item.ok {
                    item.path.clone()
                } else {
                    strings::TOOL_PATH_NOT_FOUND.to_string()
                }),
        )
        .child(
            gpui::div()
                .text_size(px(11.))
                .font_family(t.sans.clone())
                .text_color(if item.ok { t.success } else { t.error })
                .child(if item.ok {
                    strings::INSTALLED
                } else {
                    strings::NOT_INSTALLED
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

        let adb_ok = match &self.tools {
            LoadState::Ready(report) => Some(report.adb_ok()),
            _ => None,
        };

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
                adb_ok,
                cx.listener(|this, _, window, cx| this.open_tools_dialog(window, cx)),
            ))
            .children(tools_dialog)
    }
}
