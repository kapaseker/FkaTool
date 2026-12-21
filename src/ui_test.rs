//! `cargo run --features ui-test -- --ui-test <场景>`：在真实窗口里注入合成点击。
//!
//! 事件经 `Window::dispatch_event` 直接进入 GPUI 事件循环，等价于用户点击，
//! 但不经过系统输入队列，真实光标不会移动。目标元素渲染时需包一层
//! `.test_support()` 才会被注册，步骤按 ElementId 查找并以元素中心为点击位置。
//!
//! 注意：程序是 windows 子系统，stderr 通常不可见，步骤日志同时写入
//! 系统临时目录下的 `fka-tool-ui-test.log`。

// 未启用特性时脚本数据不会被读取，属预期。
#![cfg_attr(not(feature = "ui-test"), allow(dead_code, unused_imports))]

use std::time::Duration;

use gpui_kit::gpui::{Context, Task, Window, point, px};

use crate::app::AppShell;

/// 单个注入步骤。
enum Step {
    /// 等待若干毫秒，给上一帧渲染和异步任务留出时间。
    Wait(u64),
    /// 点击目标元素中心。
    Click(&'static str),
    /// 选择 FKA_TEST_DEVICE 指定的设备，未指定时选择第一台在线设备。
    SelectDevice,
    /// 进程内合成双击，不移动真实光标。
    DoubleClick(&'static str),
    Press(&'static str),
    /// 按住目标不松开，供真实窗口截图检查按下态。
    MouseDown(&'static str),
    /// 悬停到目标元素中心，触发 hover 态。
    Hover(&'static str),
    /// 从目标元素中心按下，按 (dx, dy) 窗口像素拖拽后松开（8 步插值）。
    DragBy(&'static str, f32, f32),
    /// 向当前焦点输入文本。
    Type(&'static str),
    /// 将当前在线设备的序列号输入已聚焦的搜索框。
    SearchDevice,
    /// 检查搜索输入、过滤条件和真实窗口中注册的在线设备行。
    CheckDeviceSearch(&'static str),
    /// ui-test 专用：绕过文件对话框，直接让 APK 页读取指定路径。
    OpenApk(&'static str),
    /// ui-test 专用：往 APK 页注入清单与授予状态展示数据（不读真实 APK）。
    LoadApkFixture,
    /// 固定文件页加载态，便于截图复核居中圆环。
    LoadFilesLoadingFixture,
    /// ui-test 专用：直接进入仓库详情壳（名称, 路径）。
    OpenRepo(&'static str, &'static str),
    /// ui-test 专用：直接打开工具可用性弹窗。
    OpenTools,
}

/// 一条验证脚本。
pub struct Scenario {
    pub name: &'static str,
    steps: &'static [Step],
    /// 最后一帧保持窗口的时间，留给截图。
    hold: Duration,
}

/// 冒烟脚本：依次点击 4 个 rail 入口，验证注入链路与页面切换。
const SMOKE: Scenario = Scenario {
    name: "smoke",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-startup"),
        Step::Wait(250),
        Step::Click("rail-apk"),
        Step::Wait(250),
        Step::Click("rail-repo"),
        Step::Wait(250),
        Step::Click("rail-device"),
    ],
    hold: Duration::from_secs(3),
};

const SCENARIOS: &[&Scenario] = &[
    &SMOKE,
    &PRESS_PRIMARY,
    &PRESS_NEUTRAL,
    &PRESS_SECONDARY,
    &STARTUP,
    &INPUT_CLEAR,
    &STARTUP_TOASTS,
    &STARTUP_FULL,
    &APK,
    &APK_ERROR,
    &APK_MANIFEST,
    &APK_SCROLL,
    &TOOLS,
    &TOOLS_HOVER,
    &TOOLS_DRAG,
    &TOOLS_REFRESH,
    &STARTUP_HOVER,
    &TITLEBAR_HOVER_MIN,
    &TITLEBAR_HOVER_MAX,
    &REPO,
    &REPO_DIALOG,
    &REPO_DETAIL,
    &REPO_DETAIL_GIT,
    &DEVICE,
    &DEVICE_PERF,
    &DEVICE_WIFI,
    &DEVICE_SEARCH_CLEAR,
    &DEVICE_FILES,
    &DEVICE_FILES_ERROR,
    &DEVICE_FILES_LOADING,
    &SETTINGS,
];

const PRESS_PRIMARY: Scenario = Scenario {
    name: "press-primary",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-startup"),
        Step::Wait(300),
        Step::MouseDown("startup-add"),
    ],
    hold: Duration::from_secs(30),
};

const PRESS_NEUTRAL: Scenario = Scenario {
    name: "press-neutral",
    steps: &[Step::Wait(800), Step::MouseDown("rail-device")],
    hold: Duration::from_secs(30),
};

const PRESS_SECONDARY: Scenario = Scenario {
    name: "press-secondary",
    steps: &[
        Step::Wait(800),
        Step::OpenTools,
        Step::Wait(300),
        Step::MouseDown("tools-refresh"),
    ],
    hold: Duration::from_secs(30),
};

/// 设备页脚本：切到设备页，再从状态栏打开设备选择弹窗，截图核对空态/弹窗列表/Tab 条。
const DEVICE: Scenario = Scenario {
    name: "device",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-device"),
        Step::Wait(2000),
        Step::Click("status-device"),
        Step::Wait(2000),
    ],
    hold: Duration::from_secs(6),
};

const DEVICE_FILES: Scenario = Scenario {
    name: "device-files",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-device"),
        Step::Wait(1500),
        Step::Click("status-device"),
        Step::Wait(800),
        Step::SelectDevice,
        Step::Wait(300),
        Step::Click("device-confirm"),
        Step::Wait(500),
        Step::Click("tab-files"),
        Step::Wait(2000),
        Step::DoubleClick("files-entry-sdcard"),
        Step::Wait(2000),
        Step::Click("files-sort-size"),
        Step::Click("tab-refresh-files"),
        Step::Wait(2000),
    ],
    hold: Duration::from_secs(10),
};

const DEVICE_FILES_LOADING: Scenario = Scenario {
    name: "device-files-loading",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-device"),
        Step::Wait(1500),
        Step::Click("status-device"),
        Step::Wait(800),
        Step::SelectDevice,
        Step::Wait(300),
        Step::Click("device-confirm"),
        Step::Wait(500),
        Step::Click("tab-files"),
        Step::Wait(2000),
        Step::LoadFilesLoadingFixture,
        Step::Wait(300),
    ],
    hold: Duration::from_secs(10),
};

const DEVICE_FILES_ERROR: Scenario = Scenario {
    name: "device-files-error",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-device"),
        Step::Wait(1500),
        Step::Click("status-device"),
        Step::Wait(800),
        Step::SelectDevice,
        Step::Wait(300),
        Step::Click("device-confirm"),
        Step::Wait(500),
        Step::Click("tab-files"),
        Step::Wait(2000),
        Step::Click("files-path"),
        Step::Press("ctrl-a"),
        Step::Type("/fka-directory-does-not-exist"),
        Step::Press("enter"),
        Step::Wait(1000),
    ],
    hold: Duration::from_secs(10),
};

/// 设备页性能 Tab：进入进程列表，截图核对表头排序图标与文字的垂直对齐。
const DEVICE_PERF: Scenario = Scenario {
    name: "device-perf",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-device"),
        Step::Wait(1500),
        Step::Click("status-device"),
        Step::Wait(800),
        Step::SelectDevice,
        Step::Wait(300),
        Step::Click("device-confirm"),
        Step::Wait(1000),
        Step::Click("tab-perf"),
        Step::Wait(3000),
    ],
    hold: Duration::from_secs(12),
};

/// 设备选择弹窗内的 WiFi ADB 弹窗：状态栏打开设备弹窗，再叠加 WiFi 弹窗，截图核对文案。
const DEVICE_WIFI: Scenario = Scenario {
    name: "device-wifi",
    steps: &[
        Step::Wait(800),
        Step::Click("status-device"),
        Step::Wait(1200),
        Step::Click("device-wifi"),
        Step::Wait(500),
    ],
    hold: Duration::from_secs(6),
};

const DEVICE_SEARCH_CLEAR: Scenario = Scenario {
    name: "device-search-clear",
    steps: &[
        Step::Wait(1000),
        Step::Click("status-device"),
        Step::Wait(2000),
        Step::CheckDeviceSearch("before"),
        Step::Click("device-search"),
        Step::SearchDevice,
        Step::Wait(500),
        Step::CheckDeviceSearch("filtered"),
        Step::Click("input-clear"),
        Step::Wait(500),
        Step::CheckDeviceSearch("cleared"),
    ],
    hold: Duration::from_secs(8),
};

/// APK 页脚本：切到 APK 页停留（选择文件对话框无法脚本化），留出截图时间。
const APK: Scenario = Scenario {
    name: "apk",
    steps: &[Step::Wait(800), Step::Click("rail-apk"), Step::Wait(400)],
    hold: Duration::from_secs(6),
};

/// APK 页组件与权限面板：注入展示数据，人工核对表格排版。
const APK_MANIFEST: Scenario = Scenario {
    name: "apk-manifest",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-apk"),
        Step::Wait(300),
        Step::LoadApkFixture,
        Step::Wait(500),
    ],
    hold: Duration::from_secs(8),
};

/// APK 页竖向滚动条：拖滑块 200px，内容随之上移、滑块跟随；截图核对条带位置与内容位移。
const APK_SCROLL: Scenario = Scenario {
    name: "apk-scroll",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-apk"),
        Step::Wait(300),
        Step::LoadApkFixture,
        Step::Wait(500),
        Step::DragBy("apk-scroll-thumb", 0.0, 200.0),
        Step::Wait(600),
    ],
    hold: Duration::from_secs(8),
};

