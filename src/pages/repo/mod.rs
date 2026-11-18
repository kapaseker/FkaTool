use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::base::DialogChangeReason;
use gpui_kit::base::input::InputState;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle, Hsla,
    InteractiveElement, IntoElement, ParentElement, Render, Stateful, StatefulInteractiveElement,
    Styled, Task, Window, px,
};

use crate::db::{Db, Repo};
use crate::platform::{self, BRANCH_FETCH_CONCURRENCY, RepoProject};
use crate::resource::icons::Icon;
use crate::resource::text::{self, CommonText, RepoText, ShellText};
use crate::ui::state::LoadState;
use crate::ui::{button, dialog, input, metrics, panel, progress, switch, table, theme, toast};

/// 列表行视图模型：登记项 + 目录是否仍是 Repo 根（`.repo/manifests/default.xml`）。
#[derive(Clone)]
struct RepoEntry {
    repo: Repo,
    is_repo_dir: bool,
}

#[derive(Clone)]
struct RepoRef {
    id: i64,
    name: String,
    path: String,
}

#[derive(Clone)]
enum DialogKind {
    /// `id` 为 `None` 表示新增，`Some` 表示编辑。
    Edit {
        id: Option<i64>,
    },
    Delete {
        repo: RepoRef,
    },
}

/// 仓库页：仓库列表 + 编辑模式 + 添加 / 编辑 / 删除弹窗 + 详情入口（S5 填充）。
pub struct RepoPage {
    db: Arc<Db>,
    repos: LoadState<Vec<RepoEntry>>,
    generation: u64,
    load_task: Option<Task<()>>,
    edit_mode: bool,
    name_input: Entity<InputState>,
    path_input: Entity<InputState>,
    dialog: Option<DialogKind>,
    dialog_focus: FocusHandle,
    selected: Option<RepoRef>,
    // ---- 详情（S5） ----
    detail_generation: u64,
    detail_task: Option<Task<()>>,
    projects: LoadState<Vec<RepoProject>>,
    scanning: bool,
    scan_total: usize,
    scan_done: usize,
    scan_current: String,
    scan_tasks: Vec<Task<()>>,
    selected_project: Option<String>,
    git_status: LoadState<Vec<String>>,
    git_ignore_symlinks: bool,
    git_generation: u64,
    git_task: Option<Task<()>>,
}

impl RepoPage {
    pub fn new(db: Arc<Db>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name_input = cx.new(|cx| input::state(window, cx, text::text(RepoText::NamePlaceholder)));
        input::style(&name_input, cx);
        let path_input = cx.new(|cx| input::state(window, cx, text::text(RepoText::PathPlaceholder)));
        input::style(&path_input, cx);

        Self {
            db,
            repos: LoadState::Idle,
            generation: 0,
            load_task: None,
            edit_mode: false,
            name_input,
            path_input,
            dialog: None,
            dialog_focus: cx.focus_handle(),
            selected: None,
            detail_generation: 0,
            detail_task: None,
            projects: LoadState::Idle,
            scanning: false,
            scan_total: 0,
            scan_done: 0,
            scan_current: String::new(),
            scan_tasks: Vec::new(),
            selected_project: None,
            git_status: LoadState::Idle,
            git_ignore_symlinks: true,
            git_generation: 0,
            git_task: None,
        }
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("repo: activate");
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        log::info!("repo: deactivate");
        self.load_task = None;
        self.reset_detail();
    }

    /// ui-test 专用：无列表数据时直接进入详情（名称, 路径）。
    #[cfg(feature = "ui-test")]
    pub fn open_detail(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        self.enter_detail(RepoRef { id: 0, name, path }, cx);
    }

    // ---- 详情 ----

    fn enter_detail(&mut self, repo: RepoRef, cx: &mut Context<Self>) {
        self.selected = Some(repo);
        self.load_detail(cx);
    }

    /// 返回列表 / 切仓库：取消扫描与状态任务，丢弃所有过期回写。
    fn reset_detail(&mut self) {
        self.detail_generation += 1;
        self.git_generation += 1;
        self.detail_task = None;
        self.scan_tasks.clear();
        self.git_task = None;
        self.projects = LoadState::Idle;
        self.scanning = false;
        self.scan_total = 0;
        self.scan_done = 0;
        self.scan_current.clear();
        self.selected_project = None;
        self.git_status = LoadState::Idle;
    }

    fn exit_detail(&mut self, cx: &mut Context<Self>) {
        self.reset_detail();
        self.selected = None;
        cx.notify();
    }

