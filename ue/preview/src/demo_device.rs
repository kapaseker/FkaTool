use std::{collections::HashMap, future::pending, sync::Mutex};

use crate::{
    apk::example,
    device::{
        DeviceBackend, DeviceFile, DeviceInfo, DevicePermission, DeviceProp, DeviceState,
        DeviceTask, DiskInfo, ProcessInfo, PullSource, RuntimeInfo, SignatureInfo, TransferCancel,
        TransferFailure, TransferProgress, TransferReport, TransferReporter,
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

#[derive(Default)]
pub struct DemoDeviceBackend {
    pub executor: Option<gpui_kit::gpui::BackgroundExecutor>,
    pub devices: Mutex<Scenario>,
    pub props: Mutex<Scenario>,
    pub signature: Mutex<Scenario>,
    pub disks: Mutex<Scenario>,
    pub files: Mutex<Scenario>,
    pub runtime: Mutex<Scenario>,
    pub wifi: Mutex<Scenario>,
    settings: Mutex<HashMap<String, String>>,
    stopped: Mutex<Vec<(String, String)>>,
}

impl DemoDeviceBackend {
    /// 演示传输：逐项模拟耗时并上报进度，Scenario::Error 时全部失败，支持取消。
    fn simulate_transfer(
        &self,
        op: &'static str,
        names: Vec<String>,
        progress: TransferReporter,
        cancel: TransferCancel,
    ) -> DeviceTask<'static, TransferReport> {
        let executor = self.executor.clone().unwrap();
        let scenario = *self.files.lock().unwrap();
        Box::pin(async move {
            let total = names.len();
            let mut report = TransferReport::default();
            for (index, name) in names.into_iter().enumerate() {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    report.cancelled = true;
                    break;
                }
                progress(TransferProgress {
                    done: index,
                    total,
                    current: name.clone(),
                });
                executor.timer(std::time::Duration::from_millis(400)).await;
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    report.cancelled = true;
                    report.failed.push(TransferFailure {
                        name,
                        error: "已取消".into(),
                    });
                    break;
                }
                if matches!(scenario, Scenario::Error) {
                    report.failed.push(TransferFailure {
                        name,
                        error: format!("adb {op} 失败：设备离线"),
                    });
                } else {
                    report.succeeded.push(name);
                }
            }
            Ok(report)
        })
    }
}

impl DeviceBackend for DemoDeviceBackend {
    fn devices(&self) -> DeviceTask<'_, Vec<DeviceInfo>> {
        let scenario = *self.devices.lock().unwrap();
        Box::pin(async move {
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
        Box::pin(async move { Ok(sample_properties(serial)) })
    }

    fn props<'a>(&self, serial: &'a str) -> DeviceTask<'a, Vec<DeviceProp>> {
        let scenario = *self.props.lock().unwrap();
        Box::pin(async move {
            match scenario {
                Scenario::Normal => Ok(sample_properties(serial)),
                Scenario::Loading => pending().await,
                Scenario::Empty => Ok(Vec::new()),
                Scenario::Error => Err("getprop 返回失败".into()),
            }
        })
    }

    fn permissions(&self, _: &str) -> Result<Vec<DevicePermission>, String> {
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

    fn disks<'a>(&self, _: &'a str) -> DeviceTask<'a, Vec<DiskInfo>> {
        let scenario = *self.disks.lock().unwrap();
        Box::pin(async move {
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

    fn files<'a>(&self, _: &'a str, path: &'a str) -> DeviceTask<'a, Vec<DeviceFile>> {
        let scenario = *self.files.lock().unwrap();
        Box::pin(async move {
            match scenario {
                Scenario::Loading => return pending().await,
                Scenario::Error => return Err("读取目录失败：权限不足".into()),
                Scenario::Empty => return Ok(Vec::new()),
                Scenario::Normal => {}
            }
            let entries: &[(&str, bool, u64)] = match path {
                "/" => &[
                    ("sdcard", true, 0),
                    ("data", true, 0),
                    ("system", true, 0),
                    (".hidden", false, 128),
                ],
                "/sdcard" => &[
                    ("Download", true, 0),
                    ("DCIM", true, 0),
                    ("Documents", true, 0),
                    ("说明.txt", false, 2048),
                ],
                "/sdcard/Download" => &[
                    ("demo.apk", false, 14_680_064),
                    ("文件 名称.txt", false, 256),
                ],
                "/sdcard/DCIM" => &[("Camera", true, 0)],
                "/system" => &[("build.prop", false, 8765), ("app", true, 0)],
                "/data" => return Err("无法访问 /data：权限不足".into()),
                "/sdcard/Documents" | "/sdcard/DCIM/Camera" | "/system/app" => &[],
                "/sdcard/说明.txt"
                | "/sdcard/Download/demo.apk"
                | "/system/build.prop"
                | "/.hidden"
                | "/sdcard/Download/文件 名称.txt" => return Err("目标不是目录".into()),
                _ => return Err("目录不存在".into()),
            };
            Ok(entries
                .iter()
                .enumerate()
                .map(|(index, &(name, is_dir, size))| DeviceFile {
                    name: name.into(),
                    is_dir,
                    size,
                    modified: 1_795_551_000 + index as i64 * 60,
                    modified_text: format!("2026-11-24 10:{index:02}:00"),
                    permissions: if is_dir { "drwxr-xr-x" } else { "-rw-r--r--" }.into(),
                })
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

    fn pullable<'a>(&self, _: &'a str, path: &'a str) -> DeviceTask<'a, bool> {
        let scenario = *self.files.lock().unwrap();
        Box::pin(async move {
            match scenario {
                Scenario::Loading => pending().await,
                Scenario::Error => Err("设备连接中断，无法确认拉取资格".into()),
                // 演示规则：/data 下的路径无拉取权限，其余可拉取。
                _ => Ok(!path.starts_with("/data")),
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
        self.simulate_transfer("push", local_paths, progress, cancel)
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
        self.simulate_transfer("pull", names, progress, cancel)
    }

    fn runtime<'a>(&self, serial: &'a str) -> DeviceTask<'a, RuntimeInfo> {
        let scenario = *self.runtime.lock().unwrap();
        let stopped = self.stopped.lock().unwrap().clone();
        Box::pin(async move {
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
                        ("1842", "system", 12.5, 3.8, "system_server"),
                        ("3975", "u0_a152", 3.4, 1.2, "com.example.demo"),
                    ]
                    .into_iter()
                    .filter(|(_, _, _, _, name)| {
                        !stopped
                            .iter()
                            .any(|(device, process)| device == serial && process == name)
                    })
                    .map(|(pid, user, cpu_percent, mem_percent, args)| ProcessInfo {
                        pid: pid.into(),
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

    fn load_packages(&self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn kill_process(&self, serial: &str, name: &str) -> Result<(), String> {
        self.stopped
            .lock()
            .unwrap()
            .push((serial.into(), name.into()));
        Ok(())
    }

    fn action(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn connect_wifi<'a>(&self, address: &'a str) -> DeviceTask<'a, String> {
        let scenario = *self.wifi.lock().unwrap();
        Box::pin(async move {
            match scenario {
                Scenario::Loading => pending().await,
                Scenario::Error => Err(format!("无法连接到 {address}")),
                _ => Ok(address.into()),
            }
        })
    }

    fn wifi_history(&self) -> Vec<String> {
        vec!["192.168.1.36:5555".into(), "10.0.0.88:5555".into()]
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
