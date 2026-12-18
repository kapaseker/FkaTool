mod adb;
mod apk;
mod app_inventory;
mod git;
pub use app_inventory::{clear_app_data, list_installed_apps, read_app_icons, uninstall_app};

pub use adb::*;
pub use apk::*;
pub use git::*;

pub fn new_command(program: &str) -> std::process::Command {
    crate::os::current_platform().command(program)
}