/// 工具可用性弹窗：等探测完成后打开，留出截图时间。
const TOOLS: Scenario = Scenario {
    name: "tools",
    steps: &[Step::Wait(900), Step::OpenTools],
    hold: Duration::from_secs(9),
};

/// 工具弹窗 hover 态：悬停「刷新」按钮。
const TOOLS_HOVER: Scenario = Scenario {
    name: "tools-hover",
    steps: &[
        Step::Wait(900),
        Step::OpenTools,
        Step::Wait(400),
        Step::Hover("tools-refresh"),
        Step::Wait(300),
    ],
    hold: Duration::from_secs(9),
};

/// 滚动条拖拽回归：斜向拖出 10px 条带并在上方松开（验证按下才拖、拖出仍跟手、
/// 条带外松手清状态），再纯 hover 右箭头（验证 hover 不再触发滚动）。
/// 截图点：shot1 初始、shot2 拖后（内容应右移 150px）、shot3 hover 后（须与 shot2 一致）。
const TOOLS_DRAG: Scenario = Scenario {
    name: "tools-drag",
    steps: &[
        Step::Wait(900),
        Step::OpenTools,
        Step::Wait(1200),
        Step::DragBy("tools-thumb", 150.0, -260.0),
        Step::Wait(800),
        Step::Hover("tools-scroll-right"),
        Step::Wait(800),
    ],
    hold: Duration::from_secs(12),
};