    /// 解析 Manifest → 自动选中首个项目 → 并发扫描分支。刷新也走这里。
    fn load_detail(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.selected.clone() else {
            return;
        };
        self.reset_detail();
        let generation = self.detail_generation;
        self.projects = LoadState::Loading;
        cx.notify();

        let repo_path = repo.path.clone();
        self.detail_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    platform::parse_repo_manifest(&repo_path).map_err(|e| e.to_string())
                })
                .await;
            let loaded = this.update(cx, |this, cx| {
                if this.detail_generation != generation {
                    return None;
                }
                match result {
                    Err(error) => {
                        this.projects = LoadState::Failed(error);
                        cx.notify();
                        None
                    }
                    Ok(projects) => {
                        let keep = this.selected_project.clone();
                        this.selected_project = keep
                            .filter(|path| projects.iter().any(|project| &project.path == path))
                            .or_else(|| projects.first().map(|project| project.path.clone()));
                        this.scan_total = projects.len();
                        this.scanning = !projects.is_empty();
                        this.projects = LoadState::Ready(projects.clone());
                        cx.notify();
                        Some(projects)
                    }
                }
            });
            let Ok(Some(projects)) = loaded else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                if this.detail_generation != generation {
                    return;
                }
                if this.selected_project.is_some() {
                    this.load_git(cx);
                }
                if !projects.is_empty() {
                    let repo_path = this
                        .selected
                        .as_ref()
                        .map(|repo| repo.path.clone())
                        .unwrap_or_default();
                    this.start_scan(repo_path, projects, cx);
                }
            });
        }));
    }

    /// 工作队列 + 固定 worker 数，等价 `chunks(4)` 并发；每个 worker 逐个取项目。
    fn start_scan(
        &mut self,
        repo_path: String,
        projects: Vec<RepoProject>,
        cx: &mut Context<Self>,
    ) {
        let generation = self.detail_generation;
        let total = projects.len();
        self.scanning = true;
        self.scan_total = total;
        self.scan_done = 0;
        self.scan_current.clear();

        let queue = Arc::new(Mutex::new((0..total).collect::<VecDeque<_>>()));
        let projects = Arc::new(projects);
        let workers = total.min(BRANCH_FETCH_CONCURRENCY);
        self.scan_tasks = (0..workers)
            .map(|_| {
                let queue = queue.clone();
                let projects = projects.clone();
                let repo_path = repo_path.clone();
                cx.spawn(async move |this, cx| {
                    while let Some(index) =
                        queue.lock().ok().and_then(|mut queue| queue.pop_front())
                    {
                        let project = projects[index].path.clone();
                        let _ = this.update(cx, |this, cx| {
                            if this.detail_generation != generation {
                                return;
                            }
                            this.scan_current = project.clone();
                            cx.notify();
                        });

                        let project_path = projects[index].path.clone();
                        let repo_path = repo_path.clone();
                        let result = cx
                            .background_spawn(async move {
                                platform::disable_single_project_filemode_diff(
                                    &repo_path,
                                    &project_path,
                                );
                                let (local, remote) = platform::fetch_single_project_branch(
                                    &repo_path,
                                    &project_path,
                                );
                                let statuses = platform::fetch_single_project_status_summary(
                                    &repo_path,
                                    &project_path,
                                );
                                (index, local, remote, statuses)
                            })
                            .await;

                        let _ = this.update(cx, |this, cx| {
                            if this.detail_generation != generation {
                                return;
                            }
                            if let LoadState::Ready(list) = &mut this.projects
                                && let Some(item) = list.get_mut(result.0)
                            {
                                item.local_branch = result.1;
                                item.actual_remote_branch = result.2;
                                item.status_codes = result.3;
                            }
                            this.scan_done += 1;
                            if this.scan_done >= this.scan_total {
                                this.scanning = false;
                                this.scan_current.clear();
                            }
                            cx.notify();
                        });
                    }
                })
            })
            .collect();
    }

    fn select_project(&mut self, path: String, cx: &mut Context<Self>) {
        if self.selected_project.as_deref() == Some(path.as_str()) {
            return;
        }
        self.selected_project = Some(path);
        self.load_git(cx);
    }

    fn toggle_symlinks(&mut self, cx: &mut Context<Self>) {
        self.git_ignore_symlinks = !self.git_ignore_symlinks;
        self.load_git(cx);
    }

    fn load_git(&mut self, cx: &mut Context<Self>) {
        let (Some(repo), Some(project)) = (self.selected.clone(), self.selected_project.clone())
        else {
            return;
        };
        self.git_generation += 1;
        let generation = self.git_generation;
        self.git_status = LoadState::Loading;
        cx.notify();

        let ignore = self.git_ignore_symlinks;
        self.git_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    if ignore {
                        platform::fetch_single_project_status_lines_ignoring_symlinks(
                            &repo.path, &project,
                        )
                    } else {
                        platform::fetch_single_project_status_lines(&repo.path, &project)
                    }
                    .map_err(|e: anyhow::Error| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.git_generation != generation {
                    return;
                }
                this.git_status = match result {
                    Ok(lines) => LoadState::Ready(lines),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.repos = LoadState::Loading;
        cx.notify();

        let db = self.db.clone();
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let repos = db.get_repos().map_err(|e| e.to_string())?;
                    Ok::<_, String>(
                        repos
                            .into_iter()
                            .map(|repo| RepoEntry {
                                is_repo_dir: platform::is_repo_dir(Path::new(&repo.path)),
                                repo,
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.repos = match result {
                    Ok(repos) => LoadState::Ready(repos),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn open_editor(&mut self, repo: Option<Repo>, window: &mut Window, cx: &mut Context<Self>) {
        let (id, name, path) = match repo {
            Some(repo) => (Some(repo.id), repo.name, repo.path),
            None => (None, String::new(), String::new()),
        };
        self.name_input
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.path_input
            .update(cx, |state, cx| state.set_value(path, window, cx));
        self.dialog = Some(DialogKind::Edit { id });
        window.focus(&self.dialog_focus, cx);
        cx.notify();
    }

    fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let id = match &self.dialog {
            Some(DialogKind::Edit { id }) => *id,
            _ => return,
        };
        let name = self.name_input.read(cx).value().to_string();
        let path = self.path_input.read(cx).value().to_string();
        let Some((name, path)) = trimmed(&name, &path) else {
            return;
        };

        let db = self.db.clone();
        let saved_name = name.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let result = match id {
                        Some(id) => db.update_repo(id, &name, &path),
                        None => db.add_repo(&name, &path).map(|_| ()),
                    };
                    result.map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(()) => {
                        this.dialog = None;
                        this.reload(cx);
                        toast::success(
                            window,
                            cx,
                            text::format(RepoText::RepoSaved, &[("name", &saved_name)]),
                        );
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        text::format(RepoText::RepoSaveFailed, &[("error", &error)]),
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        let repo = match &self.dialog {
            Some(DialogKind::Delete { repo }) => repo.clone(),
            _ => return,
        };

        let db = self.db.clone();
        let name = repo.name.clone();
        cx.spawn(async move |this, cx| {
            let id = repo.id;
            let result = cx
                .background_spawn(async move { db.delete_repo(id).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(()) => {
                        this.dialog = None;
                        this.reload(cx);
                        toast::success(
                            window,
                            cx,
                            text::format(RepoText::RepoDeleted, &[("name", &name)]),
                        );
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        text::format(RepoText::RepoDeleteFailed, &[("error", &error)]),
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_folder(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .set_title(text::text(RepoText::SelectFolder))
                        .pick_folder()
                        .map(|path| path.to_string_lossy().to_string())
                })
                .await;
            let Some(path) = picked else {
                return;
            };
            let name = dir_name(&path);
            let _ = this.update_in(cx, |this, window, cx| {
                this.path_input
                    .update(cx, |state, cx| state.set_value(path.clone(), window, cx));
                if this.name_input.read(cx).value().trim().is_empty() {
                    this.name_input
                        .update(cx, |state, cx| state.set_value(name, window, cx));
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_folder(&mut self, path: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    platform::new_command("explorer")
                        .arg(&path)
                        .spawn()
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                })
                .await;
            let Err(error) = result else {
                return;
            };
            let _ = this.update_in(cx, |_, window, cx| {
                toast::error(
                    window,
                    cx,
                    text::format(RepoText::ErrOpenDirFailed, &[("error", &error)]),
                );
            });
        })
        .detach();
    }

    // ---- 渲染 ----

    fn head(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let count = match &self.repos {
            LoadState::Ready(repos) if !repos.is_empty() => Some(repos.len()),
            _ => None,
        };

        panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(metrics::GAP_SM))
                .child(panel::title(text::text(RepoText::ListTitle), t))
                .children(count.map(|count| {
                    panel::meta(
                        text::format(CommonText::ItemCount, &[("count", &count.to_string())]),
                        t,
                    )
                })),
            gpui::div()
                .flex()
                .items_center()
                .gap(px(metrics::GAP_LG))
                .children(count.map(|_| {
                    switch::switch(
                        "repo-edit-toggle",
                        self.edit_mode,
                        text::text(CommonText::EditMode),
                        t,
                        cx.listener(|this, _: &ClickEvent, _window, cx| {
                            this.edit_mode = !this.edit_mode;
                            cx.notify();
                        }),
                    )
                }))
                .child(probe(
                    "repo-add",
                    button::primary(
                        "repo-add-button",
                        text::text(RepoText::AddRepo),
                        t,
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_editor(None, window, cx)
                        }),
                    )
                    .child(button::svg_icon(
                        Icon::Add,
                        metrics::ICON_LG,
                        t.primary_fg,
                    )),
                )),
        )
    }

    fn body(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Stateful<Div> {
        let list = gpui::div()
            .id("repo-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll();

        match &self.repos {
            LoadState::Idle | LoadState::Loading => list
                .p(px(metrics::PAD_X))
                .child(table::skeleton(t, &[0.92, 0.84, 0.88, 0.7])),
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                list.p(px(metrics::PAD_X))
                    .child(table::error(t, error.clone(), retry))
            }
            LoadState::Ready(repos) if repos.is_empty() => list.child(
                gpui::div()
                    .id("repo-empty")
                    .flex_1()
                    .min_h(px(0.))
                    .child(panel::empty(t, text::text(RepoText::NoRepos)))
                    .test_support(),
            ),
            LoadState::Ready(repos) => list.children(
                repos
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| self.row(index, entry.clone(), t, cx)),
            ),
        }
    }

    fn row(
        &self,
        index: usize,
        entry: RepoEntry,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let repo = RepoRef {
            id: entry.repo.id,
            name: entry.repo.name,
            path: entry.repo.path,
        };

        let actions = gpui::div()
            .flex()
            .items_center()
            .gap(px(metrics::GAP_SM))
            .flex_shrink_0();

        let actions = if self.edit_mode {
            let edit_repo = repo.repo();
            let edit = cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_editor(Some(edit_repo.clone()), window, cx)
            });
            let delete_repo = repo.clone();
            let delete = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.dialog = Some(DialogKind::Delete {
                    repo: delete_repo.clone(),
                });
                cx.notify();
            });
            actions
                .child(
                    button::tiny(
                        format!("repo-edit-{index}"),
                        text::text(CommonText::Edit),
                        t,
                        edit,
                    )
                    .child(button::svg_icon(
                        Icon::Edit,
                        metrics::ICON_SM,
                        t.text_secondary,
                    )),
                )
                .child(
                    button::tiny_danger(
                        format!("repo-delete-{index}"),
                        text::text(CommonText::Delete),
                        t,
                        delete,
                    )
                    .child(button::svg_icon(
                        Icon::Trash,
                        metrics::ICON_SM,
                        t.error,
                    )),
                )
        } else {
            let open_path = repo.path.clone();
            let open = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.open_folder(open_path.clone(), cx)
            });
            let detail_repo = repo.clone();
            let enter = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.enter_detail(detail_repo.clone(), cx);
            });
            actions
                .child(button::icon_small(
                    ElementId::from(format!("repo-open-folder-{index}")),
                    Icon::Folder,
                    t.text_weak,
                    t,
                    open,
                ))
                .child(
                    button::tiny(
                        format!("repo-enter-{index}"),
                        text::text(RepoText::EnterDetail),
                        t,
                        enter,
                    )
                    .child(button::svg_icon(
                        Icon::Forward,
                        metrics::ICON_SM,
                        t.text_secondary,
                    )),
                )
        };

        let mut row = gpui::div()
            .id(ElementId::from(format!("repo-row-{index}")))
            .flex()
            .items_center()
            .w_full()
            .h(px(metrics::LIST_ROW_H))
            .px(px(metrics::PAD))
            .gap(px(metrics::GAP_LG))
            .border_b_1()
            .border_color(t.border_row)
            .hover(|s| s.bg(t.hover))
            .child(
                // 原型 `.lrow strong`：名称 12px/600，固定列宽。
                gpui::div()
                    .w(px(NAME_COL_W))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .text_size(px(metrics::TEXT_MD))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .font_family(t.sans.clone())
                    .text_color(t.text)
                    .text_ellipsis()
                    .child(repo.name.clone()),
            )
            .child(
                gpui::div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.mono.clone())
                    .text_color(t.text_faint)
                    .text_ellipsis()
                    .child(repo.path.clone()),
            );

        if !entry.is_repo_dir {
            // 原型未覆盖此状态；chip 规格对齐 `.chip.warn`（高 19、圆角 3、10px）。
            row = row.child(
                gpui::div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .h(px(metrics::CHIP_H))
                    .px(px(metrics::CHIP_PX))
                    .rounded(px(metrics::RADIUS_SM))
                    .bg(t.warning_bg)
                    .text_size(px(metrics::TEXT_XS))
                    .font_family(t.sans.clone())
                    .text_color(t.warning)
                    .child(text::text(RepoText::NotRepoDir)),
            );
        }

        row.child(actions).test_support().into_any_element()
    }

    fn detail(&self, repo: RepoRef, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let back = cx.listener(|this, _: &ClickEvent, _window, cx| this.exit_detail(cx));
        let crumb_back = cx.listener(|this, _: &ClickEvent, _window, cx| this.exit_detail(cx));
        let refresh = cx.listener(|this, _: &ClickEvent, _window, cx| this.load_detail(cx));
        let manifest_path = format!(
            "{}{}{}",
            repo.path,
            std::path::MAIN_SEPARATOR_STR,
            text::text(RepoText::ManifestFile)
        );

        // 原型 `.pagehead`：高 76、border_strong 下边框、左 crumb/标题/副题、右刷新。
        let head = gpui::div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(metrics::GAP_XL))
            .w_full()
            .h(px(metrics::PAGE_HEADER_H))
            .px(px(metrics::PAGE_PX))
            .flex_shrink_0()
            .border_b_1()
            .border_color(t.border_strong)
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .min_w(px(0.))
                    .child(
                        // 原型 `.crumb`：11px，可点项 text_weak hover 琥珀，分隔符 control_border。
                        gpui::div()
                            .id("repo-crumb")
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP_SM))
                            .text_size(px(metrics::TEXT_SM))
                            .font_family(t.sans.clone())
                            .child(
                                gpui::div()
                                    .id("repo-crumb-nav")
                                    .cursor_pointer()
                                    .text_color(t.text_weak)
                                    .hover(|s| s.text_color(t.primary))
                                    .on_click(crumb_back)
                                    .child(text::text(ShellText::NavRepo)),
                            )
                            .child(gpui::div().text_color(t.control_border).child("/"))
                            .child(
                                gpui::div()
                                    .text_color(t.text_secondary)
                                    .child(repo.name.clone()),
                            )
                            .test_support(),
                    )
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP))
                            .child(probe(
                                "repo-back",
                                button::icon_small(
                                    "repo-back-button",
                                    Icon::Back,
                                    t.text_secondary,
                                    t,
                                    back,
                                ),
                            ))
                            .child(
                                // 原型 `.h1row h1`：页面标题 19px/600。
                                gpui::div()
                                    .text_size(px(metrics::TEXT_XL))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .font_family(t.sans.clone())
                                    .text_color(t.text)
                                    .child(repo.name.clone()),
                            )
                            .child(chip_info(t, text::text(RepoText::ManifestChip))),
                    )
                    .child(
                        gpui::div()
                            .mt(px(3.)) // 原型 .sub margin-top 3，阶梯外值
                            .overflow_hidden()
                            .text_size(px(metrics::TEXT_XS))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .text_ellipsis()
                            .child(manifest_path),
                    ),
            )
            .child(probe(
                "repo-detail-refresh",
                button::icon_button("repo-detail-refresh-button", Icon::Refresh, t, refresh),
            ));

        let mut body = gpui::div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .child(
                gpui::div()
                    .flex()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .pt(px(metrics::PAGE_PT))
                    .px(px(metrics::PAGE_PX))
                    .pb(px(metrics::PAGE_PX))
                    .child(self.projects_panel(t, cx)),
            );
        if self.selected_project.is_some() {
            body = body.child(self.inspector(t, cx));
        }

        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .child(head)
            .child(body)
    }

    fn projects_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let count = self.projects.ready().map(|projects| projects.len());
        let meta = text::format(
            RepoText::ManifestMeta,
            &[("count", &count.unwrap_or(0).to_string())],
        );
        let shell = panel::panel(t).flex_1().min_w(px(0.)).child(panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(metrics::GAP))
                .child(panel::title(text::text(RepoText::ManifestProjectsTitle), t))
                .when(count.is_some(), |head| head.child(panel::meta(meta, t))),
            gpui::div(),
        ));

        match &self.projects {
            LoadState::Idle | LoadState::Loading => shell.child(
                gpui::div()
                    .p(px(metrics::PAD_X))
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_LG))
                    .child(loading_line(text::text(RepoText::LoadingManifest), t))
                    .child(table::skeleton(t, &[0.72, 0.88, 0.6, 0.92, 0.5])),
            ),
            LoadState::Failed(error) if error == text::text(RepoText::NoManifestFile) => {
                // 原型空态带图标（`.ph` + alert 22px）。
                shell.child(icon_empty(
                    t,
                    Icon::Alert,
                    t.text_dim,
                    text::text(RepoText::NoManifestFile),
                    "repo-manifest-empty",
                ))
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.load_detail(cx));
                shell.child(gpui::div().p(px(metrics::PAD_X)).child(table::error(
                    t,
                    text::format(RepoText::ErrManifestParse, &[("error", error.as_str())]),
                    retry,
                )))
            }
            LoadState::Ready(projects) if projects.is_empty() => {
                shell.child(panel::empty(t, text::text(RepoText::NoProjects)))
            }
            LoadState::Ready(projects) => {
                if self.scanning {
                    shell.child(self.scan_body(t))
                } else {
                    shell.child(self.project_table(projects, t, cx))
                }
            }
        }
    }

    fn scan_body(&self, t: &theme::AppTokens) -> Div {
        let ratio = if self.scan_total == 0 {
            0.
        } else {
            self.scan_done as f32 / self.scan_total as f32
        };
        let progress_text = text::format(
            RepoText::ScanProgress,
            &[
                ("done", &self.scan_done.to_string()),
                ("total", &self.scan_total.to_string()),
            ],
        );

        gpui::div()
            .flex()
            .flex_col()
            .gap(px(metrics::GAP_LG))
            .p(px(metrics::PAD_X))
            .child(loading_line(text::text(RepoText::LoadingBranches), t))
            .child(progress::bar(t, ratio, t.info))
            .child(
                // 原型 `.metric-sub`：10px text_dim。
                gpui::div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(metrics::TEXT_XS))
                    .font_family(t.sans.clone())
                    .text_color(t.text_dim)
                    .child(progress_text)
                    .child(self.scan_current.clone()),
            )
    }

    fn project_table(
        &self,
        projects: &[RepoProject],
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> Div {
        let header = table::head(t)
            .child(table::th(text::text(RepoText::ProjectPath), None, false, true, t))
            .child(table::th(
                text::text(RepoText::ProjectName),
                None,
                false,
                true,
                t,
            ))
            .child(table::th(
                text::text(RepoText::BranchLocal),
                Some(BRANCH_W),
                false,
                true,
                t,
            ))
            .child(table::th(
                text::text(RepoText::BranchRemoteActual),
                Some(BRANCH_W),
                false,
                true,
                t,
            ))
            .child(table::th(
                text::text(RepoText::BranchRemoteXml),
                Some(BRANCH_W),
                false,
                true,
                t,
            ));

        let rows = gpui::div()
            .id("project-rows")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .children(projects.iter().enumerate().map(|(index, project)| {
                let selected = self.selected_project.as_deref() == Some(project.path.as_str());
                let path = project.path.clone();
                let click = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.select_project(path.clone(), cx);
                });

                table::row(t)
                    .id(ElementId::from(format!("project-{index}")))
                    .when(selected, |row| row.bg(t.selected))
                    .cursor_pointer()
                    .on_click(click)
                    .child(table::td(None, false, true, project.path.clone(), t))
                    .child(table::td(None, false, false, project.name.clone(), t))
                    .child(branch_cell(project.local_branch.as_deref(), false, t))
                    .child(branch_cell(
                        project.actual_remote_branch.as_deref(),
                        remote_mismatch(project),
                        t,
                    ))
                    .child(branch_cell(project.xml_branch.as_deref(), false, t))
                    .test_support()
            }));

        gpui::div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .child(header)
            .child(rows)
    }

    fn inspector(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let title = self.selected_project.clone().unwrap_or_default();
        let refresh = cx.listener(|this, _: &ClickEvent, _window, cx| this.load_git(cx));
        let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.load_git(cx));
        let toggle = cx.listener(|this, _: &ClickEvent, _window, cx| this.toggle_symlinks(cx));
        let count = self.git_status.ready().map(|lines| lines.len());

        let body: AnyElement = match &self.git_status {
            LoadState::Idle | LoadState::Loading => gpui::div()
                .flex()
                .flex_col()
                .gap(px(metrics::GAP_LG))
                .p(px(metrics::PAD))
                .child(loading_line(text::text(RepoText::GitStatusLoading), t))
                .child(table::skeleton(t, &[0.78, 0.9, 0.62, 0.84]))
                .into_any_element(),
            LoadState::Failed(error) => gpui::div()
                .p(px(metrics::PAD))
                .child(table::error(t, error.clone(), retry))
                .into_any_element(),
            LoadState::Ready(lines) if lines.is_empty() => icon_empty(
                t,
                Icon::Shield,
                t.success,
                text::text(RepoText::GitStatusClean),
                "git-clean",
            ),
            LoadState::Ready(lines) => gpui::div().flex().flex_col().flex_1().min_h(px(0.)).child(
                gpui::div()
                    .id("git-status-rows")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .children(lines.iter().map(|line| status_line(line, t))),
            ).into_any_element(),
        };

        gpui::div()
            .w(px(metrics::INSPECTOR_W))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(t.inspector_bg)
            .border_l_1()
            .border_color(t.border_strong)
            .child(
                // 原型 `.insp-head`：高 42、px14、border_strong 下边框、10px text_faint。
                gpui::div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(metrics::GAP))
                    .h(px(metrics::INSP_HEAD_H))
                    .px(px(metrics::PAD_X))
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(t.border_strong)
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(metrics::TEXT_XS))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .child(title),
                    )
                    .child(probe(
                        "git-refresh",
                        button::icon_small(
                            "git-refresh-button",
                            Icon::Refresh,
                            t.text_secondary,
                            t,
                            refresh,
                        ),
                    )),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h(px(0.))
                    .p(px(metrics::PAD))
                    .child(
                        panel::panel(t)
                            .flex_1()
                            .min_h(px(0.))
                            .child(panel::head(
                                t,
                                // 原型标题为 `code`：11px mono text_secondary。
                                gpui::div()
                                    .text_size(px(metrics::TEXT_SM))
                                    .font_family(t.mono.clone())
                                    .text_color(t.text_secondary)
                                    .child(text::text(RepoText::GitStatusTitle)),
                                gpui::div()
                                    .flex()
                                    .items_center()
                                    .gap(px(metrics::GAP_LG))
                                    .child(switch::switch(
                                        "git-ignore-symlink",
                                        self.git_ignore_symlinks,
                                        text::text(RepoText::GitIgnoreSymlink),
                                        t,
                                        toggle,
                                    ))
                                    .when(count.is_some(), |right| {
                                        right.child(panel::meta(
                                            text::format(
                                                CommonText::ItemCount,
                                                &[("count", &count.unwrap_or(0).to_string())],
                                            ),
                                            t,
                                        ))
                                    }),
                            ))
                            .child(
                                // 原型 `.pmhint`：高 26、11px mono text_dim。
                                gpui::div()
                                    .flex()
                                    .items_center()
                                    .h(px(metrics::CONTROL_H_SM))
                                    .px(px(metrics::PAD))
                                    .flex_shrink_0()
                                    .text_size(px(metrics::TEXT_SM))
                                    .font_family(t.mono.clone())
                                    .text_color(t.text_dim)
                                    .child(text::text(RepoText::GitStatusCommand)),
                            )
                            .child(body),
                    ),
            )
    }

    fn dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kind = self.dialog.as_ref()?;

        let (title, body, footer) = match kind {
            DialogKind::Edit { .. } => {
                let title = if matches!(kind, DialogKind::Edit { id: Some(_) }) {
                    text::text(RepoText::EditRepo)
                } else {
                    text::text(RepoText::AddRepo)
                };
                (title, self.editor_body(t, cx), self.editor_footer(t, cx))
            }
            DialogKind::Delete { repo } => (
                text::text(CommonText::Delete),
                self.delete_body(repo, t),
                self.delete_footer(t, cx),
            ),
        };

        let close = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let weak = cx.entity().downgrade();
        let on_open_change =
            move |open: bool, _reason: DialogChangeReason, _window: &mut Window, cx: &mut App| {
                if !open {
                    let _ = weak.update(cx, |this, cx| this.close_dialog(cx));
                }
            };

        Some(
            dialog::modal(
                cx,
                title,
                body,
                Some(footer),
                t,
                self.dialog_focus.clone(),
                close,
                on_open_change,
            )
            .into_any_element(),
        )
    }

    fn editor_body(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let pick = cx.listener(|this, _: &ClickEvent, _window, cx| this.pick_folder(cx));

        gpui::div()
            .flex()
            .flex_col()
            .gap(px(metrics::GAP_XL))
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_SM))
                    .child(field_label(text::text(CommonText::FieldName), t))
                    .child(input::field("repo-name", &self.name_input, None, t)),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_SM))
                    .child(field_label(text::text(CommonText::FieldDir), t))
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP))
                            .child(gpui::div().flex_1().min_w(px(0.)).child(input::field(
                                "repo-path",
                                &self.path_input,
                                None,
                                t,
                            )))
                            // 原型选择目录按钮无图标。
                            .child(button::secondary(
                                "repo-pick",
                                text::text(RepoText::SelectFolder),
                                t,
                                pick,
                            )),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_XS))
                            .font_family(t.sans.clone())
                            .text_color(t.text_faint)
                            .child(text::text(RepoText::PathHint)),
                    ),
            )
    }

    fn editor_footer(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let save = cx.listener(|this, _: &ClickEvent, _window, cx| this.save(cx));

        gpui::div()
            .flex()
            .gap(px(8.))
            .child(probe(
                "repo-cancel",
                button::secondary("repo-cancel-button", text::text(CommonText::Cancel), t, cancel),
            ))
            .child(probe(
                "repo-save",
                button::primary("repo-save-button", text::text(CommonText::Save), t, save),
            ))
    }

    fn delete_body(&self, repo: &RepoRef, t: &theme::AppTokens) -> Div {
        gpui::div()
            .flex()
            .flex_col()
            .gap(px(metrics::GAP_XL))
            .child(
                // 原型 `.del-item`：名称 12px/600 + mono 路径，边框 input_bg 底。
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_XS))
                    .px(px(metrics::PAD))
                    .py(px(metrics::GAP_LG))
                    .rounded(px(metrics::RADIUS))
                    .border_1()
                    .border_color(t.border)
                    .bg(t.input_bg)
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_MD))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .font_family(t.sans.clone())
                            .text_color(t.text)
                            .child(repo.name.clone()),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_SM))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .child(repo.path.clone()),
                    ),
            )
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.sans.clone())
                    .text_color(t.error)
                    .child(text::text(RepoText::DeleteNote)),
            )
    }

    fn delete_footer(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let confirm = cx.listener(|this, _: &ClickEvent, _window, cx| this.confirm_delete(cx));

        gpui::div()
            .flex()
            .gap(px(8.))
            .child(probe(
                "repo-cancel",
                button::secondary("repo-cancel-button", text::text(CommonText::Cancel), t, cancel),
            ))
            .child(probe(
                "repo-confirm",
                button::danger("repo-confirm-button", text::text(CommonText::ConfirmDelete), t, confirm),
            ))
    }
}

