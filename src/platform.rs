use std::collections::BTreeSet;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::resource::text::{self, ApkText, DeviceText, RepoText};
use anyhow::{Context, Result, anyhow, bail};
use log::{debug, warn};
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

mod app_inventory;
pub use app_inventory::{
    clear_app_data, list_installed_apps, read_app_icons, uninstall_app,
};

const CREATE_NO_WINDOW: u32 = 0x08000000;
pub use crate::repository::{BRANCH_FETCH_CONCURRENCY, GitStatusCode, RepoProject};

pub fn new_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn is_repo_dir(path: &Path) -> bool {
    path.join(".repo/manifests/default.xml").exists()
}

pub use crate::device::{
    DeviceInfo, DevicePermission, DeviceProp, DeviceState, DiskInfo, SignatureInfo,
};

// Batch names separately from stat lines: Toybox stat does not expand NUL escapes.
fn file_list_command(path: &str) -> String {
    let path = path.replace('\'', "'\"'\"'");
    let not_directory = text::text(DeviceText::FilesNotDirectory);
    let denied = text::text(DeviceText::FilesDenied);
    format!(
        r#"export LC_ALL=C; path='{path}';
if [ -e "$path" ] && [ ! -d "$path" ]; then echo '{not_directory}' >&2; exit 1; fi
cd -- "$path" || exit 1
if [ ! -r . ] || [ ! -x . ]; then echo '{denied}' >&2; exit 1; fi
emit_batch() {{
    [ "$#" -gt 0 ] || return 0
    printf '%s\0' "$@" '' || exit 1
    stat $follow -c '%A|%s|%Y|%y' -- "$@" || exit 1
}}
for follow in -L ''; do
    set --
    for entry in ./* ./.[!.]* ./..?*; do
        [ -e "$entry" ] || [ -L "$entry" ] || continue
        if [ -d "$entry" ]; then
            [ -n "$follow" ] || continue
        else
            [ -z "$follow" ] || continue
        fi
        set -- "$@" "$entry"
        if [ "$#" -ge 128 ]; then
            emit_batch "$@"
            set --
        fi
    done
    emit_batch "$@"
done"#
    )
}

pub fn list_device_files(serial: &str, path: &str) -> Result<Vec<crate::device::DeviceFile>> {
    if !path.starts_with('/') || path.contains('\0') {
        bail!(text::text(DeviceText::FilesInvalidPath));
    }
    let output = new_command("adb")
        .args(["-s", serial, "shell", "-T", &file_list_command(path)])
        .output()
        .context(text::text(DeviceText::FilesReadFailed))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        bail!(
            "{}: {}",
            text::text(DeviceText::FilesReadFailed),
            file_list_error(stderr.trim())
        );
    }
    parse_device_files(&output.stdout)
}

fn file_list_error(stderr: &str) -> &str {
    let lower = stderr.to_ascii_lowercase();
    if lower.contains("permission denied") {
        text::text(DeviceText::FilesDenied)
    } else if lower.contains("no such file or directory") {
        text::text(DeviceText::FilesMissing)
    } else if lower.contains("not a directory") {
        text::text(DeviceText::FilesNotDirectory)
    } else {
        stderr
    }
}

fn parse_device_files(bytes: &[u8]) -> Result<Vec<crate::device::DeviceFile>> {
    let invalid = || anyhow!(text::text(DeviceText::FilesUnsupported));
    let mut remaining = std::str::from_utf8(bytes).map_err(|_| invalid())?;
    let mut files = Vec::new();
    while !remaining.is_empty() {
        let mut names = Vec::new();
        loop {
            let (name, rest) = remaining.split_once('\0').ok_or_else(invalid)?;
            remaining = rest;
            if name.is_empty() {
                break;
            }
            let name = name
                .strip_prefix("./")
                .filter(|name| !name.is_empty())
                .ok_or_else(invalid)?;
            names.push(name);
        }
        if names.is_empty() {
            return Err(invalid());
        }
        for name in names {
            let (line, rest) = remaining.split_once('\n').ok_or_else(invalid)?;
            remaining = rest;
            let metadata: Vec<_> = line.trim_end_matches('\r').splitn(4, '|').collect();
            if metadata.len() != 4 || metadata[0].is_empty() {
                return Err(invalid());
            }
            files.push(crate::device::DeviceFile {
                name: name.into(),
                is_dir: metadata[0].starts_with('d'),
                permissions: metadata[0].into(),
                size: metadata[1].parse().map_err(|_| invalid())?,
                modified: metadata[2].parse().map_err(|_| invalid())?,
                modified_text: metadata[3].split('.').next().unwrap_or(metadata[3]).into(),
            });
        }
    }
    Ok(files)
}

pub fn list_adb_devices() -> Result<Vec<DeviceInfo>> {
    let output = new_command("adb")
        .args(["devices", "-l"])
        .output()
        .context(text::text(DeviceText::ErrRunAdbDevicesFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrAdbDevicesNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let devices = stdout
        .lines()
        .skip(1)
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('*') {
                return None;
            }
            let mut parts = trimmed.split_whitespace();
            let serial = parts.next()?;
            let status = parts.next()?;
            let state = match status {
                "device" => DeviceState::Online,
                "offline" => DeviceState::Offline,
                "unauthorized" => DeviceState::Unauthorized,
                _ => DeviceState::Other,
            };
            let model = trimmed
                .split_whitespace()
                .find_map(|part| part.strip_prefix("model:"))
                .map(|model| model.replace('_', " "));
            Some(DeviceInfo {
                serial: serial.to_string(),
                state,
                model,
            })
        })
        .collect();

    Ok(devices)
}

pub fn open_system_settings(serial: &str) -> Result<()> {
    let output = new_command("adb")
        .args([
            "-s",
            serial,
            "shell",
            "am",
            "start",
            "-n",
            "com.android.settings/.Settings",
        ])
        .output()
        .context(text::text(DeviceText::ErrOpenSettingsFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrOpenSettingsNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
        bail!(message);
    }
    Ok(())
}

pub fn open_developer_options(serial: &str) -> Result<()> {
    let output = new_command("adb")
        .args([
            "-s",
            serial,
            "shell",
            "am",
            "start",
            "-a",
            "android.settings.APPLICATION_DEVELOPMENT_SETTINGS",
        ])
        .output()
        .context(text::text(DeviceText::ErrOpenDeveloperFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrOpenDeveloperNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
        bail!(message);
    }
    Ok(())
}

pub const KEYCODE_HOME: &str = "KEYCODE_HOME";
pub const KEYCODE_BACK: &str = "KEYCODE_BACK";

pub fn send_key_event(serial: &str, keycode: &str) -> Result<()> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "input", "keyevent", keycode])
        .output()
        .context("Failed to send key event")?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        bail!("Key event failed: {}", message);
    }
    Ok(())
}

pub fn list_device_props(serial: &str) -> Result<Vec<DeviceProp>> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "getprop"])
        .output()
        .context(text::text(DeviceText::ErrRunGetpropFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrGetpropNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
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

pub fn list_device_permissions(serial: &str) -> Result<Vec<DevicePermission>> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "pm", "list", "permissions", "-f"])
        .output()
        .context(text::text(DeviceText::ErrRunPermissionsFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrPermissionsNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut permissions = Vec::new();
    let mut current: Option<DevicePermission> = None;

    for line in stdout.lines() {
        let trimmed = line.trim();

        if let Some(name) = trimmed.strip_prefix("+ permission:") {
            if let Some(perm) = current.take() {
                permissions.push(perm);
            }
            current = Some(DevicePermission {
                name: name.to_string(),
                package: String::new(),
                label: None,
                description: None,
                protection_level: None,
            });
            continue;
        }

        if let Some(ref mut perm) = current {
            if let Some(pkg) = trimmed.strip_prefix("package:") {
                perm.package = pkg.to_string();
            } else if let Some(val) = trimmed.strip_prefix("label:") {
                perm.label = if val == "null" {
                    None
                } else {
                    Some(val.to_string())
                };
            } else if let Some(val) = trimmed.strip_prefix("description:") {
                perm.description = if val == "null" {
                    None
                } else {
                    Some(val.to_string())
                };
            } else if let Some(val) = trimmed.strip_prefix("protectionLevel:") {
                perm.protection_level = if val == "null" {
                    None
                } else {
                    Some(val.to_string())
                };
            }
        }
    }

    if let Some(perm) = current {
        permissions.push(perm);
    }

    Ok(permissions)
}

pub fn fetch_framework_signature(
    serial: &str,
    progress: &(dyn Fn(crate::device::SignatureProgress) + Send + Sync),
) -> Result<SignatureInfo> {
    let apk_path = pull_framework_res(serial, progress)?;
    progress(crate::device::SignatureProgress::Parsing);
    let (sha1, sha256) = read_apk_fingerprint(&apk_path)?;
    Ok(SignatureInfo {
        sha1,
        sha256,
        pulled_apk_path: apk_path,
    })
}

fn pull_framework_res(
    serial: &str,
    progress: &(dyn Fn(crate::device::SignatureProgress) + Send + Sync),
) -> Result<PathBuf> {
    let cwd = std::env::current_dir().context(text::text(DeviceText::ErrReadCurrentDirFailed))?;
    let device_dir = cwd.join("temp").join(sanitize_device_dir_name(serial));
    std::fs::create_dir_all(&device_dir).with_context(|| {
        text::format(
            DeviceText::ErrCreateDirFailed,
            &[("path", &device_dir.display().to_string())],
        )
    })?;

    let target_path = device_dir.join("framework-res.apk");
    // Measure bytes written instead of depending on adb's terminal-only progress output.
    let total = new_command("adb")
        .args([
            "-s",
            serial,
            "shell",
            "stat",
            "-Lc",
            "%s",
            "/system/framework/framework-res.apk",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        })
        .filter(|size| *size > 0);
    // adb overwrites this cache too; truncate first so a previous pull cannot report 100%.
    std::fs::File::create(&target_path)?;
    progress(crate::device::SignatureProgress::Pulling { copied: 0, total });
    let child = new_command("adb")
        .args([
            "-s",
            serial,
            "pull",
            "/system/framework/framework-res.apk",
            target_path.to_string_lossy().as_ref(),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .with_context(|| text::format(DeviceText::ErrPullFrameworkFailed, &[("serial", serial)]))?;
    let output = std::thread::scope(|scope| {
        let (send, recv) = std::sync::mpsc::channel();
        scope.spawn(move || {
            let _ = send.send(child.wait_with_output());
        });
        loop {
            match recv.recv_timeout(std::time::Duration::from_millis(80)) {
                Ok(result) => break result,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let copied = std::fs::metadata(&target_path)
                        .map(|m| m.len())
                        .unwrap_or(0);
                    progress(crate::device::SignatureProgress::Pulling { copied, total });
                }
                Err(_) => break Err(std::io::Error::other("adb worker disconnected")),
            }
        }
    })
    .with_context(|| text::format(DeviceText::ErrPullFrameworkFailed, &[("serial", serial)]))?;

    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrPullFrameworkNonZero,
            &[
                ("serial", serial),
                ("error", String::from_utf8_lossy(&output.stderr).trim()),
            ],
        );
        bail!(message);
    }

    Ok(target_path)
}

// ---- 文件传输（推送 / 拉取）----

/// 打开本地文件多选对话框（阻塞调用，须在后台线程执行）。
pub fn pick_local_files() -> Vec<String> {
    rfd::FileDialog::new()
        .set_title(text::text(DeviceText::PickPushFilesTitle))
        .pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

/// 打开本地目录多选对话框（阻塞调用，须在后台线程执行）。
pub fn pick_local_folders() -> Vec<String> {
    rfd::FileDialog::new()
        .set_title(text::text(DeviceText::PickPushFoldersTitle))
        .pick_folders()
        .unwrap_or_default()
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

/// 打开拉取目的地目录选择对话框（阻塞调用，须在后台线程执行）。
pub fn pick_local_destination() -> Option<String> {
    rfd::FileDialog::new()
        .set_title(text::text(DeviceText::PickPullDestTitle))
        .pick_folder()
        .map(|path| path.to_string_lossy().into_owned())
}

/// 检查设备路径自身能否拉取：符号链接与特殊文件不可拉取；
/// 目录要求可读可进入，普通文件要求可读。
/// `Ok(false)` 表示该路径不具备拉取资格（类型 / 权限），
/// `Err` 表示检查本身失败（设备离线、adb 不可用等），二者在调用方都按不可拉取处理。
pub fn device_path_pullable(serial: &str, path: &str) -> Result<bool> {
    if !path.starts_with('/') || path.contains('\0') {
        bail!(text::text(DeviceText::FilesInvalidPath));
    }
    let quoted = path.replace('\'', "'\"'\"'");
    let script = format!(
        "p='{quoted}'; if [ -L \"$p\" ]; then exit 1; fi; if [ -d \"$p\" ]; then [ -r \"$p\" ] && [ -x \"$p\" ]; else [ -f \"$p\" ] && [ -r \"$p\" ]; fi"
    );
    let output = new_command("adb")
        .args(["-s", serial, "shell", "-T", &script])
        .output()
        .context(text::text(DeviceText::FilesReadFailed))?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        code => Err(anyhow!(
            "{}: adb exit {code:?}",
            text::text(DeviceText::FilesReadFailed)
        )),
    }
}

pub fn install_local_apk(serial: &str, path: &Path) -> Result<()> {
    if !path.is_file() {
        bail!("APK 文件不存在：{}", path.display());
    }
    let output = new_command("adb")
        .args(["-s", serial, "install", "-r"])
        .arg(path)
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() && stdout.lines().any(|line| line.trim() == "Success") {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let details = [stdout.trim(), stderr.trim()].join("\n");
    if details.trim().is_empty() {
        bail!("adb: {}", output.status);
    }
    bail!("{}", details.trim())
}

pub fn install_device_apk(serial: &str, path: &str) -> Result<()> {
    if !path.starts_with('/') || path.contains('\0') {
        bail!(text::text(DeviceText::FilesInvalidPath));
    }
    let quoted = path.replace('\'', "'\"'\"'");
    // 从设备端直接读取 APK，系统安装服务无需访问原路径。
    let script = format!(
        r#"p='{quoted}'
if [ ! -f "$p" ]; then echo "Not a regular file: $p" >&2; exit 1; fi
exec < "$p" || exit 1
size=$(stat -Lc %s /proc/self/fd/0) || exit 1
cat | pm install -r -S "$size""#
    );
    let output = new_command("adb")
        .args(["-s", serial, "shell", "-T", &script])
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() && stdout.lines().any(|line| line.trim() == "Success") {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let details = [stdout.trim(), stderr.trim()].join("\n");
    if details.trim().is_empty() {
        bail!("adb: {}", output.status);
    }
    bail!("{}", details.trim())
}

/// 单项传输任务：来源、目的地与展示名；`preflight_error` 为执行前本地检查出的硬失败。
struct TransferJob {
    name: String,
    source: String,
    target: String,
    is_dir: bool,
    preflight_error: Option<String>,
}

/// 读取设备端文件字节数（stat -Lc %s）；失败、不存在或为 0 时返回 None。
fn remote_file_size(serial: &str, path: &str) -> Option<u64> {
    let quoted = path.replace('\'', "'\"'\"'");
    new_command("adb")
        .args([
            "-s",
            serial,
            "shell",
            "stat",
            "-Lc",
            "%s",
            &format!("'{quoted}'"),
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        })
        .filter(|size| *size > 0)
}

/// 解析 adb 传完单个文件时输出的统计行，如 `1486 KB/s (3456789 bytes in 2.285s)`；
/// 命中返回该文件字节数。ponytail: 该输出非 adb 契约，格式变化时解析不到
/// 即视为无进度，目录项自动退回按项计数。
fn parse_transfer_done_line(line: &str) -> Option<u64> {
    let idx = line.find(" bytes in ")?;
    line[..idx].rsplit([' ', '(']).next()?.parse::<u64>().ok()
}

/// 递归统计本地目录内文件数（不可读子目录跳过）；0 个文件视为 None。
fn count_local_files(root: &Path) -> Option<u64> {
    let mut count = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                count += 1;
            }
        }
    }
    (count > 0).then_some(count)
}

/// 统计设备端目录内文件数（find -type f 行数）；失败或 0 个文件视为 None。
fn count_remote_files(serial: &str, path: &str) -> Option<u64> {
    let quoted = path.replace('\'', "'\"'\"'");
    let output = new_command("adb")
        .args([
            "-s",
            serial,
            "shell",
            "find",
            &format!("'{quoted}'"),
            "-type",
            "f",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let count = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count() as u64;
    (count > 0).then_some(count)
}

/// 逐项执行 adb push / pull：单项失败记录原因后继续，取消则终止当前项并停止后续项。
/// 同名文件由 adb 直接覆盖；同名目录合并并覆盖内部同名文件；
/// 文件与目录类型冲突时 adb 报错且不删除目标。
/// 单文件项附带字节进度：pull 读本地目标大小，push 轮询远端 stat（约 320ms 一轮）。
/// 目录项附带文件数进度：开工前预扫描一次总文件数，传输中逐行读 adb 的逐文件
/// 统计行累加已完成数（事件驱动，无轮询）。
/// ponytail: 目录内单个大文件传输中途不可见（adb 传完才报行）；统计行格式随 adb
/// 版本变化时，目录项退回纯项数进度。
fn run_transfer(
    op: &str,
    serial: &str,
    jobs: &[TransferJob],
    progress: &(dyn Fn(crate::device::TransferProgress) + Send + Sync),
    cancel: &std::sync::atomic::AtomicBool,
) -> crate::device::TransferReport {
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let total = jobs.len();
    let mut report = crate::device::TransferReport::default();
    for (index, job) in jobs.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        // 单文件项才追踪字节；preflight 失败的项不执行 adb，也不清空本地目标。
        let byte_total: Option<u64> = (!job.is_dir && job.preflight_error.is_none())
            .then(|| {
                if op == "pull" {
                    let size = remote_file_size(serial, &job.source);
                    if size.is_some() {
                        // adb pull 启动后也会覆盖本地目标；先清空，避免旧文件让进度从 100% 起步。
                        let _ = std::fs::File::create(&job.target);
                    }
                    size
                } else {
                    std::fs::metadata(&job.source)
                        .ok()
                        .filter(|meta| meta.is_file())
                        .map(|meta| meta.len())
                        .filter(|size| *size > 0)
                }
            })
            .flatten();
        // 目录项只追踪文件数：开工前预扫描一次总量，之后靠 adb 逐文件统计行累加。
        let dir_total: Option<u64> = (job.is_dir && job.preflight_error.is_none())
            .then(|| {
                if op == "pull" {
                    count_remote_files(serial, &job.source)
                } else {
                    count_local_files(Path::new(&job.source))
                }
            })
            .flatten();
        progress(crate::device::TransferProgress {
            done: index,
            total,
            current: job.name.clone(),
            fraction: byte_total
                .map(|size| (0, size))
                .or(dir_total.map(|files| (0, files))),
        });
        if let Some(error) = &job.preflight_error {
            report.failed.push(crate::device::TransferFailure {
                name: job.name.clone(),
                error: error.clone(),
            });
            continue;
        }
        let mut child = match new_command("adb")
            .args(["-s", serial, op, &job.source, &job.target])
            // 逐文件统计行落在 stdout 还是 stderr 随 adb 版本而异，目录项两路都接走。
            .stdout(if dir_total.is_some() {
                std::process::Stdio::piped()
            } else {
                std::process::Stdio::null()
            })
            .stderr(std::process::Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(error) => {
                report.failed.push(crate::device::TransferFailure {
                    name: job.name.clone(),
                    error: error.to_string(),
                });
                continue;
            }
        };
        // 目录项：后台线程逐行读输出，解析到统计行就累加完成数（事件驱动，无轮询）；
        // 原始行同时留存，失败时照旧充当错误信息。
        let dir_live = dir_total.map(|files| {
            let state = Arc::new((AtomicUsize::new(0), Mutex::new(String::new())));
            let mut handles = Vec::new();
            let mut pipes: Vec<Box<dyn std::io::Read + Send>> = Vec::new();
            if let Some(out) = child.stdout.take() {
                pipes.push(Box::new(out));
            }
            if let Some(err) = child.stderr.take() {
                pipes.push(Box::new(err));
            }
            for pipe in pipes {
                let shared = state.clone();
                handles.push(std::thread::spawn(move || {
                    let mut reader = std::io::BufReader::new(pipe);
                    let mut line = String::new();
                    loop {
                        line.clear();
                        match std::io::BufRead::read_line(&mut reader, &mut line) {
                            Ok(0) | Err(_) => break,
                            Ok(_) => {
                                let (count, raw) = &*shared;
                                if parse_transfer_done_line(&line).is_some() {
                                    count.fetch_add(1, Ordering::Relaxed);
                                }
                                raw.lock().unwrap().push_str(&line);
                            }
                        }
                    }
                }));
            }
            (state, handles, files)
        });
        let mut stderr = child.stderr.take();
        enum ItemOutcome {
            Done(std::process::ExitStatus),
            Failed(String),
            Cancelled,
        }
        let mut tick: u32 = 0;
        let outcome = loop {
            match child.try_wait() {
                Ok(Some(status)) => break ItemOutcome::Done(status),
                Ok(None) => {
                    if cancel.load(Ordering::Relaxed) {
                        let _ = child.kill();
                        let _ = child.wait();
                        break ItemOutcome::Cancelled;
                    }
                    // 目录项：读本项已完成文件计数（后台线程递增），每轮报一次。
                    if let Some((state, _, files)) = &dir_live {
                        let done_files = state.0.load(Ordering::Relaxed) as u64;
                        progress(crate::device::TransferProgress {
                            done: index,
                            total,
                            current: job.name.clone(),
                            fraction: Some((done_files.min(*files), *files)),
                        });
                    }
                    // 单文件：pull 读本地文件大小，每轮都报；push 起远端 stat，4 轮报一次。
                    if let Some(size) = byte_total.filter(|_| op == "pull" || tick % 4 == 0) {
                        let copied = if op == "pull" {
                            std::fs::metadata(&job.target)
                                .map(|meta| meta.len())
                                .unwrap_or(0)
                        } else {
                            let remote =
                                format!("{}/{}", job.target.trim_end_matches('/'), job.name);
                            remote_file_size(serial, &remote).unwrap_or(0)
                        };
                        progress(crate::device::TransferProgress {
                            done: index,
                            total,
                            current: job.name.clone(),
                            fraction: Some((copied.min(size), size)),
                        });
                    }
                    tick += 1;
                    std::thread::sleep(std::time::Duration::from_millis(80));
                }
                Err(error) => break ItemOutcome::Failed(error.to_string()),
            }
        };
        let mut stderr_text = String::new();
        if let Some((state, handles, _)) = dir_live {
            for handle in handles {
                let _ = handle.join();
            }
            stderr_text = std::mem::take(&mut *state.1.lock().unwrap());
        } else if let Some(pipe) = stderr.as_mut() {
            let _ = std::io::Read::read_to_string(pipe, &mut stderr_text);
        }
        match outcome {
            ItemOutcome::Done(status) if status.success() => {
                report.succeeded.push(job.name.clone())
            }
            ItemOutcome::Done(status) => {
                let detail = stderr_text.trim();
                let error = if detail.is_empty() {
                    format!("adb {op} exit {:?}", status.code())
                } else {
                    detail.to_string()
                };
                report.failed.push(crate::device::TransferFailure {
                    name: job.name.clone(),
                    error,
                });
            }
            ItemOutcome::Failed(error) => report.failed.push(crate::device::TransferFailure {
                name: job.name.clone(),
                error,
            }),
            ItemOutcome::Cancelled => {
                report.cancelled = true;
                report.failed.push(crate::device::TransferFailure {
                    name: job.name.clone(),
                    error: text::text(DeviceText::TransferCancelledItem).into(),
                });
                break;
            }
        }
    }
    report
}

/// 将本地文件 / 目录批量推送到设备目录，保留所选项名称。
pub fn push_items(
    serial: &str,
    remote_dir: &str,
    locals: &[String],
    progress: &(dyn Fn(crate::device::TransferProgress) + Send + Sync),
    cancel: &std::sync::atomic::AtomicBool,
) -> crate::device::TransferReport {
    let jobs = locals
        .iter()
        .map(|local| {
            let name = Path::new(local)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| local.clone());
            TransferJob {
                name,
                source: local.clone(),
                target: remote_dir.to_string(),
                is_dir: Path::new(local).is_dir(),
                preflight_error: None,
            }
        })
        .collect::<Vec<_>>();
    run_transfer("push", serial, &jobs, progress, cancel)
}

/// 将设备文件 / 批量目录拉取到本地目录，保留原名；
/// 本地同名目标类型冲突时在执行前判定为失败，不删除目标。
pub fn pull_items(
    serial: &str,
    sources: &[crate::device::PullSource],
    local_dir: &str,
    progress: &(dyn Fn(crate::device::TransferProgress) + Send + Sync),
    cancel: &std::sync::atomic::AtomicBool,
) -> crate::device::TransferReport {
    let jobs = sources
        .iter()
        .map(|source| {
            let name = source
                .path
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(&source.path)
                .to_string();
            let target = Path::new(local_dir)
                .join(&name)
                .to_string_lossy()
                .into_owned();
            let preflight_error = std::fs::metadata(&target)
                .ok()
                .filter(|meta| meta.is_dir() != source.is_dir)
                .map(|_| text::text(DeviceText::TransferTypeConflict).into());
            TransferJob {
                name,
                source: source.path.clone(),
                target,
                is_dir: source.is_dir,
                preflight_error,
            }
        })
        .collect::<Vec<_>>();
    run_transfer("pull", serial, &jobs, progress, cancel)
}

pub fn get_apk_signature(apk_path: &Path) -> Result<(String, String)> {
    read_apk_fingerprint(apk_path)
}

fn read_apk_fingerprint(apk_path: &Path) -> Result<(String, String)> {
    // SDK 里的 apksigner 是 .bat，CreateProcess 按 PATH 查找只补 .exe，
    // 必须先用 where 解析出全路径再执行。
    let apksigner_output = find_tool_path("apksigner").and_then(|apksigner| {
        new_command(apksigner.to_string_lossy().as_ref())
            .args([
                "verify",
                "--print-certs",
                apk_path.to_string_lossy().as_ref(),
            ])
            .output()
            .ok()
    });

    if let Some(output) = apksigner_output
        && output.status.success()
    {
        let stdout = String::from_utf8_lossy(&output.stdout);
        if let Some(result) = parse_sha1_sha256(&stdout) {
            return Ok(result);
        }
    }

    let keytool_output = new_command("keytool")
        .args([
            "-printcert",
            "-jarfile",
            apk_path.to_string_lossy().as_ref(),
        ])
        .output()
        .context(text::text(DeviceText::ErrRunKeytoolFailed))?;

    if !keytool_output.status.success() {
        let message = text::format(
            DeviceText::ErrReadSignatureFailed,
            &[(
                "error",
                String::from_utf8_lossy(&keytool_output.stderr).trim(),
            )],
        );
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&keytool_output.stdout);
    parse_sha1_sha256(&stdout).ok_or_else(|| anyhow!(text::text(DeviceText::ErrParseShaFailed)))
}

fn parse_sha1_sha256(text: &str) -> Option<(String, String)> {
    let mut sha1 = None;
    let mut sha256 = None;

    for line in text.lines() {
        let normalized = line.trim().replace(' ', "");
        let lower = normalized.to_lowercase();
        // keytool: "SHA1: xx:yy..."；apksigner: "Signer #1 certificate SHA-1 digest: hex"
        if sha1.is_none() && (lower.contains("sha1:") || lower.contains("sha-1digest:")) {
            let value = normalized.split_once(':')?.1;
            sha1 = Some(value.to_string());
        }
        if sha256.is_none()
            && (lower.contains("sha-256:")
                || lower.contains("sha256:")
                || lower.contains("sha-256digest:"))
        {
            let value = normalized.split_once(':')?.1;
            sha256 = Some(value.to_string());
        }
    }

    match (sha1, sha256) {
        (Some(s1), Some(s256)) => Some((s1, s256)),
        _ => None,
    }
}

// ---- APK 清单 ----

pub use crate::apk::{ApkComponent, ApkManifest, ComponentKind};

impl ComponentKind {
    fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "activity" => Some(Self::Activity),
            "service" => Some(Self::Service),
            "receiver" => Some(Self::Receiver),
            "provider" => Some(Self::Provider),
            _ => None,
        }
    }
}

/// 用 aapt2 解析 APK 内的 AndroidManifest.xml。
pub fn read_apk_manifest(apk_path: &Path) -> Result<ApkManifest> {
    let aapt2 = aapt2_path()?;
    let output = new_command(aapt2.to_string_lossy().as_ref())
        .args(["dump", "xmltree", "--file", "AndroidManifest.xml"])
        .arg(apk_path)
        .output()
        .context(text::text(ApkText::ErrRunAapt2Failed))?;
    if !output.status.success() {
        bail!(text::format(
            ApkText::ErrAapt2NonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        ));
    }
    parse_manifest_xmltree(&String::from_utf8_lossy(&output.stdout))
        .ok_or_else(|| anyhow!(text::text(ApkText::ErrManifestUnparsable)))
}

/// 优先用 PATH 上的 aapt2；缺失时回退到 apksigner 同目录（build-tools）。
pub fn aapt2_path() -> Result<PathBuf> {
    if let Some(path) = find_tool_path("aapt2") {
        return Ok(path);
    }
    if let Some(apksigner) = find_tool_path("apksigner")
        && let Some(dir) = apksigner.parent()
    {
        for name in ["aapt2.exe", "aapt2"] {
            let candidate = dir.join(name);
            if candidate.exists() {
                return Ok(candidate);
            }
        }
    }
    bail!(text::text(ApkText::ErrAapt2NotFound))
}

fn find_tool_path(tool: &str) -> Option<PathBuf> {
    let output = new_command("cmd")
        .args(["/c", "where", tool])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(PathBuf::from)
}

struct XmlElem {
    tag: String,
    depth: usize,
    parent: Option<usize>,
    attrs: Vec<(String, String)>,
}

impl XmlElem {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// 解析 `aapt2 dump xmltree` 的缩进文本；无法识别出 manifest/package 时返回 None。
fn parse_manifest_xmltree(text: &str) -> Option<ApkManifest> {
    let elems = parse_xmltree(text);
    let manifest = elems.iter().position(|elem| elem.tag == "manifest")?;
    let package = elems[manifest].attr("package")?.to_string();
    if package.is_empty() {
        return None;
    }

    let application_index = elems
        .iter()
        .position(|elem| elem.parent == Some(manifest) && elem.tag == "application");
    let application = application_index
        .and_then(|index| elems[index].attr("name"))
        .map(|name| resolve_class(name, &package));

    let permissions = elems
        .iter()
        .filter(|elem| {
            elem.parent == Some(manifest)
                && matches!(
                    elem.tag.as_str(),
                    "uses-permission" | "uses-permission-sdk-23"
                )
        })
        .filter_map(|elem| elem.attr("name").map(str::to_string))
        .collect();

    // 组件声明在 <application> 里；极端情况下也兼容直接挂在 manifest 下。
    let component_parent = application_index.unwrap_or(manifest);
    let mut components: Vec<ApkComponent> = elems
        .iter()
        .enumerate()
        .filter(|(_, elem)| elem.parent == Some(component_parent))
        .filter_map(|(index, elem)| {
            let kind = ComponentKind::from_tag(&elem.tag)?;
            let name = elem.attr("name")?;
            Some(ApkComponent {
                kind,
                name: resolve_class(name, &package),
                exported: elem.attr("exported").is_some_and(is_true),
                entry: is_launcher_component(&elems, index),
            })
        })
        .collect();
    // 稳定排序：同类组件保持 manifest 声明顺序。
    components.sort_by_key(|component| component.kind);

    Some(ApkManifest {
        package,
        application,
        components,
        permissions,
    })
}

/// 按缩进还原元素父子关系；只识别 `E:`（元素）与 `A:`（属性）行。
fn parse_xmltree(text: &str) -> Vec<XmlElem> {
    let mut elems: Vec<XmlElem> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut last = None;

    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("E: ") {
            let tag = rest.split_whitespace().next().unwrap_or_default();
            while stack
                .last()
                .is_some_and(|index| elems[*index].depth >= indent)
            {
                stack.pop();
            }
            elems.push(XmlElem {
                tag: tag.to_string(),
                depth: indent,
                parent: stack.last().copied(),
                attrs: Vec::new(),
            });
            last = Some(elems.len() - 1);
            stack.push(elems.len() - 1);
        } else if let Some(rest) = trimmed.strip_prefix("A: ")
            && let Some(index) = last
            && let Some(attr) = parse_xmltree_attr(rest)
        {
            elems[index].attrs.push(attr);
        }
    }

    elems
}

/// `http://…/android:name(0x01010003)="x" (Raw: "x")` → (`android:name`, `x`)。
fn parse_xmltree_attr(text: &str) -> Option<(String, String)> {
    let (key, value) = text.split_once('=')?;
    let key = key.rsplit('/').next().unwrap_or(key);
    let key = key.split('(').next().unwrap_or(key);
    let key = key.rsplit(':').next().unwrap_or(key).to_string();
    let value = match value.find("(Raw: \"") {
        Some(start) => value[start + 7..].split('"').next()?.to_string(),
        None => value
            .split_once(" (Raw:")
            .map(|(value, _)| value)
            .unwrap_or(value)
            .trim()
            .trim_matches('"')
            .to_string(),
    };
    Some((key, value))
}

fn is_true(value: &str) -> bool {
    value == "true" || value.ends_with("0xffffffff")
}

fn resolve_class(name: &str, package: &str) -> String {
    match name.strip_prefix('.') {
        Some(rest) => format!("{package}.{rest}"),
        None => name.to_string(),
    }
}

fn is_launcher_component(elems: &[XmlElem], component: usize) -> bool {
    elems
        .iter()
        .enumerate()
        .filter(|(_, elem)| elem.parent == Some(component) && elem.tag == "intent-filter")
        .any(|(filter, _)| {
            let mut main = false;
            let mut launcher = false;
            for (index, elem) in elems.iter().enumerate() {
                if !is_descendant(elems, index, filter) {
                    continue;
                }
                match (elem.tag.as_str(), elem.attr("name")) {
                    ("action", Some("android.intent.action.MAIN")) => main = true,
                    ("category", Some("android.intent.category.LAUNCHER")) => launcher = true,
                    _ => {}
                }
            }
            main && launcher
        })
}

fn is_descendant(elems: &[XmlElem], child: usize, ancestor: usize) -> bool {
    let mut current = child;
    while let Some(parent) = elems[current].parent {
        if parent == ancestor {
            return true;
        }
        current = parent;
    }
    false
}

// ---- 设备侧权限授予状态 ----

pub use crate::apk::PackagePermissionStatus;

/// 查询当前设备上该包的权限授予状态。
pub fn fetch_package_permissions(serial: &str, package: &str) -> Result<PackagePermissionStatus> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "dumpsys", "package", package])
        .output()
        .context(text::text(ApkText::ErrRunDumpsysFailed))?;
    if !output.status.success() {
        bail!(text::format(
            ApkText::ErrDumpsysNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        ));
    }
    Ok(parse_package_permissions(&String::from_utf8_lossy(
        &output.stdout,
    )))
}

/// 解析 `install permissions:` 与 `runtime permissions:` 两段。
/// 已知取舍：不查 appops，两段都没出现的权限按未授予处理；多用户时取首次出现的值。
fn parse_package_permissions(text: &str) -> PackagePermissionStatus {
    if !text.lines().any(|line| line.contains("Package [")) {
        return PackagePermissionStatus::NotInstalled;
    }

    let mut install = std::collections::HashMap::new();
    let mut runtime = std::collections::HashMap::new();
    // None = 不在权限段内；Some(false) = install permissions；Some(true) = runtime permissions。
    let mut section: Option<bool> = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("install permissions:") {
            section = Some(false);
            continue;
        }
        if trimmed.starts_with("runtime permissions:") {
            section = Some(true);
            continue;
        }
        let Some(is_runtime) = section else {
            continue;
        };
        if trimmed.is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            section = None;
            continue;
        }
        if let Some((permission, rest)) = trimmed.split_once(": granted=") {
            let target = if is_runtime {
                &mut runtime
            } else {
                &mut install
            };
            target
                .entry(permission.to_string())
                .or_insert_with(|| rest.starts_with("true"));
        }
    }
    // runtime 段是实际授予状态，覆盖 install 段的默认值。
    install.extend(runtime);
    PackagePermissionStatus::Installed(install)
}

fn sanitize_device_dir_name(serial: &str) -> String {
    serial
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect()
}

pub fn connect_adb_wifi(ip: &str) -> Result<String> {
    let addr = if ip.contains(':') {
        ip.to_string()
    } else {
        format!("{}:5555", ip)
    };
    let output = new_command("adb")
        .args(["connect", &addr])
        .output()
        .context(text::text(DeviceText::ErrAdbConnectExec))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.contains("connected to") {
        Ok(addr)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let msg = if stderr.is_empty() { stdout } else { stderr };
        bail!("{}", msg);
    }
}

pub fn list_disk_info(serial: &str) -> Result<Vec<DiskInfo>> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "df", "-h"])
        .output()
        .context(text::text(DeviceText::ErrRunDfFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrDfNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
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

use crate::device::{MemCategory, ProcessApps, ProcessDetail, RestartOutcome, RestartableApp, StopOutcome};
pub use crate::device::{ProcessInfo, RuntimeInfo};

pub fn fetch_runtime_info(serial: &str) -> Result<RuntimeInfo> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "top", "-b", "-n", "2", "-d", "1"])
        .output()
        .context(text::text(DeviceText::ErrRunTopFailed))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        warn!("top stderr: {}", stderr);
        let message = text::format(DeviceText::ErrTopNonZero, &[("error", &stderr)]);
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(parse_runtime_info(&stdout))
}

fn parse_runtime_info(stdout: &str) -> RuntimeInfo {
    // 采用第二帧的一秒区间，避开 top 启动时过短的首帧统计窗口。
    let stdout = stdout.rfind("Tasks:").map_or(stdout, |start| &stdout[start..]);
    let mut info = RuntimeInfo::default();
    let mut cpu_scale = 1.;
    let mut cpu_matched = false;
    let mut mem_matched = false;
    let mut proc_count = 0usize;
    let mut header_skipped = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();

        if !cpu_matched && lower.contains("%user") {
            debug!("CPU line: {}", trimmed);
            cpu_scale = parse_cpu_line(trimmed, &mut info);
            cpu_matched = true;
            continue;
        }

        if !mem_matched && lower.starts_with("mem") && lower.contains("total") {
            debug!("MEM line: {}", trimmed);
            parse_mem_line(trimmed, &mut info);
            mem_matched = true;
            continue;
        }

        if !header_skipped && lower.starts_with("pid") && lower.contains("cpu") {
            header_skipped = true;
            continue;
        }

        if header_skipped
            && !trimmed.is_empty()
            && trimmed.chars().next().is_some_and(|c| c.is_ascii_digit())
            && let Some(proc_info) = parse_process_line(trimmed)
        {
            info.processes.push(proc_info);
            proc_count += 1;
        }
    }

    for process in &mut info.processes {
        process.cpu_percent *= cpu_scale;
    }

    debug!(
        "parsed: cpu_user={:.1}% cpu_system={:.1}% cpu_idle={:.1}% | mem total={}kB used={}kB free={}kB | {} processes",
        info.cpu_user,
        info.cpu_system,
        info.cpu_idle,
        info.mem_total_kb,
        info.mem_used_kb,
        info.mem_free_kb,
        proc_count
    );

    info
}

fn parse_cpu_line(line: &str, info: &mut RuntimeInfo) -> f32 {
    let mut total_cpu = 100.0f32;
    let mut user_raw = 0.0f32;
    let mut system_raw = 0.0f32;
    let mut idle_raw = 0.0f32;

    for part in line.split_whitespace() {
        let lower = part.to_lowercase();
        let num_str: String = part
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let num: f32 = num_str.parse().unwrap_or(0.0);

        if lower.ends_with("%cpu") {
            total_cpu = num;
        } else if lower.ends_with("%user") || lower.ends_with("%usr") || lower.ends_with("%nice") {
            user_raw += num;
        } else if ["%sys", "%kernel", "%irq", "%sirq", "%host"]
            .iter()
            .any(|suffix| lower.ends_with(suffix))
        {
            system_raw += num;
        } else if lower.ends_with("%idle") || lower.ends_with("%iow") {
            // I/O 等待没有执行任务，与空闲一起从 CPU 使用时间中排除。
            idle_raw += num;
        }
    }

    if total_cpu > 0.0 {
        info.cpu_user = user_raw / total_cpu * 100.0;
        info.cpu_system = system_raw / total_cpu * 100.0;
        info.cpu_idle = idle_raw / total_cpu * 100.0;
        return 100.0 / total_cpu;
    }
    1.
}

fn parse_kb_value(token: &str) -> u64 {
    let trimmed = token.trim();
    let lower = trimmed.to_lowercase();
    let num_str: String = trimmed
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let num: f64 = num_str.parse().unwrap_or(0.0);

    if lower.ends_with('g') {
        (num * 1024.0 * 1024.0) as u64
    } else if lower.ends_with('m') {
        (num * 1024.0) as u64
    } else {
        num as u64
    }
}

fn parse_mem_line(line: &str, info: &mut RuntimeInfo) {
    let mut total = 0u64;
    let mut used = 0u64;
    let mut free = 0u64;

    for segment in line.split(',') {
        let t = segment.trim();
        if t.is_empty() {
            continue;
        }
        let lower = t.to_lowercase();

        if !t.chars().any(|c| c.is_ascii_digit()) {
            continue;
        }

        let val_kb = parse_kb_value(t);

        if total == 0 && lower.contains("total") && val_kb > 0 {
            total = val_kb;
        } else if used == 0 && lower.contains("used") && val_kb > 0 {
            used = val_kb;
        } else if free == 0 && lower.contains("free") && val_kb > 0 {
            free = val_kb;
        }
    }

    info.mem_total_kb = total;
    info.mem_used_kb = used;
    info.mem_free_kb = free;
}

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

/// 单进程性能详情：`dumpsys meminfo` + `/proc` 状态。Ok(None) 表示进程已结束。
pub fn fetch_process_detail(serial: &str, process: &ProcessInfo) -> Result<Option<ProcessDetail>> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "dumpsys", "meminfo", &process.pid])
        .output()
        .context(text::text(DeviceText::ErrRunMeminfoFailed))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        warn!("dumpsys meminfo stderr: {}", stderr);
        bail!(text::format(
            DeviceText::ErrMeminfoNonZero,
            &[("error", &stderr)]
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let Some(mut detail) = parse_meminfo(&stdout, &process.pid) else {
        return Ok(None); // 输出里没有该进程块：进程已结束
    };
    detail.user = process.user.clone();
    detail.uid = process.android_app_uid();
    detail.cpu_percent = process.cpu_percent;
    detail.cmdline = process.args.clone();

    // RSS/线程/Swap/启动时间尽力而为：/proc 读取失败不影响其余明细展示。
    let shell = format!(
        "cat /proc/{pid}/status 2>/dev/null; echo ---STAT---; stat -c %y /proc/{pid} 2>/dev/null",
        pid = process.pid
    );
    if let Ok(output) = new_command("adb")
        .args(["-s", serial, "shell", &shell])
        .output()
        && let Some((status_text, stat_text)) =
            String::from_utf8_lossy(&output.stdout).split_once("---STAT---")
    {
        parse_proc_status(status_text, &mut detail);
        detail.start_time = parse_start_time(stat_text);
    }
    Ok(Some(detail))
}

/// 解析 `dumpsys meminfo <pid>` 输出：分类表 + App Summary。找不到进程块返回 None。
fn parse_meminfo(stdout: &str, pid: &str) -> Option<ProcessDetail> {
    let marker = format!("** MEMINFO in pid {pid} ");
    let body = &stdout[stdout.find(&marker)?..];
    let mut detail = ProcessDetail::default();
    let mut in_table = false;
    let mut in_summary = false;
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("App Summary") {
            in_table = false;
            in_summary = true;
            continue;
        }
        if in_summary {
            // 形如 "Java Heap:  28672 ..."，取冒号后第一个数字（Pss 列）。
            let Some((key, value)) = trimmed.split_once(':') else {
                continue;
            };
            let Some(value) = value
                .split_whitespace()
                .next()
                .and_then(|token| token.parse::<u64>().ok())
            else {
                continue;
            };
            match key.trim() {
                "Java Heap" => detail.java_heap_kb = value,
                "Native Heap" => detail.native_heap_kb = value,
                "Code" => detail.code_kb = value,
                "Stack" => detail.stack_kb = value,
                "Graphics" => detail.graphics_kb = value,
                "System" => detail.system_kb = value,
                "TOTAL PSS" => detail.total_pss_kb = value,
                _ => {}
            }
            continue;
        }
        if trimmed.contains('-') && trimmed.chars().all(|c| c == '-' || c.is_whitespace()) {
            in_table = true;
            continue;
        }
        if !in_table {
            continue;
        }
        if trimmed.is_empty() {
            in_table = false;
            continue;
        }
        // 形如 ".so mmap  9216  128  8192  64 ..."：首个纯数字前是类别名，之后依次
        // PSS / Private Dirty / Private Clean / SwapPss。
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        let Some(first_number) = tokens.iter().position(|token| {
            !token.is_empty() && token.bytes().all(|c| c.is_ascii_digit())
        }) else {
            continue;
        };
        if first_number == 0 {
            continue;
        }
        let numbers: Vec<u64> = tokens[first_number..]
            .iter()
            .filter_map(|token| token.parse().ok())
            .collect();
        let Some(&pss) = numbers.first() else {
            continue;
        };
        detail.categories.push(MemCategory {
            name: tokens[..first_number].join(" "),
            pss_kb: pss,
            private_dirty_kb: numbers.get(1).copied().unwrap_or_default(),
            private_clean_kb: numbers.get(2).copied().unwrap_or_default(),
            swap_pss_kb: numbers.get(3).copied().unwrap_or_default(),
        });
    }
    // 老设备缺 App Summary 时退回分类表 TOTAL 行。
    if detail.total_pss_kb == 0 {
        detail.total_pss_kb = detail
            .categories
            .iter()
            .find(|row| row.name == "TOTAL")
            .map_or(0, |row| row.pss_kb);
    }
    Some(detail)
}

fn parse_proc_status(text: &str, detail: &mut ProcessDetail) {
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let Some(number) = value
            .split_whitespace()
            .next()
            .and_then(|token| token.parse::<u64>().ok())
        else {
            continue;
        };
        match key.trim() {
            "VmRSS" => detail.rss_kb = number,
            "VmSwap" => detail.vm_swap_kb = number,
            "Threads" => detail.threads = number as u32,
            _ => {}
        }
    }
}

/// `stat -c %y` 输出 "2026-12-09 10:24:31.665 +0800" -> "10:24:31"。
fn parse_start_time(stat: &str) -> String {
    stat.split_whitespace()
        .nth(1)
        .and_then(|time| time.split('.').next())
        .unwrap_or_default()
        .to_string()
}

#[cfg(test)]
#[test]
fn launcher_activity_must_run_in_the_selected_process() {
    let output = "\
 Activity #0:
 ActivityInfo:
   name=com.example.app.MainActivity
   packageName=com.example.app
   enabled=true exported=true directBootAware=false
   ApplicationInfo:
     uid=10152 flags=0x0
 Activity #1:
 ActivityInfo:
   name=com.example.remote.MainActivity
   packageName=com.example.remote
   processName=com.example.remote:ui
   enabled=true exported=true directBootAware=false
   ApplicationInfo:
     uid=10153 flags=0x0
 Activity #2:
 ActivityInfo:
   name=com.example.private.MainActivity
   packageName=com.example.private
   enabled=true exported=true directBootAware=false
   permission=com.example.private.START
   ApplicationInfo:
     uid=10154 flags=0x0";
    let apps = parse_restartable_apps(output, 0);
    assert_eq!(apps.len(), 1);
    assert_eq!(
        apps[0].component,
        "com.example.app/com.example.app.MainActivity"
    );
    let mut process = ProcessInfo {
        args: "com.example.app".into(),
        user: "u0_a152".into(),
        ..ProcessInfo::default()
    };
    assert!(apps[0].matches(&process));
    process.user = "u10_a152".into();
    assert!(!apps[0].matches(&process));
}

fn restart_adb_shell(serial: &str, args: &[&str]) -> Result<String> {
    let output = new_command("adb")
        .args(["-s", serial, "shell"])
        .args(args)
        .output()
        .context(text::text(DeviceText::ErrRunRestartCommand))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        bail!(
            "{}",
            if detail.is_empty() {
                output.status.to_string()
            } else {
                detail.into()
            }
        );
    }
    Ok(stdout.into_owned())
}

fn parse_restartable_apps(output: &str, user: u32) -> Vec<RestartableApp> {
    output
        .split("Activity #")
        .filter_map(|entry| {
            let (_, entry) = entry.split_once("ActivityInfo:")?;
            let (activity, app) = entry.split_once("ApplicationInfo:")?;
            let field = |prefix| {
                activity
                    .lines()
                    .find_map(|line| line.trim().strip_prefix(prefix))
            };
            let package = field("packageName=")?;
            let name = field("name=")?;
            if field("processName=").is_some_and(|process| process != package)
                || field("permission=").is_some()
                || !field("enabled=").is_some_and(|value| value.starts_with("true exported=true "))
                || !valid_package_name(package)
                || name.is_empty()
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._$".contains(&c))
            {
                return None;
            }
            let mut uid_line = app
                .lines()
                .find_map(|line| line.trim().strip_prefix("uid="))?
                .split_whitespace();
            let uid: u32 = uid_line.next()?.parse().ok()?;
            let flags = u32::from_str_radix(uid_line.next()?.strip_prefix("flags=0x")?, 16).ok()?;
            // FLAG_PERSISTENT and FLAG_SUSPENDED prevent the normal stop-and-launch cycle.
            if uid / 100_000 != user
                || !(10_000..=19_999).contains(&(uid % 100_000))
                || flags & 0x4000_0008 != 0
            {
                return None;
            }
            Some(RestartableApp {
                package: package.into(),
                component: format!("{package}/{name}"),
                uid,
            })
        })
        .collect()
}

const MAIN_ACTIVITY: [&str; 4] = [
    "-a",
    "android.intent.action.MAIN",
    "-c",
    "android.intent.category.LAUNCHER",
];

fn query_restartable_apps(serial: &str, user: u32) -> Result<Vec<RestartableApp>> {
    let user_arg = user.to_string();
    let mut args = vec!["cmd", "package", "query-activities", "--user", &user_arg];
    args.extend(MAIN_ACTIVITY);
    Ok(parse_restartable_apps(
        &restart_adb_shell(serial, &args)?,
        user,
    ))
}

fn valid_package_name(package: &str) -> bool {
    package.contains('.')
        && package
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._".contains(&c))
}

fn installed_process_apps(output: &str, user: u32) -> impl Iterator<Item = (u32, &str)> {
    output.lines().filter_map(move |line| {
        let (package, uid) = line.trim().strip_prefix("package:")?.split_once(" uid:")?;
        let uid: u32 = uid.parse().ok()?;
        (valid_package_name(package)
            && uid / 100_000 == user
            && (10_000..=19_999).contains(&(uid % 100_000)))
        .then_some((uid, package))
    })
}

fn list_process_packages(serial: &str, user: u32) -> Result<String> {
    restart_adb_shell(
        serial,
        &["pm", "list", "packages", "--user", &user.to_string(), "-U"],
    )
}

pub fn fetch_process_apps(serial: &str) -> Result<ProcessApps> {
    let users = restart_adb_shell(serial, &["pm", "list", "users"])?;
    let mut apps = ProcessApps::default();
    for user in users.lines().filter_map(|line| {
        line.trim()
            .strip_prefix("UserInfo{")?
            .split_once(':')?
            .0
            .parse()
            .ok()
    }) {
        if let Ok(packages) = list_process_packages(serial, user) {
            apps.stoppable.extend(
                installed_process_apps(&packages, user)
                    .map(|(uid, package)| (uid, package.to_owned())),
            );
        }
        if let Ok(restartable) = query_restartable_apps(serial, user) {
            apps.restartable.extend(restartable);
        }
    }
    Ok(apps)
}

const PS_COMMAND: &[&str] = &["ps", "-A", "-w", "-o", "PID,UID:10,ARGS"];

fn process_ids(output: &str, matches: impl Fn(u32, u32, Option<&str>) -> bool) -> Result<Vec<u32>> {
    let mut rows = output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let uid = fields.next()?.parse().ok()?;
            let name = fields.next().filter(|_| fields.next().is_none());
            Some((pid, uid, name))
        })
        .peekable();
    if rows.peek().is_none() {
        bail!("{}", text::text(DeviceText::ErrProcessListUnreadable));
    }
    Ok(rows
        .filter_map(|(pid, uid, name)| matches(pid, uid, name).then_some(pid))
        .collect())
}

fn wait_for_process_state(ready: impl Fn() -> Result<bool>) -> Result<bool> {
    for attempt in 0..5 {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        if ready()? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn stop_app_process(
    shell: impl Fn(&[&str]) -> Result<String>,
    package: &str,
    uid: u32,
    pid: u32,
    unavailable: DeviceText,
) -> Result<StopOutcome> {
    let before = process_ids(&shell(PS_COMMAND)?, |_, owner, name| {
        owner == uid && name == Some(package)
    })?;
    if before.as_slice() != [pid] {
        bail!("{}", text::text(unavailable));
    }
    let user = (uid / 100_000).to_string();
    shell(&["am", "force-stop", "--user", &user, package])?;
    if wait_for_process_state(|| {
        process_ids(&shell(PS_COMMAND)?, |running, _, _| running == pid).map(|pids| pids.is_empty())
    })
    .context(text::text(DeviceText::KillUnconfirmed))?
    {
        Ok(StopOutcome::Stopped)
    } else {
        Ok(StopOutcome::StillRunning)
    }
}

#[cfg(test)]
#[test]
fn force_stop_success_requires_original_pid_to_disappear() {
    const TARGET: &str = "PID UID ARGS\n1 0 init\n42 1010152 com.example.app";
    for (after, expected) in [
        ("PID UID ARGS\n1 0 init", Ok(StopOutcome::Stopped)),
        (TARGET, Ok(StopOutcome::StillRunning)),
        ("", Err(())),
    ] {
        let sent = std::cell::Cell::new(false);
        let result = stop_app_process(
            |args| {
                if args == PS_COMMAND {
                    return Ok(if sent.get() { after } else { TARGET }.into());
                }
                assert_eq!(
                    args,
                    ["am", "force-stop", "--user", "10", "com.example.app"]
                );
                assert!(!sent.replace(true));
                Ok(String::new())
            },
            "com.example.app",
            1010152,
            42,
            DeviceText::KillUnavailable,
        );
        assert_eq!(result.map_err(|_| ()), expected);
    }
}

pub fn restart_process(serial: &str, process: &ProcessInfo) -> Result<RestartOutcome> {
    let unavailable = || anyhow::anyhow!("{}", text::text(DeviceText::RestartUnavailable));
    let pid: u32 = process.pid.parse().map_err(|_| unavailable())?;
    let user = process.android_app_uid().ok_or_else(unavailable)? / 100_000;
    let apps = query_restartable_apps(serial, user)?;
    let mut candidates = apps.iter().filter(|app| app.matches(process));
    let mut app = candidates.next().ok_or_else(unavailable)?;
    let user = user.to_string();
    if let Some(second) = candidates.next() {
        let mut args = vec![
            "cmd",
            "package",
            "resolve-activity",
            "--components",
            "--user",
            &user,
        ];
        args.extend(MAIN_ACTIVITY);
        args.extend(["-p", &app.package]);
        let resolved = restart_adb_shell(serial, &args)?;
        if let Some((package, name)) = resolved.trim().split_once('/') {
            let component = if name.starts_with('.') {
                format!("{package}/{package}{name}")
            } else {
                resolved.trim().to_owned()
            };
            app = [app, second]
                .into_iter()
                .chain(candidates)
                .find(|candidate| candidate.component == component)
                .unwrap_or(app);
        }
    }
    if stop_app_process(
        |args| restart_adb_shell(serial, args),
        &app.package,
        app.uid,
        pid,
        DeviceText::RestartUnavailable,
    )? == StopOutcome::StillRunning
    {
        return Ok(RestartOutcome::DidNotStop);
    }

    // A nested Activity class can contain '$', which the device shell would expand.
    let component = format!("'{}'", app.component);
    let mut args = vec!["am", "start", "-W", "--user", &user, "-n", &component];
    args.extend(MAIN_ACTIVITY);
    let output =
        restart_adb_shell(serial, &args).context(text::text(DeviceText::RestartStartFailed))?;
    if !output.lines().any(|line| line.trim() == "Status: ok") {
        bail!(
            "{}\n{}",
            text::text(DeviceText::RestartStartFailed),
            output.trim()
        );
    }
    if !wait_for_process_state(|| {
        let pids = process_ids(&restart_adb_shell(serial, PS_COMMAND)?, |_, uid, name| {
            uid == app.uid && name == Some(app.package.as_str())
        })?;
        Ok(!pids.is_empty() && !pids.contains(&pid))
    })
    .context(text::text(DeviceText::RestartUnconfirmed))?
    {
        bail!("{}", text::text(DeviceText::RestartUnconfirmed));
    }
    Ok(RestartOutcome::Restarted)
}

pub fn kill_process(serial: &str, process: &ProcessInfo) -> Result<StopOutcome> {
    let unavailable = || anyhow::anyhow!("{}", text::text(DeviceText::KillUnavailable));
    let pid = process.pid.parse().map_err(|_| unavailable())?;
    let uid = process.android_app_uid().ok_or_else(unavailable)?;
    let user = uid / 100_000;
    let packages = list_process_packages(serial, user)?;
    if !installed_process_apps(&packages, user).any(|app| app == (uid, process.args.as_str())) {
        return Err(unavailable());
    }
    stop_app_process(
        |args| restart_adb_shell(serial, args),
        &process.args,
        uid,
        pid,
        DeviceText::KillUnavailable,
    )
}

pub fn parse_repo_manifest(repo_path: &str) -> Result<Vec<RepoProject>> {
    let manifest_path = Path::new(repo_path).join(".repo/manifests/default.xml");
    if !manifest_path.exists() {
        bail!("{}", text::text(RepoText::NoManifestFile));
    }

    let content = std::fs::read_to_string(&manifest_path).with_context(|| {
        text::format(
            RepoText::ErrManifestRead,
            &[("path", &manifest_path.display().to_string())],
        )
    })?;

    let mut reader = Reader::from_str(&content);
    reader.config_mut().trim_text(true);

    let mut projects = Vec::new();
    let mut buf = Vec::new();
    let mut default_revision: Option<String> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) if e.name().as_ref() == "default" => {
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == "revision" {
                        default_revision = attr
                            .normalized_value(XmlVersion::Implicit1_0)
                            .ok()
                            .map(|v| v.into_owned());
                    }
                }
            }
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) if e.name().as_ref() == "project" => {
                let mut path = None;
                let mut name = None;
                let mut revision = None;
                for attr in e.attributes().flatten() {
                    match attr.key.as_ref() {
                        "path" => {
                            path = attr
                                .normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        }
                        "name" => {
                            name = attr
                                .normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        }
                        "revision" => {
                            revision = attr
                                .normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        }
                        _ => {}
                    }
                }
                if let (Some(p), Some(n)) = (path, name) {
                    let xml_branch = revision.or(default_revision.clone());
                    projects.push(RepoProject {
                        path: p,
                        name: n,
                        xml_branch,
                        local_branch: None,
                        actual_remote_branch: None,
                        status_codes: Vec::new(),
                    });
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => {
                let offset = (reader.error_position() as usize).min(content.len());
                let line = content[..offset].bytes().filter(|b| *b == b'\n').count() + 1;
                bail!(
                    "{}：{}",
                    text::format(RepoText::ErrManifestLine, &[("line", &line.to_string())]),
                    error
                )
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(projects)
}

pub fn fetch_single_project_branch(
    repo_path: &str,
    project_path: &str,
) -> (Option<String>, Option<String>) {
    let project_dir = Path::new(repo_path).join(project_path);
    if !project_dir.exists() {
        return (None, None);
    }

    let local = new_command("git")
        .current_dir(&project_dir)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string());

    let remote = new_command("git")
        .current_dir(&project_dir)
        .args(["rev-parse", "--abbrev-ref", "@{upstream}"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string());

    (local, remote)
}

pub fn disable_single_project_filemode_diff(repo_path: &str, project_path: &str) {
    let project_dir = Path::new(repo_path).join(project_path);
    if !project_dir.exists() {
        return;
    }

    let _ = new_command("git")
        .current_dir(&project_dir)
        .args(["config", "core.filemode", "false"])
        .output();
}

pub fn fetch_single_project_status_summary(
    repo_path: &str,
    project_path: &str,
) -> Vec<GitStatusCode> {
    let Ok(lines) = fetch_single_project_status_lines_ignoring_symlinks(repo_path, project_path)
    else {
        return Vec::new();
    };
    let mut unique = BTreeSet::new();

    for line in lines {
        let bytes = line.as_bytes();
        if bytes.len() < 2 {
            continue;
        }
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        for code in map_git_status_chars(x, y) {
            unique.insert(code);
        }
    }

    unique.into_iter().collect()
}

pub fn fetch_single_project_status_lines(
    repo_path: &str,
    project_path: &str,
) -> Result<Vec<String>> {
    let project_dir = Path::new(repo_path).join(project_path);
    if !project_dir.exists() {
        return Ok(Vec::new());
    }

    let output = new_command("git")
        .current_dir(&project_dir)
        .args(["status", "-s"])
        .output()
        .context(text::text(RepoText::ErrRunGitStatus))?;
    if !output.status.success() {
        bail!(
            "{}",
            text::format(
                RepoText::ErrGitStatusNonZero,
                &[(
                    "error",
                    &String::from_utf8_lossy(&output.stderr).trim().to_string()
                )],
            )
        );
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.trim_end().to_string())
        .filter(|line| !line.is_empty())
        .collect())
}

pub fn fetch_single_project_status_lines_ignoring_symlinks(
    repo_path: &str,
    project_path: &str,
) -> Result<Vec<String>> {
    let lines = fetch_single_project_status_lines(repo_path, project_path)?;
    let project_dir = Path::new(repo_path).join(project_path);
    Ok(lines
        .into_iter()
        .filter(|line| {
            parse_git_status_path(line)
                .as_deref()
                .is_none_or(|p| !is_tracked_symlink_path(&project_dir, p))
        })
        .collect())
}

fn map_git_status_chars(x: char, y: char) -> Vec<GitStatusCode> {
    let mut codes = BTreeSet::new();

    if x == '?' && y == '?' {
        codes.insert(GitStatusCode::Untracked);
    }

    for ch in [x, y] {
        match ch {
            'A' => {
                codes.insert(GitStatusCode::Added);
            }
            'M' => {
                codes.insert(GitStatusCode::Modified);
            }
            'D' => {
                codes.insert(GitStatusCode::Deleted);
            }
            'R' => {
                codes.insert(GitStatusCode::Renamed);
            }
            'C' => {
                codes.insert(GitStatusCode::Copied);
            }
            'U' => {
                codes.insert(GitStatusCode::Unmerged);
            }
            _ => {}
        }
    }

    codes.into_iter().collect()
}

fn parse_git_status_path(line: &str) -> Option<String> {
    let mut chars = line.chars();
    chars.next()?;
    chars.next()?;
    let rest: String = chars.collect();
    let raw = rest.trim_start();
    if raw.is_empty() {
        return None;
    }

    let candidate = if let Some((_, dst)) = raw.split_once(" -> ") {
        dst.trim()
    } else {
        raw
    };
    if candidate.is_empty() {
        return None;
    }

    Some(strip_wrapping_quotes(candidate))
}

fn strip_wrapping_quotes(value: &str) -> String {
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn is_tracked_symlink_path(project_dir: &Path, relative_path: &str) -> bool {
    let output = new_command("git")
        .current_dir(project_dir)
        .args(["ls-files", "--stage", "--", relative_path])
        .output();

    let Ok(output) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .any(|mode| mode == "120000")
}

#[cfg(test)]
mod tests {
    use super::{
        ComponentKind, PackagePermissionStatus, parse_manifest_xmltree, parse_package_permissions,
        parse_repo_manifest, parse_sha1_sha256,
    };

    #[test]
    fn runtime_cpu_uses_same_machine_time_for_process_and_system() {
        let first = "Tasks: 1 total\n800%cpu 800%user 0%sys 0%idle\nPID USER PR NI VIRT RES SHR S %CPU %MEM TIME+ ARGS\n9588 u0_a317 10 -10 8G 714M 280M S 800 12.4 1:00 com.mxnavi.travel.assistant\n";
        let second = "Tasks: 1 total\n800%cpu 112%user 27%nice 50%sys 610%idle 1%iow 0%irq 2%sirq 0%host\nPID USER PR NI VIRT RES SHR S %CPU %MEM TIME+ ARGS\n9588 u0_a317 10 -10 8G 714M 280M S 63.0 12.4 1:01 com.mxnavi.travel.assistant\n";
        let info = super::parse_runtime_info(&format!("{first}{second}"));
        assert_eq!(info.processes.len(), 1);
        assert_eq!(info.processes[0].cpu_percent, 7.875);
        assert_eq!(info.cpu_user, 17.375);
        assert_eq!(info.cpu_system, 6.5);
        assert_eq!(info.cpu_idle, 76.375);
    }

    #[test]
    fn fingerprint_parses_apksigner_and_keytool_formats() {
        let apksigner = "Signer #1 certificate DN: CN=Aurelien Schiltz, OU=Unknown, O=SocialChain\n\
             Signer #1 certificate SHA-256 digest: edf0ff488ec65fe2626b36ca21311dc8c1119339734ec363d31e053d724ad479\n\
             Signer #1 certificate SHA-1 digest: 968b5c651cb9ced6f0b0edc6cc71e5cf0c6e7aec\n\
             Signer #1 certificate MD5 digest: afc52658cf09982da85cbd89be138e6a";
        assert_eq!(
            parse_sha1_sha256(apksigner),
            Some((
                "968b5c651cb9ced6f0b0edc6cc71e5cf0c6e7aec".into(),
                "edf0ff488ec65fe2626b36ca21311dc8c1119339734ec363d31e053d724ad479".into(),
            ))
        );

        let keytool = "Certificate fingerprints:\n\t SHA1: 96:8B:5C:65\n\t SHA256: ED:F0:FF:48";
        assert_eq!(
            parse_sha1_sha256(keytool),
            Some(("96:8B:5C:65".into(), "ED:F0:FF:48".into()))
        );

        assert_eq!(parse_sha1_sha256("未签名的 jar 文件"), None);
    }

    const XMLTREE: &str = r#"N: android=http://schemas.android.com/apk/res/android (line=2)
  E: manifest (line=2)
    A: http://schemas.android.com/apk/res/android:versionCode(0x0101021b)=1
    A: package="com.example.demo"
    E: uses-permission (line=4)
      A: http://schemas.android.com/apk/res/android:name(0x01010003)="android.permission.INTERNET" (Raw: "android.permission.INTERNET")
    E: uses-permission (line=5)
      A: http://schemas.android.com/apk/res/android:name(0x01010003)="android.permission.CAMERA" (Raw: "android.permission.CAMERA")
    E: application (line=7)
      A: http://schemas.android.com/apk/res/android:label(0x01010001)="Demo" (Raw: "Demo")
      E: service (line=9)
        A: http://schemas.android.com/apk/res/android:name(0x01010003)="com.example.demo.SyncService" (Raw: "com.example.demo.SyncService")
      E: activity (line=11)
        A: http://schemas.android.com/apk/res/android:name(0x01010003)=".MainActivity" (Raw: ".MainActivity")
        A: http://schemas.android.com/apk/res/android:exported(0x01010010)=(type 0x12)0xffffffff
        E: intent-filter (line=12)
          E: action (line=13)
            A: http://schemas.android.com/apk/res/android:name(0x01010003)="android.intent.action.MAIN" (Raw: "android.intent.action.MAIN")
          E: category (line=14)
            A: http://schemas.android.com/apk/res/android:name(0x01010003)="android.intent.category.LAUNCHER" (Raw: "android.intent.category.LAUNCHER")
      E: receiver (line=16)
        A: http://schemas.android.com/apk/res/android:name(0x01010003)=".BootReceiver" (Raw: ".BootReceiver")
        A: http://schemas.android.com/apk/res/android:exported(0x01010010)=(type 0x12)0x0
      E: provider (line=18)
        A: http://schemas.android.com/apk/res/android:name(0x01010003)=".DataProvider" (Raw: ".DataProvider")
        A: http://schemas.android.com/apk/res/android:exported(0x01010010)=(type 0x12)0xffffffff
"#;

    #[test]
    fn manifest_parses_components_and_permissions() {
        let manifest = parse_manifest_xmltree(XMLTREE).unwrap();

        assert_eq!(manifest.package, "com.example.demo");
        assert_eq!(
            manifest.permissions,
            vec!["android.permission.INTERNET", "android.permission.CAMERA"]
        );
        let summary: Vec<_> = manifest
            .components
            .iter()
            .map(|component| {
                (
                    component.kind,
                    component.name.as_str(),
                    component.exported,
                    component.entry,
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                (
                    ComponentKind::Activity,
                    "com.example.demo.MainActivity",
                    true,
                    true
                ),
                (
                    ComponentKind::Service,
                    "com.example.demo.SyncService",
                    false,
                    false
                ),
                (
                    ComponentKind::Receiver,
                    "com.example.demo.BootReceiver",
                    false,
                    false
                ),
                (
                    ComponentKind::Provider,
                    "com.example.demo.DataProvider",
                    true,
                    false
                ),
            ]
        );
    }

    #[test]
    fn manifest_without_manifest_element_is_unparsable() {
        assert!(parse_manifest_xmltree("E: resources (line=1)\n").is_none());
    }

    const DUMPSYS: &str = r#"Packages:
  Package [com.example.demo] (abc123):
    userId=10123
    install permissions:
      android.permission.INTERNET: granted=true, flags=[ INSTALLED ]
      android.permission.CAMERA: granted=false, flags=[ RESTRICTED ]
    User 0: 
      runtime permissions:
        android.permission.CAMERA: granted=true, flags=[ USER_SET ]
"#;

    #[test]
    fn dumpsys_grant_state_prefers_runtime_section() {
        let status = parse_package_permissions(DUMPSYS);
        let PackagePermissionStatus::Installed(granted) = status else {
            panic!("expected installed");
        };
        assert_eq!(granted.get("android.permission.INTERNET"), Some(&true));
        assert_eq!(granted.get("android.permission.CAMERA"), Some(&true));
    }

    #[test]
    fn dumpsys_without_package_section_is_not_installed() {
        assert_eq!(
            parse_package_permissions("Unable to find package: com.missing\n"),
            PackagePermissionStatus::NotInstalled
        );
    }

    #[test]
    fn manifest_parse_error_reports_line_number() {
        let repo = std::env::temp_dir().join(format!("fka-manifest-{}", std::process::id()));
        let manifests = repo.join(".repo/manifests");
        std::fs::create_dir_all(&manifests).unwrap();
        std::fs::write(
            manifests.join("default.xml"),
            "<manifest>\n  <project path=\"a\" name=\"a\">\n</manifest>\n",
        )
        .unwrap();

        let error = parse_repo_manifest(&repo.to_string_lossy())
            .unwrap_err()
            .to_string();
        let _ = std::fs::remove_dir_all(&repo);

        assert!(error.contains("第 3 行"), "unexpected error: {error}");
    }
}

#[cfg(test)]
mod device_files_tests {
    use super::*;

    #[test]
    #[ignore = "requires FKA_TEST_DEVICE and a connected Android device"]
    fn reads_real_device_directories() {
        let serial = std::env::var("FKA_TEST_DEVICE").expect("set FKA_TEST_DEVICE");
        let root = list_device_files(&serial, "/").unwrap();
        assert!(
            root.iter()
                .any(|entry| entry.name == "sdcard" && entry.is_dir)
        );
        let storage = list_device_files(&serial, "/sdcard").unwrap();
        assert!(
            storage
                .iter()
                .any(|entry| entry.name == "Download" && entry.is_dir)
        );
        assert!(root.iter().all(|entry| entry.permissions.len() >= 10));
        assert!(
            list_device_files(&serial, "/proc/version")
                .unwrap_err()
                .to_string()
                .contains(text::text(DeviceText::FilesNotDirectory))
        );
        assert!(list_device_files(&serial, "/fka-missing-'$(echo unsafe)'").is_err());
    }

    #[test]
    #[ignore = "requires FKA_TEST_DEVICE and a connected Android device"]
    fn large_device_directory_loads_promptly() {
        let serial = std::env::var("FKA_TEST_DEVICE").expect("set FKA_TEST_DEVICE");
        let start = std::time::Instant::now();
        let entries = list_device_files(&serial, "/dev").unwrap();
        let elapsed = start.elapsed();
        eprintln!("/dev: {} entries in {elapsed:?}", entries.len());
        assert!(!entries.is_empty());
        assert!(
            elapsed < std::time::Duration::from_secs(2),
            "directory scan took {elapsed:?}"
        );
    }

    #[test]
    fn parses_batched_names_without_splitting_whitespace_or_link_arrows() {
        let bytes = "./ 文件 ' 名\n -> .txt \0./.hidden|file\0\0-rw-r--r--|2048|1730000000|2026-11-25 10:00:00.000000000 +0800\r\n-rw-------|1|1730000000|2026-11-25 10:00:00.000000000 +0800\r\n./sdcard\0./broken-link\0\0drwxrwxrwx|4096|1730000001|2026-11-25 10:01:00.000000000 +0800\nlrwxrwxrwx|21|1730000001|2026-11-25 10:01:00.000000000 +0800\n";
        let files = parse_device_files(bytes.as_bytes()).unwrap();
        assert_eq!(files.len(), 4);
        assert_eq!(files[0].name, " 文件 ' 名\n -> .txt ");
        assert_eq!(files[0].size, 2048);
        assert_eq!(files[0].modified_text, "2026-11-25 10:00:00");
        assert_eq!(files[1].name, ".hidden|file");
        assert!(files[2].is_dir);
        assert_eq!(files[2].permissions, "drwxrwxrwx");
        assert!(!files[3].is_dir);
        assert!(parse_device_files(b"").unwrap().is_empty());
        for invalid in [
            b"truncated".as_slice(),
            b"\0",
            b"./a\0",
            b"./a\0\0bad\n",
            b"./a\0./b\0\0-rw-r--r--|0|0|date\n",
            b"./a\0\0-rw-r--r--|bad|0|date\n",
            b"./a\0\0-rw-r--r--|0|0|date",
            b"\xff\0\0x|0|0|date\n",
        ] {
            assert!(parse_device_files(invalid).is_err());
        }
    }

    #[test]
    fn directory_errors_keep_the_actual_reason() {
        assert_eq!(
            file_list_error("sh: cd: /data/user/0: Permission denied"),
            text::text(DeviceText::FilesDenied)
        );
        assert_eq!(
            file_list_error("sh: cd: /missing: No such file or directory"),
            text::text(DeviceText::FilesMissing)
        );
        assert_eq!(
            file_list_error("sh: cd: /proc/version: Not a directory"),
            text::text(DeviceText::FilesNotDirectory)
        );
        assert_eq!(
            file_list_error("error: device offline"),
            "error: device offline"
        );
    }

    #[test]
    fn shell_paths_are_single_quoted() {
        assert!(
            file_list_command("/sdcard/it's $(touch nope); `id`")
                .contains("path='/sdcard/it'\"'\"'s $(touch nope); `id`'")
        );
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;
    use crate::device::{PullSource, TransferProgress};
    use std::sync::atomic::AtomicBool;

    fn noop_progress() -> impl Fn(TransferProgress) + Send + Sync {
        |_| {}
    }

    /// 非法路径在调用 adb 之前就被拒绝（离线可测）。
    #[test]
    fn pullable_rejects_invalid_paths_before_adb() {
        assert!(device_path_pullable("serial", "relative/path").is_err());
        assert!(device_path_pullable("serial", "/has\0nul").is_err());
    }

    /// adb 逐文件统计行解析：命中返回字节数，非统计行一律 None（回退项数进度）。
    #[test]
    fn parses_adb_per_file_summary_lines() {
        assert_eq!(
            parse_transfer_done_line("1486 KB/s (3456789 bytes in 2.285s)"),
            Some(3456789)
        );
        assert_eq!(
            parse_transfer_done_line("512 KB/s (98304 bytes in 0.18s)\r"),
            Some(98304)
        );
        assert_eq!(parse_transfer_done_line("adb: error: failed to copy"), None);
        assert_eq!(parse_transfer_done_line("total 42"), None);
        assert_eq!(parse_transfer_done_line("( bytes in 1.0s)"), None);
    }

    /// 取消标志在首项之前置位：不执行任何项、不产生失败记录。
    #[test]
    fn cancel_before_first_item_stops_everything() {
        let cancel = AtomicBool::new(true);
        let report = push_items(
            "serial-unused",
            "/sdcard",
            &["C:\\whatever".into()],
            &noop_progress(),
            &cancel,
        );
        assert!(report.cancelled);
        assert!(report.succeeded.is_empty());
        assert!(report.failed.is_empty());
    }

    /// 本地同名目标类型冲突在执行前判定：不调 adb、不删目标、其余语义不受影响。
    #[test]
    fn pull_type_conflict_fails_preflight_and_keeps_target() {
        let dir = std::env::temp_dir().join(format!("fka-pull-conflict-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 本地 x 是文件；设备 "/x/" 声明为目录 → 冲突。尾斜杠不应影响名称推导。
        std::fs::write(dir.join("x"), b"keep").unwrap();
        let report = pull_items(
            "serial-unused",
            &[PullSource {
                path: "/x/".into(),
                is_dir: true,
            }],
            &dir.to_string_lossy(),
            &noop_progress(),
            &AtomicBool::new(false),
        );
        assert!(report.succeeded.is_empty());
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].name, "x");
        assert_eq!(
            report.failed[0].error,
            text::text(DeviceText::TransferTypeConflict)
        );
        assert_eq!(std::fs::read(dir.join("x")).unwrap(), b"keep");

        // 同类型（都是文件）不触发 preflight 冲突——这里用不存在设备序列号会走 adb 失败，
        // 因此只验证"冲突判定"本身：本地目录 + 设备目录 → 无 preflight_error。
        std::fs::create_dir_all(dir.join("y")).unwrap();
        let report = pull_items(
            "serial-unused",
            &[PullSource {
                path: "/y".into(),
                is_dir: true,
            }],
            &dir.to_string_lossy(),
            &noop_progress(),
            // 立即取消，避免真的 spawn adb；preflight 通过与否可由失败记录区分。
            &AtomicBool::new(true),
        );
        assert!(report.cancelled);
        assert!(
            report.failed.is_empty(),
            "同类型目录不应有 preflight 失败: {:?}",
            report.failed
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "requires FKA_TEST_DEVICE and a connected Android device"]
    fn push_pull_roundtrip_on_device() {
        let serial = std::env::var("FKA_TEST_DEVICE").expect("set FKA_TEST_DEVICE");
        let tag = std::process::id();
        let tmp = std::env::temp_dir().join(format!("fka-transfer-{tag}"));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("sub dir")).unwrap();
        std::fs::write(tmp.join("file.txt"), b"hello").unwrap();
        std::fs::write(tmp.join("sub dir/n.txt"), b"nested").unwrap();
        let remote = format!("/sdcard/Download/fka-transfer-{tag}");
        let cancel = AtomicBool::new(false);

        // 推送文件与目录（含空格名），保留原名。
        let locals = vec![
            tmp.join("file.txt").to_string_lossy().into_owned(),
            tmp.join("sub dir").to_string_lossy().into_owned(),
        ];
        let report = push_items(
            &serial,
            "/sdcard/Download",
            &locals,
            &noop_progress(),
            &cancel,
        );
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(
            report.succeeded,
            vec!["file.txt".to_string(), "sub dir".to_string()]
        );

        // 拉取资格：普通文件与目录自身可拉取，不存在的路径不可。
        assert!(device_path_pullable(&serial, &format!("{remote}/file.txt")).unwrap());
        assert!(device_path_pullable(&serial, &remote).unwrap());
        assert!(
            !device_path_pullable(&serial, &format!("/sdcard/Download/fka-missing-{tag}")).unwrap()
        );

        // 覆盖：同名文件重推后内容以最新为准。
        std::fs::write(tmp.join("file.txt"), b"hello2").unwrap();
        let report = push_items(
            &serial,
            "/sdcard/Download",
            &locals[..1],
            &noop_progress(),
            &cancel,
        );
        assert!(report.failed.is_empty(), "{:?}", report.failed);

        // 拉取回本地新目录，文件与目录内容一致。
        let dest = tmp.join("dest");
        std::fs::create_dir_all(&dest).unwrap();
        let sources = [
            PullSource {
                path: format!("{remote}/file.txt"),
                is_dir: false,
            },
            PullSource {
                path: remote.clone(),
                is_dir: true,
            },
        ];
        let report = pull_items(
            &serial,
            &sources,
            &dest.to_string_lossy(),
            &noop_progress(),
            &cancel,
        );
        assert!(report.failed.is_empty(), "{:?}", report.failed);
        assert_eq!(std::fs::read(dest.join("file.txt")).unwrap(), b"hello2");
        assert_eq!(
            std::fs::read(dest.join("fka-transfer-{tag}/sub dir/n.txt")).unwrap(),
            b"nested"
        );

        // 类型冲突：本地同名文件 vs 设备目录 → preflight 失败且不删除目标。
        std::fs::write(dest.join(format!("fka-transfer-{tag}")), b"keep").unwrap();
        let report = pull_items(
            &serial,
            &sources[1..],
            &dest.to_string_lossy(),
            &noop_progress(),
            &cancel,
        );
        assert!(report.succeeded.is_empty());
        assert_eq!(
            report.failed[0].error,
            text::text(DeviceText::TransferTypeConflict)
        );
        assert_eq!(
            std::fs::read(dest.join(format!("fka-transfer-{tag}"))).unwrap(),
            b"keep"
        );

        let _ = new_command("adb")
            .args(["-s", &serial, "shell", "rm", "-rf", &remote])
            .output();
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod signature_progress_tests {
    use super::*;
    use crate::device::SignatureProgress;

    #[test]
    #[ignore = "requires FKA_TEST_DEVICE and an online Android device"]
    fn signature_progress_on_device() {
        let serial = std::env::var("FKA_TEST_DEVICE").expect("set FKA_TEST_DEVICE");
        let events = std::sync::Mutex::new(Vec::new());
        let info = fetch_framework_signature(&serial, &|progress| {
            eprintln!("{progress:?}");
            events.lock().unwrap().push(progress);
        })
        .unwrap();
        assert!(!info.sha1.is_empty());
        assert!(!info.sha256.is_empty());
        let events = events.into_inner().unwrap();
        assert!(matches!(
            events.first(),
            Some(SignatureProgress::Pulling {
                copied: 0,
                total: Some(_)
            })
        ));
        assert!(matches!(events.last(), Some(SignatureProgress::Parsing)));
        assert!(info.pulled_apk_path.metadata().unwrap().len() > 0);
    }

    #[test]
    fn parse_meminfo_extracts_summary_and_categories() {
        let stdout = "Applications Memory Usage (in Kilobytes):\n\
             Uptime: 12345 Realtime: 67890\n\n\
             ** MEMINFO in pid 3975 [com.example.demo] **\n\
             \x20                  Pss  Private  Private  SwapPss      Rss\n\
             \x20                Total    Dirty    Clean    Dirty    Total\n\
             \x20               ------   ------   ------   ------   ------\n\
             \x20 Native Heap    41980    41472      512      256    43800\n\
             \x20 Dalvik Heap    28672    28160      512      128    29600\n\
             \x20 .so mmap       9216      128     8192       64    12288\n\
             \x20 EGL mtrack    32768    32768        0        0    32768\n\
             \x20 Unknown       22528    21504     1024      384    24576\n\
             \x20 TOTAL        157052   128256    24320     1044   170624\n\n\
             \x20App Summary\n\
             \x20               ------\n\
             \x20 Java Heap:     28672     28160      512      128\n\
             \x20 Native Heap:   41980     41472      512      256\n\
             \x20 Code:          29696       128    27264      168\n\
             \x20 Stack:          1024      1024        0        0\n\
             \x20 Graphics:      32768     32768        0        0\n\
             \x20 System:        22912     21760     1152      396\n\
             \x20 TOTAL PSS:    157052    128256    24320     1044   TOTAL RSS: 170624\n";
        let detail = super::parse_meminfo(stdout, "3975").expect("应解析出进程块");
        assert_eq!(detail.java_heap_kb, 28672);
        assert_eq!(detail.native_heap_kb, 41980);
        assert_eq!(detail.code_kb, 29696);
        assert_eq!(detail.stack_kb, 1024);
        assert_eq!(detail.graphics_kb, 32768);
        assert_eq!(detail.system_kb, 22912);
        assert_eq!(detail.total_pss_kb, 157052);
        let names: Vec<&str> = detail.categories.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["Native Heap", "Dalvik Heap", ".so mmap", "EGL mtrack", "Unknown", "TOTAL"]);
        let so = &detail.categories[2];
        assert_eq!((so.pss_kb, so.private_dirty_kb, so.private_clean_kb, so.swap_pss_kb), (9216, 128, 8192, 64));
    }

    #[test]
    fn parse_meminfo_falls_back_to_total_row_without_summary() {
        let stdout = "** MEMINFO in pid 4078 [com.example.worker] **\n\
             \x20               ------   ------\n\
             \x20 Unknown        5632     5376\n\
             \x20 TOTAL         31744    25248\n";
        let detail = super::parse_meminfo(stdout, "4078").expect("应解析出进程块");
        assert_eq!(detail.total_pss_kb, 31744);
    }

    #[test]
    fn parse_meminfo_without_process_block_reports_gone() {
        let stdout = "Applications Memory Usage (in Kilobytes):\nUptime: 12345\n";
        assert!(super::parse_meminfo(stdout, "999999").is_none());
        // pid 前缀不能误匹配：查 397 时不应命中 3975 的块。
        let other = "** MEMINFO in pid 3975 [com.example.demo] **\n";
        assert!(super::parse_meminfo(other, "397").is_none());
    }

    #[test]
    fn parse_proc_status_reads_rss_swap_threads_and_start_time() {
        let status = "Name:\tpkg.example\nUmask:\t0077\nState:\tS (sleeping)\n\
             VmRSS:\t  214532 kB\nVmSwap:\t    8192 kB\nThreads:\t42\n";
        let mut detail = crate::device::ProcessDetail::default();
        super::parse_proc_status(status, &mut detail);
        assert_eq!((detail.rss_kb, detail.vm_swap_kb, detail.threads), (214532, 8192, 42));
        assert_eq!(
            super::parse_start_time("2026-12-09 10:24:31.665000000 +0800"),
            "10:24:31"
        );
    }
}
