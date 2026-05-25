use iced::Element;
use iced::Task;
use std::sync::Arc;

use crate::db::Db;
use crate::message::Message;
use crate::pages::device_page::{DeviceState, DeviceMessage, DevicePage};
use crate::pages::prop_page::{PropState, PropMessage, PropPage};
use crate::pages::disk_page::{DiskState, DiskMessage, DiskPage};
use crate::pages::runtime_page::{RuntimeState, RuntimeMessage, RuntimePage};
use crate::pages::startup_page::{StartupState, StartupMessage, StartupPage};
use crate::pages::apk_page::{ApkState, ApkPage};
use crate::pages::git_detail_page::{GitDetailState, GitDetailMessage, GitDetailPage};
use crate::pages::repo_page::{RepoState, RepoMessage, RepoPage};
use crate::pages::repo_detail_page::{RepoDetailState, RepoDetailMessage, RepoDetailPage};
use crate::pages::home_page::HomePage;

/// ViewModel trait：每个页面 State 需实现此 trait，
/// 将"状态持有 + 消息处理"绑定到页面自身。
///
/// 入参：
/// - `msg`: 页面子消息。
/// - `db`: 共享数据库访问。
///
/// 出参：
/// - `Task<Msg>`: 页面产生的异步任务；若无则返回 Task::none()。
pub trait ViewModel<Msg> {
    fn update(&mut self, msg: Msg, db: &Arc<Db>) -> Task<Msg>;
}

/// 当前激活页面枚举。
///
/// 控制主视图显示哪个页面，首页为默认值。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivePage {
    #[default]
    Home,
    Device,
    Startup,
    Prop,
    Disk,
    Runtime,
    Apk,
    Repo,
    RepoDetail,
    GitDetail,
}

/// 应用根状态：只持有页面 State 和共享资源，不处理业务逻辑。
///
/// 各页面 ViewModel 自包含状态和更新逻辑，App 仅作为路由分发器。
pub struct App {
    adb_installed: bool,
    keytool_installed: bool,
    apksigner_installed: bool,
    active_page: ActivePage,
    device_state: DeviceState,
    prop_state: PropState,
    disk_state: DiskState,
    runtime_state: RuntimeState,
    startup_state: StartupState,
    apk_state: ApkState,
    repo_state: RepoState,
    repo_detail_state: RepoDetailState,
    git_detail_state: GitDetailState,
    db: Arc<Db>,
}

impl App {
    /// 创建应用实例。
    ///
    /// 入参：
    /// - `db`: 共享数据库连接，包装为 `Arc` 以支持线程安全共享。
    ///
    /// 出参：
    /// - `Self`: 初始化完成的应用状态。
    pub fn new(db: Arc<Db>) -> Self {
        Self {
            adb_installed: crate::platform::adb_installed(),
            keytool_installed: crate::platform::keytool_installed(),
            apksigner_installed: crate::platform::apksigner_installed(),
            active_page: ActivePage::default(),
            device_state: DeviceState::default(),
            prop_state: PropState::default(),
            disk_state: DiskState::default(),
            runtime_state: RuntimeState::default(),
            startup_state: StartupState::default(),
            apk_state: ApkState::default(),
            repo_state: RepoState::default(),
            repo_detail_state: RepoDetailState::default(),
            git_detail_state: GitDetailState::default(),
            db,
        }
    }

    /// 纯路由分发器：不再包含任何业务逻辑。
    ///
    /// 路由变体：App 设置 active_page，可能附带初始子消息。
    /// 组合变体：解包子消息 → 调用对应 ViewModel.update() → .map 包装回顶层。
    /// 跨页面导航：由 message.rs 的 from_xxx 转换函数处理。
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            // ---- 路由变体：App 处理页面切换 ----
            Message::NavigateToHome => {
                self.active_page = ActivePage::Home;
                Task::none()
            }
            Message::NavigateToDevice => {
                self.active_page = ActivePage::Device;
                self.device_state
                    .update(DeviceMessage::LoadDevices, &self.db)
                    .map(Message::from_device)
            }
            Message::NavigateToStartup => {
                self.active_page = ActivePage::Startup;
                self.startup_state
                    .update(StartupMessage::LoadLaunchers, &self.db)
                    .map(Message::from_startup)
            }
            Message::NavigateToApk => {
                self.active_page = ActivePage::Apk;
                Task::none()
            }
            Message::NavigateToRepo => {
                self.active_page = ActivePage::Repo;
                self.repo_state
                    .update(RepoMessage::LoadRepos, &self.db)
                    .map(Message::from_repo)
            }
            Message::NavigateToProp(inner) => {
                self.active_page = ActivePage::Prop;
                // PropMessage::LoadProps 会使用 prop_state 已有的 device_serial
                self.prop_state
                    .update(inner, &self.db)
                    .map(Message::from_prop)
            }
            Message::NavigateToDisk(inner) => {
                self.active_page = ActivePage::Disk;
                self.disk_state
                    .update(inner, &self.db)
                    .map(Message::from_disk)
            }
            Message::NavigateToRuntime(inner) => {
                self.active_page = ActivePage::Runtime;
                self.runtime_state
                    .update(inner, &self.db)
                    .map(Message::from_runtime)
            }
            Message::NavigateToRepoDetail { id, name, path } => {
                self.active_page = ActivePage::RepoDetail;
                self.repo_detail_state
                    .update(RepoDetailMessage::Init { id, name, path }, &self.db)
                    .map(Message::from_repo_detail)
            }

