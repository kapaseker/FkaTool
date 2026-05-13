use iced::Element;
use iced::Task;
use std::collections::HashSet;
use std::sync::Arc;

use crate::db::Db;
use crate::message::Message;
use crate::pages::apk_page::ApkPage;
use crate::pages::device_page::DevicePage;
use crate::pages::disk_page::DiskPage;
use crate::pages::home_page::HomePage;
use crate::pages::prop_page::PropPage;
use crate::pages::runtime_page::RuntimePage;
use crate::pages::startup_page::StartupPage;
use crate::platform::{
    adb_installed, apksigner_installed, connect_adb_wifi, fetch_framework_signature, fetch_package_list,
    fetch_runtime_info, get_apk_signature, kill_process, keytool_installed,
    list_adb_devices, list_device_props, list_disk_info, open_developer_options, open_system_settings, send_key_event, KEYCODE_BACK, KEYCODE_HOME,
    DeviceInfo, DeviceProp, DiskInfo, RuntimeInfo, SignatureInfo,
};
use crate::resource::strings;
use crate::util::sort::SortDirection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Pid,
    User,
    Cpu,
    Mem,
    Time,
    Args,
}

impl SortColumn {
    pub fn to_key(&self) -> &'static str {
        match self {
            Self::Pid => "pid",
            Self::User => "user",
            Self::Cpu => "cpu",
            Self::Mem => "mem",
            Self::Time => "time",
            Self::Args => "args",
        }
    }

    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "pid" => Some(Self::Pid),
            "user" => Some(Self::User),
            "cpu" => Some(Self::Cpu),
            "mem" => Some(Self::Mem),
            "time" => Some(Self::Time),
            "args" => Some(Self::Args),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiskSortColumn {
    #[default]
    Filesystem,
    Size,
    Used,
    Available,
    UsePercent,
    MountedOn,
}

impl DiskSortColumn {
    pub fn to_key(&self) -> &'static str {
        match self {
            Self::Filesystem => "filesystem",
            Self::Size => "size",
            Self::Used => "used",
            Self::Available => "available",
            Self::UsePercent => "use_percent",
            Self::MountedOn => "mounted_on",
        }
    }

    /// 从持久化存储的键名还原磁盘排序列枚举。
    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "filesystem" => Some(Self::Filesystem),
            "size" => Some(Self::Size),
            "used" => Some(Self::Used),
            "available" => Some(Self::Available),
            "use_percent" => Some(Self::UsePercent),
            "mounted_on" => Some(Self::MountedOn),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
/// 表示当前应用激活的页面。
pub enum ActivePage {
    #[default]
    Home,
    Device,
    Startup,
    Prop,
    Disk,
    Runtime,
    Apk,
}

/// 应用根状态，负责持有页面状态与共享资源。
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
    db: Arc<Db>,
}

#[derive(Debug)]
/// 设备页状态，包含设备列表、选中项与签名查询状态。
pub struct DeviceState {
    pub devices: Vec<DeviceInfo>,
    pub selected_device: Option<DeviceInfo>,
    pub loading_devices: bool,
    pub refreshing_signature: bool,
    pub signature: Option<SignatureInfo>,
    pub status_message: Option<String>,
    pub wifi_dialog_open: bool,
    pub wifi_ip_input: String,
    pub wifi_connecting: bool,
    pub wifi_error: Option<String>,
    pub pending_wifi_addr: Option<String>,
    pub wifi_history: Vec<String>,
}

impl Default for DeviceState {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            selected_device: None,
            loading_devices: false,
            refreshing_signature: false,
            signature: None,
            status_message: None,
            wifi_dialog_open: false,
            wifi_ip_input: String::new(),
            wifi_connecting: false,
            wifi_error: None,
            pending_wifi_addr: None,
            wifi_history: Vec::new(),
        }
    }
}

