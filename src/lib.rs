#[cfg(not(target_os = "windows"))]
compile_error!("This project only supports Windows.");

pub mod app;
pub mod message;
pub mod pages;
pub mod platform;
pub mod resource;
pub mod widget;
pub mod db;
pub mod util;
