#![allow(dead_code)]

#[cfg(not(target_arch = "wasm32"))]
compile_error!("The browser preview requires --target wasm32-unknown-unknown");

#[path = "../../../src/apk.rs"]
mod apk;
#[path = "../../../src/pages/apk.rs"]
mod apk_page;
#[path = "../../../src/device.rs"]
mod device;
#[path = "../../../src/pages/device/mod.rs"]
mod device_page;
#[path = "../../../src/launcher.rs"]
mod launcher;
#[path = "../../../src/pages/repo/mod.rs"]
mod repo;
#[path = "../../../src/repository.rs"]
mod repository;
#[path = "../../../src/resource/mod.rs"]
mod resource;
#[path = "../../../src/pages/settings.rs"]
mod settings;
#[path = "../../../src/pages/startup.rs"]
mod startup;
#[path = "../../../src/ui/mod.rs"]
mod ui;
#[path = "../../../src/update.rs"]
mod update;

mod browser;
mod demo_apk;
mod demo_db;
mod demo_device;
mod demo_launcher;
mod demo_update;
