#[derive(Debug, Clone)]
/// 应用消息枚举，定义所有页面交互与异步任务回调事件。
pub enum Message {
    // ==================== 页面导航 ====================
    /// 导航到设备管理页。
    NavigateToDevice,
    /// 导航到启动器管理页。
    NavigateToStartup,
    /// 导航到首页。
    NavigateToHome,
    /// 导航到设备属性页。
    NavigateToProp,
    /// 导航到 APK 校验页。
    NavigateToApk,
    /// 导航到磁盘信息页。
    NavigateToDisk,
    /// 导航到运行时信息页。
    NavigateToRuntime,
    /// 导航到 Repo 管理页。
    NavigateToRepo,

    /// 空操作，不触发任何状态变更。
    NoOp,

    // ==================== 设备管理 ====================
    /// 触发加载 ADB 设备列表。
    DeviceLoadDevices,
    /// 设备列表加载完成回调。
    /// - `Ok(Vec<DeviceInfo>)`: 设备列表。
    /// - `Err(String)`: 错误信息。
    DevicesLoaded(Result<Vec<crate::platform::DeviceInfo>, String>),
    /// 选中某个设备。
    /// - `DeviceInfo`: 被选中的设备信息。
    DeviceSelected(crate::platform::DeviceInfo),
    /// 触发刷新当前设备的签名信息。
    DeviceRefreshSignature,
    /// 打开设备系统设置界面。
    DeviceOpenSystemSettings,
    /// 打开设备开发者选项界面。
    DeviceOpenDeveloperOptions,
    /// 向设备发送 HOME 按键事件。
    DevicePressHome,
    /// 向设备发送 BACK 按键事件。
    DevicePressBack,
    /// 设备签名信息加载完成回调。
    /// - `Ok(SignatureInfo)`: 签名信息。
    /// - `Err(String)`: 错误信息。
    DeviceSignatureLoaded(Result<crate::platform::SignatureInfo, String>),
    /// 触发加载设备属性列表。
    DeviceLoadProps,
    /// 设备属性列表加载完成回调。
    /// - `Ok(Vec<DeviceProp>)`: 属性列表。
    /// - `Err(String)`: 错误信息。
    DevicePropsLoaded(Result<Vec<crate::platform::DeviceProp>, String>),
    /// 触发加载磁盘分区信息。
    DeviceLoadDiskInfo,
    /// 磁盘分区信息加载完成回调。
    /// - `Ok(Vec<DiskInfo>)`: 磁盘分区列表。
    /// - `Err(String)`: 错误信息。
    DeviceDiskInfoLoaded(Result<Vec<crate::platform::DiskInfo>, String>),

    // ==================== WiFi ADB 连接 ====================
    /// 打开 WiFi ADB 连接对话框。
    DeviceWifiDialogOpen,
    /// 关闭 WiFi ADB 连接对话框。
    DeviceWifiDialogClose,
    /// WiFi 对话框中 IP 输入框内容变化。
    /// - `String`: 当前输入的 IP 文本。
    DeviceWifiIpChanged(String),
    /// 从历史记录中选择一个 WiFi 地址。
    /// - `String`: 被选中的地址。
    DeviceWifiSelected(String),
    /// 触发执行 WiFi ADB 连接。
    DeviceWifiConnect,
    /// WiFi ADB 连接完成回调。
    /// - `Ok(String)`: 连接成功的地址。
    /// - `Err(String)`: 连接失败的错误信息。
    DeviceWifiConnected(Result<String, String>),

    // ==================== 属性搜索 ====================
    /// 清空属性搜索框。
    PropSearchClear,
    /// 属性搜索框内容变化。
    /// - `String`: 当前搜索文本。
    PropSearchChanged(String),

    // ==================== 启动器管理 ====================
    /// 触发加载启动器列表。
    StartupLoadLaunchers,
    /// 启动器列表加载完成回调。
    /// - `Ok(Vec<Launcher>)`: 启动器列表。
    /// - `Err(String)`: 错误信息。
    StartupLaunchersLoaded(Result<Vec<crate::db::Launcher>, String>),
    /// 启动器名称输入框内容变化。
    /// - `String`: 当前输入的名称。
    StartupNameInputChanged(String),
    /// 启动器路径输入框内容变化。
    /// - `String`: 当前输入的路径。
    StartupPathInputChanged(String),
    /// 触发创建新启动器。
    StartupStartCreate,
    /// 触发打开文件选择对话框。
    StartupPickFile,
    /// 文件选择对话框关闭回调。
    /// - `Option<String>`: 选中的文件路径（取消则为 `None`）。
    StartupFilePicked(Option<String>),
    /// 触发保存启动器（新建或更新）。
    StartupSaveLauncher,
    /// 触发编辑指定启动器。
    /// - `i64`: 待编辑启动器的 ID。
    StartupEditLauncher(i64),
    /// 取消编辑启动器。
    StartupCancelEdit,
    /// 触发删除指定启动器。
    /// - `i64`: 待删除启动器的 ID。
    StartupDeleteLauncher(i64),
    /// 触发启动指定程序。
    /// - `String`: 目标程序的可执行文件路径。
    StartupLaunchProgram(String),
    /// 切换启动器页编辑模式。
    StartupToggleEditMode,
    /// 启动器删除二次确认（进入确认态）。
    /// - `i64`: 待确认删除的启动器 ID。
    StartupConfirmDelete(i64),
    /// 取消启动器删除确认。
    StartupCancelDelete,

