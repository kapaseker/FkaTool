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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackagePermissionStatus {
    NotInstalled,
    Installed(std::collections::HashMap<String, bool>),
}

pub type Signature = (String, String);
pub type SignatureTask<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<Signature, String>> + Send + 'a>>;

pub type InstallTask<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>>;

pub trait ApkBackend: Send + Sync {
    fn install<'a>(&self, serial: &'a str, path: &'a str) -> InstallTask<'a>;
    fn pick_file(&self) -> Option<String>;
    fn signature<'a>(&self, path: &'a str) -> SignatureTask<'a>;
    fn manifest(&self, path: &str) -> Result<ApkManifest, String>;
    fn permissions(&self, serial: &str, package: &str) -> Result<PackagePermissionStatus, String>;
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::Path;

    use super::{ApkBackend, ApkManifest, InstallTask, PackagePermissionStatus, SignatureTask};
    use crate::platform;
    use crate::resource::text::{self, ApkText};

    pub struct NativeApkBackend;

    impl ApkBackend for NativeApkBackend {
        fn install<'a>(&self, serial: &'a str, path: &'a str) -> InstallTask<'a> {
            Box::pin(async move {
                platform::install_local_apk(serial, Path::new(path))
                    .map_err(|error| error.to_string())
            })
        }

        fn pick_file(&self) -> Option<String> {
            rfd::FileDialog::new()
                .set_title(text::text(ApkText::SelectApkFile))
                .add_filter(text::text(ApkText::FileFilterApk), &["apk"])
                .pick_file()
                .map(|path| path.to_string_lossy().into_owned())
        }

        fn signature<'a>(&self, path: &'a str) -> SignatureTask<'a> {
            Box::pin(async move {
                platform::get_apk_signature(Path::new(path)).map_err(|error| error.to_string())
            })
        }

        fn manifest(&self, path: &str) -> Result<ApkManifest, String> {
            platform::read_apk_manifest(Path::new(path)).map_err(|error| error.to_string())
        }

        fn permissions(
            &self,
            serial: &str,
            package: &str,
        ) -> Result<PackagePermissionStatus, String> {
            platform::fetch_package_permissions(serial, package).map_err(|error| error.to_string())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeApkBackend;

#[cfg(any(test, target_arch = "wasm32", feature = "ui-test"))]
pub mod example {
    use super::*;
    use std::collections::HashMap;

    pub const PATH: &str = "E:\\FkaSamples\\demo-app-release.apk";
    pub const DEVICE: &str = "emulator-5554";

    pub fn signature() -> Signature {
        (
            "3f2c9a1d8b7e6f5a4c3d2e1f0a9b8c7d6e5f4a3b".into(),
            "9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b".into(),
        )
    }

    pub fn manifest() -> ApkManifest {
        ApkManifest {
            package: "com.example.demo".into(),
            application: Some("com.example.demo.DemoApp".into()),
            components: vec![
                ApkComponent {
                    kind: ComponentKind::Activity,
                    name: "com.example.demo.MainActivity".into(),
                    exported: true,
                    entry: true,
                },
                ApkComponent {
                    kind: ComponentKind::Activity,
                    name: "com.example.demo.SettingsActivity".into(),
                    exported: false,
                    entry: false,
                },
                ApkComponent {
                    kind: ComponentKind::Service,
                    name: "com.example.demo.SyncService".into(),
                    exported: false,
                    entry: false,
                },
                ApkComponent {
                    kind: ComponentKind::Receiver,
                    name: "com.example.demo.BootReceiver".into(),
                    exported: true,
                    entry: false,
                },
                ApkComponent {
                    kind: ComponentKind::Provider,
                    name: "com.example.demo.DataProvider".into(),
                    exported: false,
                    entry: false,
                },
            ],
            permissions: {
                let mut permissions: Vec<String> = vec![
                    "android.permission.INTERNET".into(),
                    "android.permission.CAMERA".into(),
                    "android.permission.READ_PHONE_STATE".into(),
                    "com.example.demo.permission.SYNC".into(),
                ];
                // 真实 APK 的权限列表通常长于一屏，fixture 也铺这么长，才能核对竖向滚动条。
                permissions
                    .extend((0..26).map(|index| format!("android.permission.EXTRA_{index:02}")));
                permissions
            },
        }
    }

    pub fn permissions() -> HashMap<String, bool> {
        HashMap::from([
            ("android.permission.INTERNET".to_string(), true),
            ("android.permission.CAMERA".to_string(), false),
            ("android.permission.READ_PHONE_STATE".to_string(), true),
        ])
    }
}
