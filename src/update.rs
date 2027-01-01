//! 应用自更新：检测 GitHub 最新版本、后台下载校验、提示并触发安装。

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::base::DialogChangeReason;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Styled,
    Task, Window, px,
};

use crate::resource::text::{self, SettingsText};
use crate::ui::{button, dialog, metrics, theme, toast};

/// GitHub Release 中当前平台可用的更新。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub asset: String,
    pub url: String,
    pub digest: Option<String>,
}

/// 失败后「重试」要重做的动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryKind {
    Check,
    Install { version: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Downloading { version: String, ratio: Option<f32> },
    Ready { version: String },
    Installing { version: String },
    Failed { message: String, retry: RetryKind },
}

/// 宿主平台的自更新后端：网络请求与安装都在后台阻塞上下文里执行。
pub trait UpdateBackend: Send + Sync {
    /// 查询比当前版本更新的 release；已是最新返回 `None`。
    fn latest(&self) -> Result<Option<Release>, String>;
    /// 下载并校验安装包，返回本地路径。
    fn download(
        &self,
        release: &Release,
        on_progress: &mut dyn FnMut(Option<f32>),
    ) -> Result<PathBuf, String>;
    /// 执行安装；成功时已安排重启（Windows 交给后台脚本拉起，Linux 直接拉起新实例）。
    fn install(&self, package: &std::path::Path) -> Result<(), String>;
}

enum DownloadMessage {
    Progress(Option<f32>),
    Done(Result<PathBuf, String>),
}

pub struct UpdateController {
    backend: Arc<dyn UpdateBackend>,
    state: UpdateState,
    package: Option<PathBuf>,
    dialog_open: bool,
    focus: FocusHandle,
    task: Option<Task<()>>,
}

impl UpdateController {
    pub fn new(backend: Arc<dyn UpdateBackend>, cx: &mut Context<Self>) -> Self {
        Self {
            backend,
            state: UpdateState::Idle,
            package: None,
            dialog_open: false,
            focus: cx.focus_handle(),
            task: None,
        }
    }

    pub fn state(&self) -> &UpdateState {
        &self.state
    }

    /// 已下载（或安装失败但安装包仍在）的版本号，供状态栏提示与弹窗使用。
    pub fn pending_version(&self) -> Option<&str> {
        match &self.state {
            UpdateState::Ready { version } => Some(version),
            UpdateState::Failed {
                retry: RetryKind::Install { version },
                ..
            } => Some(version),
            _ => None,
        }
    }

    pub fn is_install_dialog_open(&self) -> bool {
        self.dialog_open
    }

