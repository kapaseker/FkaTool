//! 设备页文字资源（工单 03 迁入）：设备列 / 概览 / 属性 / 权限 / 磁盘 / 性能 / WiFi / 平台设备错误。
//!
//! 跨页共享条目（`SHA1/SHA256` 标签、`COPIED`、`ITEM_COUNT`、`CANCEL` 等）仍留
//! `resource::strings`，由后续工单收编。

use super::{Lang, TextEntry};

/// 设备页文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceText {
    // 主 Tab 条
    TabOverview,
    TabProps,
    TabDisk,
    TabPerf,
    // 设备列
    SearchPlaceholder,
    OnlineCount,
    StatusOnline,
    StatusOffline,
    StatusUnauthorized,
    NoMatchingDevices,
    NoConnectedDevice,
    ReloadDevices,
    LoadingDevices,
    SelectDeviceFirst,
    // 概览
    DeviceInfoTitle,
    DeviceInfoMeta,
    TransportLabel,
    TransportUsb,
    TransportWifi,
    SignatureTitle,
    SignatureMeta,
    RefreshingSignature,
    SignatureEmptyHint,
    GetSignature,
    RefetchSignature,
    PullPathLabel,
    // 快捷动作
    OpenSystemSettings,
    OpenDeveloperOptions,
    HomeKey,
    BackKey,
    // WiFi ADB
    WifiTitle,
    WifiIpLabel,
    WifiIpPlaceholder,
    Connect,
    Connecting,
    ErrWifiIpEmpty,
    ErrAdbConnectFailed,
    WifiConnected,
    WifiHistoryTitle,
    WifiHistoryEmpty,
    // 属性
    PropSearchPlaceholder,
    LoadingProps,
    NoProps,
    NoMatchingProps,
    PropKeyLabel,
    PropValueLabel,
    ErrRunGetpropFailed,
    ErrGetpropNonZero,
    // 权限
    TabPermissions,
    PermissionNameLabel,
    PermissionProtectionLevel,
    ProtectionAll,
    FilterProtectionLevel,
    PermissionSearchPlaceholder,
    LoadingPermissions,
    NoPermissions,
    NoMatchingPermissions,
    ErrRunPermissionsFailed,
    ErrPermissionsNonZero,
    // 磁盘
    DiskInfoTitle,
    DiskMeta,
    DiskFilesystem,
    DiskSize,
    DiskUsed,
    DiskAvailable,
    DiskUsePercent,
    DiskMountedOn,
    LoadingDisk,
    NoDisk,
    ErrRunDfFailed,
    ErrDfNonZero,
    // 性能
    CpuUsageTitle,
    MemUsageTitle,
    CpuUser,
    CpuSystem,
    CpuIdle,
    MemUsed,
    MemTotal,
    MemFree,
    LoadingRuntimeInfo,
    NoRuntimeInfo,
    RefreshInterval,
    SecondsFmt,
    ProcessListTitle,
    ProcSearchPlaceholder,
    ProcPid,
    ProcUser,
    ProcCpu,
    ProcMem,
    ProcTime,
    ProcArgs,
    NoMatchingProcess,
    PackagesLoading,
    KillSummary,
    KillConfirmTitle,
    KillConfirmMessage,
    KillConfirmRisk,
    KillConfirmAction,
    KillSuccess,
    KillFailed,
    ErrRunTopFailed,
    ErrTopNonZero,
    ErrRunPmListFailed,
    ErrPmListNonZero,
    ErrRunForceStopFailed,
    ErrForceStopNonZero,
    // 平台设备错误
    ErrRunAdbDevicesFailed,
    ErrAdbDevicesNonZero,
    ErrOpenSettingsFailed,
    ErrOpenSettingsNonZero,
    ErrOpenDeveloperFailed,
    ErrOpenDeveloperNonZero,
    ErrReadCurrentDirFailed,
    ErrCreateDirFailed,
    ErrPullFrameworkFailed,
    ErrPullFrameworkNonZero,
    ErrRunKeytoolFailed,
    ErrReadSignatureFailed,
    ErrParseShaFailed,
    ErrAdbConnectExec,
}

