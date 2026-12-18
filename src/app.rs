use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::gpui::{
    self, AnyElement, Context, Entity, IntoElement, ParentElement, Styled, Task, Window, px,
};

use crate::apk::NativeApkBackend;
use crate::db::Db;
use crate::device::NativeDeviceBackend;
use crate::launcher::NativeLauncherBackend;
use crate::pages::settings::SettingsPage;
use crate::pages::{apk::ApkPage, device::DevicePage, repo::RepoPage, startup::StartupPage};
use crate::platform;
use crate::repository::NativeRepoBackend;
use crate::resource::text::{self, ShellText};
use crate::resource::{icons::Icon, strings};
use crate::ui::state::LoadState;
pub use crate::ui::tools::{ToolReport, ToolStatus};
use crate::ui::tools::{ToolRotation, ToolsDialog};
use crate::ui::{rail, status_bar, theme, title_bar, toast};

/// 常驻页面路由。无 NavStack，页内结构全部由各页面实体自己持有。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Device,
    Startup,
    Apk,
    Repo,
    Settings,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Device => text::text(ShellText::NavDevice),
            Page::Startup => text::text(ShellText::NavStartup),
            Page::Apk => text::text(ShellText::NavApk),
            Page::Repo => text::text(ShellText::NavRepo),
            Page::Settings => text::text(ShellText::NavSettings),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Device => Icon::Phone,
            Page::Startup => Icon::Rocket,
            Page::Apk => Icon::Shield,
            Page::Repo => Icon::Git,
            Page::Settings => Icon::Setting,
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
            Page::Settings => "rail-settings",
        }
    }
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

pub struct AppShell {
    page: Page,
    tools: LoadState<ToolReport>,
    tools_generation: u64,
    missing_adb_notified: bool,
    tools_dialog: ToolsDialog,
    device_page: Entity<DevicePage>,
    startup_page: Entity<StartupPage>,
    apk_page: Entity<ApkPage>,
    repo_page: Entity<RepoPage>,
    settings_page: Entity<SettingsPage>,
    tools_task: Option<Task<()>>,
    rotation: ToolRotation,
    _rot_task: Option<Task<()>>,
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
            tools_dialog: ToolsDialog::new(cx),
            device_page: cx.new(|cx| {
                DevicePage::new(Arc::new(NativeDeviceBackend::new(db.clone())), window, cx)
            }),
            startup_page: cx.new(|cx| {
                StartupPage::new(Arc::new(NativeLauncherBackend::new(db.clone())), window, cx)
            }),
            apk_page: cx.new(|_| ApkPage::new(Arc::new(NativeApkBackend))),
            repo_page: cx
                .new(|cx| RepoPage::new(Arc::new(NativeRepoBackend::new(db.clone())), window, cx)),
            settings_page: cx.new(|_| SettingsPage),
            tools_task: None,
            rotation: ToolRotation::new(),
            _rot_task: None,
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
            this.apk_page
                .update(cx, |page, cx| page.set_device(serial, cx));
            cx.notify();
        })
        .detach();
        this.refresh_tools(false, cx);
        this._rot_task = Some(ToolRotation::start(|shell| &mut shell.rotation, cx));
        this
    }

    fn switch_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if page == self.page {
            return;
        }
        match self.page {
            Page::Device => self
                .device_page
                .update(cx, |page, cx| page.on_deactivate(cx)),
            Page::Startup => self.startup_page.update(cx, |page, _| page.on_deactivate()),
            Page::Apk => self.apk_page.update(cx, |page, _| page.on_deactivate()),
            Page::Repo => self.repo_page.update(cx, |page, _| page.on_deactivate()),
            // 设置页是静态信息，无激活/失活流程。
            Page::Settings => {}
        }
        self.page = page;
        match page {
            Page::Device => self.device_page.update(cx, |page, cx| page.on_activate(cx)),
            Page::Startup => self
                .startup_page
                .update(cx, |page, cx| page.on_activate(cx)),
            Page::Apk => self.apk_page.update(cx, |page, cx| page.on_activate(cx)),
            Page::Repo => self.repo_page.update(cx, |page, cx| page.on_activate(cx)),
            Page::Settings => {}
        }
        cx.notify();
    }

    #[cfg(feature = "ui-test")]
    pub(crate) fn device_search_state_for_test(
        &self,
        cx: &gpui_kit::gpui::App,
    ) -> (String, String, Vec<String>) {
        self.device_page.read(cx).search_state_for_test(cx)
    }

    #[cfg(feature = "ui-test")]
    pub fn show_files_loading_for_test(&mut self, cx: &mut Context<Self>) {
        self.device_page
            .update(cx, |page, cx| page.show_files_loading_for_test(cx));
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
        self.tools_dialog.open = true;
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
                let summary = report.summary();
                this.tools = LoadState::Ready(report);
                cx.notify();
                if notify {
                    toast::success(window, cx, summary);
                }
                if adb_missing && !this.missing_adb_notified {
                    this.missing_adb_notified = true;
                    toast::error(window, cx, text::text(ShellText::ErrAdbMissing));
                }
            });
        }));
    }
}

