use std::{
    collections::HashMap,
    future::pending,
    sync::{Arc, Mutex},
};

use crate::{
    apk::example,
    device::{
        AppIcon, AppInventoryReporter, AppInventoryUpdate, DeviceBackend, DeviceFile, DeviceInfo,
        DevicePermission, DeviceProp, DeviceState, DeviceTask, DiskInfo, FileAccess, FileOperation,
        FileOutcome, InstalledApp, MemCategory, ProcessApps, ProcessDetail, ProcessInfo,
        PullSource, RestartOutcome, RestartableApp, RuntimeInfo, SignatureInfo, StopOutcome,
        TransferCancel, TransferFailure, TransferProgress, TransferReport, TransferReporter,
    },
};

#[derive(Clone, Copy, Default)]
pub enum Scenario {
    #[default]
    Normal,
    Loading,
    Empty,
    Error,
}

/// 进程详情页演示态：正常轮询 / 首次加载挂起 / 抓取失败 / 进程已结束 / 明细稀疏。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum DetailScenario {
    #[default]
    Normal,
    Loading,
    Error,
    Gone,
    Sparse,
}

/// 概览「设备信息」演示态：两组独立加载，PartialError 模拟仅 getprop 组失败。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum OverviewScenario {
    #[default]
    Normal,
    Loading,
    Error,
    WifiDisconnected,
    PartialError,
}

#[derive(Default)]
pub struct DemoDeviceBackend {
    pub executor: Option<gpui_kit::gpui::BackgroundExecutor>,
    pub devices: Mutex<Scenario>,
    pub props: Mutex<Scenario>,
    pub signature: Mutex<Scenario>,
    pub disks: Mutex<Scenario>,
    pub files: Mutex<Scenario>,
    trees: Mutex<HashMap<String, HashMap<String, DeviceFile>>>,
    pub apps: Mutex<Scenario>,
    pub app_names_loading: Mutex<bool>,
    pub transfer_failure: Mutex<bool>,
    pub runtime: Mutex<Scenario>,
    pub wifi: Mutex<Scenario>,
    pub overview: Mutex<OverviewScenario>,
    /// 模拟拔线：设备从列表消失，且所有按序列号的命令返回 adb 断联标记。
    pub unplugged: Mutex<bool>,
    wifi_addresses: Arc<Mutex<Option<Vec<String>>>>,
    pub detail: Mutex<DetailScenario>,
    detail_calls: Mutex<u32>,
    settings: Mutex<HashMap<String, String>>,
    stopped: Mutex<Vec<(String, String)>>,
    demo_app_pids: Mutex<HashMap<String, u32>>,
}

impl DemoDeviceBackend {
    fn is_unplugged(&self) -> bool {
        *self.unplugged.lock().unwrap()
    }

    /// Dock 切换演示态时重置抓取计数，让 Gone 等按次分支可重复演示。
    pub fn reset_detail_tick(&self) {
        *self.detail_calls.lock().unwrap() = 0;
    }

    /// 演示传输逐项上报进度。失败模式下最后一项失败，便于查看批量汇总。
    fn simulate_transfer(
        &self,
        names: Vec<String>,
        progress: TransferReporter,
        cancel: TransferCancel,
    ) -> DeviceTask<'static, TransferReport> {
        let executor = self.executor.clone().unwrap();
        let fail = *self.transfer_failure.lock().unwrap();
        Box::pin(async move {
            let total = names.len();
            let mut report = TransferReport::default();
            for (index, name) in names.into_iter().enumerate() {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    report.cancelled = true;
                    break;
                }
                for step in 0..10 {
                    progress(TransferProgress {
                        done: index,
                        total,
                        current: name.clone(),
                        fraction: Some((step, 10)),
                    });
                    executor.timer(std::time::Duration::from_millis(250)).await;
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        report.cancelled = true;
                        report.failed.push(TransferFailure {
                            name,
                            error: "已取消".into(),
                        });
                        return Ok(report);
                    }
                }
                if fail && index + 1 == total {
                    report.failed.push(TransferFailure {
                        name,
                        error: "设备离线".into(),
                    });
                } else {
                    report.succeeded.push(name);
                }
            }
            Ok(report)
        })
    }
}

