use std::{future::Future, pin::Pin};

pub const BRANCH_FETCH_CONCURRENCY: usize = 4;

#[derive(Debug, Clone)]
/// Repo 实体，表示一个 Git 仓库目录配置。
pub struct Repo {
    pub id: i64,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone)]
pub struct RepoProject {
    pub path: String,
    pub name: String,
    pub xml_branch: Option<String>,
    pub local_branch: Option<String>,
    pub actual_remote_branch: Option<String>,
    pub status_codes: Vec<GitStatusCode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitStatusCode {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    Unmerged,
    Untracked,
}

impl GitStatusCode {
    pub fn short(self) -> &'static str {
        match self {
            Self::Added => "A",
            Self::Modified => "M",
            Self::Deleted => "D",
            Self::Renamed => "R",
            Self::Copied => "C",
            Self::Unmerged => "U",
            Self::Untracked => "?",
        }
    }
}

/// 登记项及其目录是否为 Repo 根目录。
#[derive(Clone)]
pub struct RepoEntry {
    pub repo: Repo,
    pub is_repo_dir: bool,
}

pub struct ProjectScan {
    pub local_branch: Option<String>,
    pub remote_branch: Option<String>,
    pub status_codes: Vec<GitStatusCode>,
}

pub type RepoFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// 仓库页需要的外部操作。页面负责进度、选择、取消过期任务与用户反馈。
pub trait RepoBackend: Send + Sync {
    fn list(&self) -> Result<Vec<RepoEntry>, String>;
    fn save(&self, id: Option<i64>, name: &str, path: &str) -> Result<(), String>;
    fn delete(&self, id: i64) -> Result<(), String>;
    fn pick_folder(&self) -> Option<String>;
    fn open_folder(&self, path: &str) -> Result<(), String>;
    fn manifest<'a>(&'a self, path: &'a str) -> RepoFuture<'a, Result<Vec<RepoProject>, String>>;
    fn scan_project<'a>(&'a self, repo: &'a str, project: &'a str) -> RepoFuture<'a, ProjectScan>;
    fn git_status<'a>(
        &'a self,
        repo: &'a str,
        project: &'a str,
        ignore_symlinks: bool,
    ) -> RepoFuture<'a, Result<Vec<String>, String>>;
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::{path::Path, sync::Arc};

    use super::*;
    use crate::db::Db;
    use crate::platform;
    use crate::resource::text::{self, RepoText};

    pub struct NativeRepoBackend {
        db: Arc<Db>,
    }

    impl NativeRepoBackend {
        pub fn new(db: Arc<Db>) -> Self {
            Self { db }
        }
    }

    impl RepoBackend for NativeRepoBackend {
        fn list(&self) -> Result<Vec<RepoEntry>, String> {
            let repos = self.db.get_repos().map_err(|error| error.to_string())?;
            Ok(repos
                .into_iter()
                .map(|repo| RepoEntry {
                    is_repo_dir: platform::is_repo_dir(Path::new(&repo.path)),
                    repo,
                })
                .collect())
        }

        fn save(&self, id: Option<i64>, name: &str, path: &str) -> Result<(), String> {
            match id {
                Some(id) => self.db.update_repo(id, name, path),
                None => self.db.add_repo(name, path).map(|_| ()),
            }
            .map_err(|error| error.to_string())
        }

        fn delete(&self, id: i64) -> Result<(), String> {
            self.db.delete_repo(id).map_err(|error| error.to_string())
        }

        fn pick_folder(&self) -> Option<String> {
            rfd::FileDialog::new()
                .set_title(text::text(RepoText::SelectFolder))
                .pick_folder()
                .map(|path| path.to_string_lossy().into_owned())
        }

        fn open_folder(&self, path: &str) -> Result<(), String> {
            crate::os::current_platform()
                .open_directory(path.as_ref())
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        }

        fn manifest<'a>(
            &'a self,
            path: &'a str,
        ) -> RepoFuture<'a, Result<Vec<RepoProject>, String>> {
            Box::pin(async move {
                platform::parse_repo_manifest(path).map_err(|error| error.to_string())
            })
        }

        fn scan_project<'a>(
            &'a self,
            repo: &'a str,
            project: &'a str,
        ) -> RepoFuture<'a, ProjectScan> {
            Box::pin(async move {
                crate::os::current_platform()
                    .prepare_project(&std::path::Path::new(repo).join(project));
                let (local_branch, remote_branch) =
                    platform::fetch_single_project_branch(repo, project);
                ProjectScan {
                    local_branch,
                    remote_branch,
                    status_codes: platform::fetch_single_project_status_summary(repo, project),
                }
            })
        }

        fn git_status<'a>(
            &'a self,
            repo: &'a str,
            project: &'a str,
            ignore_symlinks: bool,
        ) -> RepoFuture<'a, Result<Vec<String>, String>> {
            Box::pin(async move {
                if ignore_symlinks {
                    platform::fetch_single_project_status_lines_ignoring_symlinks(repo, project)
                } else {
                    platform::fetch_single_project_status_lines(repo, project)
                }
                .map_err(|error| error.to_string())
            })
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeRepoBackend;
