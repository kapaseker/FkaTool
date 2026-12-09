#[cfg(not(target_os = "windows"))]
compile_error!("FkaTool 目前只支持 Windows");

pub mod apk;
pub mod app;
pub mod db;
pub mod device;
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
