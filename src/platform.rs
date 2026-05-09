use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, anyhow, bail};
use crate::resource::strings;

/// 检测本机 `PATH` 中是否可用 `adb`（`where adb`）
///
/// 入参：
/// - 无。
///
/// 出参：
/// - `bool`: `true` 表示可用，`false` 表示不可用。
pub fn adb_installed() -> bool {
    tool_installed("adb")
}

/// 检测本机 `PATH` 中是否可用 `keytool`。
///
/// 入参：
/// - 无。
///
/// 出参：
/// - `bool`: `true` 表示可用，`false` 表示不可用。
pub fn keytool_installed() -> bool {
    tool_installed("keytool")
}

/// 检测本机 `PATH` 中是否可用 `apksigner`。
///
/// 入参：
/// - 无。
///
/// 出参：
/// - `bool`: `true` 表示可用，`false` 表示不可用。
pub fn apksigner_installed() -> bool {
    tool_installed("apksigner")
}

/// 通用命令可用性检测（Windows 下通过 `where`）。
///
/// 入参：
/// - `tool`: 需要检测的命令名。
///
/// 出参：
/// - `bool`: `true` 表示命令可执行，`false` 表示不可执行。
fn tool_installed(tool: &str) -> bool {
    Command::new("cmd")
        .args(["/c", "where", tool])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// 设备信息，目前仅包含设备序列号。
pub struct DeviceInfo {
    pub serial: String,
}

impl fmt::Display for DeviceInfo {
    /// 将设备信息格式化为可读文本。
    ///
    /// 入参：
    /// - `f`: 格式化输出器。
    ///
    /// 出参：
    /// - `fmt::Result`: 格式化结果。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.serial)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// 设备属性键值对。
pub struct DeviceProp {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// 系统签名信息，包含摘要与拉取后的文件路径。
pub struct SignatureInfo {
    pub sha1: String,
    pub sha256: String,
    pub pulled_apk_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
/// 磁盘分区信息。
pub struct DiskInfo {
    pub filesystem: String,
    pub size: String,
    pub used: String,
    pub available: String,
    pub use_percent: String,
    pub mounted_on: String,
}

/// 执行 `adb devices` 并解析在线设备列表。
///
/// 入参：
/// - 无。
///
/// 出参：
/// - `Result<Vec<DeviceInfo>>`: 成功返回在线设备集合，失败返回命令或解析错误。
pub fn list_adb_devices() -> Result<Vec<DeviceInfo>> {
    let output = Command::new("adb")
        .arg("devices")
        .output()
        .context(strings::ERR_RUN_ADB_DEVICES_FAILED)?;
    if !output.status.success() {
        let message = strings::ERR_ADB_DEVICES_NON_ZERO
            .replace("{}", String::from_utf8_lossy(&output.stderr).trim());
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let devices = stdout
        .lines()
        .skip(1)
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let mut parts = trimmed.split_whitespace();
            let serial = parts.next()?;
            let status = parts.next()?;
            if status == "device" {
                Some(DeviceInfo {
                    serial: serial.to_string(),
                })
            } else {
                None
            }
        })
        .collect();

    Ok(devices)
}

/// 通过 ADB 启动设备的系统设置界面。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<()>`: 成功返回空值，失败返回执行错误。
pub fn open_system_settings(serial: &str) -> Result<()> {
    let output = Command::new("adb")
        .args(["-s", serial, "shell", "am", "start", "-n", "com.android.settings/.Settings"])
        .output()
        .context(strings::ERR_OPEN_SYSTEM_SETTINGS_FAILED)?;
    if !output.status.success() {
        let message = strings::ERR_OPEN_SYSTEM_SETTINGS_NON_ZERO
            .replace("{}", String::from_utf8_lossy(&output.stderr).trim());
        bail!(message);
    }
    Ok(())
}

/// 通过 ADB 启动设备的开发者选项界面。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<()>`: 成功返回空值，失败返回执行错误。
pub fn open_developer_options(serial: &str) -> Result<()> {
    let output = Command::new("adb")
        .args(["-s", serial, "shell", "am", "start", "-a", "android.settings.APPLICATION_DEVELOPMENT_SETTINGS"])
        .output()
        .context(strings::ERR_OPEN_DEVELOPER_OPTIONS_FAILED)?;
    if !output.status.success() {
        let message = strings::ERR_OPEN_DEVELOPER_OPTIONS_NON_ZERO
            .replace("{}", String::from_utf8_lossy(&output.stderr).trim());
        bail!(message);
    }
    Ok(())
}

/// 执行 `adb -s <serial> shell getprop` 并解析设备属性列表。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<Vec<DeviceProp>>`: 成功返回属性键值对集合，失败返回命令或解析错误。
pub fn list_device_props(serial: &str) -> Result<Vec<DeviceProp>> {
    let output = Command::new("adb")
        .args(["-s", serial, "shell", "getprop"])
        .output()
        .context(strings::ERR_RUN_ADB_GETPROP_FAILED)?;
    if !output.status.success() {
        let message = strings::ERR_ADB_GETPROP_NON_ZERO
            .replace("{}", String::from_utf8_lossy(&output.stderr).trim());
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let props = stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let rest = trimmed.strip_prefix('[')?;
            let (key, rest2) = rest.split_once(']')?;
            let rest3 = rest2.strip_prefix(": [")?;
            let value = rest3.strip_suffix(']')?;
            if value.is_empty() {
                return None;
            }
            Some(DeviceProp {
                key: key.to_string(),
                value: value.to_string(),
            })
        })
        .collect();

    Ok(props)
}

/// 拉取设备系统框架包并解析签名摘要。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<SignatureInfo>`: 成功返回签名信息，失败返回拉取或解析错误。
pub fn fetch_framework_signature(serial: &str) -> Result<SignatureInfo> {
    let apk_path = pull_framework_res(serial)?;
    let (sha1, sha256) = read_apk_fingerprint(&apk_path)?;
    Ok(SignatureInfo {
        sha1,
        sha256,
        pulled_apk_path: apk_path,
    })
}

/// 从指定设备拉取 `framework-res.apk` 到本地临时目录。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<PathBuf>`: 成功返回本地 APK 路径，失败返回拉取错误。
fn pull_framework_res(serial: &str) -> Result<PathBuf> {
    let cwd = std::env::current_dir().context(strings::ERR_READ_CURRENT_DIR_FAILED)?;
    let device_dir = cwd.join("temp").join(sanitize_device_dir_name(serial));
    std::fs::create_dir_all(&device_dir).with_context(|| {
        strings::ERR_CREATE_DIR_FAILED.replace("{}", &device_dir.display().to_string())
    })?;

    let target_path = device_dir.join("framework-res.apk");
    let output = Command::new("adb")
        .args([
            "-s",
            serial,
            "pull",
            "/system/framework/framework-res.apk",
            target_path.to_string_lossy().as_ref(),
        ])
        .output()
        .with_context(|| strings::ERR_PULL_FRAMEWORK_FAILED.replace("{serial}", serial))?;

    if !output.status.success() {
        let message = strings::ERR_PULL_FRAMEWORK_NON_ZERO
            .replacen("{}", serial, 1)
            .replacen("{}", String::from_utf8_lossy(&output.stderr).trim(), 1);
        bail!(message);
    }

    Ok(target_path)
}

/// 公开接口：读取 APK 文件的 SHA1 与 SHA256 签名。
///
/// 入参：
/// - `apk_path`: 目标 APK 文件路径。
///
/// 出参：
/// - `Result<(String, String)>`: 成功返回 `(sha1, sha256)`，失败返回读取或解析错误。
pub fn get_apk_signature(apk_path: &Path) -> Result<(String, String)> {
    read_apk_fingerprint(apk_path)
}

/// 优先使用 apksigner，失败后回退到 keytool 读取签名。
///
/// 入参：
/// - `apk_path`: 目标 APK 文件路径。
///
/// 出参：
/// - `Result<(String, String)>`: 成功返回 `(sha1, sha256)`，失败返回读取或解析错误。
fn read_apk_fingerprint(apk_path: &Path) -> Result<(String, String)> {
    let apksigner_output = Command::new("apksigner")
        .args(["verify", "--print-certs", apk_path.to_string_lossy().as_ref()])
        .output();

    if let Ok(output) = apksigner_output {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(result) = parse_sha1_sha256(&stdout) {
                return Ok(result);
            }
        }
    }

    let keytool_output = Command::new("keytool")
        .args(["-printcert", "-jarfile", apk_path.to_string_lossy().as_ref()])
        .output()
        .context(strings::ERR_RUN_KEYTOOL_FAILED)?;

    if !keytool_output.status.success() {
        let message = strings::ERR_READ_SIGNATURE_FAILED
            .replace("{}", String::from_utf8_lossy(&keytool_output.stderr).trim());
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&keytool_output.stdout);
    parse_sha1_sha256(&stdout).ok_or_else(|| anyhow!(strings::ERR_PARSE_SHA_FAILED))
}

/// 从工具输出文本中提取 SHA1 与 SHA256 值。
///
/// 入参：
/// - `text`: 待解析的命令输出文本。
///
/// 出参：
/// - `Option<(String, String)>`: 成功返回 `(sha1, sha256)`，失败返回 `None`。
fn parse_sha1_sha256(text: &str) -> Option<(String, String)> {
    let mut sha1 = None;
    let mut sha256 = None;

    for line in text.lines() {
        let normalized = line.trim().replace(' ', "");
        let lower = normalized.to_lowercase();
        if sha1.is_none() && lower.contains("sha1:") {
            let value = normalized.split_once(':')?.1;
            sha1 = Some(value.to_string());
        }
        if sha256.is_none() && lower.contains("sha-256:") {
            let value = normalized.split_once(':')?.1;
            sha256 = Some(value.to_string());
        } else if sha256.is_none() && lower.contains("sha256:") {
            let value = normalized.split_once(':')?.1;
            sha256 = Some(value.to_string());
        }
    }

    match (sha1, sha256) {
        (Some(s1), Some(s256)) => Some((s1, s256)),
        _ => None,
    }
}

/// 将设备序列号转换为可用作目录名的字符串。
///
/// 入参：
/// - `serial`: 原始设备序列号。
///
/// 出参：
/// - `String`: 过滤非法路径字符后的目录名。
fn sanitize_device_dir_name(serial: &str) -> String {
    serial
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect()
}

/// 通过 `adb connect` 以无线方式连接设备。
///
/// 入参：
/// - `ip`: 设备 IP 地址（可带端口号，不带则默认 5555）。
///
/// 出参：
/// - `Result<String>`: 成功返回完整连接地址（如 `192.168.1.100:5555`），失败返回错误信息。
pub fn connect_adb_wifi(ip: &str) -> Result<String> {
    let addr = if ip.contains(':') {
        ip.to_string()
    } else {
        format!("{}:5555", ip)
    };
    let output = Command::new("adb")
        .args(["connect", &addr])
        .output()
        .context("执行 adb connect 失败")?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.contains("connected to") {
        Ok(addr)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let msg = if stderr.is_empty() { stdout } else { stderr };
        bail!("{}", msg);
    }
}

/// 执行 `adb -s <serial> shell df -h` 并解析磁盘分区信息。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<Vec<DiskInfo>>`: 成功返回磁盘分区信息集合，失败返回命令或解析错误。
pub fn list_disk_info(serial: &str) -> Result<Vec<DiskInfo>> {
    let output = Command::new("adb")
        .args(["-s", serial, "shell", "df", "-h"])
        .output()
        .context(strings::ERR_RUN_DF_FAILED)?;
    if !output.status.success() {
        let message = strings::ERR_DF_NON_ZERO
            .replace("{}", String::from_utf8_lossy(&output.stderr).trim());
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let disks = stdout
        .lines()
        .skip(1)
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() < 6 {
                return None;
            }
            Some(DiskInfo {
                filesystem: parts[0].to_string(),
                size: parts[1].to_string(),
                used: parts[2].to_string(),
                available: parts[3].to_string(),
                use_percent: parts[4].to_string(),
                mounted_on: parts[5..].join(" "),
            })
        })
        .collect();

    Ok(disks)
}