/// 工具弹窗刷新流程：点「刷新」，验证弹窗不关且完成后弹 toast。
const TOOLS_REFRESH: Scenario = Scenario {
    name: "tools-refresh",
    steps: &[
        Step::Wait(900),
        Step::OpenTools,
        Step::Wait(400),
        Step::Click("tools-refresh"),
        Step::Wait(400),
    ],
    hold: Duration::from_secs(9),
};

/// 标题栏 hover 对照：分别停在缩小/放大按钮上，截图比较反馈是否一致。
const TITLEBAR_HOVER_MIN: Scenario = Scenario {
    name: "titlebar-hover-min",
    steps: &[Step::Wait(900), Step::Hover("win-min"), Step::Wait(300)],
    hold: Duration::from_secs(9),
};

const TITLEBAR_HOVER_MAX: Scenario = Scenario {
    name: "titlebar-hover-max",
    steps: &[
        Step::Wait(900),
        Step::Click("win-max"),
        Step::Wait(600),
        Step::Hover("win-max"),
        Step::Wait(300),
    ],
    hold: Duration::from_secs(9),
};

/// 对照验证：弹窗外 Button 的 hover 态（主按钮底色变亮）。
const STARTUP_HOVER: Scenario = Scenario {
    name: "startup-hover",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-startup"),
        Step::Wait(400),
        Step::Hover("startup-add"),
        Step::Wait(300),
    ],
    hold: Duration::from_secs(6),
};

