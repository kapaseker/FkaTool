use std::{fmt, future::Future, path::PathBuf, pin::Pin};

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
pub struct DeviceFile {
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
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub time: String,
    pub args: String,
}

pub type DeviceTask<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

pub trait DeviceBackend: Send + Sync {
    fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>>;
    fn overview_props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
        self.props(serial)
    }
    fn props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>>;
    fn permissions(&self, serial: &str) -> Result<Vec<DevicePermission>, String>;
    fn framework_signature<'a>(
        &self,
        serial: &'a str,
        progress: SignatureReporter,
    ) -> DeviceTask<'a, SignatureInfo>;
    fn disks<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DiskInfo>>;
    fn files<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>>;
    fn runtime<'a>(&self, serial: &'a str) -> DeviceTask<'a, RuntimeInfo>;
    fn load_packages(&self, serial: &str) -> Result<(), String>;
    fn kill_process(&self, serial: &str, name: &str) -> Result<(), String>;
    fn action(&self, serial: &str, action: &str) -> Result<(), String>;
    fn connect_wifi<'a>(&self, address: &'a str) -> DeviceTask<'a, String>;
    fn wifi_history(&self) -> Vec<String>;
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
        fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>> {
            Box::pin(async { platform::list_adb_devices().map_err(|err| err.to_string()) })
        }

        fn props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
            Box::pin(
                async move { platform::list_device_props(serial).map_err(|err| err.to_string()) },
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

        fn files<'a>(&self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
            Box::pin(async move {
                platform::list_device_files(serial, path).map_err(|err| err.to_string())
            })
        }

        fn load_packages(&self, serial: &str) -> Result<(), String> {
            platform::fetch_package_list(serial)
                .map(|_| ())
                .map_err(|err| err.to_string())
        }

        fn kill_process(&self, serial: &str, name: &str) -> Result<(), String> {
            platform::kill_process(serial, name).map_err(|err| err.to_string())
        }

        fn action(&self, serial: &str, action: &str) -> Result<(), String> {
            match action {
                "settings" => platform::open_system_settings(serial),
                "developer" => platform::open_developer_options(serial),
                keycode => platform::send_key_event(serial, keycode),
            }
            .map_err(|err| err.to_string())
        }

        fn connect_wifi<'a>(&self, address: &'a str) -> DeviceTask<'a, String> {
            Box::pin(
                async move { platform::connect_adb_wifi(address).map_err(|err| err.to_string()) },
            )
        }

        fn wifi_history(&self) -> Vec<String> {
            self.db.get_wifi_addresses().unwrap_or_default()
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
