#[derive(Debug, Clone)]
/// 应用消息枚举，定义所有页面交互与异步任务回调事件。
pub enum Message {
    NavigateToDevice,
    NavigateToStartup,
    NavigateToHome,
    NavigateToProp,
    NavigateToApk,
    NavigateToDisk,
    NavigateToRuntime,

    NoOp,

    DeviceLoadDevices,
    DevicesLoaded(Result<Vec<crate::platform::DeviceInfo>, String>),
    DeviceSelected(crate::platform::DeviceInfo),
    DeviceRefreshSignature,
    DeviceOpenSystemSettings,
    DeviceSignatureLoaded(Result<crate::platform::SignatureInfo, String>),
    DeviceLoadProps,
    DevicePropsLoaded(Result<Vec<crate::platform::DeviceProp>, String>),
    DeviceLoadDiskInfo,
    DeviceDiskInfoLoaded(Result<Vec<crate::platform::DiskInfo>, String>),

    PropSearchClear,
    PropSearchChanged(String),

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


    RuntimeRefreshTick,
    RuntimeInfoLoaded(Result<crate::platform::RuntimeInfo, String>),
    RuntimeIntervalChanged(f64),
    RuntimeSearchChanged(String),
    RuntimeSortChanged(crate::app::SortColumn),
    RuntimeSearchClear,
    RuntimePackagesLoaded(Result<std::collections::HashSet<String>, String>),
    RuntimeKillProcess(String),
    RuntimeKillResult(Result<String, String>),

    
    ApkPickFile,
    ApkFilePicked(Option<String>),
    ApkSignatureLoaded(Result<(String, String), String>),
    DiskSortChanged(crate::app::DiskSortColumn),
}
