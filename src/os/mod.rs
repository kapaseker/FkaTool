//! 宿主系统边界。Android 设备上的 shell 命令仍由共用 ADB 层处理。
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

pub trait OsPlatform: Send + Sync {
    fn data_dir(&self) -> anyhow::Result<PathBuf>;
    fn cache_dir(&self) -> anyhow::Result<PathBuf>;
    fn find_tool(&self, name: &str) -> Option<PathBuf>;
    fn command(&self, program: &str) -> Command;
    fn open_directory(&self, path: &Path) -> Command;
    fn launcher_dialog(&self) -> rfd::FileDialog;
    fn launch(&self, path: &str) -> Command;
    fn prepare_project(&self, _dir: &Path) {}
}

pub fn current_platform() -> &'static dyn OsPlatform {
    static INSTANCE: LazyLock<Arc<dyn OsPlatform>> = LazyLock::new(|| {
        #[cfg(windows)]
        {
            Arc::new(windows::WindowsPlatform)
        }
        #[cfg(target_os = "linux")]
        {
            Arc::new(linux::LinuxPlatform)
        }
    });
    INSTANCE.as_ref()
}