    // ==================== Repo 管理 ====================
    /// 触发加载 Repo 列表。
    RepoLoadRepos,
    /// Repo 列表加载完成回调。
    RepoReposLoaded(Result<Vec<crate::db::Repo>, String>),
    /// 触发创建新 Repo。
    RepoStartCreate,
    /// Repo 名称输入框内容变化。
    RepoNameInputChanged(String),
    /// Repo 路径输入框内容变化。
    RepoPathInputChanged(String),
    /// 触发打开目录选择对话框。
    RepoPickFolder,
    /// 目录选择对话框关闭回调。
    RepoFolderPicked(Option<String>),
    /// 触发保存 Repo。
    RepoSaveRepo,
    /// 取消编辑 Repo。
    RepoCancelEdit,
    /// 触发删除指定 Repo。
    RepoDeleteRepo(i64),
    /// 切换 Repo 页编辑模式。
    RepoToggleEditMode,
    /// 触发编辑指定 Repo。
    /// - `i64`: 待编辑 Repo 的 ID。
    RepoEditRepo(i64),
    /// Repo 删除二次确认（进入确认态）。
    /// - `i64`: 待确认删除的 Repo ID。
    RepoConfirmDelete(i64),
    /// 取消 Repo 删除确认。
    RepoCancelDelete,
    /// 触发打开 Repo 所在目录。
    /// - `String`: 目标目录路径。
    RepoOpenFolder(String),
    /// 导航到 Repo 详情页。
    NavigateToRepoDetail { id: i64, name: String, path: String },
    /// 从 Repo 详情页返回。
    RepoDetailBack,
    /// Repo Manifest 解析完成回调。
    RepoDetailManifestLoaded(Result<Vec<crate::platform::RepoProject>, String>),
    /// 单个项目分支信息加载完成回调（项目索引, 本地分支, 实际远端分支）。
    RepoDetailBranchLoaded(usize, Option<String>, Option<String>),

    // ==================== 运行时信息 ====================
    /// 定时刷新 tick，触发重新获取运行时信息。
    RuntimeRefreshTick,
    /// 运行时信息加载完成回调。
    /// - `Ok(RuntimeInfo)`: 运行时信息。
    /// - `Err(String)`: 错误信息。
    RuntimeInfoLoaded(Result<crate::platform::RuntimeInfo, String>),
    /// 运行时刷新间隔变更。
    /// - `f64`: 新的刷新间隔（秒）。
    RuntimeIntervalChanged(f64),
    /// 运行时进程搜索框内容变化。
    /// - `String`: 当前搜索文本。
    RuntimeSearchChanged(String),
    /// 运行时进程列表排序列变更。
    /// - `SortColumn`: 新的排序列。
    RuntimeSortChanged(crate::app::SortColumn),
    /// 清空运行时进程搜索框。
    RuntimeSearchClear,
    /// 已安装包名列表加载完成回调。
    /// - `Ok(HashSet<String>)`: 包名集合。
    /// - `Err(String)`: 错误信息。
    RuntimePackagesLoaded(Result<std::collections::HashSet<String>, String>),
    /// 触发强制停止指定进程。
    /// - `String`: 目标应用包名。
    RuntimeKillProcess(String),
    /// 强制停止进程的结果回调。
    /// - `Ok(String)`: 成功停止的包名。
    /// - `Err(String)`: 错误信息。
    RuntimeKillResult(Result<String, String>),

    // ==================== APK 校验 ====================
    /// 触发打开 APK 文件选择对话框。
    ApkPickFile,
    /// APK 文件选择对话框关闭回调。
    /// - `Option<String>`: 选中的文件路径（取消则为 `None`）。
    ApkFilePicked(Option<String>),
    /// APK 签名加载完成回调。
    /// - `Ok((String, String))`: `(SHA1, SHA256)` 签名值。
    /// - `Err(String)`: 错误信息。
    ApkSignatureLoaded(Result<(String, String), String>),

    // ==================== 磁盘信息 ====================
    /// 磁盘列表排序列变更。
    /// - `DiskSortColumn`: 新的排序列。
    DiskSortChanged(crate::app::DiskSortColumn),
}