            // ---- 组合变体：分发到对应 ViewModel ----
            Message::Device(inner) => {
                match inner {
                    DeviceMessage::GoToProp => {
                        if let Some(serial) = self.device_state.selected_device.as_ref().map(|d| d.serial.clone()) {
                            self.update(Message::NavigateToProp(PropMessage::Init { serial }))
                        } else {
                            Task::none()
                        }
                    }
                    DeviceMessage::GoToRuntime => {
                        if let Some(serial) = self.device_state.selected_device.as_ref().map(|d| d.serial.clone()) {
                            self.update(Message::NavigateToRuntime(RuntimeMessage::Init { serial }))
                        } else {
                            Task::none()
                        }
                    }
                    DeviceMessage::GoToDisk => {
                        if let Some(serial) = self.device_state.selected_device.as_ref().map(|d| d.serial.clone()) {
                            self.update(Message::NavigateToDisk(DiskMessage::Init { serial }))
                        } else {
                            Task::none()
                        }
                    }
                    _ => {
                        self.device_state
                            .update(inner, &self.db)
                            .map(Message::from_device)
                    }
                }
            }
            Message::Prop(inner) => {
                self.prop_state
                    .update(inner, &self.db)
                    .map(Message::from_prop)
            }
            Message::Disk(inner) => {
                self.disk_state
                    .update(inner, &self.db)
                    .map(Message::from_disk)
            }
            Message::Runtime(inner) => {
                self.runtime_state
                    .update(inner, &self.db)
                    .map(Message::from_runtime)
            }
            Message::Startup(inner) => {
                self.startup_state
                    .update(inner, &self.db)
                    .map(Message::from_startup)
            }
            Message::Apk(inner) => {
                self.apk_state
                    .update(inner, &self.db)
                    .map(Message::from_apk)
            }
            Message::Repo(inner) => {
                self.repo_state
                    .update(inner, &self.db)
                    .map(Message::from_repo)
            }
            Message::RepoDetail(inner) => match inner {
                RepoDetailMessage::OpenGitDetail { path, name } => {
                    self.active_page = ActivePage::GitDetail;
                    self.git_detail_state
                        .update(
                            GitDetailMessage::Init {
                                repo_path: self.repo_detail_state.repo_path.clone(),
                                project_path: path,
                                project_name: name,
                            },
                            &self.db,
                        )
                        .map(Message::from_git_detail)
                }
                _ => self
                    .repo_detail_state
                    .update(inner, &self.db)
                    .map(Message::from_repo_detail),
            },
            Message::GitDetail(inner) => match inner {
                GitDetailMessage::Back => {
                    self.active_page = ActivePage::RepoDetail;
                    Task::none()
                }
                _ => self
                    .git_detail_state
                    .update(inner, &self.db)
                    .map(Message::from_git_detail),
            },
        }
    }

    /// 视图渲染：各页面自带标题栏（含返回首页按钮）。
    /// App 只做 active_page match 分发。
    pub fn view(&self) -> Element<'_, Message> {
        match self.active_page {
            ActivePage::Home => HomePage::view(
                self.adb_installed,
                self.keytool_installed,
                self.apksigner_installed,
                self.repo_state.git_installed,
            ),
            ActivePage::Device => {
                DevicePage::view(&self.device_state).map(Message::from_device)
            }
            ActivePage::Prop => {
                PropPage::view(&self.prop_state).map(Message::from_prop)
            }
            ActivePage::Disk => {
                DiskPage::view(&self.disk_state).map(Message::from_disk)
            }
            ActivePage::Runtime => {
                RuntimePage::view(&self.runtime_state).map(Message::from_runtime)
            }
            ActivePage::Startup => {
                StartupPage::view(&self.startup_state).map(Message::from_startup)
            }
            ActivePage::Apk => {
                ApkPage::view(&self.apk_state).map(Message::from_apk)
            }
            ActivePage::Repo => {
                RepoPage::view(&self.repo_state).map(Message::from_repo)
            }
            ActivePage::RepoDetail => {
                RepoDetailPage::view(&self.repo_detail_state)
                    .map(Message::from_repo_detail)
            }
            ActivePage::GitDetail => {
                GitDetailPage::view(&self.git_detail_state)
                    .map(Message::from_git_detail)
            }
        }
    }

    /// 订阅：只有运行时页需要定时刷新。
    ///
    /// 入参：当前应用状态（用于判断 active_page 和读取 refresh_interval）。
    ///
    /// 出参：
    /// - 当页面为运行时页时，返回定时触发的 `Subscription`。
    /// - 其他页面返回空订阅。
    pub fn subscription(&self) -> iced::Subscription<Message> {
        match self.active_page {
            ActivePage::Runtime => {
                let interval = self.runtime_state.refresh_interval;
                iced::time::every(std::time::Duration::from_secs_f64(interval))
                    .map(|_| Message::Runtime(RuntimeMessage::RefreshTick))
            }
            _ => iced::Subscription::none(),
        }
    }
}