fn in_tree(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

fn demo_writable(dir: &str) -> bool {
    in_tree(dir, "/sdcard")
}

fn demo_tree() -> HashMap<String, DeviceFile> {
    let mut tree = HashMap::new();
    let mut add = |dir: &str, entries: &[(&str, bool, u64)]| {
        for (index, &(name, is_dir, size)) in entries.iter().enumerate() {
            tree.insert(
                format!("{}/{name}", dir.trim_end_matches('/')),
                DeviceFile {
                    parent_write_denied: !demo_writable(dir),
                    name: name.into(),
                    is_dir,
                    size,
                    modified: 1_795_551_000 + index as i64 * 60,
                    modified_text: format!("2026-11-24 10:{index:02}:00"),
                    permissions: if is_dir { "drwxr-xr-x" } else { "-rw-r--r--" }.into(),
                },
            );
        }
    };
    add(
        "/",
        &[
            ("sdcard", true, 0),
            ("data", true, 0),
            ("system", true, 0),
            (".hidden", false, 128),
        ],
    );
    add(
        "/sdcard",
        &[
            ("Download", true, 0),
            ("DCIM", true, 0),
            ("Documents", true, 0),
            ("说明.txt", false, 2048),
        ],
    );
    add(
        "/sdcard/Download",
        &[
            ("demo.apk", false, 14_680_064),
            ("invalid.apk", false, 1024),
            ("文件 名称.txt", false, 256),
        ],
    );
    add("/sdcard/DCIM", &[("Camera", true, 0)]);
    add("/system", &[("build.prop", false, 8765), ("app", true, 0)]);
    tree
}

impl DeviceBackend for DemoDeviceBackend {
    fn installed_apps<'a>(
        &self,
        serial: &'a str,
        mut report: AppInventoryReporter,
    ) -> DeviceTask<'a, ()> {
        let scenario = *self.apps.lock().unwrap();
        let names_loading = *self.app_names_loading.lock().unwrap();
        let unplugged = self.is_unplugged();
        Box::pin(async move {
            if unplugged {
                return Err(unplugged_adb_error(serial));
            }
            match scenario {
                Scenario::Normal => {
                    let extra = if serial == example::DEVICE {
                        ("com.android.camera2", "相机")
                    } else {
                        ("com.android.documentsui", "文件")
                    };
                    let mut packages = [
                        ("android", "Android 系统"),
                        ("com.android.settings", "设置"),
                        ("com.example.fkatool", "FkaTool 示例"),
                        extra,
                    ];
                    packages.sort_unstable();
                    if !report(AppInventoryUpdate::Packages {
                        user: 0,
                        apps: packages
                            .iter()
                            .map(|&(package, _)| InstalledApp {
                                package: package.into(),
                                name: None,
                                system: !package.starts_with("com.example."),
                            })
                            .collect(),
                    }) {
                        return Ok(());
                    }
                    let count = if names_loading { 1 } else { packages.len() };
                    if report(AppInventoryUpdate::Names(
                        packages[..count]
                            .iter()
                            .map(|(package, name)| ((*package).into(), (*name).into()))
                            .collect(),
                    )) && names_loading
                    {
                        pending().await
                    } else {
                        Ok(())
                    }
                }
                Scenario::Loading => pending().await,
                Scenario::Empty => {
                    report(AppInventoryUpdate::Packages {
                        user: 0,
                        apps: Vec::new(),
                    });
                    Ok(())
                }
                Scenario::Error => Err("无法读取已安装的应用".into()),
            }
        })
    }

    fn clear_app_data(&self, _: &str, _: &str, _: u32) -> Result<(), String> {
        Ok(())
    }

    fn uninstall_app(&self, _: &str, _: &str, _: u32) -> Result<(), String> {
        Ok(())
    }

    fn app_icons<'a>(
        &self,
        _: &'a str,
        packages: &'a [String],
    ) -> DeviceTask<'a, Vec<Option<AppIcon>>> {
        Box::pin(async move {
            use gpui_kit::gpui::{Image, ImageFormat};
            Ok(packages
                .iter()
                .map(|package| {
                    (package == "com.example.fkatool").then(|| {
                        std::sync::Arc::new(Image::from_bytes(
                            ImageFormat::Png,
                            include_bytes!("../../../assets/image/app/icon_fkatool_small.png")
                                .to_vec(),
                        ))
                    })
                })
                .collect())
        })
    }

    fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>> {
        let scenario = *self.devices.lock().unwrap();
        let unplugged = self.is_unplugged();
        Box::pin(async move {
            if unplugged {
                return Ok(Vec::new());
            }
            match scenario {
                Scenario::Normal => Ok([
                    (example::DEVICE, DeviceState::Online, Some("Pixel 7")),
                    ("demo-device-02", DeviceState::Online, Some("Pixel 6a")),
                    ("demo-offline", DeviceState::Offline, None),
                    ("demo-unauthorized", DeviceState::Unauthorized, None),
                ]
                .into_iter()
                .map(|(serial, state, model)| DeviceInfo {
                    serial: serial.into(),
                    state,
                    model: model.map(str::to_owned),
                })
                .collect()),
                Scenario::Loading => pending().await,
                Scenario::Empty => Ok(Vec::new()),
                Scenario::Error => Err("ADB 设备列表读取失败".into()),
            }
        })
    }

    fn overview_props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
        let unplugged = self.is_unplugged();
        let scenario = *self.overview.lock().unwrap();
        Box::pin(async move {
            if unplugged {
                return Err(unplugged_adb_error(serial));
            }
            match scenario {
                OverviewScenario::Normal | OverviewScenario::WifiDisconnected => {
                    Ok(sample_properties(serial))
                }
                OverviewScenario::Loading => pending().await,
                OverviewScenario::Error | OverviewScenario::PartialError => {
                    Err("getprop 返回失败".into())
                }
            }
        })
    }

    fn wifi_info<'a>(&self, serial: &'a str) -> DeviceTask<'a, crate::device::WifiInfo> {
        let unplugged = self.is_unplugged();
        let scenario = *self.overview.lock().unwrap();
        Box::pin(async move {
            if unplugged {
                return Err(unplugged_adb_error(serial));
            }
            match scenario {
                OverviewScenario::Normal | OverviewScenario::PartialError => {
                    Ok(crate::device::WifiInfo {
                        ip: Some("192.168.1.36".into()),
                        mac: Some("02:15:b2:00:00:00".into()),
                    })
                }
                OverviewScenario::WifiDisconnected => Ok(crate::device::WifiInfo {
                    ip: None,
                    mac: Some("02:15:b2:00:00:00".into()),
                }),
                OverviewScenario::Loading => pending().await,
                OverviewScenario::Error => Err("dumpsys wifi 返回失败".into()),
            }
        })
    }

    fn props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
        let scenario = *self.props.lock().unwrap();
        let unplugged = self.is_unplugged();
        Box::pin(async move {
            if unplugged {
                return Err(unplugged_adb_error(serial));
            }
            match scenario {
                Scenario::Normal => Ok(sample_properties(serial)),
                Scenario::Loading => pending().await,
                Scenario::Empty => Ok(Vec::new()),
                Scenario::Error => Err("getprop 返回失败".into()),
            }
        })
    }

    fn permissions(&self, serial: &str) -> Result<Vec<DevicePermission>, String> {
        if self.is_unplugged() {
            return Err(unplugged_adb_error(serial));
        }
        match *self.props.lock().unwrap() {
            Scenario::Empty => Ok(Vec::new()),
            Scenario::Error => Err("读取设备权限列表失败".into()),
            _ => Ok(vec![
                DevicePermission {
                    name: "android.permission.CAMERA".into(),
                    package: "android".into(),
                    label: Some("相机".into()),
                    description: None,
                    protection_level: Some("dangerous".into()),
                },
                DevicePermission {
                    name: "android.permission.INTERNET".into(),
                    package: "android".into(),
                    label: Some("访问网络".into()),
                    description: None,
                    protection_level: Some("normal".into()),
                },
            ]),
        }
    }

    fn framework_signature<'a>(
        &self,
        _: &'a str,
        progress: crate::device::SignatureReporter,
    ) -> DeviceTask<'a, SignatureInfo> {
        let executor = self.executor.clone().unwrap();
        let scenario = *self.signature.lock().unwrap();
        Box::pin(async move {
            executor.timer(std::time::Duration::from_millis(400)).await;
            for percent in (0..=100).step_by(5) {
                progress(crate::device::SignatureProgress::Pulling {
                    copied: percent * 400_000,
                    total: Some(40_000_000),
                });
                if percent == 60 && matches!(scenario, Scenario::Loading) {
                    return pending().await;
                }
                executor.timer(std::time::Duration::from_millis(100)).await;
            }
            progress(crate::device::SignatureProgress::Parsing);
            executor.timer(std::time::Duration::from_millis(600)).await;
            if matches!(scenario, Scenario::Error) {
                return Err("获取系统签名失败".into());
            }
            let (sha1, sha256) = example::signature();
            Ok(SignatureInfo {
                sha1,
                sha256,
                pulled_apk_path: "framework-res.apk".into(),
            })
        })
    }

    fn disks<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DiskInfo>> {
        let scenario = *self.disks.lock().unwrap();
        let unplugged = self.is_unplugged();
        Box::pin(async move {
            if unplugged {
                return Err(unplugged_adb_error(serial));
            }
            match scenario {
                Scenario::Normal => Ok([
                    ("/dev/block/dm-0", "2.6G", "2.4G", "200M", "93%", "/system"),
                    ("/dev/block/dm-6", "64G", "31G", "33G", "49%", "/data"),
                    ("tmpfs", "1.9G", "12M", "1.8G", "1%", "/dev"),
                ]
                .into_iter()
                .map(
                    |(filesystem, size, used, available, percent, mount)| DiskInfo {
                        filesystem: filesystem.into(),
                        size: size.into(),
                        used: used.into(),
                        available: available.into(),
                        use_percent: percent.into(),
                        mounted_on: mount.into(),
                    },
                )
                .collect()),
                Scenario::Loading => pending().await,
                Scenario::Empty => Ok(Vec::new()),
                Scenario::Error => Err("df -h 返回失败".into()),
            }
        })
    }

    fn files<'a>(&'a self, serial: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
        let scenario = *self.files.lock().unwrap();
        let unplugged = self.is_unplugged();
        Box::pin(async move {
            if unplugged {
                return Err(unplugged_adb_error(serial));
            }
            match scenario {
                Scenario::Loading => return pending().await,
                Scenario::Error => return Err("读取目录失败：权限不足".into()),
                Scenario::Empty => return Ok(Vec::new()),
                Scenario::Normal => {}
            }
            if path == "/data" {
                return Err("无法访问 /data：权限不足".into());
            }
            let mut trees = self.trees.lock().unwrap();
            let tree = trees.entry(serial.into()).or_insert_with(demo_tree);
            if path != "/" && !tree.get(path).ok_or("目录不存在")?.is_dir {
                return Err("目标不是目录".into());
            }
            Ok(tree
                .iter()
                .filter(|(key, _)| key.rsplit_once('/').unwrap().0 == path.trim_end_matches('/'))
                .map(|(_, file)| file.clone())
                .collect())
        })
    }

    fn pick_local_files(&self) -> Vec<String> {
        vec!["C:\\Demo\\report.pdf".into(), "C:\\Demo\\notes.txt".into()]
    }

    fn pick_local_folders(&self) -> Vec<String> {
        vec!["C:\\Demo\\photos".into()]
    }

    fn pick_local_destination(&self) -> Option<String> {
        Some("C:\\Demo\\Downloads".into())
    }

    fn file_access<'a>(
        &self,
        _: &'a str,
        dir: &'a str,
        path: Option<&'a str>,
    ) -> DeviceTask<'a, FileAccess> {
        let scenario = *self.files.lock().unwrap();
        Box::pin(async move {
            match scenario {
                Scenario::Loading => pending().await,
                Scenario::Error => Err("设备连接中断，无法确认文件权限".into()),
                _ => {
                    let readable = path.is_some_and(|p| !p.starts_with("/data"));
                    Ok(FileAccess {
                        pull: readable,
                        copy: readable,
                        writable: demo_writable(dir),
                    })
                }
            }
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
            self.executor
                .as_ref()
                .unwrap()
                .timer(std::time::Duration::from_millis(500))
                .await;
            if self.is_unplugged() {
                return Err(unplugged_adb_error(serial));
            }
            if *self.transfer_failure.lock().unwrap() || !demo_writable(dir) {
                return Err("权限不足".into());
            }
            let mut trees = self.trees.lock().unwrap();
            let tree = trees.entry(serial.into()).or_insert_with(demo_tree);
            let file = tree.get(source).ok_or("源文件不存在")?;
            let dst = format!("{}/{}", dir.trim_end_matches('/'), file.name);
            if in_tree(&dst, source) || in_tree(source, &dst) {
                return Err("不能操作源路径自身或其子目录".into());
            }
            let mut copies = Vec::new();
            for (path, entry) in tree.iter().filter(|(path, _)| in_tree(path, source)) {
                let key = format!("{dst}{}", &path[source.len()..]);
                if tree
                    .get(&key)
                    .is_some_and(|other| other.is_dir != entry.is_dir)
                {
                    return Err("目标位置存在同名但类型不同的文件或文件夹".into());
                }
                copies.push((
                    key,
                    DeviceFile {
                        parent_write_denied: false,
                        ..entry.clone()
                    },
                ));
            }
            if tree.contains_key(&dst) && !overwrite {
                return Ok(FileOutcome::Conflict);
            }
            tree.extend(copies);
            if op == FileOperation::Move {
                tree.retain(|path, _| !in_tree(path, source));
            }
            Ok(FileOutcome::Complete)
        })
    }

    fn delete_file<'a>(&'a self, serial: &'a str, path: &'a str, _: bool) -> DeviceTask<'a, ()> {
        Box::pin(async move {
            self.executor
                .as_ref()
                .unwrap()
                .timer(std::time::Duration::from_secs(1))
                .await;
            if self.is_unplugged() {
                return Err(unplugged_adb_error(serial));
            }
            if *self.transfer_failure.lock().unwrap() {
                return Err("权限不足".into());
            }
            self.trees
                .lock()
                .unwrap()
                .entry(serial.into())
                .or_insert_with(demo_tree)
                .retain(|key, _| !in_tree(key, path));
            Ok(())
        })
    }

    fn create_dir<'a>(&'a self, serial: &'a str, path: &'a str) -> DeviceTask<'a, ()> {
        Box::pin(async move {
            if self.is_unplugged() {
                return Err(unplugged_adb_error(serial));
            }
            let (parent, name) = path.rsplit_once('/').ok_or("路径无效")?;
            let parent = if parent.is_empty() { "/" } else { parent };
            if !demo_writable(parent) {
                return Err("权限不足".into());
            }
            let mut trees = self.trees.lock().unwrap();
            let tree = trees.entry(serial.into()).or_insert_with(demo_tree);
            if tree.contains_key(path) {
                return Err("目标位置已存在同名文件或文件夹".into());
            }
            if parent != "/" && !tree.get(parent).is_some_and(|entry| entry.is_dir) {
                return Err("目录不存在".into());
            }
            tree.insert(
                path.into(),
                DeviceFile {
                    parent_write_denied: false,
                    name: name.into(),
                    is_dir: true,
                    size: 0,
                    modified: 1_795_551_000,
                    modified_text: "2026-11-24 10:00:00".into(),
                    permissions: "drwxr-xr-x".into(),
                },
            );
            Ok(())
        })
    }

    fn install_apk<'a>(&self, _: &'a str, path: &'a str) -> DeviceTask<'a, ()> {
        let executor = self.executor.clone().unwrap();
        Box::pin(async move {
            executor.timer(std::time::Duration::from_secs(2)).await;
            if path.ends_with("/invalid.apk") {
                Err("INSTALL_FAILED_INVALID_APK".into())
            } else {
                Ok(())
            }
        })
    }

    fn push_files<'a>(
        &self,
        _: &'a str,
        _: &'a str,
        local_paths: Vec<String>,
        progress: TransferReporter,
        cancel: TransferCancel,
    ) -> DeviceTask<'a, TransferReport> {
        let names = local_paths
            .into_iter()
            .map(|path| path.rsplit(['/', '\\']).next().unwrap_or(&path).to_owned())
            .collect();
        self.simulate_transfer(names, progress, cancel)
    }

    fn pull_files<'a>(
        &self,
        _: &'a str,
        sources: Vec<PullSource>,
        _: &'a str,
        progress: TransferReporter,
        cancel: TransferCancel,
    ) -> DeviceTask<'a, TransferReport> {
        let names = sources
            .into_iter()
            .map(|source| {
                source
                    .path
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or(&source.path)
                    .to_string()
            })
            .collect();
        self.simulate_transfer(names, progress, cancel)
    }

    fn runtime<'a>(&self, serial: &'a str) -> DeviceTask<'a, RuntimeInfo> {
        let scenario = *self.runtime.lock().unwrap();
        let unplugged = self.is_unplugged();
        let stopped = self.stopped.lock().unwrap().clone();
        let app_pid = self
            .demo_app_pids
            .lock()
            .unwrap()
            .get(serial)
            .copied()
            .unwrap_or(3975);
        Box::pin(async move {
            if unplugged {
                return Err(unplugged_adb_error(serial));
            }
            match scenario {
                Scenario::Loading => pending().await,
                Scenario::Error => Err("top 返回失败".into()),
                Scenario::Normal | Scenario::Empty => Ok(RuntimeInfo {
                    cpu_user: 18.6,
                    cpu_system: 7.4,
                    cpu_idle: 74.0,
                    mem_total_kb: 8_388_608,
                    mem_used_kb: 4_718_592,
                    mem_free_kb: 3_670_016,
                    processes: [
                        (1842, "system", 12.5, 3.8, "system_server"),
                        (app_pid, "u0_a152", 3.4, 1.2, "com.example.demo"),
                        (4076, "u0_a153", 0.2, 0.5, "com.example.worker"),
                    ]
                    .into_iter()
                    .filter(|(_, _, _, _, name)| {
                        !stopped
                            .iter()
                            .any(|(device, process)| device == serial && process == name)
                    })
                    .map(|(pid, user, cpu_percent, mem_percent, args)| ProcessInfo {
                        pid: pid.to_string(),
                        user: user.into(),
                        cpu_percent,
                        mem_percent,
                        time: "0:04.18".into(),
                        args: args.into(),
                    })
                    .collect(),
                }),
            }
        })
    }

    fn process_apps(&self, _: &str) -> Result<ProcessApps, String> {
        Ok(ProcessApps {
            stoppable: [
                (10152, "com.example.demo".into()),
                (10153, "com.example.worker".into()),
            ]
            .into(),
            restartable: vec![RestartableApp {
                package: "com.example.demo".into(),
                component: "com.example.demo/.MainActivity".into(),
                uid: 10152,
            }],
        })
    }

    fn restart_process(
        &self,
        serial: &str,
        process: &ProcessInfo,
    ) -> Result<RestartOutcome, String> {
        let mut pids = self.demo_app_pids.lock().unwrap();
        let pid = pids.entry(serial.into()).or_insert(3975);
        if process.pid.parse::<u32>() != Ok(*pid)
            || !self
                .process_apps(serial)?
                .restartable
                .iter()
                .any(|app| app.matches(process))
        {
            return Err("进程已变化或启动入口不可用".into());
        }
        *pid += 1;
        Ok(RestartOutcome::Restarted)
    }

    fn kill_process(&self, serial: &str, process: &ProcessInfo) -> Result<StopOutcome, String> {
        let pid = if process.args == "com.example.demo" {
            self.demo_app_pids
                .lock()
                .unwrap()
                .get(serial)
                .copied()
                .unwrap_or(3975)
        } else {
            4076
        };
        let entry = (serial.to_owned(), process.args.clone());
        let mut stopped = self.stopped.lock().unwrap();
        if !self.process_apps(serial)?.can_stop(process)
            || process.pid.parse::<u32>() != Ok(pid)
            || stopped.contains(&entry)
        {
            return Err("进程已变化或无法确认所属应用".into());
        }
        stopped.push(entry);
        Ok(StopOutcome::Stopped)
    }

    fn process_detail<'a>(
        &self,
        _: &'a str,
        process: &'a ProcessInfo,
    ) -> DeviceTask<'a, Option<ProcessDetail>> {
        let scenario = *self.detail.lock().unwrap();
        let call = {
            let mut calls = self.detail_calls.lock().unwrap();
            *calls += 1;
            *calls
        };
        let pid = process.pid.clone();
        let worker = process.args == "com.example.worker";
        Box::pin(async move {
            match scenario {
                DetailScenario::Loading => pending().await,
                DetailScenario::Error => Err("dumpsys meminfo 执行失败：权限不足".into()),
                DetailScenario::Gone => Ok(None),
                DetailScenario::Sparse => Ok(Some(sparse_detail(&pid, worker))),
                DetailScenario::Normal => Ok(Some(sample_detail(&pid, worker, call))),
            }
        })
    }

    fn action(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn connect_wifi<'a>(&self, address: &'a str) -> DeviceTask<'a, String> {
        let scenario = *self.wifi.lock().unwrap();
        let history = self.wifi_addresses.clone();
        Box::pin(async move {
            match scenario {
                Scenario::Loading => pending().await,
                Scenario::Error => Err(format!("无法连接到 {address}")),
                _ => {
                    let address = if address.contains(':') {
                        address.to_string()
                    } else {
                        format!("{address}:5555")
                    };
                    let mut history = history.lock().unwrap();
                    let addresses = history.get_or_insert_with(sample_wifi_addresses);
                    if !addresses.contains(&address) {
                        addresses.push(address.clone());
                    }
                    Ok(address)
                }
            }
        })
    }

    fn wifi_history(&self) -> Vec<String> {
        self.wifi_addresses
            .lock()
            .unwrap()
            .get_or_insert_with(sample_wifi_addresses)
            .clone()
    }

    fn delete_wifi_address(&self, address: &str) -> Result<(), String> {
        self.wifi_addresses
            .lock()
            .unwrap()
            .get_or_insert_with(sample_wifi_addresses)
            .retain(|entry| entry != address);
        Ok(())
    }

    fn setting(&self, key: &str) -> Option<String> {
        self.settings.lock().unwrap().get(key).cloned()
    }

    fn save_setting(&self, key: &str, value: &str) {
        self.settings
            .lock()
            .unwrap()
            .insert(key.into(), value.into());
    }
}