/// 设备运行时信息，包含 CPU 使用率、内存用量及进程列表。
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

/// 单条进程信息。
#[derive(Debug, Clone, Default)]
pub struct ProcessInfo {
    pub pid: String,
    pub user: String,
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub time: String,
    pub args: String,
}

/// 执行 `adb -s <serial> shell top -b -n 1` 并解析设备运行时信息（CPU、内存、进程）。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<RuntimeInfo>`: 成功返回运行时信息，失败返回命令或解析错误。
pub fn fetch_runtime_info(serial: &str) -> Result<RuntimeInfo> {
    let output = Command::new("adb")
        .args(["-s", serial, "shell", "top", "-b", "-n", "1"])
        .output()
        .context(strings::ERR_RUN_TOP_FAILED)?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        println!("[Runtime] top stderr: {}", stderr);
        let message = strings::ERR_TOP_NON_ZERO
            .replace("{}", &stderr);
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    // println!("[Runtime] top output (first 20 lines):");
    // for line in stdout.lines().take(20) {
        // println!("[Runtime]   {}", line);
    // }

    let mut info = RuntimeInfo::default();
    let mut cpu_matched = false;
    let mut mem_matched = false;
    let mut proc_count = 0usize;
    let mut header_skipped = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();

        if !cpu_matched && lower.contains("%user") {
            println!("[Runtime] CPU line: {}", trimmed);
            parse_cpu_line(trimmed, &mut info);
            cpu_matched = true;
            continue;
        }

        if !mem_matched && lower.starts_with("mem") && lower.contains("total") {
            println!("[Runtime] MEM line: {}", trimmed);
            parse_mem_line(trimmed, &mut info);
            mem_matched = true;
            continue;
        }

        if !header_skipped && lower.starts_with("pid") && lower.contains("cpu") {
            header_skipped = true;
            continue;
        }

        if header_skipped && !trimmed.is_empty() && trimmed.chars().next().map_or(false, |c| c.is_ascii_digit()) {
            if let Some(proc_info) = parse_process_line(trimmed) {
                info.processes.push(proc_info);
                proc_count += 1;
            }
        }
    }

    println!("[Runtime] parsed: cpu_user={:.1}% cpu_system={:.1}% cpu_idle={:.1}% | mem total={}kB used={}kB free={}kB | {} processes",
        info.cpu_user, info.cpu_system, info.cpu_idle,
        info.mem_total_kb, info.mem_used_kb, info.mem_free_kb, proc_count);

    Ok(info)
}