#[derive(Debug, Default)]
/// 设备属性页状态。
pub struct PropState {
    pub device_serial: String,
    pub props: Vec<DeviceProp>,
    pub prop_search_query: String,
    pub loading_props: bool,
}

#[derive(Debug, Default)]
/// 磁盘信息页状态。
pub struct DiskState {
    pub device_serial: String,
    pub disks: Vec<DiskInfo>,
    pub loading: bool,
    pub status_message: Option<String>,
    pub sort_column: DiskSortColumn,
    pub sort_direction: SortDirection,
}

#[derive(Debug)]
/// 运行时信息页状态。
pub struct RuntimeState {
    pub device_serial: String,
    pub info: Option<RuntimeInfo>,
    pub loading: bool,
    pub status_message: Option<String>,
    pub refresh_interval: f64,
    pub proc_search_query: String,
    pub sort_column: SortColumn,
    pub sort_direction: SortDirection,
    pub packages: HashSet<String>,
    pub packages_loading: bool,
    pub kill_result: Option<Result<String, String>>,
}

impl Default for RuntimeState {
    fn default() -> Self {
        Self {
            device_serial: String::new(),
            info: None,
            loading: false,
            status_message: None,
            refresh_interval: 1.0,
            proc_search_query: String::new(),
            sort_column: SortColumn::Pid,
            sort_direction: SortDirection::Asc,
            packages: HashSet::new(),
            packages_loading: false,
            kill_result: None,
        }
    }
}

#[derive(Debug, Default)]
/// 启动页状态，包含启动器列表与编辑表单状态。
pub struct StartupState {
    pub launchers: Vec<crate::db::Launcher>,
    pub input_name: String,
    pub input_path: String,
    pub editing_id: Option<i64>,
    pub editor_open: bool,
}

#[derive(Debug, Default)]
/// APK 校验页状态。
pub struct ApkState {
    pub apk_path: String,
    pub signature: Option<(String, String)>,
    pub loading: bool,
    pub status_message: Option<String>,
}

impl Default for App {
    /// 初始化应用默认状态，并准备数据库连接。
    ///
    /// 入参：
    /// - 无。
    ///
    /// 出参：
    /// - `Self`: 构建完成的应用实例。
    fn default() -> Self {
        let db = Db::new().expect("Failed to initialize database");
        Self {
            adb_installed: adb_installed(),
            keytool_installed: keytool_installed(),
            apksigner_installed: apksigner_installed(),
            active_page: ActivePage::default(),
            device_state: DeviceState::default(),
            prop_state: PropState::default(),
            disk_state: DiskState::default(),
            runtime_state: RuntimeState::default(),
            startup_state: StartupState::default(),
            apk_state: ApkState::default(),
            db: Arc::new(db),
        }
    }
}