impl DeviceText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[DeviceText] = &[
        DeviceText::TabOverview,
        DeviceText::TabProps,
        DeviceText::TabDisk,
        DeviceText::TabPerf,
        DeviceText::SearchPlaceholder,
        DeviceText::OnlineCount,
        DeviceText::StatusOnline,
        DeviceText::StatusOffline,
        DeviceText::StatusUnauthorized,
        DeviceText::NoMatchingDevices,
        DeviceText::NoConnectedDevice,
        DeviceText::ReloadDevices,
        DeviceText::LoadingDevices,
        DeviceText::SelectDeviceFirst,
        DeviceText::DeviceInfoTitle,
        DeviceText::DeviceInfoMeta,
        DeviceText::TransportLabel,
        DeviceText::TransportUsb,
        DeviceText::TransportWifi,
        DeviceText::SignatureTitle,
        DeviceText::SignatureMeta,
        DeviceText::RefreshingSignature,
        DeviceText::SignatureEmptyHint,
        DeviceText::GetSignature,
        DeviceText::RefetchSignature,
        DeviceText::PullPathLabel,
        DeviceText::OpenSystemSettings,
        DeviceText::OpenDeveloperOptions,
        DeviceText::HomeKey,
        DeviceText::BackKey,
        DeviceText::WifiTitle,
        DeviceText::WifiIpLabel,
        DeviceText::WifiIpPlaceholder,
        DeviceText::Connect,
        DeviceText::Connecting,
        DeviceText::ErrWifiIpEmpty,
        DeviceText::ErrAdbConnectFailed,
        DeviceText::WifiConnected,
        DeviceText::WifiHistoryTitle,
        DeviceText::WifiHistoryEmpty,
        DeviceText::PropSearchPlaceholder,
        DeviceText::LoadingProps,
        DeviceText::NoProps,
        DeviceText::NoMatchingProps,
        DeviceText::PropKeyLabel,
        DeviceText::PropValueLabel,
        DeviceText::ErrRunGetpropFailed,
        DeviceText::ErrGetpropNonZero,
        DeviceText::TabPermissions,
        DeviceText::PermissionNameLabel,
        DeviceText::PermissionProtectionLevel,
        DeviceText::ProtectionAll,
        DeviceText::FilterProtectionLevel,
        DeviceText::PermissionSearchPlaceholder,
        DeviceText::LoadingPermissions,
        DeviceText::NoPermissions,
        DeviceText::NoMatchingPermissions,
        DeviceText::ErrRunPermissionsFailed,
        DeviceText::ErrPermissionsNonZero,
        DeviceText::DiskInfoTitle,
        DeviceText::DiskMeta,
        DeviceText::DiskFilesystem,
        DeviceText::DiskSize,
        DeviceText::DiskUsed,
        DeviceText::DiskAvailable,
        DeviceText::DiskUsePercent,
        DeviceText::DiskMountedOn,
        DeviceText::LoadingDisk,
        DeviceText::NoDisk,
        DeviceText::ErrRunDfFailed,
        DeviceText::ErrDfNonZero,
        DeviceText::CpuUsageTitle,
        DeviceText::MemUsageTitle,
        DeviceText::CpuUser,
        DeviceText::CpuSystem,
        DeviceText::CpuIdle,
        DeviceText::MemUsed,
        DeviceText::MemTotal,
        DeviceText::MemFree,
        DeviceText::LoadingRuntimeInfo,
        DeviceText::NoRuntimeInfo,
        DeviceText::RefreshInterval,
        DeviceText::SecondsFmt,
        DeviceText::ProcessListTitle,
        DeviceText::ProcSearchPlaceholder,
        DeviceText::ProcPid,
        DeviceText::ProcUser,
        DeviceText::ProcCpu,
        DeviceText::ProcMem,
        DeviceText::ProcTime,
        DeviceText::ProcArgs,
        DeviceText::NoMatchingProcess,
        DeviceText::PackagesLoading,
        DeviceText::KillSummary,
        DeviceText::KillConfirmTitle,
        DeviceText::KillConfirmMessage,
        DeviceText::KillConfirmRisk,
        DeviceText::KillConfirmAction,
        DeviceText::KillSuccess,
        DeviceText::KillFailed,
        DeviceText::ErrRunTopFailed,
        DeviceText::ErrTopNonZero,
        DeviceText::ErrRunPmListFailed,
        DeviceText::ErrPmListNonZero,
        DeviceText::ErrRunForceStopFailed,
        DeviceText::ErrForceStopNonZero,
        DeviceText::ErrRunAdbDevicesFailed,
        DeviceText::ErrAdbDevicesNonZero,
        DeviceText::ErrOpenSettingsFailed,
        DeviceText::ErrOpenSettingsNonZero,
        DeviceText::ErrOpenDeveloperFailed,
        DeviceText::ErrOpenDeveloperNonZero,
        DeviceText::ErrReadCurrentDirFailed,
        DeviceText::ErrCreateDirFailed,
        DeviceText::ErrPullFrameworkFailed,
        DeviceText::ErrPullFrameworkNonZero,
        DeviceText::ErrRunKeytoolFailed,
        DeviceText::ErrReadSignatureFailed,
        DeviceText::ErrParseShaFailed,
        DeviceText::ErrAdbConnectExec,
    ];
}