/// 启动页完整脚本：新增启动器 → 开启编辑模式 → 删除确认，结束即清理数据。
const STARTUP_FULL: Scenario = Scenario {
    name: "startup-full",
    steps: &[
        Step::Wait(900),
        Step::Click("rail-startup"),
        Step::Wait(300),
        Step::Click("startup-add"),
        Step::Wait(300),
        Step::Click("launcher-name"),
        Step::Type("记事本"),
        Step::Wait(100),
        Step::Click("launcher-path"),
        Step::Type("C:\\Windows\\System32\\notepad.exe"),
        Step::Wait(100),
        Step::Click("launcher-save"),
        Step::Wait(600),
        Step::Click("startup-edit-toggle"),
        Step::Wait(300),
        Step::Click("launcher-edit-0"),
        Step::Wait(400),
        Step::Click("launcher-cancel"),
        Step::Wait(200),
        Step::Click("launcher-delete-0"),
        Step::Wait(300),
        Step::Click("launcher-confirm"),
        Step::Wait(600),
    ],
    hold: Duration::from_secs(3),
};

/// 启动页 toast 脚本：空保存错误 toast → 新增成功 toast → 启动信息 toast → 删除清理。
/// toast 存续 5s，配合外部定时抓图核对三种状态色（design-spec §4）。
const STARTUP_TOASTS: Scenario = Scenario {
    name: "startup-toasts",
    steps: &[
        Step::Wait(900),
        Step::Click("rail-startup"),
        Step::Wait(300),
        Step::Click("startup-add"),
        Step::Wait(300),
        Step::Click("launcher-save"),
        Step::Wait(1500),
        Step::Click("launcher-cancel"),
        Step::Wait(200),
        Step::Click("startup-add"),
        Step::Wait(200),
        Step::Click("launcher-name"),
        Step::Type("记事本"),
        Step::Wait(100),
        Step::Click("launcher-path"),
        Step::Type("C:\\Windows\\System32\\notepad.exe"),
        Step::Wait(100),
        Step::Click("launcher-save"),
        Step::Wait(1200),
        Step::Click("launcher-launch-0"),
        Step::Wait(1200),
        Step::Click("startup-edit-toggle"),
        Step::Wait(300),
        Step::Click("launcher-delete-0"),
        Step::Wait(300),
        Step::Click("launcher-confirm"),
        Step::Wait(600),
    ],
    hold: Duration::from_secs(3),
};

/// 启动页脚本：切页 → 开添加弹窗 → 取消。
const STARTUP: Scenario = Scenario {
    name: "startup",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-startup"),
        Step::Wait(300),
        Step::Click("startup-add"),
        Step::Wait(400),
        Step::Click("launcher-cancel"),
        Step::Wait(200),
        Step::Click("rail-device"),
    ],
    hold: Duration::from_secs(3),
};

