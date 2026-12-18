use super::*;
use crate::resource::text::{self, StartupText};
use anyhow::Context;
use std::os::windows::process::CommandExt;

pub(super) struct WindowsPlatform;

impl OsPlatform for WindowsPlatform {
    fn data_dir(&self) -> anyhow::Result<PathBuf> {
        Ok(
            PathBuf::from(
                std::env::var_os("LOCALAPPDATA").context("环境变量 LOCALAPPDATA 不可用")?,
            )
            .join("FkaTool"),
        )
    }
    fn cache_dir(&self) -> anyhow::Result<PathBuf> {
        Ok(std::env::current_dir()?.join("temp"))
    }
    fn command(&self, program: &str) -> Command {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    fn open_directory(&self, path: &Path) -> Command {
        let mut cmd = self.command("explorer");
        cmd.arg(path);
        cmd
    }
    fn launcher_dialog(&self) -> rfd::FileDialog {
        rfd::FileDialog::new().add_filter(text::text(StartupText::FileFilterExecutable), &["exe"])
    }
    fn launch(&self, path: &str) -> Command {
        self.command(path)
    }
    fn prepare_project(&self, dir: &Path) {
        let _ = self
            .command("git")
            .current_dir(dir)
            .args(["config", "core.filemode", "false"])
            .output();
    }
    fn find_tool(&self, name: &str) -> Option<PathBuf> {
        self.where_tool(name).or_else(|| {
            if name != "aapt2" {
                return None;
            }
            let signer = self.where_tool("apksigner")?;
            let dir = signer.parent()?;
            ["aapt2.exe", "aapt2"]
                .into_iter()
                .map(|file| dir.join(file))
                .find(|p| p.is_file())
        })
    }
}

impl WindowsPlatform {
    fn where_tool(&self, name: &str) -> Option<PathBuf> {
        let output = self
            .command("cmd")
            .args(["/c", "where", name])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .find(|s| !s.is_empty())
            .map(PathBuf::from)
    }
}