impl RepoRef {
    fn repo(&self) -> Repo {
        Repo {
            id: self.id,
            name: self.name.clone(),
            path: self.path.clone(),
        }
    }
}

impl Render for RepoPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);

        if let Some(repo) = self.selected.clone() {
            return self.detail(repo, &t, cx).into_any_element();
        }

        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(metrics::PAGE_PT))
            .px(px(metrics::PAGE_PX))
            .pb(px(metrics::PAGE_PX))
            .gap(px(metrics::GAP_XL))
            .child(
                panel::panel(&t)
                    .flex_1()
                    .min_h(px(0.))
                    .child(self.head(&t, cx))
                    .child(self.body(&t, cx)),
            )
            .children(self.dialog(&t, cx))
            .into_any_element()
    }
}

/// 名称与路径去空白；任一为空则视为未填写。
fn trimmed(name: &str, path: &str) -> Option<(String, String)> {
    let name = name.trim();
    let path = path.trim();
    if name.is_empty() || path.is_empty() {
        None
    } else {
        Some((name.to_string(), path.to_string()))
    }
}

/// 目录末段，用于名称留空时自动回填。
fn dir_name(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
        .to_string()
}

/// `Button` 不满足 `test_support` 的 Element 约束，用同尺寸容器包一层供 ui-test 定位。
fn probe(id: &'static str, element: impl IntoElement) -> impl IntoElement {
    gpui::div().id(id).child(element).test_support()
}

