//! 仓库页（列表 + 详情 + 相关平台错误）文字资源（工单 06 迁入）。
//!
//! 共享条目（SAVE/CANCEL/EDIT/DELETE/EDIT_MODE/CONFIRM_DELETE/ITEM_COUNT/FIELD_NAME/FIELD_DIR）
//! 仍引用 `resource::strings`。
//! `GIT_STATUS_COMMAND` 等命令回显按实现实际执行的 `git status -s` 保留（原型标注
//! `--porcelain -z` 与实际命令不符，提示须真实）。

use super::{Lang, TextEntry};

/// 仓库页文字 ID。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RepoText {
    ListTitle,
    NoRepos,
    EnterDetail,
    NotRepoDir,
    AddRepo,
    EditRepo,
    NamePlaceholder,
    PathPlaceholder,
    SelectFolder,
    PathHint,
    DeleteNote,
    RepoSaved,
    RepoSaveFailed,
    RepoDeleted,
    RepoDeleteFailed,
    ErrOpenDirFailed,
    ManifestChip,
    ManifestProjectsTitle,
    ManifestMeta,
    /// Manifest 相对路径（OS 差异：Windows 用 `\` 展示）。
    ManifestFile,
    NoManifestFile,
    NoProjects,
    ScanProgress,
    ProjectPath,
    ProjectName,
    LoadingManifest,
    LoadingBranches,
    ErrManifestParse,
    ErrManifestRead,
    ErrManifestLine,
    BranchLocal,
    BranchRemoteActual,
    BranchRemoteXml,
    BranchUnknown,
    GitStatusTitle,
    GitStatusCommand,
    GitStatusLoading,
    GitStatusClean,
    GitIgnoreSymlink,
    ErrRunGitStatus,
    ErrGitStatusNonZero,
}

impl RepoText {
    /// 全部变体，供一致性单测遍历。
    pub const ALL: &[RepoText] = &[
        RepoText::ListTitle,
        RepoText::NoRepos,
        RepoText::EnterDetail,
        RepoText::NotRepoDir,
        RepoText::AddRepo,
        RepoText::EditRepo,
        RepoText::NamePlaceholder,
        RepoText::PathPlaceholder,
        RepoText::SelectFolder,
        RepoText::PathHint,
        RepoText::DeleteNote,
        RepoText::RepoSaved,
        RepoText::RepoSaveFailed,
        RepoText::RepoDeleted,
        RepoText::RepoDeleteFailed,
        RepoText::ErrOpenDirFailed,
        RepoText::ManifestChip,
        RepoText::ManifestProjectsTitle,
        RepoText::ManifestMeta,
        RepoText::ManifestFile,
        RepoText::NoManifestFile,
        RepoText::NoProjects,
        RepoText::ScanProgress,
        RepoText::ProjectPath,
        RepoText::ProjectName,
        RepoText::LoadingManifest,
        RepoText::LoadingBranches,
        RepoText::ErrManifestParse,
        RepoText::ErrManifestRead,
        RepoText::ErrManifestLine,
        RepoText::BranchLocal,
        RepoText::BranchRemoteActual,
        RepoText::BranchRemoteXml,
        RepoText::BranchUnknown,
        RepoText::GitStatusTitle,
        RepoText::GitStatusCommand,
        RepoText::GitStatusLoading,
        RepoText::GitStatusClean,
        RepoText::GitIgnoreSymlink,
        RepoText::ErrRunGitStatus,
        RepoText::ErrGitStatusNonZero,
    ];
}