impl App {
    /// 处理 UI 消息并更新应用状态。
    ///
    /// 入参：
    /// - `msg`: 当前需要处理的消息事件。
    ///
    /// 出参：
    /// - `Task<Message>`: 需要异步执行的后续任务；若无则返回空任务。
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::NavigateToDevice => {
                self.active_page = ActivePage::Device;
                return self.load_devices_task();
            }
            Message::NavigateToHome => {
                self.active_page = ActivePage::Home;
            }
            Message::NavigateToProp => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    return Task::none();
                };
                self.active_page = ActivePage::Prop;
                self.prop_state.device_serial = serial.clone();
                self.prop_state.loading_props = true;
                self.prop_state.props.clear();
                self.prop_state.prop_search_query.clear();
                return Task::perform(
                    async move { list_device_props(&serial).map_err(|e| e.to_string()) },
                    Message::DevicePropsLoaded,
                );
            }
            Message::NoOp => {}
            Message::NavigateToStartup => {
                self.active_page = ActivePage::Startup;
                return self.load_launchers_task();
            }
            Message::DeviceLoadDevices => {
                return self.load_devices_task();
            }
            Message::DevicesLoaded(result) => {
                self.device_state.loading_devices = false;
                match result {
                    Ok(devices) => {
                        self.device_state.devices = devices;
                        if let Some(addr) = self.device_state.pending_wifi_addr.take() {
                            self.device_state.selected_device = self
                                .device_state
                                .devices
                                .iter()
                                .find(|d| d.serial.starts_with(&addr))
                                .cloned();
                            if self.device_state.selected_device.is_none() {
                                self.device_state.selected_device =
                                    self.device_state.devices.first().cloned();
                            }
                        } else {
                            self.device_state.selected_device =
                                self.device_state.devices.first().cloned();
                        }
                        self.device_state.signature = None;
                        self.device_state.status_message = if self.device_state.devices.is_empty() {
                            Some(crate::resource::strings::NO_CONNECTED_DEVICE.to_string())
                        } else {
                            None
                        };
                    }
                    Err(err) => {
                        self.device_state.devices.clear();
                        self.device_state.selected_device = None;
                        self.device_state.signature = None;
                        self.device_state.status_message = Some(err);
                    }
                }
            }
            Message::DeviceSelected(device) => {
                self.device_state.selected_device = Some(device);
                self.device_state.signature = None;
                self.device_state.status_message = None;
            }
            Message::DeviceRefreshSignature => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    self.device_state.status_message =
                        Some(crate::resource::strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };

                self.device_state.refreshing_signature = true;
                self.device_state.signature = None;
                self.device_state.status_message =
                    Some(crate::resource::strings::REFRESHING_SIGNATURE.to_string());

                return Task::perform(
                    async move {
                        fetch_framework_signature(&serial).map_err(|err| err.to_string())
                    },
                    Message::DeviceSignatureLoaded,
                );
            }
            Message::DeviceOpenSystemSettings => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    self.device_state.status_message =
                        Some(crate::resource::strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };

                return Task::perform(
                    async move { open_system_settings(&serial).map_err(|e| e.to_string()) },
                    |_| Message::NoOp,
                );
            }
            Message::DeviceOpenDeveloperOptions => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    self.device_state.status_message =
                        Some(crate::resource::strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };

                return Task::perform(
                    async move { open_developer_options(&serial).map_err(|e| e.to_string()) },
                    |_| Message::NoOp,
                );
            }
            Message::DevicePressHome => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    self.device_state.status_message =
                        Some(crate::resource::strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };

                return Task::perform(
                    async move { send_key_event(&serial, KEYCODE_HOME).map_err(|e| e.to_string()) },
                    |_| Message::NoOp,
                );
            }
            Message::DevicePressBack => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    self.device_state.status_message =
                        Some(crate::resource::strings::SELECT_DEVICE_FIRST.to_string());
                    return Task::none();
                };

                return Task::perform(
                    async move { send_key_event(&serial, KEYCODE_BACK).map_err(|e| e.to_string()) },
                    |_| Message::NoOp,
                );
            }
            Message::DeviceSignatureLoaded(result) => {
                self.device_state.refreshing_signature = false;
                match result {
                    Ok(signature) => {
                        self.device_state.status_message = None;
                        self.device_state.signature = Some(signature);
                    }
                    Err(err) => {
                        self.device_state.signature = None;
                        self.device_state.status_message = Some(err);
                    }
                }
            }
            Message::DeviceLoadProps => {
                let serial = self.prop_state.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                self.prop_state.loading_props = true;
                self.prop_state.props.clear();
                self.prop_state.prop_search_query.clear();
                return Task::perform(
                    async move { list_device_props(&serial).map_err(|e| e.to_string()) },
                    Message::DevicePropsLoaded,
                );
            }
            Message::DevicePropsLoaded(result) => {
                self.prop_state.loading_props = false;
                match result {
                    Ok(props) => {
                        self.prop_state.props = props;
                    }
                    Err(err) => {
                        self.prop_state.props.clear();
                        self.device_state.status_message = Some(err);
                    }
                }
            }
            Message::PropSearchChanged(query) => {
                self.prop_state.prop_search_query = query;
            }
            Message::NavigateToDisk => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    return Task::none();
                };
                self.active_page = ActivePage::Disk;
                self.disk_state.device_serial = serial.clone();
                self.disk_state.loading = true;
                self.disk_state.disks.clear();
                self.disk_state.status_message = None;

                if let Ok(Some(val)) = self.db.get_setting("disk_sort") {
                    let mut parts = val.splitn(2, ':');
                    let col = parts.next().unwrap_or("filesystem");
                    let dir = parts.next().unwrap_or("asc");
                    self.disk_state.sort_column = DiskSortColumn::from_key(col).unwrap_or(DiskSortColumn::Filesystem);
                    self.disk_state.sort_direction = SortDirection::from_key(dir).unwrap_or(SortDirection::Asc);
                } else {
                    self.disk_state.sort_column = DiskSortColumn::Filesystem;
                    self.disk_state.sort_direction = SortDirection::Asc;
                }

                return Task::perform(
                    async move { list_disk_info(&serial).map_err(|e| e.to_string()) },
                    Message::DeviceDiskInfoLoaded,
                );
            }
            Message::DeviceLoadDiskInfo => {
                let serial = self.disk_state.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                self.disk_state.loading = true;
                self.disk_state.disks.clear();
                self.disk_state.status_message = None;
                return Task::perform(
                    async move { list_disk_info(&serial).map_err(|e| e.to_string()) },
                    Message::DeviceDiskInfoLoaded,
                );
            }
            Message::DeviceDiskInfoLoaded(result) => {
                self.disk_state.loading = false;
                match result {
                    Ok(disks) => {
                        self.disk_state.disks = disks;
                        self.disk_state.status_message = None;
                    }
                    Err(err) => {
                        self.disk_state.disks.clear();
                        self.disk_state.status_message = Some(err);
                    }
                }
            }
            Message::DeviceWifiDialogOpen => {
                self.device_state.wifi_history = self.db.get_wifi_addresses().unwrap_or_default();
                self.device_state.wifi_dialog_open = true;
                self.device_state.wifi_ip_input.clear();
                self.device_state.wifi_error = None;
                self.device_state.wifi_connecting = false;
            }
            Message::DeviceWifiDialogClose => {
                self.device_state.wifi_dialog_open = false;
                self.device_state.wifi_error = None;
                self.device_state.wifi_connecting = false;
            }
            Message::DeviceWifiIpChanged(ip) => {
                self.device_state.wifi_ip_input = ip;
            }
            Message::DeviceWifiSelected(addr) => {
                self.device_state.wifi_ip_input = addr.clone();
                self.device_state.wifi_connecting = true;
                self.device_state.wifi_error = None;
                return Task::perform(
                    async move { connect_adb_wifi(&addr).map_err(|e| e.to_string()) },
                    Message::DeviceWifiConnected,
                );
            }
            Message::DeviceWifiConnect => {
                let ip = self.device_state.wifi_ip_input.trim().to_string();
                if ip.is_empty() {
                    self.device_state.wifi_error = Some(strings::ERR_WIFI_IP_EMPTY.to_string());
                    return Task::none();
                }
                self.device_state.wifi_connecting = true;
                self.device_state.wifi_error = None;
                return Task::perform(
                    async move { connect_adb_wifi(&ip).map_err(|e| e.to_string()) },
                    Message::DeviceWifiConnected,
                );
            }
            Message::DeviceWifiConnected(result) => {
                self.device_state.wifi_connecting = false;
                match result {
                    Ok(addr) => {
                        let _ = self.db.save_wifi_address(&addr);
                        self.device_state.wifi_dialog_open = false;
                        self.device_state.wifi_error = None;
                        self.device_state.pending_wifi_addr = Some(addr);
                        return self.load_devices_task();
                    }
                    Err(err) => {
                        self.device_state.wifi_error = Some(err);
                    }
                }
            }
            Message::StartupLoadLaunchers => {
                return self.load_launchers_task();
            }
            Message::StartupLaunchersLoaded(result) => {
                if let Ok(launchers) = result {
                    self.startup_state.launchers = launchers;
                }
            }
            Message::StartupNameInputChanged(name) => {
                self.startup_state.input_name = name;
            }
            Message::StartupPathInputChanged(path) => {
                self.startup_state.input_path = path;
            }
            Message::StartupStartCreate => {
                self.startup_state.input_name.clear();
                self.startup_state.input_path.clear();
                self.startup_state.editing_id = None;
                self.startup_state.editor_open = true;
            }
            Message::StartupPickFile => {
                return Task::perform(
                    async {
                        let file = rfd::AsyncFileDialog::new()
                            .add_filter(strings::FILE_FILTER_EXECUTABLE, &["exe", "bat", "cmd"])
                            .pick_file()
                            .await;
                        file.map(|f| f.path().to_string_lossy().to_string())
                    },
                    Message::StartupFilePicked,
                );
            }
            Message::StartupFilePicked(path) => {
                if let Some(p) = path {
                    self.startup_state.input_path = p;
                }
            }
            Message::StartupSaveLauncher => {
                let name = self.startup_state.input_name.trim();
                let path = self.startup_state.input_path.trim();
                
                if name.is_empty() || path.is_empty() {
                    return Task::none();
                }

                if let Some(id) = self.startup_state.editing_id {
                    let _ = self.db.update_launcher(id, name, path);
                } else {
                    let _ = self.db.add_launcher(name, path);
                }

                self.startup_state.input_name.clear();
                self.startup_state.input_path.clear();
                self.startup_state.editing_id = None;
                self.startup_state.editor_open = false;
                
                return self.load_launchers_task();
            }
            Message::StartupEditLauncher(id) => {
                if let Some(launcher) = self.startup_state.launchers.iter().find(|l| l.id == id) {
                    self.startup_state.input_name = launcher.name.clone();
                    self.startup_state.input_path = launcher.path.clone();
                    self.startup_state.editing_id = Some(id);
                    self.startup_state.editor_open = true;
                }
            }
            Message::StartupCancelEdit => {
                self.startup_state.input_name.clear();
                self.startup_state.input_path.clear();
                self.startup_state.editing_id = None;
                self.startup_state.editor_open = false;
            }
            Message::StartupDeleteLauncher(id) => {
                let _ = self.db.delete_launcher(id);
                return self.load_launchers_task();
            }
            Message::StartupLaunchProgram(path) => {
                let _ = crate::platform::new_command(&path).spawn();
            }
            Message::NavigateToRuntime => {
                let Some(serial) = self
                    .device_state
                    .selected_device
                    .as_ref()
                    .map(|d| d.serial.clone())
                else {
                    return Task::none();
                };
                self.active_page = ActivePage::Runtime;
                self.runtime_state.device_serial = serial.clone();
                self.runtime_state.info = None;
                self.runtime_state.loading = true;
                self.runtime_state.status_message = Some(strings::LOADING_RUNTIME_INFO.to_string());
                self.runtime_state.proc_search_query.clear();
                self.runtime_state.packages.clear();
                self.runtime_state.packages_loading = true;
                self.runtime_state.kill_result = None;

                if let Ok(Some(val)) = self.db.get_setting("runtime_refresh_interval") {
                    if let Ok(interval) = val.parse::<f64>() {
                        self.runtime_state.refresh_interval = interval;
                    }
                }

                if let Ok(Some(val)) = self.db.get_setting("runtime_proc_sort") {
                    let mut parts = val.splitn(2, ':');
                    let col = parts.next().unwrap_or("pid");
                    let dir = parts.next().unwrap_or("asc");
                    self.runtime_state.sort_column = SortColumn::from_key(col).unwrap_or(SortColumn::Pid);
                    self.runtime_state.sort_direction = SortDirection::from_key(dir).unwrap_or(SortDirection::Asc);
                } else {
                    self.runtime_state.sort_column = SortColumn::Pid;
                    self.runtime_state.sort_direction = SortDirection::Asc;
                }

                let serial_clone = serial.clone();
                return Task::batch(vec![
                    Task::perform(
                        async move { fetch_runtime_info(&serial).map_err(|e| e.to_string()) },
                        Message::RuntimeInfoLoaded,
                    ),
                    Task::perform(
                        async move { fetch_package_list(&serial_clone).map_err(|e| e.to_string()) },
                        Message::RuntimePackagesLoaded,
                    ),
                ]);
            }
            Message::RuntimeRefreshTick => {
                let serial = self.runtime_state.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                return Task::perform(
                    async move { fetch_runtime_info(&serial).map_err(|e| e.to_string()) },
                    Message::RuntimeInfoLoaded,
                );
            }
            Message::RuntimeInfoLoaded(result) => {
                self.runtime_state.loading = false;
                match result {
                    Ok(info) => {
                        self.runtime_state.info = Some(info);
                        self.runtime_state.status_message = None;
                    }
                    Err(err) => {
                        self.runtime_state.info = None;
                        self.runtime_state.status_message = Some(err);
                    }
                }
            }
            Message::RuntimeIntervalChanged(interval) => {
                self.runtime_state.refresh_interval = interval;
                let _ = self
                    .db
                    .set_setting("runtime_refresh_interval", &interval.to_string());
            }
            Message::RuntimeSearchChanged(query) => {
                self.runtime_state.proc_search_query = query;
            }
            Message::PropSearchClear => {
                self.prop_state.prop_search_query.clear();
            }
            Message::RuntimeSearchClear => {
                self.runtime_state.proc_search_query.clear();
            }
            Message::RuntimeSortChanged(column) => {
                if self.runtime_state.sort_column == column {
                    self.runtime_state.sort_direction = self.runtime_state.sort_direction.toggle();
                } else {
                    self.runtime_state.sort_column = column;
                    self.runtime_state.sort_direction = SortDirection::Asc;
                }
                let key = format!("{}:{}", column.to_key(), self.runtime_state.sort_direction.to_key());
                let _ = self.db.set_setting("runtime_proc_sort", &key);
            }
            Message::RuntimePackagesLoaded(result) => {
                self.runtime_state.packages_loading = false;
                match result {
                    Ok(packages) => {
                        self.runtime_state.packages = packages;
                    }
                    Err(_) => {
                        self.runtime_state.packages.clear();
                    }
                }
            }
            Message::RuntimeKillProcess(package_name) => {
                let serial = self.runtime_state.device_serial.clone();
                if serial.is_empty() {
                    return Task::none();
                }
                return Task::perform(
                    async move {
                        kill_process(&serial, &package_name)
                            .map(|_| package_name)
                            .map_err(|e| e.to_string())
                    },
                    Message::RuntimeKillResult,
                );
            }
            Message::RuntimeKillResult(result) => {
                self.runtime_state.kill_result = Some(result);
            }
            Message::DiskSortChanged(column) => {
                if self.disk_state.sort_column == column {
                    self.disk_state.sort_direction = self.disk_state.sort_direction.toggle();
                } else {
                    self.disk_state.sort_column = column;
                    self.disk_state.sort_direction = SortDirection::Asc;
                }
                let key = format!("{}:{}", column.to_key(), self.disk_state.sort_direction.to_key());
                let _ = self.db.set_setting("disk_sort", &key);
            }
            Message::NavigateToApk => {
                self.active_page = ActivePage::Apk;
                self.apk_state.apk_path.clear();
                self.apk_state.signature = None;
                self.apk_state.loading = false;
                self.apk_state.status_message = None;
            }
            Message::ApkPickFile => {
                return Task::perform(
                    async {
                        let file = rfd::AsyncFileDialog::new()
                            .add_filter(strings::FILE_FILTER_APK, &["apk"])
                            .pick_file()
                            .await;
                        file.map(|f| f.path().to_string_lossy().to_string())
                    },
                    Message::ApkFilePicked,
                );
            }
            Message::ApkFilePicked(path) => {
                if let Some(p) = path {
                    self.apk_state.apk_path = p.clone();
                    self.apk_state.loading = true;
                    self.apk_state.signature = None;
                    self.apk_state.status_message = Some(strings::READING_SIGNATURE.to_string());
                    return Task::perform(
                        async move {
                            let path = std::path::Path::new(&p);
                            get_apk_signature(path).map_err(|e| e.to_string())
                        },
                        Message::ApkSignatureLoaded,
                    );
                }
            }
            Message::ApkSignatureLoaded(result) => {
                self.apk_state.loading = false;
                match result {
                    Ok(sig) => {
                        self.apk_state.signature = Some(sig);
                        self.apk_state.status_message = None;
                    }
                    Err(err) => {
                        self.apk_state.signature = None;
                        self.apk_state.status_message = Some(err);
                    }
                }
            }
        }
        Task::none()
    }

    /// 根据当前页面返回对应的视图。
    ///
    /// 入参：
    /// - 无（使用内部状态）。
    ///
    /// 出参：
    /// - `Element<'_, Message>`: 当前页面的 UI 树。
    pub fn view(&self) -> Element<'_, Message> {
        match self.active_page {
            ActivePage::Home => {
                HomePage::view(self.adb_installed, self.keytool_installed, self.apksigner_installed)
            }
            ActivePage::Device => DevicePage::view(&self.device_state),
            ActivePage::Prop => PropPage::view(&self.prop_state),
            ActivePage::Disk => DiskPage::view(&self.disk_state),
            ActivePage::Runtime => RuntimePage::view(&self.runtime_state),
            ActivePage::Startup => StartupPage::view(&self.startup_state),
            ActivePage::Apk => ApkPage::view(&self.apk_state),
        }
    }

    /// 返回应用订阅；当前无后台订阅。
    ///
    /// 入参：
    /// - 无。
    ///
    /// 出参：
    /// - `iced::Subscription<Message>`: 订阅对象。
    pub fn subscription(&self) -> iced::Subscription<Message> {
        match self.active_page {
            ActivePage::Runtime => {
                let interval = self.runtime_state.refresh_interval;
                iced::time::every(std::time::Duration::from_secs_f64(interval))
                    .map(|_| Message::RuntimeRefreshTick)
            }
            _ => iced::Subscription::none(),
        }
    }

    /// 异步加载设备列表，并更新设备页加载状态。
    ///
    /// 入参：
    /// - 无（使用内部状态）。
    ///
    /// 出参：
    /// - `Task<Message>`: 设备列表加载任务。
    fn load_devices_task(&mut self) -> Task<Message> {
        self.device_state.loading_devices = true;
        self.device_state.refreshing_signature = false;
        self.device_state.signature = None;
        self.device_state.status_message = Some(crate::resource::strings::LOADING_DEVICES.to_string());
        Task::perform(
            async { list_adb_devices().map_err(|err| err.to_string()) },
            Message::DevicesLoaded,
        )
    }

    /// 异步从数据库加载启动器列表。
    ///
    /// 入参：
    /// - 无（使用内部状态）。
    ///
    /// 出参：
    /// - `Task<Message>`: 启动器列表加载任务。
    fn load_launchers_task(&self) -> Task<Message> {
        let db = Arc::clone(&self.db);
        Task::perform(
            async move {
                db.get_launchers().map_err(|e| e.to_string())
            },
            Message::StartupLaunchersLoaded,
        )
    }
}