/// 输入框清除按钮：启动弹窗名称框输入非空文字后长时间停留，截图核对尾部清除图标可见且不与文字重叠。
/// 名称框未订阅 InputEvent::Change，正好验证真实渲染下的自动重绘路径。
const INPUT_CLEAR: Scenario = Scenario {
    name: "input-clear",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-startup"),
        Step::Wait(300),
        Step::Click("startup-add"),
        Step::Wait(300),
        Step::Click("launcher-name"),
        Step::Type("记事本"),
        Step::Wait(300),
    ],
    hold: Duration::from_secs(8),
};

/// APK 页错误态脚本：读取不存在的路径，验证异步链路与错误面板。
const APK_ERROR: Scenario = Scenario {
    name: "apk-error",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-apk"),
        Step::Wait(300),
        Step::OpenApk("E:\\FkaSamples\\demo-app-release.apk"),
        Step::Wait(1200),
    ],
    hold: Duration::from_secs(6),
};

/// 仓库页脚本：切到仓库页停留（列表为空态），留出截图时间。
const REPO: Scenario = Scenario {
    name: "repo",
    steps: &[Step::Wait(800), Step::Click("rail-repo"), Step::Wait(400)],
    hold: Duration::from_secs(6),
};

/// 仓库页脚本：打开「添加仓库」弹窗，验证弹窗布局与字段。
const REPO_DIALOG: Scenario = Scenario {
    name: "repo-dialog",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-repo"),
        Step::Wait(300),
        Step::Click("repo-add"),
        Step::Wait(400),
    ],
    hold: Duration::from_secs(6),
};

/// 仓库详情壳脚本：验证进入详情不 panic（无 Manifest 空态），留出截图时间。
const REPO_DETAIL: Scenario = Scenario {
    name: "repo-detail",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-repo"),
        Step::Wait(300),
        Step::OpenRepo("AOSP-frameworks", "E:\\aosp\\frameworks\\base"),
        Step::Wait(500),
    ],
    hold: Duration::from_secs(6),
};

/// 仓库详情完整脚本：`.scratch` 下的 demo fixture（3 个项目），点第 2 行看右栏 git status。
const REPO_DETAIL_GIT: Scenario = Scenario {
    name: "repo-detail-git",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-repo"),
        Step::Wait(300),
        Step::OpenRepo(
            "demo-repo",
            "C:\\Users\\PC\\.cache\\fka-resource-notes\\fixtures\\demo-repo",
        ),
        Step::Wait(1500),
        Step::Click("project-1"),
        Step::Wait(800),
    ],
    hold: Duration::from_secs(6),
};

/// 设置页脚本：点 rail 底部「设置」，核对「关于软件」面板与靠下对齐的视觉。
const SETTINGS: Scenario = Scenario {
    name: "settings",
    steps: &[
        Step::Wait(800),
        Step::Click("rail-settings"),
        Step::Wait(400),
    ],
    hold: Duration::from_secs(6),
};

/// 解析 `--ui-test <name>`，未给出时返回 None。
pub fn scenario_from_args() -> Option<&'static Scenario> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg != "--ui-test" {
            continue;
        }
        if !cfg!(feature = "ui-test") {
            eprintln!(
                "--ui-test 需要启用 ui-test 特性：cargo run --features ui-test -- --ui-test <场景>"
            );
            std::process::exit(2);
        }
        let name = args.next().unwrap_or_default();
        return Some(
            SCENARIOS
                .iter()
                .copied()
                .find(|scenario| scenario.name == name)
                .unwrap_or_else(|| {
                    let names: Vec<_> = SCENARIOS.iter().map(|scenario| scenario.name).collect();
                    eprintln!("未知场景 {name:?}，可用：{names:?}");
                    std::process::exit(2);
                }),
        );
    }
    None
}

