use crate::pages::device_page::DeviceMessage;
use crate::pages::prop_page::PropMessage;
use crate::pages::disk_page::DiskMessage;
use crate::pages::runtime_page::RuntimeMessage;
use crate::pages::startup_page::StartupMessage;
use crate::pages::apk_page::ApkMessage;
use crate::pages::git_detail_page::GitDetailMessage;
use crate::pages::repo_page::RepoMessage;
use crate::pages::repo_detail_page::RepoDetailMessage;

/// 顶层消息枚举。
///
/// 结构分为两类变体：
/// 1. 路由变体：处理页面切换，App 自己消费。
/// 2. 组合变体：包裹各页面的子消息，App 只做分发到对应 ViewModel。
///
/// 导航到需要初始化数据的页面时，路由变体携带初始子消息，
/// 这样 App 不需要知道页面内部的初始化逻辑。
#[derive(Debug, Clone)]
pub enum Message {
    // ---- 路由变体：App 自己处理页面切换 ----
    NavigateToHome,
    NavigateToDevice,
    NavigateToStartup,
    NavigateToApk,
    NavigateToRepo,
    NavigateToProp(PropMessage),
    NavigateToDisk(DiskMessage),
    NavigateToRuntime(RuntimeMessage),
    NavigateToRepoDetail { id: i64, name: String, path: String },

    // ---- 组合变体：分发到对应页面的 ViewModel ----
    Device(DeviceMessage),
    Prop(PropMessage),
    Disk(DiskMessage),
    Runtime(RuntimeMessage),
    Startup(StartupMessage),
    Apk(ApkMessage),
    Repo(RepoMessage),
    RepoDetail(RepoDetailMessage),
    GitDetail(GitDetailMessage),
}

impl Message {
    pub fn from_apk(msg: ApkMessage) -> Self {
        match msg {
            ApkMessage::GoToHome => Self::NavigateToHome,
            _ => Self::Apk(msg),
        }
    }

    pub fn from_startup(msg: StartupMessage) -> Self {
        match msg {
            StartupMessage::GoToHome => Self::NavigateToHome,
            _ => Self::Startup(msg),
        }
    }

    pub fn from_runtime(msg: RuntimeMessage) -> Self {
        match msg {
            RuntimeMessage::GoToHome => Self::NavigateToHome,
            RuntimeMessage::GoToDevice => Self::NavigateToDevice,
            _ => Self::Runtime(msg),
        }
    }

    pub fn from_device(msg: DeviceMessage) -> Self {
        match msg {
            DeviceMessage::GoToHome => Self::NavigateToHome,
            _ => Self::Device(msg),
        }
    }

    pub fn from_prop(msg: PropMessage) -> Self {
        match msg {
            PropMessage::GoToDevice => Self::NavigateToDevice,
            _ => Self::Prop(msg),
        }
    }

    pub fn from_disk(msg: DiskMessage) -> Self {
        match msg {
            DiskMessage::GoToDevice => Self::NavigateToDevice,
            _ => Self::Disk(msg),
        }
    }

    pub fn from_repo(msg: RepoMessage) -> Self {
        match msg {
            RepoMessage::GoToHome => Self::NavigateToHome,
            RepoMessage::GoToDetail { id, name, path } => Self::NavigateToRepoDetail { id, name, path },
            _ => Self::Repo(msg),
        }
    }

    pub fn from_repo_detail(msg: RepoDetailMessage) -> Self {
        match msg {
            RepoDetailMessage::GoToHome => Self::NavigateToHome,
            RepoDetailMessage::Back => Self::NavigateToRepo,
            _ => Self::RepoDetail(msg),
        }
    }

    pub fn from_git_detail(msg: GitDetailMessage) -> Self {
        match msg {
            GitDetailMessage::GoToHome => Self::NavigateToHome,
            _ => Self::GitDetail(msg),
        }
    }
}
