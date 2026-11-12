use std::path::Path;
use std::sync::Arc;

use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, ElementId, Entity, FocusHandle,
    InteractiveElement, IntoElement, ParentElement, Render, Stateful, StatefulInteractiveElement,
    Styled, Task, Window, px,
};
use gpui_kit::TestSupportExt;
use gpui_kit::AppContext;
use gpui_kit::base::input::InputState;
use gpui_kit::base::DialogChangeReason;

use crate::db::{Db, Repo};
use crate::platform;
use crate::resource::icons::Icon;
use crate::resource::strings;
use crate::ui::state::LoadState;
use crate::ui::{button, dialog, input, metrics, panel, switch, table, theme, toast};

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
    Edit { id: Option<i64> },
    Delete { repo: RepoRef },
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
}

impl RepoPage {
    pub fn new(db: Arc<Db>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name_input = cx.new(|cx| input::state(window, cx, strings::REPO_NAME_PLACEHOLDER));
        input::style(&name_input, cx);
        let path_input = cx.new(|cx| input::state(window, cx, strings::REPO_PATH_PLACEHOLDER));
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
        }
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("repo: activate");
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        log::info!("repo: deactivate");
        self.load_task = None;
        self.selected = None;
    }

    /// ui-test 专用：无列表数据时直接进入详情壳，验证进入 / 返回不 panic。
    #[cfg(feature = "ui-test")]
    pub fn open_detail(&mut self, name: String, path: String, cx: &mut Context<Self>) {
        self.selected = Some(RepoRef { id: 0, name, path });
        cx.notify();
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
                        toast::success(window, cx, strings::REPO_SAVED.replace("{}", &saved_name));
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        strings::REPO_SAVE_FAILED.replace("{}", &error),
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
                        toast::success(window, cx, strings::REPO_DELETED.replace("{}", &name));
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        strings::REPO_DELETE_FAILED.replace("{}", &error),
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
                        .set_title(strings::SELECT_FOLDER)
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
                toast::error(window, cx, strings::ERR_OPEN_DIR_FAILED.replace("{}", &error));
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
                .gap(px(6.))
                .child(panel::title(strings::REPO_LIST_TITLE, t))
                .children(count.map(|count| {
                    panel::meta(strings::ITEM_COUNT.replace("{}", &count.to_string()), t)
                })),
            gpui::div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(switch::switch(
                    "repo-edit-toggle",
                    self.edit_mode,
                    strings::EDIT_MODE,
                    t,
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.edit_mode = !this.edit_mode;
                        cx.notify();
                    }),
                ))
                .child(probe(
                    "repo-add",
                    button::primary(
                        "repo-add-button",
                        strings::ADD_REPO,
                        t,
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_editor(None, window, cx)
                        }),
                    )
                    .child(button::svg_icon(Icon::Add, 12., t.primary_fg)),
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
            LoadState::Idle | LoadState::Loading => {
                list.p(px(14.)).child(table::skeleton(t, &[0.92, 0.84, 0.88, 0.7]))
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                list.p(px(14.)).child(table::error(t, error.clone(), retry))
            }
            LoadState::Ready(repos) if repos.is_empty() => {
                list.child(panel::empty(t, strings::NO_REPOS))
            }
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
    ) -> Div {
        let repo = RepoRef {
            id: entry.repo.id,
            name: entry.repo.name,
            path: entry.repo.path,
        };

        let open_path = repo.path.clone();
        let open = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.open_folder(open_path.clone(), cx)
        });

        let detail_repo = repo.clone();
        let enter = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.selected = Some(detail_repo.clone());
            cx.notify();
        });

        let mut actions = gpui::div()
            .flex()
            .items_center()
            .gap(px(6.))
            .flex_shrink_0()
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
                    strings::ENTER_DETAIL,
                    t,
                    enter,
                )
                .child(button::svg_icon(Icon::Forward, 11., t.text_secondary)),
            );

        if self.edit_mode {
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
            actions = actions
                .child(
                    button::tiny(format!("repo-edit-{index}"), strings::EDIT, t, edit)
                        .child(button::svg_icon(Icon::Edit, 11., t.text_secondary)),
                )
                .child(
                    button::tiny_danger(
                        format!("repo-delete-{index}"),
                        strings::DELETE,
                        t,
                        delete,
                    )
                    .child(button::svg_icon(Icon::Trash, 11., t.error)),
                );
        }

        let mut row = gpui::div()
            .flex()
            .items_center()
            .w_full()
            .h(px(metrics::LIST_ROW_H))
            .px(px(12.))
            .gap(px(10.))
            .border_b_1()
            .border_color(t.border_row)
            .hover(|s| s.bg(t.hover))
            .child(
                gpui::div()
                    .w(px(150.))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .text_size(px(12.))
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
                    .text_size(px(11.))
                    .font_family(t.mono.clone())
                    .text_color(t.text_faint)
                    .text_ellipsis()
                    .child(repo.path.clone()),
            );

        if !entry.is_repo_dir {
            row = row.child(
                gpui::div()
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(4.))
                    .bg(t.warning_bg)
                    .text_size(px(10.))
                    .font_family(t.sans.clone())
                    .text_color(t.warning)
                    .child(strings::NOT_REPO_DIR),
            );
        }

        row.child(actions)
    }

    fn detail(&self, repo: RepoRef, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let back = cx.listener(|this, _: &ClickEvent, _window, cx| {
            this.selected = None;
            cx.notify();
        });

        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(14.))
            .px(px(18.))
            .pb(px(18.))
            .gap(px(12.))
            .child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(probe(
                        "repo-back",
                        button::icon_small("repo-back-button", Icon::Back, t.text_secondary, t, back),
                    ))
                    .child(
                        gpui::div()
                            .flex_shrink_0()
                            .text_size(px(15.))
                            .font_family(t.sans.clone())
                            .text_color(t.text)
                            .child(repo.name),
                    )
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .text_size(px(10.))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .text_ellipsis()
                            .child(repo.path),
                    ),
            )
            .child(
                panel::panel(t)
                    .flex_1()
                    .min_h(px(0.))
                    .child(panel::placeholder(t, strings::WIP_PLACEHOLDER)),
            )
    }

    fn dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kind = self.dialog.as_ref()?;

        let (title, body, footer) = match kind {
            DialogKind::Edit { .. } => {
                let title = if matches!(kind, DialogKind::Edit { id: Some(_) }) {
                    strings::EDIT_REPO
                } else {
                    strings::ADD_REPO
                };
                (title, self.editor_body(t, cx), self.editor_footer(t, cx))
            }
            DialogKind::Delete { repo } => (
                strings::DELETE,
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
                footer,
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
            .gap(px(12.))
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(field_label(strings::FIELD_NAME, t))
                    .child(input::field("repo-name", &self.name_input, None, t)),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(field_label(strings::FIELD_DIR, t))
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                gpui::div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .child(input::field("repo-path", &self.path_input, None, t)),
                            )
                            .child(
                                button::secondary("repo-pick", strings::SELECT_FOLDER, t, pick)
                                    .child(button::svg_icon(Icon::Folder, 12., t.text_secondary)),
                            ),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(10.))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .child(strings::REPO_PATH_HINT),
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
                button::secondary("repo-cancel-button", strings::CANCEL, t, cancel),
            ))
            .child(probe(
                "repo-save",
                button::primary("repo-save-button", strings::SAVE, t, save),
            ))
    }

    fn delete_body(&self, repo: &RepoRef, t: &theme::AppTokens) -> Div {
        gpui::div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        gpui::div()
                            .text_size(px(12.))
                            .font_family(t.sans.clone())
                            .text_color(t.text)
                            .child(repo.name.clone()),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(11.))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .child(repo.path.clone()),
                    ),
            )
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(t.error)
                    .child(strings::DELETE_REPO_NOTE),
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
                button::secondary("repo-cancel-button", strings::CANCEL, t, cancel),
            ))
            .child(probe(
                "repo-confirm",
                button::danger("repo-confirm-button", strings::CONFIRM_DELETE, t, confirm),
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
            .pt(px(14.))
            .px(px(18.))
            .pb(px(18.))
            .gap(px(12.))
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
    gpui::div()
        .text_size(px(10.))
        .font_family(t.mono.clone())
        .text_color(t.text_faint)
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::dir_name;

    #[test]
    fn dir_name_from_windows_and_posix_paths() {
        assert_eq!(dir_name("E:\\aosp\\frameworks\\base"), "base");
        assert_eq!(dir_name("E:/aosp/kernel/common"), "common");
        assert_eq!(dir_name("base"), "base");
    }
}