fn field_label(label: &'static str, t: &theme::AppTokens) -> Div {
    // 原型 `.field label`：无衬线、text_weak。
    gpui::div()
        .text_size(px(metrics::TEXT_XS))
        .font_family(t.sans.clone())
        .text_color(t.text_weak)
        .child(label)
}

/// 详情页 L / R / W 列宽。
const BRANCH_W: f32 = 136.;
/// 仓库列表名称列宽（原型 `.lrow strong` 150）。
const NAME_COL_W: f32 = 150.;
/// 原型 git 状态行状态码列宽 44，阶梯外值。
const STATUS_CODE_W: f32 = 44.;

/// 原型 `.chip.info`：高 19、圆角 3、10px，前置 6px 圆点。
fn chip_info(t: &theme::AppTokens, label: &'static str) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .h(px(metrics::CHIP_H))
        .px(px(metrics::CHIP_PX))
        .gap(px(metrics::GAP_XS))
        .rounded(px(metrics::RADIUS_SM))
        .bg(t.info_bg)
        .text_size(px(metrics::TEXT_XS))
        .font_family(t.sans.clone())
        .text_color(t.info)
        .child(
            gpui::div()
                .w(px(metrics::CHIP_DOT))
                .h(px(metrics::CHIP_DOT))
                .rounded(px(metrics::CHIP_DOT / 2.))
                .bg(t.info),
        )
        .child(label)
}