impl gpui::Render for AppShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);

        let page_view: AnyElement = match self.page {
            Page::Device => self.device_page.clone().into_any_element(),
            Page::Startup => self.startup_page.clone().into_any_element(),
            Page::Apk => self.apk_page.clone().into_any_element(),
            Page::Repo => self.repo_page.clone().into_any_element(),
            Page::Settings => self.settings_page.clone().into_any_element(),
        };

        let mut rail_items: Vec<AnyElement> = [Page::Device, Page::Startup, Page::Apk, Page::Repo]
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
            .collect::<Vec<_>>();
        // 设置项靠下对齐：弹性 spacer 把第五项推到 rail 底部，间距沿用容器 gap。
        rail_items.push(gpui::div().flex_1().into_any_element());
        rail_items.push(
            rail::rail_item(
                Page::Settings.id(),
                Page::Settings.icon(),
                Page::Settings.label(),
                self.page == Page::Settings,
                &t,
                cx.listener(|this, _, _, cx| this.switch_page(Page::Settings, cx)),
            )
            .into_any_element(),
        );

        let rail_view = rail::rail(rail_items, &t);

        let badges = self
            .tools
            .ready()
            .map(ToolReport::badges)
            .unwrap_or_default();

        let (device_label, device_connected) = self.device_page.read(cx).status_bar_state();
        // 设备选择 / WiFi 弹窗：设备页激活时由页面自己叠加渲染，
        // 其他页面由外壳代渲染，保证任何页面都能从状态栏打开。
        let device_dialogs = if matches!(self.page, Page::Device) {
            Vec::new()
        } else {
            self.device_page
                .update(cx, |page, cx| page.dialogs(&t, cx))
        };

        let refresh = cx.listener(|shell, _, _, cx| shell.refresh_tools(true, cx));
        let tools_dialog = self.tools_dialog.render(
            &self.tools,
            &t,
            cx,
            |shell| &mut shell.tools_dialog,
            refresh,
        );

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
                self.rotation.index,
                self.rotation.phase,
                status_bar::DeviceStatus {
                    label: device_label,
                    connected: device_connected,
                },
                cx.listener(|this, _, window, cx| this.tools_dialog.open(window, cx)),
                cx.listener(|this, _, window, cx| {
                    this.device_page
                        .update(cx, |page, cx| page.open_dialog(window, cx));
                }),
            ))
            .children(device_dialogs)
            .children(tools_dialog)
    }
}

#[cfg(test)]
mod tests {
    use super::{Page, ToolStatus, parse_version};

    #[test]
    fn parse_version_from_known_outputs() {
        let cases = [
            ("Android Debug Bridge version 1.0.41", Some("1.0.41")),
            ("java version \"21.0.10\" 2026-01-20 LTS", Some("21.0.10")),
            ("0.9", Some("0.9")),
            ("git version 2.53.0.windows.1", Some("2.53.0.windows.1")),
            ("", None),
        ];
        for (output, expected) in cases {
            assert_eq!(
                parse_version(output).as_deref(),
                expected,
                "output: {output}"
            );
        }
    }

    /// 外壳文案必须走文字资源：rail 导航项与状态栏工具轮播的渲染结果。
    #[test]
    fn shell_labels_come_from_text_resources() {
        assert_eq!(
            [Page::Device, Page::Startup, Page::Apk, Page::Repo, Page::Settings]
                .map(Page::label),
            ["设备", "启动", "APK", "仓库", "设置"]
        );

        let status = |version: Option<&str>| {
            ToolStatus {
                name: "adb",
                ok: version.is_some(),
                path: String::new(),
                version: version.map(str::to_string),
            }
            .label()
        };
        assert_eq!(status(Some("1.0.41")), "adb 1.0.41");
        assert_eq!(status(None), "adb -");
    }
}
