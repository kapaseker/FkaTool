//! APK 页文字资源（工单 05 迁入）。
//!
//! 跨页共享条目（SHA1/SHA256 标签、COPIED、TOOL_APKSIGNER 技术名）仍留
//! `resource::strings`；`read_apk_fingerprint` 的 keytool 错误随设备页迁入
//! `resource::text::device`。

use super::{Lang, TextEntry};

/// APK 页文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApkText {
    SelectApkFile,
    FileFilterApk,
    FilterHint,
    FilePlaceholder,
    SignatureTitle,
    ReadingSignature,
    PathLabel,
    ComponentsTitle,
    ReadingManifest,
    PermissionsTitle,
    ReadingGrants,
    ComponentCol,
    TypeCol,
    ExportedCol,
    PermissionCol,
    StateCol,
    EntryTag,
    ExportedYes,
    ExportedNo,
    Granted,
    NotGranted,
    NotInstalled,
    NoComponents,
    NoPermissions,
    GrantedSummary,
    PermissionCount,
    ErrRunAapt2Failed,
    ErrAapt2NonZero,
    ErrManifestUnparsable,
    ErrAapt2NotFound,
    ErrRunDumpsysFailed,
    ErrDumpsysNonZero,
}

impl ApkText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[ApkText] = &[
        ApkText::SelectApkFile,
        ApkText::FileFilterApk,
        ApkText::FilterHint,
        ApkText::FilePlaceholder,
        ApkText::SignatureTitle,
        ApkText::ReadingSignature,
        ApkText::PathLabel,
        ApkText::ComponentsTitle,
        ApkText::ReadingManifest,
        ApkText::PermissionsTitle,
        ApkText::ReadingGrants,
        ApkText::ComponentCol,
        ApkText::TypeCol,
        ApkText::ExportedCol,
        ApkText::PermissionCol,
        ApkText::StateCol,
        ApkText::EntryTag,
        ApkText::ExportedYes,
        ApkText::ExportedNo,
        ApkText::Granted,
        ApkText::NotGranted,
        ApkText::NotInstalled,
        ApkText::NoComponents,
        ApkText::NoPermissions,
        ApkText::GrantedSummary,
        ApkText::PermissionCount,
        ApkText::ErrRunAapt2Failed,
        ApkText::ErrAapt2NonZero,
        ApkText::ErrManifestUnparsable,
        ApkText::ErrAapt2NotFound,
        ApkText::ErrRunDumpsysFailed,
        ApkText::ErrDumpsysNonZero,
    ];
}

impl TextEntry for ApkText {
    fn zh(self) -> &'static str {
        match self {
            ApkText::SelectApkFile => "选择 APK 文件",
            ApkText::FileFilterApk => "APK 文件",
            ApkText::FilterHint => "文件过滤：APK 文件",
            ApkText::FilePlaceholder => "请选择 APK 文件",
            ApkText::SignatureTitle => "APK 签名信息",
            ApkText::ReadingSignature => "正在读取签名...",
            ApkText::PathLabel => "APK 路径",
            ApkText::ComponentsTitle => "组件与入口",
            ApkText::ReadingManifest => "正在解析 AndroidManifest...",
            ApkText::PermissionsTitle => "声明权限",
            ApkText::ReadingGrants => "正在核对权限授予状态...",
            ApkText::ComponentCol => "组件",
            ApkText::TypeCol => "类型",
            ApkText::ExportedCol => "导出",
            ApkText::PermissionCol => "权限",
            ApkText::StateCol => "授予状态",
            ApkText::EntryTag => "入口",
            ApkText::ExportedYes => "是",
            ApkText::ExportedNo => "否",
            ApkText::Granted => "已授予",
            ApkText::NotGranted => "未授予",
            ApkText::NotInstalled => "未在该设备安装",
            ApkText::NoComponents => "未声明组件",
            ApkText::NoPermissions => "未声明权限",
            ApkText::GrantedSummary => "已授予 {granted} / {total}",
            ApkText::PermissionCount => "{count} 项",
            ApkText::ErrRunAapt2Failed => "执行 aapt2 失败",
            ApkText::ErrAapt2NonZero => "aapt2 返回失败：{error}",
            ApkText::ErrManifestUnparsable => "无法解析 AndroidManifest.xml",
            ApkText::ErrAapt2NotFound => "未找到 aapt2，请确认 Android build-tools 已加入 PATH",
            ApkText::ErrRunDumpsysFailed => "执行 dumpsys package 失败",
            ApkText::ErrDumpsysNonZero => "dumpsys package 返回失败：{error}",
        }
    }

    fn translated(self, _lang: Lang) -> Option<&'static str> {
        // 当前仅中文；未来翻译接在这里，缺失自动回退 zh。
        None
    }

    fn params(self) -> &'static [&'static str] {
        match self {
            ApkText::GrantedSummary => &["granted", "total"],
            ApkText::PermissionCount => &["count"],
            ApkText::ErrAapt2NonZero | ApkText::ErrDumpsysNonZero => &["error"],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::text::{placeholders, translate};

    /// 模板 `{name}` 占位符必须与声明的参数完全一致（不匹配测试期报错）。
    #[test]
    fn templates_match_declared_params() {
        for &id in ApkText::ALL {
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
        for &id in ApkText::ALL {
            assert_eq!(translate(id, Lang::En), id.zh(), "{id:?} 回退失败");
        }
    }
}
