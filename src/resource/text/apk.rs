//! APK 页文字资源（工单 05 迁入）。
//!
//! 跨页共享条目（SHA1/SHA256 标签、COPIED）已收编至 `resource::text::common::CommonText`，
//! `TOOL_APKSIGNER` 等技术名仍留 `resource::strings`；`read_apk_fingerprint` 的 keytool
//! 错误随设备页迁入 `resource::text::device`。

use super::TextEntry;

/// APK 页文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ApkText {
    SelectApkFile,
    Install,
    Installing,
    SelectApk,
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
        ApkText::Install,
        ApkText::Installing,
        ApkText::SelectApk,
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
            ApkText::Install => "安装",
            ApkText::Installing => "安装中…",
            ApkText::SelectApk => "选择 APK",
            ApkText::SelectApkFile => "选择 APK 文件",
            ApkText::FileFilterApk => "APK 文件",
            ApkText::FilterHint => "支持 APK 文件",
            ApkText::FilePlaceholder => "请选择 APK 文件",
            ApkText::SignatureTitle => "APK 签名信息",
            ApkText::ReadingSignature => "正在读取签名...",
            ApkText::PathLabel => "APK 路径",
            ApkText::ComponentsTitle => "组件与入口",
            ApkText::ReadingManifest => "正在读取应用信息...",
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
            ApkText::ErrRunAapt2Failed => "无法读取应用信息，请在「工具可用性」中检查应用解析工具",
            ApkText::ErrAapt2NonZero => "读取应用信息失败：{error}",
            ApkText::ErrManifestUnparsable => "无法读取应用信息，请确认 APK 文件完整",
            ApkText::ErrAapt2NotFound => "应用解析工具不可用，请在「工具可用性」中检查",
            ApkText::ErrRunDumpsysFailed => "无法读取权限授予状态，请检查设备连接",
            ApkText::ErrDumpsysNonZero => "读取权限授予状态失败：{error}",
        }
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
    use crate::resource::text::{assert_falls_back_to_zh, assert_templates_match_params};

    /// 模板 `{name}` 占位符必须与声明的参数完全一致（不匹配测试期报错）。
    #[test]
    fn templates_match_declared_params() {
        assert_templates_match_params(ApkText::ALL);
    }

    /// 语言回退：未翻译语言取中文默认值。
    #[test]
    fn untranslated_falls_back_to_zh() {
        assert_falls_back_to_zh(ApkText::ALL);
    }
}