fn sample_wifi_addresses() -> Vec<String> {
    vec![
        "192.168.1.36:5555".into(),
        "10.0.0.88:5555".into(),
        "192.168.8.101:5555".into(),
        "172.20.10.4:5555".into(),
        "192.168.31.120:5555".into(),
        "10.10.5.77:5555".into(),
        "192.168.50.23:5555".into(),
        "192.168.4.18:5555".into(),
        "10.20.30.40:5555".into(),
        "172.16.8.99:5555".into(),
        "192.168.100.7:5555".into(),
        "10.100.2.66:5555".into(),
    ]
}

/// 模拟拔线时 adb 的真实错误格式（serial 夹在中间）；DevicePage 收到失败后用设备列表核实存活。
fn unplugged_adb_error(serial: &str) -> String {
    format!("adb.exe: device '{serial}' not found")
}

fn sample_properties(serial: &str) -> Vec<DeviceProp> {
    let model = if serial == example::DEVICE {
        "Pixel 7"
    } else {
        "Pixel 6a"
    };
    [
        ("ro.product.model", model),
        ("ro.serialno", serial),
        ("ro.build.version.release", "15"),
        ("ro.product.cpu.abi", "arm64-v8a"),
        ("ro.build.type", "user"),
        (
            "ro.build.fingerprint",
            "google/panther/panther:15/AP4A/1:user/release-keys",
        ),
    ]
    .into_iter()
    .map(|(key, value)| DeviceProp {
        key: key.into(),
        value: value.into(),
    })
    .collect()
}

