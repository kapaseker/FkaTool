use super::*;
use anyhow::Context;
use std::{env, os::unix::fs::PermissionsExt};

pub(super) struct LinuxPlatform;

fn xdg_dir(key: &str, fallback: &str) -> anyhow::Result<PathBuf> {
    let base = env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(fallback)))
        .context("无法确定用户目录")?;
    Ok(base.join("fkatool"))
}

fn executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn sdk_tool(root: &Path, name: &str) -> Option<PathBuf> {
    if name == "adb" {
        let path = root.join("platform-tools/adb");
        return executable(&path).then_some(path);
    }
    // 先选最新的稳定版，按数字比较版本号。
    root.join("build-tools")
        .read_dir()
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path().join(name);
            if !executable(&path) {
                return None;
            }
            let version = entry.file_name();
            let version = version.to_string_lossy();
            let numbers = version
                .split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
                .ok();
            Some((numbers, path))
        })
        .max()
        .map(|(_, path)| path)
}

impl OsPlatform for LinuxPlatform {
    fn data_dir(&self) -> anyhow::Result<PathBuf> {
        xdg_dir("XDG_DATA_HOME", ".local/share")
    }
    fn cache_dir(&self) -> anyhow::Result<PathBuf> {
        xdg_dir("XDG_CACHE_HOME", ".cache")
    }
    fn find_tool(&self, name: &str) -> Option<PathBuf> {
        if let Some(path) = env::var_os("PATH").and_then(|paths| {
            env::split_paths(&paths)
                .map(|dir| dir.join(name))
                .find(|p| executable(p))
        }) {
            return Some(path);
        }
        match name {
            "adb" | "aapt2" | "apksigner" => [
                env::var_os("ANDROID_HOME").map(PathBuf::from),
                env::var_os("ANDROID_SDK_ROOT").map(PathBuf::from),
                env::home_dir().map(|home| home.join("Android/Sdk")),
            ]
            .into_iter()
            .flatten()
            .filter(|p| p.is_absolute())
            .find_map(|root| sdk_tool(&root, name))
            .or_else(|| {
                if name != "aapt2" {
                    return None;
                }
                let path = self.find_tool("apksigner")?.parent()?.join("aapt2");
                executable(&path).then_some(path)
            }),
            "keytool" => env::var_os("JAVA_HOME")
                .map(|dir| PathBuf::from(dir).join("bin/keytool"))
                .filter(|p| p.is_absolute() && executable(p)),
            _ => None,
        }
    }
    fn command(&self, program: &str) -> Command {
        match program {
            "adb" | "keytool" | "aapt2" | "apksigner" | "git" => {
                Command::new(self.find_tool(program).unwrap_or_else(|| program.into()))
            }
            _ => Command::new(program),
        }
    }
    fn open_directory(&self, path: &Path) -> Command {
        let mut cmd = Command::new("xdg-open");
        cmd.arg(path);
        cmd
    }
    fn launcher_dialog(&self) -> rfd::FileDialog {
        rfd::FileDialog::new()
    }
    fn launch(&self, path: &str) -> Command {
        if path.ends_with(".desktop") {
            let mut cmd = Command::new("gio");
            cmd.args(["launch", path]);
            cmd
        } else {
            Command::new(path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sdk_skips_non_executables_and_sorts_numerically() {
        let root = tempfile::tempdir().unwrap();
        for version in ["9.0.0", "10.0.0", "11.0.0"] {
            let dir = root.path().join("build-tools").join(version);
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("aapt2");
            std::fs::write(&file, "").unwrap();
            if version != "11.0.0" {
                std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        assert!(
            sdk_tool(root.path(), "aapt2")
                .unwrap()
                .ends_with("10.0.0/aapt2")
        );
    }
    #[test]
    fn launch_preserves_spaces_and_shell_characters() {
        let path = "/tmp/Some $tool.desktop";
        let cmd = LinuxPlatform.launch(path);
        assert_eq!(cmd.get_program(), "gio");
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["launch", path]);
        assert_eq!(
            LinuxPlatform.launch("/tmp/My App.AppImage").get_program(),
            "/tmp/My App.AppImage"
        );
    }
}
