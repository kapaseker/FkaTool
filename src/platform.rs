use std::sync::OnceLock;

use crate::resource::strings;

#[derive(Debug, Clone)]
pub enum Platform {
    Windows,
    Linux,
    Mac,
}

impl Platform {
    pub fn name(&self) -> &'static str {
        match self {
            Platform::Windows => strings::PLATFORM_WINDOWS,
            Platform::Linux => strings::PLATFORM_LINUX,
            Platform::Mac => strings::PLATFORM_MAC,
        }
    }

    pub fn adb_installed(&self) -> bool {
        match self {
            Platform::Windows => std::process::Command::new("cmd")
                .args(["/c", "where", "adb"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false),
            Platform::Linux => std::process::Command::new("sh")
                .args(["-c", "which adb"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false),
            Platform::Mac => false,
        }
    }
}

static PLATFORM_INSTANCE: OnceLock<Platform> = OnceLock::new();

fn init_platform() -> Platform {
    if cfg!(target_os = "windows") {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Mac
    } else {
        Platform::Linux
    }
}

pub fn current_platform() -> &'static Platform {
    PLATFORM_INSTANCE.get_or_init(init_platform)
}