/// 原型 `.ph` 带图标空态：图标 22px、上下留白 36、文案 11px mono text_faint。
fn icon_empty(
    t: &theme::AppTokens,
    icon: Icon,
    icon_color: Hsla,
    message: &'static str,
    id: &'static str,
) -> AnyElement {
    gpui::div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(metrics::GAP))
        .py(px(36.)) // 原型 .ph 上下留白，阶梯外值
        .px(px(metrics::PAD))
        .text_size(px(metrics::TEXT_SM))
        .font_family(t.mono.clone())
        .text_color(t.text_faint)
        .child(button::svg_icon(icon, metrics::EMPTY_ICON, icon_color))
        .child(message)
        .test_support()
        .into_any_element()
}

fn loading_line(text: &'static str, t: &theme::AppTokens) -> Div {
    gpui::div()
        .text_size(px(metrics::TEXT_SM))
        .font_family(t.sans.clone())
        .text_color(t.text_weak)
        .child(text)
}

/// 旧 App 行为：R（远端实际，去掉 `origin/` 前缀）与 W（Manifest 分支）不一致时警告色。
fn remote_mismatch(project: &RepoProject) -> bool {
    match (&project.actual_remote_branch, &project.xml_branch) {
        (Some(actual), Some(xml)) => actual.strip_prefix("origin/").unwrap_or(actual) != xml,
        _ => false,
    }
}

