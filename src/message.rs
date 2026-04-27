#[derive(Debug, Clone)]
/// 应用消息枚举，定义所有页面交互与异步任务回调事件。
pub enum Message {
    NavigateToDevice,
    NavigateToStartup,
    NavigateToHome,
    DeviceLoadDevices,
    DevicesLoaded(Result<Vec<crate::platform::DeviceInfo>, String>),
    DeviceSelected(crate::platform::DeviceInfo),
    DeviceRefreshSignature,
    DeviceSignatureLoaded(Result<crate::platform::SignatureInfo, String>),
    StartupLoadLaunchers,
    StartupLaunchersLoaded(Result<Vec<crate::db::Launcher>, String>),
    StartupNameInputChanged(String),
    StartupPathInputChanged(String),
    StartupStartCreate,
    StartupPickFile,
    StartupFilePicked(Option<String>),
    StartupSaveLauncher,
    StartupEditLauncher(i64),
    StartupCancelEdit,
    StartupDeleteLauncher(i64),
    StartupLaunchProgram(String),
}
