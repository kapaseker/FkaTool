use std::{future::pending, sync::Mutex};

use crate::apk::{ApkBackend, ApkManifest, PackagePermissionStatus, SignatureTask, example};

#[derive(Clone, Copy, Default)]
pub enum ApkScenario {
    #[default]
    Normal,
    Loading,
    Error,
}

#[derive(Default)]
pub struct DemoApkBackend(Mutex<ApkScenario>);

impl DemoApkBackend {
    pub fn set_scenario(&self, scenario: ApkScenario) {
        *self.0.lock().unwrap() = scenario;
    }
}

impl ApkBackend for DemoApkBackend {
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
            ApkScenario::Error => Err("无法读取 AndroidManifest.xml".into()),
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
