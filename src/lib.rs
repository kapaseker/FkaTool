#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("FkaTool 目前支持 Windows 和 Linux");

pub mod apk;
pub mod app;
pub mod db;
pub mod device;
pub mod os;
// 在离屏测试中复用真实原型后端，验证共用页面的演示交互。
#[cfg(test)]
#[path = "../ue/preview/src/demo_device.rs"]
#[allow(dead_code)]
pub(crate) mod demo_device;
pub mod launcher;
pub mod pages;
pub mod platform;
pub mod repository;
pub mod resource;
#[cfg(test)]
pub(crate) mod test_window;
pub mod ui;
pub mod ui_test;
pub mod update;
pub mod util;