/// 从 `top` 输出的 CPU 汇总行中提取 user、system、idle 使用率。
///
/// 入参：
/// - `line`: 包含 `%CPU`、`%user` 等关键字的行。
/// - `info`: 待填充的运行时信息结构体。
///
/// 出参：
/// - 无（直接修改 `info` 的 CPU 字段）。
fn parse_cpu_line(line: &str, info: &mut RuntimeInfo) {
    let mut total_cpu = 100.0f32;
    let mut user_raw = 0.0f32;
    let mut system_raw = 0.0f32;
    let mut idle_raw = 0.0f32;

    for part in line.split_whitespace() {
        let lower = part.to_lowercase();
        let num_str: String = part.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        let num: f32 = num_str.parse().unwrap_or(0.0);

        if lower.ends_with("%cpu") {
            total_cpu = num;
        } else if lower.ends_with("%user") || lower.ends_with("%usr") {
            user_raw = num;
        } else if lower.ends_with("%sys") || lower.ends_with("%kernel") {
            system_raw = num;
        } else if lower.ends_with("%idle") {
            idle_raw = num;
        }
    }

    if total_cpu > 0.0 {
        info.cpu_user = user_raw / total_cpu * 100.0;
        info.cpu_system = system_raw / total_cpu * 100.0;
        info.cpu_idle = idle_raw / total_cpu * 100.0;
    }
}