/// 轮询演示用的小幅波动：按抓取次数在 ±4% 内抖动，模拟真实内存增长。
fn jitter(kb: u64, call: u32, seed: u64) -> u64 {
    if call == 0 {
        return kb;
    }
    let delta = ((call as u64 + seed) % 9) as i64 - 4;
    ((kb as i64) * (100 + delta) / 100) as u64
}

fn category(name: &str, pss: u64, pd: u64, pc: u64, swap: u64) -> MemCategory {
    MemCategory {
        name: name.into(),
        pss_kb: pss,
        private_dirty_kb: pd,
        private_clean_kb: pc,
        swap_pss_kb: swap,
    }
}

/// 正常明细：数值参考真实 `dumpsys meminfo` 应用进程输出。
fn sample_detail(pid: &str, worker: bool, call: u32) -> ProcessDetail {
    let rows: &[(&str, u64, u64, u64, u64)] = if worker {
        &[
            ("Java Heap", 7168, 7168, 0, 32),
            ("Native Heap", 10496, 10368, 128, 64),
            (".so mmap", 2304, 32, 2048, 16),
            (".jar mmap", 768, 0, 640, 8),
            (".apk mmap", 1024, 0, 896, 4),
            (".dex mmap", 1536, 0, 1408, 12),
            (".art mmap", 1024, 512, 256, 24),
            ("Unknown", 5632, 5376, 256, 96),
            (".stack", 256, 256, 0, 0),
            ("EGL mtrack", 1536, 1536, 0, 0),
            ("TOTAL", 31744, 25248, 5632, 256),
        ]
    } else {
        &[
            ("Java Heap", 28672, 28672, 0, 128),
            ("Native Heap", 41980, 41472, 512, 256),
            (".so mmap", 9216, 128, 8192, 64),
            (".jar mmap", 3072, 0, 2560, 32),
            (".apk mmap", 4096, 0, 3584, 16),
            (".ttf mmap", 512, 0, 512, 0),
            (".dex mmap", 6144, 0, 5632, 48),
            (".oat mmap", 1536, 0, 1280, 8),
            (".art mmap", 4096, 2048, 1024, 96),
            ("Other mmap", 1024, 256, 512, 12),
            ("Unknown", 22528, 21504, 1024, 384),
            (".stack", 1024, 1024, 0, 0),
            ("EGL mtrack", 32768, 32768, 0, 0),
            ("Ashmem", 256, 256, 0, 0),
            ("Other dev", 128, 128, 0, 0),
            ("TOTAL", 157052, 128256, 24320, 1044),
        ]
    };
    let base = if worker {
        (7168, 10496, 6656, 256, 1536, 5632, 31744)
    } else {
        (28672, 41980, 29696, 1024, 32768, 22912, 157052)
    };
    ProcessDetail {
        user: if worker { "u0_a153" } else { "u0_a152" }.into(),
        uid: Some(if worker { 10153 } else { 10152 }),
        cpu_percent: if worker { 0.2 } else { 3.4 },
        rss_kb: jitter(if worker { 45_312 } else { 214_532 }, call, 1),
        threads: if worker { 18 } else { 42 },
        vm_swap_kb: if worker { 1_024 } else { 8_192 },
        start_time: if worker { "10:31:07" } else { "10:24:31" }.into(),
        cmdline: format!("/system/bin/app_process64 pid={pid}"),
        java_heap_kb: jitter(base.0, call, 2),
        native_heap_kb: jitter(base.1, call, 3),
        code_kb: jitter(base.2, call, 4),
        stack_kb: jitter(base.3, call, 5),
        graphics_kb: jitter(base.4, call, 6),
        system_kb: jitter(base.5, call, 7),
        total_pss_kb: jitter(base.6, call, 8),
        categories: rows
            .iter()
            .enumerate()
            .map(|(index, &(name, pss, pd, pc, swap))| {
                category(name, jitter(pss, call, index as u64), pd, pc, swap)
            })
            .collect(),
    }
}

/// 类别稀疏演示：只有 Unknown / .stack / TOTAL 三行。
fn sparse_detail(pid: &str, worker: bool) -> ProcessDetail {
    let mut detail = sample_detail(pid, worker, 0);
    detail
        .categories
        .retain(|row| matches!(row.name.as_str(), "Unknown" | ".stack" | "TOTAL"));
    detail.categories = detail
        .categories
        .iter()
        .map(|row| category(&row.name, row.pss_kb, row.private_dirty_kb, 0, 0))
        .collect();
    detail.java_heap_kb = 0;
    detail.native_heap_kb = 0;
    detail.graphics_kb = 0;
    detail
}
