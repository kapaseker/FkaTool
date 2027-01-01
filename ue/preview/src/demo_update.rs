use std::path::{Path, PathBuf};

use crate::update::{Release, UpdateBackend};

/// 预览环境的更新后端：不发网络请求，演示状态由 `set_update_scenario` 直达。
pub struct DemoUpdateBackend;

impl UpdateBackend for DemoUpdateBackend {
    fn latest(&self) -> Result<Option<Release>, String> {
        Ok(None)
    }

    fn download(
        &self,
        _release: &Release,
        _on_progress: &mut dyn FnMut(Option<f32>),
    ) -> Result<PathBuf, String> {
        Err("预览环境不支持下载".into())
    }

    fn install(&self, _package: &Path) -> Result<(), String> {
        Ok(())
    }
}
