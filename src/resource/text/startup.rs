//! 启动页文字资源（工单 01 迁入）。
//!
//! 共享条目（SAVE/CANCEL/EDIT/DELETE/EDIT_MODE/CONFIRM_DELETE/ITEM_COUNT/FIELD_NAME）
//! 仍引用 `resource::strings`，由各页面迁移工单逐步收编。

use super::{Lang, TextEntry};

/// 启动页文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartupText {
    AddLauncher,
    EditLauncher,
    NamePlaceholder,
    PathPlaceholder,
    SelectFile,
    Launch,
    FileFilterExecutable,
    FileFilterHint,
    ListTitle,
    NoLaunchers,
    FieldPath,
    DeleteIrreversible,
    ErrLaunchFailed,
    ErrFieldsEmpty,
    Launched,
    LauncherSaved,
    LauncherSaveFailed,
    LauncherDeleted,
    LauncherDeleteFailed,
}

impl StartupText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[StartupText] = &[
        StartupText::AddLauncher,
        StartupText::EditLauncher,
        StartupText::NamePlaceholder,
        StartupText::PathPlaceholder,
        StartupText::SelectFile,
        StartupText::Launch,
        StartupText::FileFilterExecutable,
        StartupText::FileFilterHint,
        StartupText::ListTitle,
        StartupText::NoLaunchers,
        StartupText::FieldPath,
        StartupText::DeleteIrreversible,
        StartupText::ErrLaunchFailed,
        StartupText::ErrFieldsEmpty,
        StartupText::Launched,
        StartupText::LauncherSaved,
        StartupText::LauncherSaveFailed,
        StartupText::LauncherDeleted,
        StartupText::LauncherDeleteFailed,
    ];
}

impl TextEntry for StartupText {
    fn zh(self) -> &'static str {
        match self {
            StartupText::AddLauncher => "添加启动器",
            StartupText::EditLauncher => "编辑启动器",
            StartupText::NamePlaceholder => "请输入启动器名称",
            StartupText::PathPlaceholder => "请选择或输入可执行文件路径",
            StartupText::SelectFile => "选择文件",
            StartupText::Launch => "启动",
            StartupText::FileFilterExecutable => "可执行文件",
            // OS 差异文字在定义处按 cfg 选择，调用方同一 ID。
            StartupText::FileFilterHint => {
                if cfg!(target_os = "windows") {
                    "文件过滤：可执行文件（*.exe）"
                } else {
                    "文件过滤：可执行文件"
                }
            }
            StartupText::ListTitle => "启动器列表",
            StartupText::NoLaunchers => "暂无启动器",
            StartupText::FieldPath => "路径",
            StartupText::DeleteIrreversible => "删除后不可恢复。",
            StartupText::ErrLaunchFailed => "启动失败：{error}",
            StartupText::ErrFieldsEmpty => "名称与路径不能为空",
            StartupText::Launched => "启动：{path}",
            StartupText::LauncherSaved => "已保存启动器：{name}",
            StartupText::LauncherSaveFailed => "保存启动器失败：{error}",
            StartupText::LauncherDeleted => "已删除启动器：{name}",
            StartupText::LauncherDeleteFailed => "删除启动器失败：{error}",
        }
    }

    fn translated(self, _lang: Lang) -> Option<&'static str> {
        // 当前仅中文；未来翻译接在这里，缺失自动回退 zh。
        None
    }

    fn params(self) -> &'static [&'static str] {
        match self {
            StartupText::LauncherSaved | StartupText::LauncherDeleted => &["name"],
            StartupText::Launched => &["path"],
            StartupText::ErrLaunchFailed
            | StartupText::LauncherSaveFailed
            | StartupText::LauncherDeleteFailed => &["error"],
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
        for &id in StartupText::ALL {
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
        for &id in StartupText::ALL {
            assert_eq!(translate(id, Lang::En), id.zh(), "{id:?} 回退失败");
        }
    }

    /// OS 差异文字在 Windows 构建下保留 *.exe 提示。
    #[test]
    #[cfg(target_os = "windows")]
    fn file_filter_hint_is_os_aware() {
        assert_eq!(StartupText::FileFilterHint.zh(), "文件过滤：可执行文件（*.exe）");
    }

    /// 保存校验错误与启动反馈逐字对齐原型（06-app.html 1514/1590）。
    #[test]
    fn validation_and_launch_texts_match_prototype() {
        assert_eq!(StartupText::ErrFieldsEmpty.zh(), "名称与路径不能为空");
        assert_eq!(
            crate::resource::text::format(StartupText::Launched, &[("path", "C:\\notepad.exe")]),
            "启动：C:\\notepad.exe"
        );
    }
}