    /// 检查更新并自动下载。`manual=false` 时失败静默（恢复原状态），`manual=true` 时展示错误。
    pub fn check(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.pending_version().is_some()
            || matches!(
                self.state,
                UpdateState::Checking
                    | UpdateState::Downloading { .. }
                    | UpdateState::Installing { .. }
            )
        {
            return;
        }
        let previous = self.state.clone();
        self.state = UpdateState::Checking;
        cx.notify();

        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let checked = cx
                .background_spawn({
                    let backend = backend.clone();
                    async move { backend.latest() }
                })
                .await;
            let release = match checked {
                Ok(Some(release)) => release,
                Ok(None) => {
                    let _ = this.update(cx, |this, cx| {
                        this.state = UpdateState::UpToDate;
                        cx.notify();
                    });
                    return;
                }
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        this.state = if manual {
                            UpdateState::Failed {
                                message: error,
                                retry: RetryKind::Check,
                            }
                        } else {
                            previous
                        };
                        cx.notify();
                    });
                    return;
                }
            };

            let version = release.version.clone();
            let _ = this.update(cx, |this, cx| {
                this.state = UpdateState::Downloading {
                    version: version.clone(),
                    ratio: None,
                };
                cx.notify();
            });

            let (tx, rx) = async_channel::unbounded::<DownloadMessage>();
            let download = cx.background_spawn({
                let backend = backend.clone();
                async move {
                    let mut report = |ratio: Option<f32>| {
                        let _ = tx.try_send(DownloadMessage::Progress(ratio));
                    };
                    let result = backend.download(&release, &mut report);
                    let _ = tx.try_send(DownloadMessage::Done(result));
                }
            });
            while let Ok(message) = rx.recv().await {
                match message {
                    DownloadMessage::Progress(ratio) => {
                        let _ = this.update(cx, |this, cx| {
                            if let UpdateState::Downloading { ratio: current, .. } = &mut this.state
                            {
                                *current = ratio;
                                cx.notify();
                            }
                        });
                    }
                    DownloadMessage::Done(result) => {
                        let _ = this.update(cx, |this, cx| {
                            match result {
                                Ok(package) => {
                                    this.package = Some(package);
                                    this.state = UpdateState::Ready {
                                        version: version.clone(),
                                    };
                                }
                                Err(error) => {
                                    this.state = UpdateState::Failed {
                                        message: error,
                                        retry: RetryKind::Check,
                                    };
                                }
                            }
                            cx.notify();
                        });
                        break;
                    }
                }
            }
            download.await;
        }));
    }

    pub fn retry(&mut self, cx: &mut Context<Self>) {
        match &self.state {
            UpdateState::Failed {
                retry: RetryKind::Check,
                ..
            } => self.check(true, cx),
            UpdateState::Failed {
                retry: RetryKind::Install { version },
                ..
            } => {
                let version = version.clone();
                self.start_install(version, cx);
            }
            _ => {}
        }
    }

    pub fn open_install_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending_version().is_none() {
            return;
        }
        self.dialog_open = true;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub fn install(&mut self, cx: &mut Context<Self>) {
        let version = match &self.state {
            UpdateState::Ready { version } => version.clone(),
            UpdateState::Failed {
                retry: RetryKind::Install { version },
                ..
            } => version.clone(),
            _ => return,
        };
        self.start_install(version, cx);
    }

    fn start_install(&mut self, version: String, cx: &mut Context<Self>) {
        let Some(package) = self.package.clone() else {
            return;
        };
        self.dialog_open = false;
        self.state = UpdateState::Installing {
            version: version.clone(),
        };
        cx.notify();

        let backend = self.backend.clone();
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { backend.install(&package) })
                .await;
            match result {
                Ok(()) => {
                    #[cfg(not(target_arch = "wasm32"))]
                    cx.update(|cx| cx.quit());
                    #[cfg(target_arch = "wasm32")]
                    let _ = this.update(cx, |this, cx| {
                        this.state = UpdateState::Idle;
                        cx.notify();
                    });
                }
                Err(error) => {
                    let _ = this.update_in(cx, |this, window, cx| {
                        toast::error(
                            window,
                            cx,
                            text::format(SettingsText::UpdateFailed, &[("message", &error)]),
                        );
                        this.state = UpdateState::Failed {
                            message: error,
                            retry: RetryKind::Install {
                                version: version.clone(),
                            },
                        };
                        cx.notify();
                    });
                }
            }
        }));
    }

    /// 安装确认弹窗；由外壳（原生 AppShell / 预览 BrowserFrame）叠加渲染。
    pub fn dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.dialog_open {
            return None;
        }
        let version = self.pending_version()?.to_string();
        let body = gpui::div()
            .text_size(px(metrics::TEXT_MD))
            .text_color(t.text)
            .child(text::format(
                SettingsText::UpdateDialogMessage,
                &[("version", &version)],
            ));
        let later = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.dialog_open = false;
            cx.notify();
        });
        let install = cx.listener(|this, _: &ClickEvent, _window, cx| this.install(cx));
        let footer = gpui::div()
            .flex()
            .gap(px(8.))
            .child(button::secondary(
                "update-later",
                text::text(SettingsText::UpdateLater),
                t,
                later,
            ))
            .child(button::primary(
                "update-confirm-install",
                text::text(SettingsText::UpdateInstall),
                t,
                install,
            ));
        let close = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.dialog_open = false;
            cx.notify();
        });
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, _window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| {
                        this.dialog_open = false;
                        cx.notify();
                    });
                }
            };
        Some(
            dialog::modal(
                cx,
                text::text(SettingsText::UpdateDialogTitle),
                body,
                Some(footer),
                t,
                self.focus.clone(),
                close,
                on_open_change,
            )
            .into_any_element(),
        )
    }

    /// 预览/测试直达演示态。
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn preview_set_state(&mut self, state: UpdateState, cx: &mut Context<Self>) {
        self.state = state;
        cx.notify();
    }
}

