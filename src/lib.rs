#[cfg(not(target_os = "windows"))]
compile_error!("FkaTool 目前只支持 Windows");

pub mod app;
pub mod db;
pub mod pages;
pub mod platform;
pub mod resource;
pub mod ui;
pub mod ui_test;
pub mod util;
