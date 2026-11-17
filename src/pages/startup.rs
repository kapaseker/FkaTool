use std::sync::Arc;

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::base::DialogChangeReason;
use gpui_kit::base::input::InputState;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Render, Stateful, StatefulInteractiveElement, Styled, Task, Window,
    px,
};

use crate::db::{Db, Launcher};
use crate::platform;
use crate::resource::icons::Icon;
use crate::resource::strings;
use crate::ui::state::LoadState;
use crate::ui::{button, dialog, input, metrics, panel, switch, table, theme, toast};

#[derive(Clone)]
enum DialogKind {
    /// `id` 为 `None` 表示新增，`Some` 表示编辑。
    Edit {
        id: Option<i64>,
    },
    Delete {
        launcher: Launcher,
    },
}

/// 启动页：启动器列表 + 编辑模式 + 添加 / 编辑 / 删除弹窗。
pub struct StartupPage {
    db: Arc<Db>,
    launchers: LoadState<Vec<Launcher>>,
    generation: u64,
    load_task: Option<Task<()>>,
    edit_mode: bool,
    name_input: Entity<InputState>,
    path_input: Entity<InputState>,
    dialog: Option<DialogKind>,
    dialog_focus: FocusHandle,
}

impl StartupPage {
    pub fn new(db: Arc<Db>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name_input = cx.new(|cx| input::state(window, cx, strings::LAUNCHER_NAME_PLACEHOLDER));
        input::style(&name_input, cx);
        let path_input = cx.new(|cx| input::state(window, cx, strings::LAUNCHER_PATH_PLACEHOLDER));
        input::style(&path_input, cx);

        Self {
            db,
            launchers: LoadState::Idle,
            generation: 0,
            load_task: None,
            edit_mode: false,
            name_input,
            path_input,
            dialog: None,
            dialog_focus: cx.focus_handle(),
        }
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("startup: activate");
        self.reload(cx);
    }