/// 版本号 `x.y.z` 数字比较；候选版本解析失败视为不比当前新。
fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(candidate), Some(current)) => candidate > current,
        _ => false,
    }
}

fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let version = version.trim_start_matches('v');
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeUpdateBackend;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::fs::File;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use sha2::{Digest, Sha256};

    use super::{Release, UpdateBackend, is_newer};

    const LATEST_URL: &str = "https://api.github.com/repos/kapaseker/FkaTool/releases/latest";
    const USER_AGENT: &str = concat!("FkaTool/", env!("CARGO_PKG_VERSION"));

    pub struct NativeUpdateBackend;

    #[cfg(windows)]
    fn expected_asset(version: &str) -> String {
        format!("FkaTool-{version}-win-x64.msi")
    }

    #[cfg(target_os = "linux")]
    fn expected_asset(version: &str) -> String {
        format!("fkatool_{version}-1_amd64.deb")
    }

    fn agent(timeout: Duration) -> ureq::Agent {
        // ureq 默认用 Rustls，而本 crate 只启用了 native-tls，必须显式指定。
        ureq::Agent::config_builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .build(),
            )
            .timeout_global(Some(timeout))
            .build()
            .into()
    }

    fn get(url: &str, timeout: Duration) -> Result<ureq::http::Response<ureq::Body>, String> {
        agent(timeout)
            .get(url)
            .header("User-Agent", USER_AGENT)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|error| match error {
                ureq::Error::StatusCode(code) => format!("GitHub 返回 HTTP {code}"),
                other => other.to_string(),
            })
    }

    fn parse_release(body: &str, current_version: &str) -> Result<Option<Release>, String> {
        let json: serde_json::Value =
            serde_json::from_str(body).map_err(|error| format!("解析 GitHub 响应失败：{error}"))?;
        let tag = json
            .get("tag_name")
            .and_then(|value| value.as_str())
            .ok_or_else(|| "GitHub 响应缺少版本号".to_string())?;
        let version = tag.trim_start_matches('v').to_string();
        if !is_newer(&version, current_version) {
            return Ok(None);
        }
        let expected = expected_asset(&version);
        let assets = json
            .get("assets")
            .and_then(|value| value.as_array())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let asset = assets
            .iter()
            .find(|asset| {
                asset.get("name").and_then(|value| value.as_str()) == Some(expected.as_str())
            })
            .ok_or_else(|| format!("Release 中未找到安装包 {expected}"))?;
        let url = asset
            .get("browser_download_url")
            .and_then(|value| value.as_str())
            .ok_or_else(|| "安装包缺少下载地址".to_string())?;
        let digest = asset
            .get("digest")
            .and_then(|value| value.as_str())
            .map(str::to_string);
        Ok(Some(Release {
            version,
            asset: expected,
            url: url.to_string(),
            digest,
        }))
    }

    fn updates_dir() -> Result<PathBuf, String> {
        #[cfg(windows)]
        let base = crate::os::current_platform().data_dir();
        #[cfg(target_os = "linux")]
        let base = crate::os::current_platform().cache_dir();
        base.map(|dir| dir.join("updates"))
            .map_err(|error| error.to_string())
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn sha256_file(path: &Path) -> Result<String, String> {
        let mut file = File::open(path).map_err(|error| format!("读取安装包失败：{error}"))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let read = file
                .read(&mut buffer)
                .map_err(|error| format!("读取安装包失败：{error}"))?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        let digest = hasher.finalize();
        Ok(hex(digest.as_ref()))
    }

    fn download_package(
        release: &Release,
        on_progress: &mut dyn FnMut(Option<f32>),
    ) -> Result<PathBuf, String> {
        let dir = updates_dir()?;
        std::fs::create_dir_all(&dir).map_err(|error| format!("创建更新目录失败：{error}"))?;
        let target = dir.join(&release.asset);
        // updates 目录只保留当前版本的安装包，避免历次升级累积旧文件。
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path != target {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        let expected_digest = release
            .digest
            .as_deref()
            .and_then(|digest| digest.strip_prefix("sha256:"));
        if target.is_file() {
            let valid = match expected_digest {
                Some(expected) => sha256_file(&target)
                    .map(|actual| actual.eq_ignore_ascii_case(expected))
                    .unwrap_or(false),
                None => true,
            };
            if valid {
                on_progress(Some(1.0));
                return Ok(target);
            }
            let _ = std::fs::remove_file(&target);
        }

        let mut response = get(&release.url, Duration::from_secs(1800))?;
        let total = response.body().content_length();
        let mut reader = response.body_mut().as_reader();
        let result = (|| -> Result<(), String> {
            let mut file =
                File::create(&target).map_err(|error| format!("创建安装包失败：{error}"))?;
            let mut hasher = Sha256::new();
            let mut buffer = [0u8; 64 * 1024];
            let mut done: u64 = 0;
            on_progress(Some(0.));
            loop {
                let read = reader
                    .read(&mut buffer)
                    .map_err(|error| format!("下载失败：{error}"))?;
                if read == 0 {
                    break;
                }
                file.write_all(&buffer[..read])
                    .map_err(|error| format!("写入安装包失败：{error}"))?;
                hasher.update(&buffer[..read]);
                done += read as u64;
                on_progress(total.map(|total| {
                    if total == 0 {
                        1.
                    } else {
                        (done as f32 / total as f32).min(1.)
                    }
                }));
            }
            file.flush()
                .map_err(|error| format!("写入安装包失败：{error}"))?;
            if let Some(expected) = expected_digest {
                let digest = hasher.finalize();
                if !hex(digest.as_ref()).eq_ignore_ascii_case(expected) {
                    return Err("安装包校验失败".to_string());
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            let _ = std::fs::remove_file(&target);
            return Err(error);
        }
        on_progress(Some(1.0));
        Ok(target)
    }

    #[cfg(windows)]
    fn install_package(package: &Path) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        let exe = std::env::current_exe().map_err(|error| format!("无法定位当前程序：{error}"))?;
        // 等当前进程退出后静默升级（/passive 仅进度条），装完删除安装包并拉起新版本。
        let script = format!(
            "ping -n 2 127.0.0.1 >nul & start \"\" /wait msiexec /i \"{}\" /passive /norestart & del /f /q \"{}\" & start \"\" \"{}\"",
            package.display(),
            package.display(),
            exe.display()
        );
        crate::os::current_platform()
            .command("cmd")
            .arg("/C")
            .raw_arg(&script)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("无法启动安装程序：{error}"))
    }

    #[cfg(target_os = "linux")]
    fn install_package(package: &Path) -> Result<(), String> {
        let status = std::process::Command::new("pkexec")
            .args(["apt-get", "install", "-y"])
            .arg(package)
            .status()
            .map_err(|error| format!("无法启动 pkexec：{error}"))?;
        if !status.success() {
            return Err(match status.code() {
                Some(126) | Some(127) => "安装已取消".to_string(),
                Some(code) => format!("安装失败（退出码 {code}）"),
                None => "安装失败".to_string(),
            });
        }
        let _ = std::fs::remove_file(package);
        if let Err(error) = std::process::Command::new("/usr/bin/fkatool").spawn() {
            log::warn!("重新启动新版本失败: {error}");
        }
        Ok(())
    }

    impl UpdateBackend for NativeUpdateBackend {
        fn latest(&self) -> Result<Option<Release>, String> {
            let mut response = get(LATEST_URL, Duration::from_secs(20))?;
            let body = response
                .body_mut()
                .read_to_string()
                .map_err(|error| format!("读取 GitHub 响应失败：{error}"))?;
            parse_release(&body, env!("CARGO_PKG_VERSION"))
        }

        fn download(
            &self,
            release: &Release,
            on_progress: &mut dyn FnMut(Option<f32>),
        ) -> Result<PathBuf, String> {
            download_package(release, on_progress)
        }

        fn install(&self, package: &Path) -> Result<(), String> {
            install_package(package)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn https_agent_uses_native_tls() {
            let agent = agent(Duration::from_secs(1));
            assert_eq!(
                agent.config().tls_config().provider(),
                ureq::tls::TlsProvider::NativeTls
            );
        }

        #[test]
        fn parse_release_picks_matching_asset() {
            let asset = expected_asset("0.3.0");
            let body = format!(
                r#"{{
                    "tag_name": "v0.3.0",
                    "assets": [
                        {{"name": "other.txt", "browser_download_url": "https://example.com/other"}},
                        {{"name": "{asset}", "browser_download_url": "https://example.com/{asset}", "digest": "sha256:abc"}}
                    ]
                }}"#
            );
            let release = parse_release(&body, "0.2.9").unwrap().unwrap();
            assert_eq!(release.version, "0.3.0");
            assert_eq!(release.asset, asset);
            assert_eq!(release.url, format!("https://example.com/{asset}"));
            assert_eq!(release.digest.as_deref(), Some("sha256:abc"));
        }

        #[test]
        fn parse_release_skips_same_or_older() {
            let body = r#"{"tag_name":"v0.2.9","assets":[]}"#;
            assert!(parse_release(body, "0.2.9").unwrap().is_none());
            let body = r#"{"tag_name":"v0.2.8","assets":[]}"#;
            assert!(parse_release(body, "0.2.9").unwrap().is_none());
        }

        #[test]
        fn parse_release_errors_without_platform_asset() {
            let body = r#"{"tag_name":"v0.3.0","assets":[]}"#;
            assert!(parse_release(body, "0.2.9").is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use gpui_kit::AppContext;
    use gpui_kit::gpui::Entity;

    use super::is_newer;
    use super::{Release, UpdateBackend, UpdateController, UpdateState};

    #[test]
    fn version_comparison_is_numeric() {
        assert!(is_newer("0.3.0", "0.2.9"));
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("1.0.0", "0.99.99"));
        assert!(!is_newer("0.2.9", "0.2.9"));
        assert!(!is_newer("0.2.8", "0.2.9"));
        assert!(!is_newer("bad", "0.2.9"));
    }

    struct Fake;

    impl UpdateBackend for Fake {
        fn latest(&self) -> Result<Option<Release>, String> {
            Ok(Some(Release {
                version: "0.3.0".into(),
                asset: "FkaTool-0.3.0-win-x64.msi".into(),
                url: "https://example.com/pkg".into(),
                digest: None,
            }))
        }

        fn download(
            &self,
            _: &Release,
            on_progress: &mut dyn FnMut(Option<f32>),
        ) -> Result<std::path::PathBuf, String> {
            on_progress(Some(0.5));
            on_progress(Some(1.0));
            Ok(std::path::PathBuf::from("/tmp/pkg"))
        }

        fn install(&self, _: &Path) -> Result<(), String> {
            Ok(())
        }
    }

    /// 检查到新版本后自动下载并进入 Ready，状态栏可读到待安装版本。
    #[gpui_kit::test]
    fn controller_checks_and_downloads_to_ready(cx: &mut gpui_kit::TestAppContext) {
        cx.update(gpui_kit::base::init);
        let controller: Entity<UpdateController> =
            cx.update(|cx| cx.new(|cx| UpdateController::new(Arc::new(Fake), cx)));
        cx.update(|cx| controller.update(cx, |update, cx| update.check(true, cx)));
        cx.run_until_parked();
        cx.update(|cx| {
            let controller = controller.read(cx);
            assert_eq!(
                controller.state(),
                &UpdateState::Ready {
                    version: "0.3.0".into()
                }
            );
            assert_eq!(controller.pending_version(), Some("0.3.0"));
        });
    }
}