impl TextEntry for RepoText {
    fn zh(self) -> &'static str {
        match self {
            RepoText::ListTitle => "仓库列表",
            RepoText::NoRepos => "暂无仓库",
            RepoText::EnterDetail => "进入详情",
            RepoText::NotRepoDir => "不是仓库目录",
            RepoText::AddRepo => "添加仓库",
            RepoText::EditRepo => "编辑仓库",
            RepoText::NamePlaceholder => "请输入仓库名称",
            RepoText::PathPlaceholder => "请选择 Git 仓库目录",
            RepoText::SelectFolder => "选择目录",
            RepoText::PathHint => "目录需为 Git 仓库根，否则保存后标记「不是仓库目录」。",
            RepoText::DeleteNote => "仅删除登记项，不影响磁盘文件。",
            RepoText::RepoSaved => "已保存仓库：{name}",
            RepoText::RepoSaveFailed => "保存仓库失败：{error}",
            RepoText::RepoDeleted => "已删除仓库：{name}",
            RepoText::RepoDeleteFailed => "删除仓库失败：{error}",
            RepoText::ErrOpenDirFailed => "打开目录失败：{error}",
            RepoText::ManifestChip => "Manifest",
            RepoText::ManifestProjectsTitle => "Manifest 项目",
            RepoText::ManifestMeta => {
                "default.xml · {count} 项 · L/R/W = 本地/远端实际/Manifest 分支"
            }
            // OS 差异文字在定义处按 cfg 选择，调用方同一 ID。
            RepoText::ManifestFile => {
                if cfg!(target_os = "windows") {
                    ".repo\\manifests\\default.xml"
                } else {
                    ".repo/manifests/default.xml"
                }
            }
            RepoText::NoManifestFile => {
                if cfg!(target_os = "windows") {
                    "未找到 .repo\\manifests\\default.xml"
                } else {
                    "未找到 .repo/manifests/default.xml"
                }
            }
            RepoText::NoProjects => "Manifest 中没有项目",
            RepoText::ScanProgress => "{done} / {total} 个项目",
            RepoText::ProjectPath => "路径",
            RepoText::ProjectName => "名称",
            RepoText::LoadingManifest => "正在解析 Manifest...",
            RepoText::LoadingBranches => "正在扫描分支信息...",
            RepoText::ErrManifestParse => "解析 Manifest 失败：{error}",
            RepoText::ErrManifestRead => "读取 {path} 失败",
            RepoText::ErrManifestLine => "default.xml 第 {line} 行",
            RepoText::BranchLocal => "L",
            RepoText::BranchRemoteActual => "R",
            RepoText::BranchRemoteXml => "W",
            RepoText::BranchUnknown => "-",
            RepoText::GitStatusTitle => "git status",
            RepoText::GitStatusCommand => "git status -s",
            RepoText::GitStatusLoading => "Loading git status...",
            RepoText::GitStatusClean => "Working tree clean",
            RepoText::GitIgnoreSymlink => "忽略 symlink",
            RepoText::ErrRunGitStatus => "执行 `git status` 失败",
            RepoText::ErrGitStatusNonZero => "`git status` 返回失败：{error}",
        }
    }

    fn translated(self, _lang: Lang) -> Option<&'static str> {
        // 当前仅中文；未来翻译接在这里，缺失自动回退 zh。
        None
    }

    fn params(self) -> &'static [&'static str] {
        match self {
            RepoText::RepoSaved | RepoText::RepoDeleted => &["name"],
            RepoText::RepoSaveFailed
            | RepoText::RepoDeleteFailed
            | RepoText::ErrOpenDirFailed
            | RepoText::ErrManifestParse
            | RepoText::ErrGitStatusNonZero => &["error"],
            RepoText::ErrManifestRead => &["path"],
            RepoText::ManifestMeta => &["count"],
            RepoText::ScanProgress => &["done", "total"],
            RepoText::ErrManifestLine => &["line"],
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
        for &id in RepoText::ALL {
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
        for &id in RepoText::ALL {
            assert_eq!(translate(id, Lang::En), id.zh(), "{id:?} 回退失败");
        }
    }

    /// 带参模板渲染与迁移前的 `.replace` 结果逐字一致。
    #[test]
    fn parameterized_templates_render() {
        assert_eq!(
            format(RepoText::RepoSaved, &[("name", "AOSP")]),
            "已保存仓库：AOSP"
        );
        assert_eq!(
            format(RepoText::ManifestMeta, &[("count", "10")]),
            "default.xml · 10 项 · L/R/W = 本地/远端实际/Manifest 分支"
        );
        assert_eq!(
            format(
                RepoText::ScanProgress,
                &[("done", "12"), ("total", "19")]
            ),
            "12 / 19 个项目"
        );
        assert_eq!(
            format(RepoText::ErrManifestLine, &[("line", "128")]),
            "default.xml 第 128 行"
        );
    }

    /// OS 差异文字在 Windows 构建下使用反斜杠展示路径。
    #[test]
    #[cfg(target_os = "windows")]
    fn manifest_paths_use_windows_separators() {
        assert_eq!(RepoText::ManifestFile.zh(), ".repo\\manifests\\default.xml");
        assert_eq!(
            RepoText::NoManifestFile.zh(),
            "未找到 .repo\\manifests\\default.xml"
        );
    }
}