/// 将带有单位后缀（K/M/G）的内存值统一转换为 KB。
///
/// 入参：
/// - `token`: 带单位的数值字符串（如 `128m`、`2g`）。
///
/// 出参：
/// - `u64`: 转换后的 KB 值。
fn parse_kb_value(token: &str) -> u64 {
    let trimmed = token.trim();
    let lower = trimmed.to_lowercase();
    let num_str: String = trimmed.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    let num: f64 = num_str.parse().unwrap_or(0.0);

    if lower.ends_with('g') {
        (num * 1024.0 * 1024.0) as u64
    } else if lower.ends_with('m') {
        (num * 1024.0) as u64
    } else if lower.ends_with('k') {
        num as u64
    } else {
        num as u64
    }
}

/// 从 `top` 输出的内存汇总行中提取 total、used、free 值。
///
/// 入参：
/// - `line`: 包含 `Mem total` 等关键字的行。
/// - `info`: 待填充的运行时信息结构体。
///
/// 出参：
/// - 无（直接修改 `info` 的内存字段）。
fn parse_mem_line(line: &str, info: &mut RuntimeInfo) {
    let mut total = 0u64;
    let mut used = 0u64;
    let mut free = 0u64;

    for token in line.split(|c: char| c == ',' || c == ' ') {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        let lower = t.to_lowercase();

        let has_num = t.chars().any(|c| c.is_ascii_digit());
        if !has_num {
            continue;
        }

        let val_kb = parse_kb_value(t);

        if total == 0 && lower.contains("total") {
            total = val_kb;
        } else if used == 0 && lower.contains("used") {
            used = val_kb;
        } else if free == 0 && lower.contains("free") {
            free = val_kb;
        }
    }

    info.mem_total_kb = total;
    info.mem_used_kb = used;
    info.mem_free_kb = free;
}