    pub fn on_deactivate(&mut self) {
        log::info!("startup: deactivate");
        self.load_task = None;
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.launchers = LoadState::Loading;
        cx.notify();

        let db = self.db.clone();
        self.load_task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { db.get_launchers().map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.launchers = match result {
                    Ok(launchers) => LoadState::Ready(launchers),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn open_editor(
        &mut self,
        launcher: Option<Launcher>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, name, path) = match launcher {
            Some(launcher) => (Some(launcher.id), launcher.name, launcher.path),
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
                        Some(id) => db.update_launcher(id, &name, &path),
                        None => db.add_launcher(&name, &path).map(|_| ()),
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
                            strings::LAUNCHER_SAVED.replace("{}", &saved_name),
                        );
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        strings::LAUNCHER_SAVE_FAILED.replace("{}", &error),
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        let launcher = match &self.dialog {
            Some(DialogKind::Delete { launcher }) => launcher.clone(),
            _ => return,
        };

        let db = self.db.clone();
        let name = launcher.name.clone();
        cx.spawn(async move |this, cx| {
            let id = launcher.id;
            let result = cx
                .background_spawn(async move { db.delete_launcher(id).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(()) => {
                        this.dialog = None;
                        this.reload(cx);
                        toast::success(window, cx, strings::LAUNCHER_DELETED.replace("{}", &name));
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        strings::LAUNCHER_DELETE_FAILED.replace("{}", &error),
                    ),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_file(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .set_title(strings::SELECT_FILE)
                        .add_filter(strings::FILE_FILTER_EXECUTABLE, &["exe"])
                        .pick_file()
                        .map(|path| path.to_string_lossy().to_string())
                })
                .await;
            let Some(path) = picked else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.path_input
                    .update(cx, |state, cx| state.set_value(path.clone(), window, cx));
                cx.notify();
            });
        })
        .detach();
    }

    fn launch(&mut self, path: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    platform::new_command(&path)
                        .spawn()
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                })
                .await;
            let Err(error) = result else {
                return;
            };
            let _ = this.update_in(cx, |_, window, cx| {
                toast::error(window, cx, strings::ERR_LAUNCH_FAILED.replace("{}", &error));
            });
        })
        .detach();
    }

    // ---- 渲染 ----

    fn head(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let count = match &self.launchers {
            LoadState::Ready(launchers) if !launchers.is_empty() => Some(launchers.len()),
            _ => None,
        };

        panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(panel::title(strings::LAUNCHER_LIST_TITLE, t))
                .children(count.map(|count| {
                    panel::meta(strings::ITEM_COUNT.replace("{}", &count.to_string()), t)
                })),
            gpui::div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(switch::switch(
                    "startup-edit-toggle",
                    self.edit_mode,
                    strings::EDIT_MODE,
                    t,
                    cx.listener(|this, _: &ClickEvent, _window, cx| {
                        this.edit_mode = !this.edit_mode;
                        cx.notify();
                    }),
                ))
                .child(probe(
                    "startup-add",
                    button::primary(
                        "startup-add-button",
                        strings::ADD_LAUNCHER,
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
            .id("startup-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll();

        match &self.launchers {
            LoadState::Idle | LoadState::Loading => {
                list.p(px(14.)).child(table::skeleton(t, &[0.3, 0.8, 0.5]))
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                list.p(px(14.)).child(table::error(t, error.clone(), retry))
            }
            LoadState::Ready(launchers) if launchers.is_empty() => {
                list.child(panel::empty(t, strings::NO_LAUNCHERS))
            }
            LoadState::Ready(launchers) => list.children(
                launchers
                    .iter()
                    .enumerate()
                    .map(|(index, launcher)| self.row(index, launcher.clone(), t, cx)),
            ),
        }
    }

    fn row(
        &self,
        index: usize,
        launcher: Launcher,
        t: &theme::AppTokens,
        cx: &mut Context<Self>,
    ) -> Div {
        let launch_path = launcher.path.clone();
        let launch = cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.launch(launch_path.clone(), cx)
        });

        let mut actions = gpui::div()
            .flex()
            .items_center()
            .gap(px(6.))
            .flex_shrink_0()
            .child(
                button::tiny(
                    format!("launcher-launch-{index}"),
                    strings::LAUNCH,
                    t,
                    launch,
                )
                .child(button::svg_icon(Icon::Play, 11., t.text_secondary)),
            );

        if self.edit_mode {
            let edit_launcher = launcher.clone();
            let edit = cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_editor(Some(edit_launcher.clone()), window, cx)
            });
            let delete_launcher = launcher.clone();
            let delete = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.dialog = Some(DialogKind::Delete {
                    launcher: delete_launcher.clone(),
                });
                cx.notify();
            });
            actions = actions
                .child(
                    button::tiny(format!("launcher-edit-{index}"), strings::EDIT, t, edit)
                        .child(button::svg_icon(Icon::Edit, 11., t.text_secondary)),
                )
                .child(
                    button::tiny_danger(
                        format!("launcher-delete-{index}"),
                        strings::DELETE,
                        t,
                        delete,
                    )
                    .child(button::svg_icon(Icon::Trash, 11., t.error)),
                );
        }

        gpui::div()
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
                    .child(launcher.name),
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
                    .child(launcher.path),
            )
            .child(actions)
    }

    fn dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kind = self.dialog.as_ref()?;

        let (title, body, footer) = match kind {
            DialogKind::Edit { .. } => {
                let title = if matches!(kind, DialogKind::Edit { id: Some(_) }) {
                    strings::EDIT_LAUNCHER
                } else {
                    strings::ADD_LAUNCHER
                };
                (title, self.editor_body(t, cx), self.editor_footer(t, cx))
            }
            DialogKind::Delete { launcher } => (
                strings::DELETE,
                self.delete_body(launcher, t),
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
        let pick = cx.listener(|this, _: &ClickEvent, _window, cx| this.pick_file(cx));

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
                    .child(input::field("launcher-name", &self.name_input, None, t)),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(field_label(strings::FIELD_PATH, t))
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(gpui::div().flex_1().min_w(px(0.)).child(input::field(
                                "launcher-path",
                                &self.path_input,
                                None,
                                t,
                            )))
                            .child(button::secondary(
                                "launcher-pick",
                                strings::SELECT_FILE,
                                t,
                                pick,
                            )),
                    ),
            )
            .child(
                gpui::div()
                    .text_size(px(10.))
                    .font_family(t.mono.clone())
                    .text_color(t.text_faint)
                    .child(strings::FILE_FILTER_HINT),
            )
    }

    fn editor_footer(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let save = cx.listener(|this, _: &ClickEvent, _window, cx| this.save(cx));

        gpui::div()
            .flex()
            .gap(px(8.))
            .child(probe(
                "launcher-cancel",
                button::secondary("launcher-cancel-button", strings::CANCEL, t, cancel),
            ))
            .child(probe(
                "launcher-save",
                button::primary("launcher-save-button", strings::SAVE, t, save),
            ))
    }

    fn delete_body(&self, launcher: &Launcher, t: &theme::AppTokens) -> Div {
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
                            .child(launcher.name.clone()),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(11.))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .child(launcher.path.clone()),
                    ),
            )
            .child(
                gpui::div()
                    .text_size(px(11.))
                    .font_family(t.sans.clone())
                    .text_color(t.error)
                    .child(strings::DELETE_IRREVERSIBLE),
            )
    }

    fn delete_footer(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let confirm = cx.listener(|this, _: &ClickEvent, _window, cx| this.confirm_delete(cx));

        gpui::div()
            .flex()
            .gap(px(8.))
            .child(probe(
                "launcher-cancel",
                button::secondary("launcher-cancel-button", strings::CANCEL, t, cancel),
            ))
            .child(probe(
                "launcher-confirm",
                button::danger(
                    "launcher-confirm-button",
                    strings::CONFIRM_DELETE,
                    t,
                    confirm,
                ),
            ))
    }
}

impl Render for StartupPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);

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
    use super::trimmed;

    #[test]
    fn launcher_fields_are_trimmed_and_required() {
        assert_eq!(
            trimmed("  微信  ", " C:\\wx.exe "),
            Some(("微信".to_string(), "C:\\wx.exe".to_string()))
        );
        assert_eq!(trimmed("   ", "C:\\wx.exe"), None);
        assert_eq!(trimmed("微信", "  "), None);
    }
}
