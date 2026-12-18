#[cfg(not(target_os = "windows"))]
compile_error!("FkaTool 目前只支持 Windows");

pub mod apk;
pub mod app;
pub mod db;
pub mod device;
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
pub mod util;