fn branch_cell(value: Option<&str>, warn: bool, t: &theme::AppTokens) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .h_full()
        .w(px(BRANCH_W))
        .px(px(metrics::PAD))
        .min_w(px(0.))
        .overflow_hidden()
        .text_size(px(metrics::TEXT_XS))
        .font_family(t.mono.clone())
        .text_color(if warn { t.warning } else { t.text_secondary })
        .text_ellipsis()
        .child(value.unwrap_or(text::text(RepoText::BranchUnknown)).to_string())
}

fn status_line(line: &str, t: &theme::AppTokens) -> Div {
    let code = line.get(..2).unwrap_or(line);
    let path = line[code.len()..].trim_start();

    // 原型 git 状态行为 `.lrow`：高 30、下边框、状态码列 44px。
    gpui::div()
        .flex()
        .items_center()
        .gap(px(metrics::GAP))
        .w_full()
        .h(px(metrics::LIST_ROW_H))
        .px(px(metrics::PAD))
        .border_b_1()
        .border_color(t.border_row)
        .child(
            gpui::div()
                .w(px(STATUS_CODE_W))
                .flex_shrink_0()
                .text_size(px(metrics::TEXT_SM))
                .font_family(t.mono.clone())
                .text_color(status_color(code, t))
                .child(code.to_string()),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .text_ellipsis()
                .text_size(px(metrics::TEXT_SM))
                .font_family(t.mono.clone())
                .text_color(t.text_faint)
                .child(path.to_string()),
        )
}

