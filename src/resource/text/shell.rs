//! 外壳（标题栏 / rail / 状态栏 / 工具可用性弹窗）文字资源（工单 02 迁入）。
//!
//! 工具名（adb/keytool/apksigner/aapt2/git）是执行探测用的可执行文件标识，
//! 不随语言翻译，保留在 `resource::strings` 的 `TOOL_*`。

use super::{Lang, TextEntry};

/// 外壳文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellText {
    AppTitle,
    /// 状态栏右侧版本：`FkaTool 0.1.0`。
    AppVersion,
    NavDevice,
    NavStartup,
    NavApk,
    NavRepo,
    ToolsTitle,
    ToolsLoading,
    /// 刷新工具后的 toast 汇总。
    ToolsDetected,
    /// 状态栏轮播项（探测成功带版本）：`adb 1.0.41`。
    ToolVersion,
    /// 状态栏轮播项（无版本/未探测）：`adb -`。
    ToolUnknown,
    Installed,
    NotInstalled,
    NoDeviceConnected,
    ErrAdbMissing,
}

impl ShellText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[ShellText] = &[
        ShellText::AppTitle,
        ShellText::AppVersion,
        ShellText::NavDevice,
        ShellText::NavStartup,
        ShellText::NavApk,
        ShellText::NavRepo,
        ShellText::ToolsTitle,
        ShellText::ToolsLoading,
        ShellText::ToolsDetected,
        ShellText::ToolVersion,
        ShellText::ToolUnknown,
        ShellText::Installed,
        ShellText::NotInstalled,
        ShellText::NoDeviceConnected,
        ShellText::ErrAdbMissing,
    ];
}

impl TextEntry for ShellText {
    fn zh(self) -> &'static str {
        match self {
            ShellText::AppTitle => "FkaTool",
            ShellText::AppVersion => "{app} {version}",
            ShellText::NavDevice => "设备",
            ShellText::NavStartup => "启动",
            ShellText::NavApk => "APK",
            ShellText::NavRepo => "仓库",
            ShellText::ToolsTitle => "工具可用性",
            ShellText::ToolsLoading => "正在检测工具...",
            ShellText::ToolsDetected => "检测完成：{summary}",
            ShellText::ToolVersion => "{tool} {version}",
            ShellText::ToolUnknown => "{tool} -",
            ShellText::Installed => " ✓",
            ShellText::NotInstalled => " ✗",
            ShellText::NoDeviceConnected => "未连接设备",
            ShellText::ErrAdbMissing => "未检测到 adb，请检查环境变量",
        }
    }

    fn translated(self, _lang: Lang) -> Option<&'static str> {
        // 当前仅中文；未来翻译接在这里，缺失自动回退 zh。
        None
    }

    fn params(self) -> &'static [&'static str] {
        match self {
            ShellText::AppVersion => &["app", "version"],
            ShellText::ToolsDetected => &["summary"],
            ShellText::ToolVersion => &["tool", "version"],
            ShellText::ToolUnknown => &["tool"],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::text::{format, placeholders, translate};

    /// 模板 `{name}` 占位符必须与声明的参数完全一致（不匹配测试期报错）。
    #[test]
    fn templates_match_declared_params() {
        for &id in ShellText::ALL {
            assert_eq!(
                placeholders(id.zh()),
                id.params().to_vec(),
                "{id:?} 模板与参数不匹配"
            );
        }
    }

    /// 语言回退：未翻译语言取中文默认值。
    #[test]
    fn untranslated_falls_back_to_zh() {
        for &id in ShellText::ALL {
            assert_eq!(translate(id, Lang::En), id.zh(), "{id:?} 回退失败");
        }
    }

    /// 状态栏轮播模板的渲染结果与迁移前逐字一致。
    #[test]
    fn tool_label_templates_render() {
        assert_eq!(
            format(
                ShellText::ToolVersion,
                &[("tool", "adb"), ("version", "1.0.41")]
            ),
            "adb 1.0.41"
        );
        assert_eq!(
            format(ShellText::ToolUnknown, &[("tool", "git")]),
            "git -"
        );
        assert_eq!(
            format(
                ShellText::ToolsDetected,
                &[("summary", "adb ✓ · git ✗")]
            ),
            "检测完成：adb ✓ · git ✗"
        );
    }
}
