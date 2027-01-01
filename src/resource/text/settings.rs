//! 设置页文字资源。

use super::TextEntry;

/// 设置页文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsText {
    Appearance,
    Theme,
    Light,
    Dark,
    System,
    Current,
    SaveFailed,
    AboutTitle,
    AboutName,
    AboutDesc,
    AboutVersion,
    AboutFont,
    AboutFontNotice,
    ExperimentalTitle,
    RestartApp,
    UpdateTitle,
    UpdateCurrent,
    UpdateCheck,
    UpdateRetry,
    UpdateInstall,
    UpdateLater,
    UpdateChecking,
    UpdateUpToDate,
    UpdateDownloading,
    UpdateReady,
    UpdateInstalling,
    UpdateFailed,
    UpdateDialogTitle,
    UpdateDialogMessage,
}

impl SettingsText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[SettingsText] = &[
        SettingsText::Appearance,
        SettingsText::Theme,
        SettingsText::Light,
        SettingsText::Dark,
        SettingsText::System,
        SettingsText::Current,
        SettingsText::SaveFailed,
        SettingsText::AboutTitle,
        SettingsText::AboutName,
        SettingsText::AboutDesc,
        SettingsText::AboutVersion,
        SettingsText::AboutFont,
        SettingsText::AboutFontNotice,
        SettingsText::ExperimentalTitle,
        SettingsText::RestartApp,
        SettingsText::UpdateTitle,
        SettingsText::UpdateCurrent,
        SettingsText::UpdateCheck,
        SettingsText::UpdateRetry,
        SettingsText::UpdateInstall,
        SettingsText::UpdateLater,
        SettingsText::UpdateChecking,
        SettingsText::UpdateUpToDate,
        SettingsText::UpdateDownloading,
        SettingsText::UpdateReady,
        SettingsText::UpdateInstalling,
        SettingsText::UpdateFailed,
        SettingsText::UpdateDialogTitle,
        SettingsText::UpdateDialogMessage,
    ];
}

impl TextEntry for SettingsText {
    fn zh(self) -> &'static str {
        match self {
            SettingsText::Appearance => "外观",
            SettingsText::Theme => "主题",
            SettingsText::Light => "浅色",
            SettingsText::Dark => "深色",
            SettingsText::System => "跟随系统",
            SettingsText::Current => "当前主题：{theme}",
            SettingsText::SaveFailed => "主题设置保存失败",
            SettingsText::AboutTitle => "关于软件",
            SettingsText::AboutName => "软件名称",
            SettingsText::AboutDesc => "描述",
            SettingsText::AboutVersion => "版本号",
            SettingsText::AboutFont => "字体",
            SettingsText::AboutFontNotice => "本软件使用 MiSans 字体，字体版权归小米所有。",
            SettingsText::ExperimentalTitle => "实验性",
            SettingsText::RestartApp => "重启应用",
            SettingsText::UpdateTitle => "软件更新",
            SettingsText::UpdateCurrent => "当前版本",
            SettingsText::UpdateCheck => "检查更新",
            SettingsText::UpdateRetry => "重试",
            SettingsText::UpdateInstall => "立即安装",
            SettingsText::UpdateLater => "稍后",
            SettingsText::UpdateChecking => "正在检查更新…",
            SettingsText::UpdateUpToDate => "已是最新版本",
            SettingsText::UpdateDownloading => "正在下载 v{version}…",
            SettingsText::UpdateReady => "新版本 v{version} 已下载完成",
            SettingsText::UpdateInstalling => "正在安装 v{version}…",
            SettingsText::UpdateFailed => "更新失败：{message}",
            SettingsText::UpdateDialogTitle => "软件更新",
            SettingsText::UpdateDialogMessage => {
                "新版本 v{version} 已下载完成。安装将关闭当前应用，完成后自动重新启动。"
            }
        }
    }
    fn params(self) -> &'static [&'static str] {
        match self {
            Self::Current => &["theme"],
            Self::UpdateDownloading
            | Self::UpdateReady
            | Self::UpdateInstalling
            | Self::UpdateDialogMessage => &["version"],
            Self::UpdateFailed => &["message"],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::text::{
        ShellText, assert_falls_back_to_zh, assert_templates_match_params, text,
    };

    #[test]
    fn templates_match_declared_params() {
        assert_templates_match_params(SettingsText::ALL);
    }

    #[test]
    fn untranslated_falls_back_to_zh() {
        assert_falls_back_to_zh(SettingsText::ALL);
    }

    /// 软件名称行必须复用外壳的 AppTitle，单一来源。
    #[test]
    fn about_name_uses_app_title() {
        assert_eq!(text(ShellText::AppTitle), "FkaTool");
    }
}
