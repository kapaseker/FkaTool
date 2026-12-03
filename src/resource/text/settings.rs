//! 设置页文字资源（关于软件 / 实验性栏目）。

use super::TextEntry;

/// 设置页文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsText {
    AboutTitle,
    AboutName,
    AboutDesc,
    AboutVersion,
    ExperimentalTitle,
    RestartApp,
}

impl SettingsText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[SettingsText] = &[
        SettingsText::AboutTitle,
        SettingsText::AboutName,
        SettingsText::AboutDesc,
        SettingsText::AboutVersion,
        SettingsText::ExperimentalTitle,
        SettingsText::RestartApp,
    ];
}

impl TextEntry for SettingsText {
    fn zh(self) -> &'static str {
        match self {
            SettingsText::AboutTitle => "关于软件",
            SettingsText::AboutName => "软件名称",
            SettingsText::AboutDesc => "描述",
            SettingsText::AboutVersion => "版本号",
            SettingsText::ExperimentalTitle => "实验性",
            SettingsText::RestartApp => "重启应用",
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
