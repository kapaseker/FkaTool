use std::{future::pending, sync::Mutex};

use crate::repository::{
    GitStatusCode, ProjectScan, Repo, RepoBackend, RepoEntry, RepoFuture, RepoProject,
};
use crate::resource::text::{self, RepoText};

#[derive(Clone, Copy, Default)]
pub enum Manifest {
    #[default]
    Normal,
    Loading,
    Scanning,
    Missing,
    Failed,
}

#[derive(Clone, Copy, Default)]
pub enum Git {
    #[default]
    Clean,
    Loading,
    Dirty,
}

#[derive(Default)]
pub struct DemoRepoBackend {
    repos: Mutex<Vec<Repo>>,
    manifest: Mutex<Manifest>,
    git: Mutex<Git>,
}

impl DemoRepoBackend {
    pub fn set_populated(&self, populated: bool) {
        let mut repos = self.repos.lock().unwrap();
        repos.clear();
        if populated {
            repos.push(Repo {
                id: 1,
                name: "安卓源码".into(),
                path: "/演示/AOSP".into(),
            });
        }
    }

    pub fn set_manifest(&self, scenario: Manifest) {
        *self.manifest.lock().unwrap() = scenario;
    }

    pub fn set_git(&self, scenario: Git) {
        *self.git.lock().unwrap() = scenario;
    }
}

impl RepoBackend for DemoRepoBackend {
    fn list(&self) -> Result<Vec<RepoEntry>, String> {
        Ok(self
            .repos
            .lock()
            .unwrap()
            .iter()
            .cloned()
            .map(|repo| RepoEntry {
                is_repo_dir: repo.path == "/演示/AOSP",
                repo,
            })
            .collect())
    }

    fn save(&self, id: Option<i64>, name: &str, path: &str) -> Result<(), String> {
        let mut repos = self.repos.lock().unwrap();
        if let Some(id) = id {
            let repo = repos
                .iter_mut()
                .find(|repo| repo.id == id)
                .ok_or("演示仓库已移除")?;
            repo.name = name.into();
            repo.path = path.into();
        } else {
            let id = repos.iter().map(|repo| repo.id).max().unwrap_or(0) + 1;
            repos.push(Repo {
                id,
                name: name.into(),
                path: path.into(),
            });
        }
        Ok(())
    }

    fn delete(&self, id: i64) -> Result<(), String> {
        self.repos.lock().unwrap().retain(|repo| repo.id != id);
        Ok(())
    }

    fn pick_folder(&self) -> Option<String> {
        Some("/演示/新仓库".into())
    }

    fn open_folder(&self, _: &str) -> Result<(), String> {
        Err("浏览器预览无法打开本机目录".into())
    }

    fn manifest<'a>(&'a self, path: &'a str) -> RepoFuture<'a, Result<Vec<RepoProject>, String>> {
        let scenario = *self.manifest.lock().unwrap();
        Box::pin(async move {
            if path != "/演示/AOSP" {
                return Err(text::text(RepoText::NoManifestFile).into());
            }
            match scenario {
                Manifest::Loading => pending().await,
                Manifest::Missing => Err(text::text(RepoText::NoManifestFile).into()),
                Manifest::Failed => Err("default.xml 第 128 行：标签未闭合".into()),
                Manifest::Normal | Manifest::Scanning => Ok([
                    ("frameworks/base", "platform/frameworks/base"),
                    ("packages/apps/Settings", "platform/packages/apps/Settings"),
                    ("system/core", "platform/system/core"),
                ]
                .into_iter()
                .map(|(path, name)| RepoProject {
                    path: path.into(),
                    name: name.into(),
                    xml_branch: Some("main".into()),
                    local_branch: None,
                    actual_remote_branch: None,
                    status_codes: Vec::new(),
                })
                .collect()),
            }
        })
    }

    fn scan_project<'a>(&'a self, _: &'a str, _: &'a str) -> RepoFuture<'a, ProjectScan> {
        let scenario = *self.manifest.lock().unwrap();
        let git = *self.git.lock().unwrap();
        Box::pin(async move {
            if matches!(scenario, Manifest::Scanning) {
                return pending().await;
            }
            ProjectScan {
                local_branch: Some("main".into()),
                remote_branch: Some("main".into()),
                status_codes: if matches!(git, Git::Dirty) {
                    vec![GitStatusCode::Modified]
                } else {
                    Vec::new()
                },
            }
        })
    }

    fn git_status<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        ignore_symlinks: bool,
    ) -> RepoFuture<'a, Result<Vec<String>, String>> {
        let scenario = *self.git.lock().unwrap();
        Box::pin(async move {
            match scenario {
                Git::Loading => pending().await,
                Git::Clean => Ok(Vec::new()),
                Git::Dirty => {
                    let mut lines = vec![" M README.md".into(), "?? preview-notes.txt".into()];
                    if !ignore_symlinks {
                        lines.push(" M sample-link".into());
                    }
                    Ok(lines)
                }
            }
        })
    }
}
