use std::{future::pending, sync::Mutex};

use crate::apk::{
    ApkBackend, ApkManifest, InstallTask, PackagePermissionStatus, SignatureTask, example,
};

#[derive(Clone, Copy, Default)]
pub enum ApkScenario {
    #[default]
    Normal,
    Loading,
    Error,
}

pub struct DemoApkBackend(Mutex<ApkScenario>, pub gpui_kit::gpui::BackgroundExecutor);

impl DemoApkBackend {
    pub fn new(executor: gpui_kit::gpui::BackgroundExecutor) -> Self {
        Self(Mutex::new(ApkScenario::Normal), executor)
    }

    pub fn set_scenario(&self, scenario: ApkScenario) {
        *self.0.lock().unwrap() = scenario;
    }
}

impl ApkBackend for DemoApkBackend {
    fn install<'a>(&self, _: &'a str, _: &'a str) -> InstallTask<'a> {
        let scenario = *self.0.lock().unwrap();
        let executor = self.1.clone();
        Box::pin(async move {
            executor.timer(std::time::Duration::from_secs(2)).await;
            match scenario {
                ApkScenario::Normal => Ok(()),
                ApkScenario::Loading => pending().await,
                ApkScenario::Error => Err("INSTALL_FAILED_INVALID_APK".into()),
            }
        })
    }

    fn pick_file(&self) -> Option<String> {
        Some(example::PATH.into())
    }

    fn signature<'a>(&self, _: &'a str) -> SignatureTask<'a> {
        let scenario = *self.0.lock().unwrap();
        Box::pin(async move {
            match scenario {
                ApkScenario::Normal => Ok(example::signature()),
                ApkScenario::Loading => pending().await,
                ApkScenario::Error => Err("文件不是有效的 APK 归档".into()),
            }
        })
    }

    fn manifest(&self, _: &str) -> Result<ApkManifest, String> {
        match *self.0.lock().unwrap() {
            ApkScenario::Error => Err("无法读取应用信息，请确认 APK 文件完整".into()),
            _ => Ok(example::manifest()),
        }
    }

    fn permissions(&self, serial: &str, package: &str) -> Result<PackagePermissionStatus, String> {
        if serial == example::DEVICE && package == "com.example.demo" {
            Ok(PackagePermissionStatus::Installed(example::permissions()))
        } else {
            Ok(PackagePermissionStatus::NotInstalled)
        }
    }
}