/// 从 `top` 输出的单条进程行中提取进程信息。
///
/// 入参：
/// - `line`: 包含进程信息的单行文本。
///
/// 出参：
/// - `Option<ProcessInfo>`: 成功返回进程信息，格式不匹配返回 `None`。
fn parse_process_line(line: &str) -> Option<ProcessInfo> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 11 {
        return None;
    }

    let pid = parts[0].to_string();
    let user = parts[1].to_string();
    let cpu_percent: f32 = parts[8].parse().unwrap_or(0.0);
    let mem_percent: f32 = parts[9].parse().unwrap_or(0.0);
    let time = parts[10].to_string();
    let args = if parts.len() > 11 {
        parts[11..].join(" ")
    } else {
        String::new()
    };

    Some(ProcessInfo {
        pid,
        user,
        cpu_percent,
        mem_percent,
        time,
        args,
    })
}

/// 执行 `adb -s <serial> shell pm list packages` 并返回已安装包名集合。
///
/// 入参：
/// - `serial`: 设备序列号。
///
/// 出参：
/// - `Result<HashSet<String>>`: 成功返回包名集合，失败返回错误。
pub fn fetch_package_list(serial: &str) -> Result<HashSet<String>> {
    let output = Command::new("adb")
        .args(["-s", serial, "shell", "pm", "list", "packages"])
        .output()
        .context(strings::ERR_RUN_PM_LIST_FAILED)?;
    if !output.status.success() {
        let message = strings::ERR_PM_LIST_NON_ZERO
            .replace("{}", String::from_utf8_lossy(&output.stderr).trim());
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let packages = stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            trimmed.strip_prefix("package:").map(|s| s.to_string())
        })
        .collect();

    Ok(packages)
}

/// 执行 `adb -s <serial> shell am force-stop <package_name>` 强制停止指定应用。
///
/// 入参：
/// - `serial`: 设备序列号。
/// - `package_name`: 目标应用包名。
///
/// 出参：
/// - `Result<()>`: 成功返回空值，失败返回执行错误。
pub fn kill_process(serial: &str, package_name: &str) -> Result<()> {
    let output = Command::new("adb")
        .args(["-s", serial, "shell", "am", "force-stop", package_name])
        .output()
        .context(strings::ERR_RUN_AM_FORCE_STOP_FAILED)?;
    if !output.status.success() {
        let message = strings::ERR_AM_FORCE_STOP_NON_ZERO
            .replace("{}", String::from_utf8_lossy(&output.stderr).trim());
        bail!(message);
    }
    Ok(())
}
