use std::{
    fmt,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{Arc, atomic::AtomicBool},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceState {
    Online,
    Offline,
    Unauthorized,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub serial: String,
    pub state: DeviceState,
    pub model: Option<String>,
}

pub struct InstalledApp {
    pub package: String,
    pub name: Option<String>,
    /// 系统预装应用（`pm list packages -s`），不可卸载。
    pub system: bool,
}

pub enum AppInventoryUpdate {
    /// 首帧：当前 Android 用户 + 按包名排序的应用条目（含系统标记）。
    Packages {
        user: u32,
        apps: Vec<InstalledApp>,
    },
    Names(Vec<(String, String)>),
}

pub type AppInventoryReporter = Box<dyn FnMut(AppInventoryUpdate) -> bool + Send>;

pub type AppIcon = Arc<gpui_kit::gpui::Image>;

impl fmt::Display for DeviceInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.serial)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceProp {
    pub key: String,
    pub value: String,
}

/// 概览设备信息面板的 WiFi 信息；`ip` 为空表示未连接 WiFi，`mac` 已按当前 MAC → 出厂 MAC 兜底。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WifiInfo {
    pub ip: Option<String>,
    pub mac: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePermission {
    pub name: String,
    pub package: String,
    pub label: Option<String>,
    pub description: Option<String>,
    pub protection_level: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureInfo {
    pub sha1: String,
    pub sha256: String,
    pub pulled_apk_path: PathBuf,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SignatureProgress {
    #[default]
    Preparing,
    Pulling {
        copied: u64,
        total: Option<u64>,
    },
    Parsing,
}

pub type SignatureReporter = Box<dyn Fn(SignatureProgress) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskInfo {
    pub filesystem: String,
    pub size: String,
    pub used: String,
    pub available: String,
    pub use_percent: String,
    pub mounted_on: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileAccess {
    pub pull: bool,
    pub copy: bool,
    pub writable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileOperation {
    Copy,
    Move,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FileOutcome {
    Complete,
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceFile {
    pub parent_write_denied: bool,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: i64,
    pub modified_text: String,
    pub permissions: String,
}

#[derive(Debug, Clone, Default)]
pub struct RuntimeInfo {
    pub cpu_user: f32,
    pub cpu_system: f32,
    pub cpu_idle: f32,
    pub mem_total_kb: u64,
    pub mem_used_kb: u64,
    pub mem_free_kb: u64,
    pub processes: Vec<ProcessInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct ProcessInfo {
    pub pid: String,
    pub user: String,
    /// 占整机逻辑 CPU 总时间的百分比，所有核等权。
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub time: String,
    pub args: String,
}

impl ProcessInfo {
    pub fn android_app_uid(&self) -> Option<u32> {
        let uid = if let Ok(uid) = self.user.parse() {
            uid
        } else {
            let (user, app) = self.user.strip_prefix('u')?.split_once("_a")?;
            let app = app.parse::<u32>().ok()?;
            if app > 9_999 {
                return None;
            }
            user.parse::<u32>()
                .ok()?
                .checked_mul(100_000)?
                .checked_add(app + 10_000)?
        };
        (10_000..=19_999).contains(&(uid % 100_000)).then_some(uid)
    }
}

/// 进程内存明细的单条分类行（对应 `dumpsys meminfo` 的分类表）。
#[derive(Debug, Clone, Default)]
pub struct MemCategory {
    pub name: String,
    pub pss_kb: u64,
    pub private_dirty_kb: u64,
    pub private_clean_kb: u64,
    pub swap_pss_kb: u64,
}

/// 单进程性能明细：进程信息 + 内存摘要 + 分类明细。
#[derive(Debug, Clone, Default)]
pub struct ProcessDetail {
    pub user: String,
    pub uid: Option<u32>,
    pub cpu_percent: f32,
    pub rss_kb: u64,
    pub threads: u32,
    pub vm_swap_kb: u64,
    pub start_time: String,
    pub cmdline: String,
    pub java_heap_kb: u64,
    pub native_heap_kb: u64,
    pub code_kb: u64,
    pub stack_kb: u64,
    pub graphics_kb: u64,
    pub system_kb: u64,
    pub total_pss_kb: u64,
    pub categories: Vec<MemCategory>,
}

#[derive(Debug, Clone)]
pub struct RestartableApp {
    pub package: String,
    pub component: String,
    pub uid: u32,
}

impl RestartableApp {
    pub fn matches(&self, process: &ProcessInfo) -> bool {
        self.package == process.args && process.android_app_uid() == Some(self.uid)
    }
}

pub enum RestartOutcome {
    Restarted,
    DidNotStop,
}

#[derive(Default)]
pub struct ProcessApps {
    pub stoppable: std::collections::HashSet<(u32, String)>,
    pub restartable: Vec<RestartableApp>,
}

impl ProcessApps {
    pub fn can_stop(&self, process: &ProcessInfo) -> bool {
        process
            .android_app_uid()
            .is_some_and(|uid| self.stoppable.contains(&(uid, process.args.clone())))
    }

    pub fn exclude(&mut self, process: &ProcessInfo) {
        if let Some(uid) = process.android_app_uid() {
            self.stoppable.remove(&(uid, process.args.clone()));
        }
        self.restartable.retain(|app| !app.matches(process));
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum StopOutcome {
    Stopped,
    StillRunning,
}

pub type DeviceTask<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

/// 传输方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferDirection {
    Push,
    Pull,
}

/// 传输进度：按项计数；`fraction` 为当前项的 (分子, 分母)——
/// 单文件项是字节 (已传, 总量)，目录项是文件数 (已完成, 总数)，
/// 拿不到的项（类型未知、预扫描失败、空目录）为 None。
#[derive(Debug, Clone)]
pub struct TransferProgress {
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub fraction: Option<(u64, u64)>,
}

pub type TransferReporter = Box<dyn Fn(TransferProgress) + Send + Sync>;

/// 取消标志：UI 设置 true，后端在每项开始前和 adb 子进程等待期间轮询。
pub type TransferCancel = Arc<AtomicBool>;

/// 单项失败记录。
#[derive(Debug, Clone)]
pub struct TransferFailure {
    pub name: String,
    pub error: String,
}

/// 拉取来源：设备路径 + 列表中标记的目录属性（不重新预扫）。
#[derive(Debug, Clone)]
pub struct PullSource {
    pub path: String,
    pub is_dir: bool,
}

/// 一次批量传输的汇总结果。
#[derive(Debug, Clone, Default)]
pub struct TransferReport {
    pub succeeded: Vec<String>,
    pub failed: Vec<TransferFailure>,
    pub cancelled: bool,
}

pub trait DeviceBackend: Send + Sync {
    fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>>;
    fn overview_props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
        self.props(serial)
    }
    fn props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>>;
    fn wifi_info<'a>(&self, serial: &'a str) -> DeviceTask<'a, WifiInfo>;
    fn permissions(&self, serial: &str) -> Result<Vec<DevicePermission>, String>;
    fn framework_signature<'a>(
        &self,
        serial: &'a str,
        progress: SignatureReporter,
    ) -> DeviceTask<'a, SignatureInfo>;
    fn disks<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DiskInfo>>;
    fn installed_apps<'a>(
        &self,
        serial: &'a str,
        report: AppInventoryReporter,
    ) -> DeviceTask<'a, ()>;
    fn app_icons<'a>(
        &self,
        serial: &'a str,
        packages: &'a [String],
    ) -> DeviceTask<'a, Vec<Option<AppIcon>>>;
    fn files<'a>(&'a self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>>;
    /// 打开本地文件多选对话框；取消返回空 Vec（阻塞调用，须在后台线程执行）。
    fn pick_local_files(&self) -> Vec<String>;
    /// 打开本地目录多选对话框；取消返回空 Vec（阻塞调用，须在后台线程执行）。
    fn pick_local_folders(&self) -> Vec<String>;
    /// 打开本地目录单选对话框（拉取目的地）；取消返回 None（阻塞调用）。
    fn pick_local_destination(&self) -> Option<String>;
    fn file_access<'a>(
        &self,
        serial: &'a str,
        dir: &'a str,
        path: Option<&'a str>,
    ) -> DeviceTask<'a, FileAccess>;
    fn transfer_file<'a>(
        &'a self,
        serial: &'a str,
        source: &'a str,
        dir: &'a str,
        op: FileOperation,
        overwrite: bool,
    ) -> DeviceTask<'a, FileOutcome>;
    fn delete_file<'a>(
        &'a self,
        serial: &'a str,
        path: &'a str,
        is_dir: bool,
    ) -> DeviceTask<'a, ()>;
    /// 在设备上新建单个文件夹（父目录必须已存在）。
    fn create_dir<'a>(&'a self, serial: &'a str, path: &'a str) -> DeviceTask<'a, ()>;
    fn install_apk<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, ()>;
    /// 将本地文件/目录批量推送到设备目录，逐项执行、单项失败继续其余项。
    fn push_files<'a>(
        &self,
        serial: &'a str,
        remote_dir: &'a str,
        local_paths: Vec<String>,
        progress: TransferReporter,
        cancel: TransferCancel,
    ) -> DeviceTask<'a, TransferReport>;
    /// 将设备文件/目录批量拉取到本地目录，逐项执行、单项失败继续其余项。
    fn pull_files<'a>(
        &self,
        serial: &'a str,
        sources: Vec<PullSource>,
        local_dir: &'a str,
        progress: TransferReporter,
        cancel: TransferCancel,
    ) -> DeviceTask<'a, TransferReport>;
    fn runtime<'a>(&self, serial: &'a str) -> DeviceTask<'a, RuntimeInfo>;
    fn process_apps(&self, serial: &str) -> Result<ProcessApps, String>;
    fn restart_process(
        &self,
        serial: &str,
        process: &ProcessInfo,
    ) -> Result<RestartOutcome, String>;
    fn kill_process(&self, serial: &str, process: &ProcessInfo) -> Result<StopOutcome, String>;
    /// 单进程性能明细（`dumpsys meminfo` + `/proc/<pid>/status`）；`Ok(None)` 表示进程已结束。
    fn process_detail<'a>(
        &self,
        serial: &'a str,
        process: &'a ProcessInfo,
    ) -> DeviceTask<'a, Option<ProcessDetail>>;
    /// 清除指定 Android 用户下应用的全部数据（`pm clear`）。
    fn clear_app_data(&self, serial: &str, package: &str, user: u32) -> Result<(), String>;
    /// 为指定 Android 用户卸载应用（`pm uninstall`）。
    fn uninstall_app(&self, serial: &str, package: &str, user: u32) -> Result<(), String>;
    fn action(&self, serial: &str, action: &str) -> Result<(), String>;
    fn connect_wifi<'a>(&self, address: &'a str) -> DeviceTask<'a, String>;
    fn wifi_history(&self) -> Vec<String>;
    fn delete_wifi_address(&self, address: &str) -> Result<(), String>;
    fn setting(&self, key: &str) -> Option<String>;
    fn save_setting(&self, key: &str, value: &str);
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::Arc;

    use super::*;
    use crate::{db::Db, platform};

    pub struct NativeDeviceBackend {
        db: Arc<Db>,
    }

    impl NativeDeviceBackend {
        pub fn new(db: Arc<Db>) -> Self {
            Self { db }
        }
    }

    impl DeviceBackend for NativeDeviceBackend {
        fn installed_apps<'a>(
            &self,
            serial: &'a str,
            report: AppInventoryReporter,
        ) -> DeviceTask<'a, ()> {
            Box::pin(async move {
                platform::list_installed_apps(serial, report).map_err(|err| err.to_string())
            })
        }

        fn app_icons<'a>(
            &self,
            serial: &'a str,
            packages: &'a [String],
        ) -> DeviceTask<'a, Vec<Option<AppIcon>>> {
            Box::pin(async move {
                platform::read_app_icons(serial, packages).map_err(|err| err.to_string())
            })
        }

        fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>> {
            Box::pin(async { platform::list_adb_devices().map_err(|err| err.to_string()) })
        }

        fn props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
            Box::pin(
                async move { platform::list_device_props(serial).map_err(|err| err.to_string()) },
            )
        }

        fn wifi_info<'a>(&self, serial: &'a str) -> DeviceTask<'a, WifiInfo> {
            Box::pin(
                async move { platform::fetch_wifi_info(serial).map_err(|err| err.to_string()) },
            )
        }

        fn permissions(&self, serial: &str) -> Result<Vec<DevicePermission>, String> {
            platform::list_device_permissions(serial).map_err(|err| err.to_string())
        }

        fn framework_signature<'a>(
            &self,
            serial: &'a str,
            progress: SignatureReporter,
        ) -> DeviceTask<'a, SignatureInfo> {
            Box::pin(async move {
                platform::fetch_framework_signature(serial, progress.as_ref())
                    .map_err(|err| err.to_string())
            })
        }

        fn disks<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DiskInfo>> {
            Box::pin(async move { platform::list_disk_info(serial).map_err(|err| err.to_string()) })
        }

        fn runtime<'a>(&self, serial: &'a str) -> DeviceTask<'a, RuntimeInfo> {
            Box::pin(
                async move { platform::fetch_runtime_info(serial).map_err(|err| err.to_string()) },
            )
        }

        fn files<'a>(&'a self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
            Box::pin(async move {
                platform::list_device_files(serial, path).map_err(|err| err.to_string())
            })
        }

        fn pick_local_files(&self) -> Vec<String> {
            platform::pick_local_files()
        }

        fn pick_local_folders(&self) -> Vec<String> {
            platform::pick_local_folders()
        }

        fn pick_local_destination(&self) -> Option<String> {
            platform::pick_local_destination()
        }

        fn file_access<'a>(
            &self,
            serial: &'a str,
            dir: &'a str,
            path: Option<&'a str>,
        ) -> DeviceTask<'a, FileAccess> {
            Box::pin(async move {
                platform::device_file_access(serial, dir, path).map_err(|e| e.to_string())
            })
        }

        fn transfer_file<'a>(
            &'a self,
            serial: &'a str,
            source: &'a str,
            dir: &'a str,
            op: FileOperation,
            overwrite: bool,
        ) -> DeviceTask<'a, FileOutcome> {
            Box::pin(async move {
                platform::transfer_device_file(serial, source, dir, op, overwrite)
                    .map_err(|e| e.to_string())
            })
        }

        fn delete_file<'a>(
            &'a self,
            serial: &'a str,
            path: &'a str,
            is_dir: bool,
        ) -> DeviceTask<'a, ()> {
            Box::pin(async move {
                platform::delete_device_file(serial, path, is_dir).map_err(|err| err.to_string())
            })
        }

        fn create_dir<'a>(&'a self, serial: &'a str, path: &'a str) -> DeviceTask<'a, ()> {
            Box::pin(async move {
                platform::create_device_dir(serial, path).map_err(|err| err.to_string())
            })
        }

        fn install_apk<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, ()> {
            Box::pin(async move {
                platform::install_device_apk(serial, path).map_err(|err| err.to_string())
            })
        }

        fn push_files<'a>(
            &self,
            serial: &'a str,
            remote_dir: &'a str,
            local_paths: Vec<String>,
            progress: TransferReporter,
            cancel: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            Box::pin(async move {
                Ok(platform::push_items(
                    serial,
                    remote_dir,
                    &local_paths,
                    progress.as_ref(),
                    &cancel,
                ))
            })
        }

        fn pull_files<'a>(
            &self,
            serial: &'a str,
            sources: Vec<PullSource>,
            local_dir: &'a str,
            progress: TransferReporter,
            cancel: TransferCancel,
        ) -> DeviceTask<'a, TransferReport> {
            Box::pin(async move {
                Ok(platform::pull_items(
                    serial,
                    &sources,
                    local_dir,
                    progress.as_ref(),
                    &cancel,
                ))
            })
        }

        fn process_apps(&self, serial: &str) -> Result<ProcessApps, String> {
            platform::fetch_process_apps(serial).map_err(|err| err.to_string())
        }

        fn restart_process(
            &self,
            serial: &str,
            process: &ProcessInfo,
        ) -> Result<RestartOutcome, String> {
            platform::restart_process(serial, process).map_err(|err| format!("{err:#}"))
        }

        fn kill_process(&self, serial: &str, process: &ProcessInfo) -> Result<StopOutcome, String> {
            platform::kill_process(serial, process).map_err(|err| format!("{err:#}"))
        }

        fn process_detail<'a>(
            &self,
            serial: &'a str,
            process: &'a ProcessInfo,
        ) -> DeviceTask<'a, Option<ProcessDetail>> {
            Box::pin(async move {
                platform::fetch_process_detail(serial, process).map_err(|err| format!("{err:#}"))
            })
        }

        fn clear_app_data(&self, serial: &str, package: &str, user: u32) -> Result<(), String> {
            platform::clear_app_data(serial, package, user)
        }

        fn uninstall_app(&self, serial: &str, package: &str, user: u32) -> Result<(), String> {
            platform::uninstall_app(serial, package, user)
        }

        fn action(&self, serial: &str, action: &str) -> Result<(), String> {
            match action {
                "settings" => platform::open_system_settings(serial),
                "developer" => platform::open_developer_options(serial),
                "wifi" => platform::open_wifi_settings(serial),
                keycode => platform::send_key_event(serial, keycode),
            }
            .map_err(|err| err.to_string())
        }

        fn connect_wifi<'a>(&self, address: &'a str) -> DeviceTask<'a, String> {
            let db = self.db.clone();
            Box::pin(async move {
                let address = platform::connect_adb_wifi(address).map_err(|err| err.to_string())?;
                // ADB 已连接成功，历史写入失败不能将连接结果误报为失败。
                if let Err(error) = db.save_wifi_address(&address) {
                    log::error!("保存无线连接历史失败: {error}");
                }
                Ok(address)
            })
        }

        fn wifi_history(&self) -> Vec<String> {
            self.db.get_wifi_addresses().unwrap_or_default()
        }

        fn delete_wifi_address(&self, address: &str) -> Result<(), String> {
            self.db
                .delete_wifi_address(address)
                .map_err(|err| err.to_string())
        }

        fn setting(&self, key: &str) -> Option<String> {
            self.db.get_setting(key).ok().flatten()
        }

        fn save_setting(&self, key: &str, value: &str) {
            let _ = self.db.set_setting(key, value);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeDeviceBackend;
