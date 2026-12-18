use super::new_command;
use crate::resource::text::{self, ApkText, DeviceText};
use anyhow::{Context, Result, anyhow, bail};
use std::path::{Path, PathBuf};
pub fn get_apk_signature(apk_path: &Path) -> Result<(String, String)> {
    read_apk_fingerprint(apk_path)
}

pub(super) fn read_apk_fingerprint(apk_path: &Path) -> Result<(String, String)> {
    // SDK 里的 apksigner 是 .bat，CreateProcess 按 PATH 查找只补 .exe，
    // 必须先用 where 解析出全路径再执行。
    let apksigner_output = crate::os::current_platform()
        .find_tool("apksigner")
        .and_then(|apksigner| {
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
        // Build Tools 37 在证书信息前增加了 "V3.0 Signer:"。只截取摘要标签后的内容，
        // 保留 keytool 用于分隔字节的冒号。
        let digest = |labels: &[&str]| {
            labels.iter().find_map(|label| {
                let index = lower.find(label)? + label.len();
                normalized.get(index..).map(str::to_owned)
            })
        };
        if sha1.is_none() {
            sha1 = digest(&["sha1:", "sha-1digest:"]);
        }
        if sha256.is_none() {
            sha256 = digest(&["sha-256:", "sha256:", "sha-256digest:"]);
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

pub fn aapt2_path() -> Result<PathBuf> {
    crate::os::current_platform()
        .find_tool("aapt2")
        .context(text::text(ApkText::ErrAapt2NotFound))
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

#[cfg(test)]
mod tests {
    use super::*;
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

        assert_eq!(
            parse_sha1_sha256(&apksigner.replace("Signer #1", "V3.0 Signer:")),
            parse_sha1_sha256(apksigner)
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
}
