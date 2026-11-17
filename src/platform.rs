use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::resource::text::{self, ApkText, DeviceText, RepoText};
use anyhow::{Context, Result, anyhow, bail};
use log::{debug, warn};
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};

const CREATE_NO_WINDOW: u32 = 0x08000000;
pub const BRANCH_FETCH_CONCURRENCY: usize = 4;

pub fn new_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

pub fn is_repo_dir(path: &Path) -> bool {
    path.join(".repo/manifests/default.xml").exists()
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskInfo {
    pub filesystem: String,
    pub size: String,
    pub used: String,
    pub available: String,
    pub use_percent: String,
    pub mounted_on: String,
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

pub fn fetch_framework_signature(serial: &str) -> Result<SignatureInfo> {
    let apk_path = pull_framework_res(serial)?;
    let (sha1, sha256) = read_apk_fingerprint(&apk_path)?;
    Ok(SignatureInfo {
        sha1,
        sha256,
        pulled_apk_path: apk_path,
    })
}

fn pull_framework_res(serial: &str) -> Result<PathBuf> {
    let cwd = std::env::current_dir().context(text::text(DeviceText::ErrReadCurrentDirFailed))?;
    let device_dir = cwd.join("temp").join(sanitize_device_dir_name(serial));
    std::fs::create_dir_all(&device_dir).with_context(|| {
        text::format(
            DeviceText::ErrCreateDirFailed,
            &[("path", &device_dir.display().to_string())],
        )
    })?;

    let target_path = device_dir.join("framework-res.apk");
    let output = new_command("adb")
        .args([
            "-s",
            serial,
            "pull",
            "/system/framework/framework-res.apk",
            target_path.to_string_lossy().as_ref(),
        ])
        .output()
        .with_context(|| {
            text::format(DeviceText::ErrPullFrameworkFailed, &[("serial", serial)])
        })?;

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

pub fn get_apk_signature(apk_path: &Path) -> Result<(String, String)> {
    read_apk_fingerprint(apk_path)
}

fn read_apk_fingerprint(apk_path: &Path) -> Result<(String, String)> {
    let apksigner_output = new_command("apksigner")
        .args([
            "verify",
            "--print-certs",
            apk_path.to_string_lossy().as_ref(),
        ])
        .output();

    if let Ok(output) = apksigner_output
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
            &[("error", String::from_utf8_lossy(&keytool_output.stderr).trim())],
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
        if sha1.is_none() && lower.contains("sha1:") {
            let value = normalized.split_once(':')?.1;
            sha1 = Some(value.to_string());
        }
        if sha256.is_none() && (lower.contains("sha-256:") || lower.contains("sha256:")) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentKind {
    Activity,
    Service,
    Receiver,
    Provider,
}

impl ComponentKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Activity => "Activity",
            Self::Service => "Service",
            Self::Receiver => "Receiver",
            Self::Provider => "Provider",
        }
    }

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApkComponent {
    pub kind: ComponentKind,
    pub name: String,
    pub exported: bool,
    /// intent-filter 同时包含 MAIN 与 LAUNCHER。
    pub entry: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApkManifest {
    pub package: String,
    pub application: Option<String>,
    pub components: Vec<ApkComponent>,
    pub permissions: Vec<String>,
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
                && matches!(elem.tag.as_str(), "uses-permission" | "uses-permission-sdk-23")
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackagePermissionStatus {
    NotInstalled,
    Installed(std::collections::HashMap<String, bool>),
}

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
            let target = if is_runtime { &mut runtime } else { &mut install };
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

pub fn fetch_runtime_info(serial: &str) -> Result<RuntimeInfo> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "top", "-b", "-n", "1"])
        .output()
        .context(text::text(DeviceText::ErrRunTopFailed))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        warn!("top stderr: {}", stderr);
        let message = text::format(DeviceText::ErrTopNonZero, &[("error", &stderr)]);
        bail!(message);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut info = RuntimeInfo::default();
    let mut cpu_matched = false;
    let mut mem_matched = false;
    let mut proc_count = 0usize;
    let mut header_skipped = false;

    for line in stdout.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_lowercase();

        if !cpu_matched && lower.contains("%user") {
            debug!("CPU line: {}", trimmed);
            parse_cpu_line(trimmed, &mut info);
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

    Ok(info)
}

fn parse_cpu_line(line: &str, info: &mut RuntimeInfo) {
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

pub fn fetch_package_list(serial: &str) -> Result<HashSet<String>> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "pm", "list", "packages"])
        .output()
        .context(text::text(DeviceText::ErrRunPmListFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrPmListNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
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

pub fn kill_process(serial: &str, package_name: &str) -> Result<()> {
    let output = new_command("adb")
        .args(["-s", serial, "shell", "am", "force-stop", package_name])
        .output()
        .context(text::text(DeviceText::ErrRunForceStopFailed))?;
    if !output.status.success() {
        let message = text::format(
            DeviceText::ErrForceStopNonZero,
            &[("error", String::from_utf8_lossy(&output.stderr).trim())],
        );
        bail!(message);
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct RepoProject {
    pub path: String,
    pub name: String,
    pub xml_branch: Option<String>,
    pub local_branch: Option<String>,
    pub actual_remote_branch: Option<String>,
    pub status_codes: Vec<GitStatusCode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitStatusCode {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Unmerged,
    Untracked,
}

impl GitStatusCode {
    pub fn short(self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Copied => "C",
            Self::Unmerged => "U",
            Self::Untracked => "?",
        }
    }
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
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e))
                if e.name().as_ref() == "default" =>
            {
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == "revision" {
                        default_revision = attr
                            .normalized_value(XmlVersion::Implicit1_0)
                            .ok()
                            .map(|v| v.into_owned());
                    }
                }
            }
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e))
                if e.name().as_ref() == "project" =>
            {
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
                &[("error", &String::from_utf8_lossy(&output.stderr).trim().to_string())],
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
        parse_repo_manifest,
    };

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
                (ComponentKind::Activity, "com.example.demo.MainActivity", true, true),
                (
                    ComponentKind::Service,
                    "com.example.demo.SyncService",
                    false,
                    false
                ),
                (ComponentKind::Receiver, "com.example.demo.BootReceiver", false, false),
                (ComponentKind::Provider, "com.example.demo.DataProvider", true, false),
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