/// 启动脚本；返回的 Task 必须持有，丢弃即取消。
///
/// 未启用 `ui-test` 特性时 `scenario_from_args` 已提前退出，这里返回 None。
pub fn run(
    scenario: &'static Scenario,
    window: &Window,
    cx: &mut Context<AppShell>,
) -> Option<Task<()>> {
    if cfg!(not(feature = "ui-test")) {
        let _ = (scenario, window, cx);
        return None;
    }

    #[cfg(feature = "ui-test")]
    {
        use gpui_kit::test::TestWindowExt;

        // 必须在窗口上下文里更新：在 AppShell 自身的 update 中渲染会重入实体借用。
        Some(cx.spawn_in(window, async move |this, cx| {
            for (index, step) in scenario.steps.iter().enumerate() {
                match step {
                    Step::Wait(ms) => {
                        cx.background_executor()
                            .timer(Duration::from_millis(*ms))
                            .await;
                    }
                    Step::OpenApk(path) => {
                        log(&format!(
                            "{}/{} open apk {path}",
                            index + 1,
                            scenario.steps.len()
                        ));
                        let _ = this.update(cx, |shell, cx| {
                            shell.open_apk_path(path.to_string(), cx);
                        });
                    }
                    Step::LoadFilesLoadingFixture => {
                        let _ = this.update(cx, |shell, cx| shell.show_files_loading_for_test(cx));
                    }
                    Step::LoadApkFixture => {
                        log(&format!(
                            "{}/{} load apk fixture",
                            index + 1,
                            scenario.steps.len()
                        ));
                        let _ = this.update(cx, |shell, cx| {
                            shell.open_apk_fixture(cx);
                        });
                    }
                    Step::OpenRepo(name, path) => {
                        log(&format!(
                            "{}/{} open repo {name}",
                            index + 1,
                            scenario.steps.len()
                        ));
                        let _ = this.update(cx, |shell, cx| {
                            shell.open_repo_detail(name.to_string(), path.to_string(), cx);
                        });
                    }
                    Step::OpenTools => {
                        log(&format!(
                            "{}/{} open tools dialog",
                            index + 1,
                            scenario.steps.len()
                        ));
                        let _ = this.update(cx, |shell, cx| {
                            shell.open_tools_for_test(cx);
                        });
                    }
                    Step::Click(id) => {
                        let label = format!("{}/{} click {id}", index + 1, scenario.steps.len());
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            if window.try_find(*id).is_none() {
                                log(&format!("{label}：元素未注册，跳过"));
                                return;
                            }
                            log(&label);
                            window.click(*id, cx);
                        });
                    }
                    Step::SelectDevice => {
                        let _ = cx.update(|window, _| window.activate_window());
                        let serial = cx
                            .background_executor()
                            .spawn(async {
                                std::env::var("FKA_TEST_DEVICE").ok().or_else(|| {
                                    crate::platform::list_adb_devices()
                                        .ok()?
                                        .into_iter()
                                        .find(|device| {
                                            device.state == crate::device::DeviceState::Online
                                        })
                                        .map(|device| device.serial)
                                })
                            })
                            .await;
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            if let Some(serial) = serial {
                                let id =
                                    gpui_kit::gpui::SharedString::from(format!("device-{serial}"));
                                if window.try_find(id.clone()).is_some() {
                                    log(&format!("select device {serial}"));
                                    window.click(id, cx);
                                } else {
                                    log("select device: element missing");
                                }
                            } else {
                                log("select device: no online device");
                            }
                        });
                    }
                    Step::DoubleClick(id) => {
                        use gpui_kit::gpui::{
                            InputEvent, MouseButton, MouseDownEvent, MouseUpEvent,
                        };
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            let Some(element) = window.try_find(*id) else {
                                log(&format!("double click {id}: element missing"));
                                return;
                            };
                            let position = element.bounds().center();
                            log(&format!("double click {id}"));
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
                        });
                    }
                    Step::Press(key) => {
                        let _ = cx.update(|window, cx| {
                            window.press(key, cx);
                        });
                    }
                    Step::MouseDown(id) => {
                        use gpui_kit::gpui::{InputEvent, MouseButton, MouseDownEvent};
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            window.hover(*id, cx);
                            let position = window.find(*id).bounds().center();
                            window.dispatch_event(MouseDownEvent {
                                position, button: MouseButton::Left, ..Default::default()
                            }.to_platform_input(), cx);
                            window.render_frame(cx);
                            log(&format!("mouse down {id}"));
                        });
                    }
                    Step::Hover(id) => {
                        let label = format!("{}/{} hover {id}", index + 1, scenario.steps.len());
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            if window.try_find(*id).is_none() {
                                log(&format!("{label}：元素未注册，跳过"));
                                return;
                            }
                            log(&label);
                            window.hover(*id, cx);
                            // hover 态在下一帧才参与样式解析，补一帧才能落进截图。
                            window.render_frame(cx);
                        });
                    }
                    Step::DragBy(id, dx, dy) => {
                        let label = format!(
                            "{}/{} drag {id} ({dx},{dy})",
                            index + 1,
                            scenario.steps.len()
                        );
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            let Some(snap) = window.try_find(*id) else {
                                log(&format!("{label}：元素未注册，跳过"));
                                return;
                            };
                            let b = snap.bounds();
                            let center = point(
                                b.origin.x + b.size.width / 2.0,
                                b.origin.y + b.size.height / 2.0,
                            );
                            let to = point(center.x + px(*dx), center.y + px(*dy));
                            log(&label);
                            window.drag(center, to, cx);
                            window.render_frame(cx);
                        });
                    }
                    Step::Type(text) => {
                        let label = format!("{}/{} type {text}", index + 1, scenario.steps.len());
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            log(&label);
                            window.input(text, cx);
                        });
                    }
                    Step::SearchDevice => {
                        let mut serial = None;
                        let _ = this.update(cx, |shell, cx| {
                            let (_, _, online) = shell.device_search_state_for_test(cx);
                            serial = online
                                .iter()
                                .find(|serial| serial.contains(':'))
                                .or_else(|| online.first())
                                .cloned();
                        });
                        let _ = cx.update(|window, cx| {
                            if let Some(serial) = serial {
                                log(&format!("search device {serial}"));
                                window.input(&serial, cx);
                            } else {
                                log("search device FAILED: no online devices");
                            }
                        });
                    }
                    Step::CheckDeviceSearch(phase) => {
                        let mut state = None;
                        let _ = this.update(cx, |shell, cx| {
                            state = Some(shell.device_search_state_for_test(cx));
                        });
                        let _ = cx.update(|window, cx| {
                            window.render_frame(cx);
                            let (input, query, online) = state.unwrap();
                            let visible: Vec<_> = online
                                .iter()
                                .filter(|serial| {
                                    window.try_find(gpui_kit::gpui::SharedString::from(
                                        format!("device-{serial}")
                                    )).is_some()
                                })
                                .collect();
                            let valid = !online.is_empty()
                                && input == query
                                && (phase != &"cleared"
                                    || (input.is_empty() && visible.len() == online.len()));
                            log(&format!(
                                "device-search {phase}: input={input:?} query={query:?} online={} visible={visible:?} {}",
                                online.len(), if valid { "PASS" } else { "FAILED" }
                            ));
                        });
                    }
                }
            }
            log(&format!(
                "{} 完成，{}s 后退出",
                scenario.name,
                scenario.hold.as_secs()
            ));
            cx.background_executor().timer(scenario.hold).await;
            let _ = cx.update(|_, cx| cx.quit());
        }))
    }

    #[cfg(not(feature = "ui-test"))]
    None
}

/// windows 子系统下 stderr 不可见，同时写临时文件备查。
fn log(line: &str) {
    eprintln!("[ui-test] {line}");
    let path = std::env::temp_dir().join("fka-tool-ui-test.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        use std::io::Write;
        let _ = writeln!(file, "[ui-test] {line}");
    }
}