fn status_color(code: &str, t: &theme::AppTokens) -> Hsla {
    match code.chars().find(|ch| !ch.is_whitespace() && *ch != '?') {
        Some('A') => t.git_added,
        Some('M') => t.git_modified,
        Some('D') => t.git_deleted,
        Some('R') => t.git_renamed,
        Some('C') => t.git_copied,
        Some('U') => t.git_unmerged,
        Some(_) => t.text_faint,
        None => t.git_untracked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::resource::text::{has, rendered_texts};
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt;
    use std::sync::Arc;

    #[test]
    fn dir_name_from_windows_and_posix_paths() {
        assert_eq!(dir_name("E:\\aosp\\frameworks\\base"), "base");
        assert_eq!(dir_name("E:/aosp/kernel/common"), "common");
        assert_eq!(dir_name("base"), "base");
    }

    fn entry(id: i64, name: &str, path: &str, is_repo_dir: bool) -> RepoEntry {
        RepoEntry {
            repo: Repo {
                id,
                name: name.into(),
                path: path.into(),
            },
            is_repo_dir,
        }
    }

    fn repo_ref(id: i64, name: &str, path: &str) -> RepoRef {
        RepoRef {
            id,
            name: name.into(),
            path: path.into(),
        }
    }

    #[gpui_kit::test]
    fn repo_page_text_resources_and_states(cx: &mut TestAppContext) {
        // 离屏上下文不走 `application()`，需手动初始化 gpui 基础全局（焦点陷阱等）。
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = Arc::new(Db::in_memory().unwrap());
        let (page, cx) = cx.add_window_view(|window, cx| RepoPage::new(db, window, cx));

        // 就绪态：行注册、按钮标签来自文字资源；非编辑模式不显示编辑/删除。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.repos = LoadState::Ready(vec![
                    entry(1, "AOSP", "E:\\aosp", true),
                    entry(2, "临时", "E:\\tmp", false),
                ]);
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let texts = rendered_texts(window);
            assert!(has(&texts, text::text(RepoText::AddRepo)), "{texts:?}");
            assert!(has(&texts, text::text(RepoText::EnterDetail)));
            assert!(!has(&texts, text::text(CommonText::Edit)));
            assert!(!has(&texts, text::text(CommonText::Delete)));
            assert!(window.try_find("repo-row-0").is_some());
            assert!(window.try_find("repo-row-1").is_some());
            assert!(window.try_find("repo-open-folder-0").is_some());
            assert!(window.try_find("repo-enter-0").is_some());
        });

        // 编辑模式开关 → 编辑/删除出现。
        cx.update(|window, cx| {
            window.click("repo-edit-toggle", cx);
            window.render_frame(cx);
        });
        cx.update(|window, _cx| {
            let texts = rendered_texts(window);
            assert!(has(&texts, text::text(CommonText::Edit)), "{texts:?}");
            assert!(has(&texts, text::text(CommonText::Delete)));
            assert!(window.try_find("repo-enter-0").is_none());
            assert!(window.try_find("repo-open-folder-0").is_none());
        });

        // 添加弹窗：按钮标签来自文字资源；输入框已注册。
        cx.update(|window, cx| {
            window.click("repo-add", cx);
            window.render_frame(cx);
        });
        cx.update(|window, _cx| {
            let texts = rendered_texts(window);
            assert!(has(&texts, text::text(CommonText::Save)), "{texts:?}");
            assert!(has(&texts, text::text(CommonText::Cancel)));
            assert!(has(&texts, text::text(RepoText::SelectFolder)));
            assert!(window.try_find("repo-name").is_some());
            assert!(window.try_find("repo-path").is_some());
        });

        // 取消关闭弹窗。
        cx.update(|window, cx| window.click("repo-cancel", cx));
        cx.update(|_, cx| assert!(page.read(cx).dialog.is_none()));

        cx.update(|window, cx| {
            page.update(cx, |page, cx| {
                page.repos = LoadState::Ready(vec![]);
                cx.notify();
            });
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("repo-edit-toggle").is_none());
            assert!(window.try_find("repo-add").is_some());
        });

        // 详情：Manifest 缺失空态带图标（`.ph`），面包屑注册。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.selected = Some(repo_ref(1, "AOSP", "E:\\aosp"));
                page.projects = LoadState::Failed(text::text(RepoText::NoManifestFile).into());
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("repo-crumb").is_some());
            assert!(window.try_find("repo-manifest-empty").is_some());
        });

        // git 状态 clean：带盾牌图标的空态注册。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.selected_project = Some("frameworks/base".into());
                page.git_status = LoadState::Ready(vec![]);
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("git-clean").is_some());
        });

        // 空列表：行消失，空态注册。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.selected = None;
                page.repos = LoadState::Ready(vec![]);
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            // 文本注册表跨帧累积，只验证元素注册表：行已消失、空态出现。
            assert!(window.try_find("repo-row-0").is_none(), "空态下行仍存在");
            assert!(window.try_find("repo-empty").is_some());
        });
    }
}