impl TextEntry for DeviceText {
    fn zh(self) -> &'static str {
        match self {
            // 主 Tab 条
            DeviceText::TabOverview => "概览",
            DeviceText::TabProps => "属性",
            DeviceText::TabDisk => "磁盘",
            DeviceText::TabPerf => "性能",
            // 设备列
            DeviceText::SearchPlaceholder => "搜索序列号或型号",
            DeviceText::OnlineCount => "{count} 台设备在线",
            DeviceText::StatusOnline => "在线",
            DeviceText::StatusOffline => "离线",
            DeviceText::StatusUnauthorized => "未授权",
            DeviceText::NoMatchingDevices => "没有匹配的设备",
            DeviceText::NoConnectedDevice => "未检测到在线设备（adb devices）",
            DeviceText::ReloadDevices => "重新加载设备",
            DeviceText::LoadingDevices => "正在加载设备列表...",
            DeviceText::SelectDeviceFirst => "请先选择设备",
            // 概览
            DeviceText::DeviceInfoTitle => "设备信息",
            DeviceText::DeviceInfoMeta => "adb shell getprop · 节选",
            DeviceText::TransportLabel => "传输方式",
            DeviceText::TransportUsb => "USB",
            DeviceText::TransportWifi => "WiFi (adb tcp)",
            DeviceText::SignatureTitle => "系统签名（framework-res）",
            DeviceText::SignatureMeta => "keytool -printcert",
            DeviceText::RefreshingSignature => "正在获取系统签名...",
            DeviceText::SignatureEmptyHint => {
                "未获取系统签名——点击「获取设备签名」拉取 framework-res 证书"
            }
            DeviceText::GetSignature => "获取设备签名",
            DeviceText::RefetchSignature => "重新获取",
            DeviceText::PullPathLabel => "拉取路径",
            // 快捷动作
            DeviceText::OpenSystemSettings => "打开系统设置",
            DeviceText::OpenDeveloperOptions => "打开开发者选项",
            DeviceText::HomeKey => "HOME",
            DeviceText::BackKey => "BACK",
            // WiFi ADB
            DeviceText::WifiTitle => "WiFi ADB 连接",
            DeviceText::WifiIpLabel => "设备 IP",
            DeviceText::WifiIpPlaceholder => "请输入设备 IP 地址",
            DeviceText::Connect => "连接",
            DeviceText::Connecting => "正在连接...",
            DeviceText::ErrWifiIpEmpty => "IP 地址不能为空",
            DeviceText::ErrAdbConnectFailed => "ADB 连接失败",
            DeviceText::WifiConnected => "已连接：{address}",
            DeviceText::WifiHistoryTitle => "历史 IP",
            DeviceText::WifiHistoryEmpty => "暂无历史 IP",
            // 属性
            DeviceText::PropSearchPlaceholder => "搜索属性名...",
            DeviceText::LoadingProps => "正在加载设备属性...",
            DeviceText::NoProps => "未获取到设备属性",
            DeviceText::NoMatchingProps => "没有匹配的属性",
            DeviceText::PropKeyLabel => "属性",
            DeviceText::PropValueLabel => "值",
            DeviceText::ErrRunGetpropFailed => "执行 `adb getprop` 失败",
            DeviceText::ErrGetpropNonZero => "`adb getprop` 返回失败：{error}",
            // 权限
            DeviceText::TabPermissions => "权限",
            DeviceText::PermissionNameLabel => "权限",
            DeviceText::PermissionProtectionLevel => "protectionLevel",
            DeviceText::ProtectionAll => "全部",
            DeviceText::FilterProtectionLevel => "保护级别过滤：",
            DeviceText::PermissionSearchPlaceholder => "搜索权限名...",
            DeviceText::LoadingPermissions => "正在加载设备权限...",
            DeviceText::NoPermissions => "未获取到设备权限",
            DeviceText::NoMatchingPermissions => "没有匹配的权限",
            DeviceText::ErrRunPermissionsFailed => "执行 `pm list permissions` 失败",
            DeviceText::ErrPermissionsNonZero => "`pm list permissions` 返回失败：{error}",
            // 磁盘
            DeviceText::DiskInfoTitle => "磁盘信息",
            DeviceText::DiskMeta => "df -h · 6 列 · 点击表头排序",
            DeviceText::DiskFilesystem => "文件系统",
            DeviceText::DiskSize => "总容量",
            DeviceText::DiskUsed => "已用",
            DeviceText::DiskAvailable => "可用",
            DeviceText::DiskUsePercent => "使用率",
            DeviceText::DiskMountedOn => "挂载点",
            DeviceText::LoadingDisk => "正在获取磁盘信息...",
            DeviceText::NoDisk => "未获取到磁盘信息",
            DeviceText::ErrRunDfFailed => "执行 `df -h` 失败",
            DeviceText::ErrDfNonZero => "`df -h` 返回失败：{error}",
            // 性能
            DeviceText::CpuUsageTitle => "CPU 使用率",
            DeviceText::MemUsageTitle => "内存使用率",
            DeviceText::CpuUser => "用户",
            DeviceText::CpuSystem => "系统",
            DeviceText::CpuIdle => "空闲",
            DeviceText::MemUsed => "已用",
            DeviceText::MemTotal => "总计",
            DeviceText::MemFree => "空闲",
            DeviceText::LoadingRuntimeInfo => "正在获取运行时信息...",
            DeviceText::NoRuntimeInfo => "未获取到运行时信息",
            DeviceText::RefreshInterval => "刷新间隔",
            DeviceText::SecondsFmt => "{secs} 秒",
            DeviceText::ProcessListTitle => "进程列表",
            DeviceText::ProcSearchPlaceholder => "搜索 PID 或命令...",
            DeviceText::ProcPid => "PID",
            DeviceText::ProcUser => "USER",
            DeviceText::ProcCpu => "CPU%",
            DeviceText::ProcMem => "MEM%",
            DeviceText::ProcTime => "TIME",
            DeviceText::ProcArgs => "ARGS",
            DeviceText::NoMatchingProcess => "没有匹配的进程",
            DeviceText::PackagesLoading => "包列表加载中...",
            DeviceText::KillSummary => "PID {pid} · {user}",
            DeviceText::KillConfirmTitle => "结束进程",
            DeviceText::KillConfirmMessage => "确定要结束该进程吗？",
            DeviceText::KillConfirmRisk => "强制结束进程可能导致系统异常。",
            DeviceText::KillConfirmAction => "确认结束",
            DeviceText::KillSuccess => "已停止进程：{name}",
            DeviceText::KillFailed => "停止进程失败：{error}",
            DeviceText::ErrRunTopFailed => "执行 `top` 失败",
            DeviceText::ErrTopNonZero => "`top` 返回失败：{error}",
            DeviceText::ErrRunPmListFailed => "执行 `pm list packages` 失败",
            DeviceText::ErrPmListNonZero => "`pm list packages` 返回失败：{error}",
            DeviceText::ErrRunForceStopFailed => "执行 `am force-stop` 失败",
            DeviceText::ErrForceStopNonZero => "`am force-stop` 返回失败：{error}",
            // 平台设备错误
            DeviceText::ErrRunAdbDevicesFailed => "执行 `adb devices` 失败",
            DeviceText::ErrAdbDevicesNonZero => "`adb devices` 返回失败：{error}",
            DeviceText::ErrOpenSettingsFailed => "打开系统设置失败",
            DeviceText::ErrOpenSettingsNonZero => "打开系统设置失败：{error}",
            DeviceText::ErrOpenDeveloperFailed => "打开开发者选项失败",
            DeviceText::ErrOpenDeveloperNonZero => "打开开发者选项失败：{error}",
            DeviceText::ErrReadCurrentDirFailed => "读取当前运行目录失败",
            DeviceText::ErrCreateDirFailed => "创建目录失败：{path}",
            DeviceText::ErrPullFrameworkFailed => "拉取 framework-res.apk 失败（设备：{serial}）",
            DeviceText::ErrPullFrameworkNonZero => {
                "拉取 framework-res.apk 失败（设备：{serial}）：{error}"
            }
            DeviceText::ErrRunKeytoolFailed => {
                "执行 keytool 失败，请确认 JDK 已安装且 `keytool` 可用"
            }
            DeviceText::ErrReadSignatureFailed => "读取签名失败：{error}",
            DeviceText::ErrParseShaFailed => "解析 SHA1/SHA256 失败",
            DeviceText::ErrAdbConnectExec => "执行 adb connect 失败",
        }
    }

    fn translated(self, _lang: Lang) -> Option<&'static str> {
        // 当前仅中文；未来翻译接在这里，缺失自动回退 zh。
        None
    }

    fn params(self) -> &'static [&'static str] {
        match self {
            DeviceText::OnlineCount => &["count"],
            DeviceText::WifiConnected => &["address"],
            DeviceText::ErrGetpropNonZero
            | DeviceText::ErrPermissionsNonZero
            | DeviceText::ErrDfNonZero
            | DeviceText::ErrTopNonZero
            | DeviceText::ErrPmListNonZero
            | DeviceText::ErrForceStopNonZero
            | DeviceText::ErrAdbDevicesNonZero
            | DeviceText::ErrOpenSettingsNonZero
            | DeviceText::ErrOpenDeveloperNonZero
            | DeviceText::ErrReadSignatureFailed
            | DeviceText::KillFailed => &["error"],
            DeviceText::SecondsFmt => &["secs"],
            DeviceText::KillSummary => &["pid", "user"],
            DeviceText::KillSuccess => &["name"],
            DeviceText::ErrCreateDirFailed => &["path"],
            DeviceText::ErrPullFrameworkFailed => &["serial"],
            DeviceText::ErrPullFrameworkNonZero => &["serial", "error"],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DeviceText;
    use crate::resource::text::{Lang, TextEntry, placeholders, translate};

    /// 模板 `{name}` 占位符必须与声明的参数完全一致。
    #[test]
    fn templates_match_declared_params() {
        for &id in DeviceText::ALL {
            assert_eq!(
                placeholders(id.zh()),
                id.params().to_vec(),
                "{id:?} 模板与参数不匹配"
            );
        }
    }

    /// 语言回退：未翻译语言取中文默认值。
    #[test]
    fn untranslated_falls_back_to_zh() {
        for &id in DeviceText::ALL {
            assert_eq!(translate(id, Lang::En), id.zh(), "{id:?} 回退失败");
        }
    }
}
