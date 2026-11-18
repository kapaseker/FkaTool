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
use crate::resource::text::{self, CommonText, StartupText};
use crate::ui::state::LoadState;
use crate::ui::{button, dialog, input, metrics, panel, switch, table, theme, toast};

/// 启动页名称列固定宽（原型 `.lrow strong` w150）。
const NAME_COL_W: f32 = 150.;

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
        let name_input = cx.new(|cx| {
            input::state(window, cx, text::text(StartupText::NamePlaceholder))
        });
        input::style(&name_input, cx);
        let path_input = cx.new(|cx| {
            input::state(window, cx, text::text(StartupText::PathPlaceholder))
        });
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

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = match &self.dialog {
            Some(DialogKind::Edit { id }) => *id,
            _ => return,
        };
        let name = self.name_input.read(cx).value().to_string();
        let path = self.path_input.read(cx).value().to_string();
        let Some((name, path)) = trimmed(&name, &path) else {
            // 原型 06:1590：空字段点保存弹错误提示，弹窗保持打开。
            toast::error(window, cx, text::text(StartupText::ErrFieldsEmpty));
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
                            text::format(StartupText::LauncherSaved, &[("name", &saved_name)]),
                        );
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        text::format(StartupText::LauncherSaveFailed, &[("error", &error)]),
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
                        toast::success(
                            window,
                            cx,
                            text::format(StartupText::LauncherDeleted, &[("name", &name)]),
                        );
                    }
                    Err(error) => toast::error(
                        window,
                        cx,
                        text::format(StartupText::LauncherDeleteFailed, &[("error", &error)]),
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
                        .set_title(text::text(StartupText::SelectFile))
                        .add_filter(text::text(StartupText::FileFilterExecutable), &["exe"])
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
        let toast_path = path.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    platform::new_command(&path)
                        .spawn()
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |_, window, cx| match result {
                // 原型 06:1514：启动成功弹信息 toast。
                Ok(()) => toast::info(
                    window,
                    cx,
                    text::format(StartupText::Launched, &[("path", &toast_path)]),
                ),
                Err(error) => toast::error(
                    window,
                    cx,
                    text::format(StartupText::ErrLaunchFailed, &[("error", &error)]),
                ),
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
                .gap(px(metrics::GAP_SM))
                .child(panel::title(text::text(StartupText::ListTitle), t))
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
                        "startup-edit-toggle",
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
                    "startup-add",
                    button::primary(
                        "startup-add-button",
                        text::text(StartupText::AddLauncher),
                        t,
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.open_editor(None, window, cx)
                        }),
                    )
                    .child(button::svg_icon(Icon::Add, metrics::ICON_LG, t.primary_fg)),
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
                list.p(px(metrics::PAD_X)).child(table::skeleton(t, &[0.3, 0.8, 0.5]))
            }
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.reload(cx));
                list.p(px(metrics::PAD_X)).child(table::error(t, error.clone(), retry))
            }
            LoadState::Ready(launchers) if launchers.is_empty() => {
                list.child(panel::empty(t, text::text(StartupText::NoLaunchers)))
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
    ) -> AnyElement {
        let actions = gpui::div()
            .flex()
            .items_center()
            .gap(px(metrics::GAP_SM))
            .flex_shrink_0();

        let actions = if self.edit_mode {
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
            actions
                .child(
                    button::tiny(
                        format!("launcher-edit-{index}"),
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
                        format!("launcher-delete-{index}"),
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
            let launch_path = launcher.path.clone();
            let launch = cx.listener(move |this, _: &ClickEvent, _window, cx| {
                this.launch(launch_path.clone(), cx)
            });
            actions.child(
                button::tiny(
                    format!("launcher-launch-{index}"),
                    text::text(StartupText::Launch),
                    t,
                    launch,
                )
                .child(button::svg_icon(
                    Icon::Play,
                    metrics::ICON_SM,
                    t.text_secondary,
                )),
            )
        };

        gpui::div()
            .id(format!("launcher-row-{index}"))
            .flex()
            .items_center()
            .w_full()
            .h(px(metrics::LIST_ROW_H))
            .px(px(metrics::PAD))
            .gap(px(metrics::GAP_LG))
            .border_b_1()
            .border_color(t.border_row)
            .hover(|s| s.bg(t.hover))
            .test_support()
            .child(
                gpui::div()
                    .w(px(NAME_COL_W))
                    .flex_shrink_0()
                    .overflow_hidden()
                    .text_size(px(metrics::TEXT_MD))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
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
                    .text_size(px(metrics::TEXT_SM))
                    .font_family(t.mono.clone())
                    .text_color(t.text_faint)
                    .text_ellipsis()
                    .child(launcher.path),
            )
            .child(actions)
            .into_any_element()
    }

    fn dialog(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let kind = self.dialog.as_ref()?;

        let (title, body, footer) = match kind {
            DialogKind::Edit { .. } => {
                let title = if matches!(kind, DialogKind::Edit { id: Some(_) }) {
                    text::text(StartupText::EditLauncher)
                } else {
                    text::text(StartupText::AddLauncher)
                };
                (title, self.editor_body(t, cx), self.editor_footer(t, cx))
            }
            DialogKind::Delete { launcher } => (
                text::text(CommonText::Delete),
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
            .gap(px(metrics::GAP_XL))
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_SM))
                    .child(field_label(text::text(CommonText::FieldName), t))
                    .child(input::field("launcher-name", &self.name_input, None, t)),
            )
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_SM))
                    .child(field_label(text::text(StartupText::FieldPath), t))
                    .child(
                        gpui::div()
                            .flex()
                            .items_center()
                            .gap(px(metrics::GAP))
                            .child(gpui::div().flex_1().min_w(px(0.)).child(input::field(
                                "launcher-path",
                                &self.path_input,
                                None,
                                t,
                            )))
                            .child(button::secondary(
                                "launcher-pick",
                                text::text(StartupText::SelectFile),
                                t,
                                pick,
                            )),
                    )
                    // 原型 `.hint`：10px sans，位于路径 field 内（gap 6）。
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_XS))
                            .font_family(t.sans.clone())
                            .text_color(t.text_faint)
                            .child(text::text(StartupText::FileFilterHint)),
                    ),
            )
    }

    fn editor_footer(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let save = cx.listener(|this, _: &ClickEvent, window, cx| this.save(window, cx));

        gpui::div()
            .flex()
            .gap(px(metrics::GAP))
            .child(probe(
                "launcher-cancel",
                button::secondary("launcher-cancel-button", text::text(CommonText::Cancel), t, cancel),
            ))
            .child(probe(
                "launcher-save",
                button::primary("launcher-save-button", text::text(CommonText::Save), t, save),
            ))
    }

    fn delete_body(&self, launcher: &Launcher, t: &theme::AppTokens) -> Div {
        // 原型 `.del-item`：描边 + 输入框底色 + 圆角 4 + 内边距 10/12，gap 4。
        gpui::div()
            .flex()
            .flex_col()
            .gap(px(metrics::GAP_XL))
            .child(
                gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(metrics::GAP_XS))
                    .rounded(px(metrics::RADIUS))
                    .border_1()
                    .border_color(t.border)
                    .bg(t.input_bg)
                    .py(px(metrics::GAP_LG))
                    .px(px(metrics::PAD))
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_MD))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .font_family(t.sans.clone())
                            .text_color(t.text)
                            .child(launcher.name.clone()),
                    )
                    .child(
                        gpui::div()
                            .text_size(px(metrics::TEXT_SM))
                            .font_family(t.mono.clone())
                            .text_color(t.text_faint)
                            .child(launcher.path.clone()),
                    ),
            )
            .child(
                gpui::div()
                    .text_size(px(metrics::TEXT_XS))
                    .font_family(t.sans.clone())
                    .text_color(t.error)
                    .child(text::text(StartupText::DeleteIrreversible)),
            )
    }

    fn delete_footer(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let cancel = cx.listener(|this, _: &ClickEvent, _window, cx| this.close_dialog(cx));
        let confirm = cx.listener(|this, _: &ClickEvent, _window, cx| this.confirm_delete(cx));

        gpui::div()
            .flex()
            .gap(px(metrics::GAP))
            .child(probe(
                "launcher-cancel",
                button::secondary("launcher-cancel-button", text::text(CommonText::Cancel), t, cancel),
            ))
            .child(probe(
                "launcher-confirm",
                button::danger(
                    "launcher-confirm-button",
                    text::text(CommonText::ConfirmDelete),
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
    // 原型 `.field label`：10px sans `#8b949e`（letter-spacing .08em 因 gpui 无字距 API 未实现）。
    gpui::div()
        .text_size(px(metrics::TEXT_XS))
        .font_family(t.sans.clone())
        .text_color(t.text_weak)
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::text::{has, rendered_texts};
    use gpui_kit::TestAppContext;
    use gpui_kit::test::TestWindowExt;
    use std::sync::Arc;

    #[test]
    fn launcher_fields_are_trimmed_and_required() {
        assert_eq!(
            trimmed("  微信  ", " C:\\wx.exe "),
            Some(("微信".to_string(), "C:\\wx.exe".to_string()))
        );
        assert_eq!(trimmed("   ", "C:\\wx.exe"), None);
        assert_eq!(trimmed("微信", "  "), None);
    }

    fn launcher(id: i64, name: &str, path: &str) -> Launcher {
        Launcher {
            id,
            name: name.into(),
            path: path.into(),
        }
    }

    /// 原型 06:1590：字段为空点保存 → 弹错误提示且弹窗不关（toast 内容离屏不可渲染，视觉验证走 ui-test）。
    #[gpui_kit::test]
    fn startup_empty_save_keeps_dialog_open(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = Arc::new(Db::in_memory().unwrap());
        let (page, cx) = cx.add_window_view(|window, cx| StartupPage::new(db, window, cx));
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.launchers = LoadState::Ready(vec![launcher(1, "记事本", "C:\\notepad.exe")]);
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.click("startup-add", cx);
            window.render_frame(cx);
            window.click("launcher-save", cx);
            window.render_frame(cx);
        });
        cx.update(|_, cx| assert!(page.read(cx).dialog.is_some(), "空字段保存不应关闭弹窗"));
    }

    #[gpui_kit::test]
    fn startup_page_text_resources_and_states(cx: &mut TestAppContext) {
        // 离屏上下文不走 `application()`，需手动初始化 gpui 基础全局（焦点陷阱等）。
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = Arc::new(Db::in_memory().unwrap());
        let (page, cx) = cx.add_window_view(|window, cx| StartupPage::new(db, window, cx));

        // 就绪态：行注册、按钮标签来自文字资源；非编辑模式不显示编辑/删除（原型 `.edit-only`）。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.launchers = LoadState::Ready(vec![
                    launcher(1, "记事本", "C:\\notepad.exe"),
                    launcher(2, "微信", "C:\\wx.exe"),
                ]);
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let texts = rendered_texts(window);
            assert!(has(&texts, text::text(StartupText::AddLauncher)), "{texts:?}");
            assert!(has(&texts, text::text(StartupText::Launch)), "{texts:?}");
            assert!(!has(&texts, text::text(CommonText::Edit)));
            assert!(!has(&texts, text::text(CommonText::Delete)));
            assert!(window.try_find("launcher-row-0").is_some());
            assert!(window.try_find("launcher-row-1").is_some());
            assert!(window.try_find("launcher-launch-0").is_some());

            // 编辑模式开关 → 编辑/删除出现。
            window.click("startup-edit-toggle", cx);
            window.render_frame(cx);
            let texts = rendered_texts(window);
            assert!(has(&texts, text::text(CommonText::Edit)));
            assert!(has(&texts, text::text(CommonText::Delete)));
            assert!(window.try_find("launcher-launch-0").is_none());
        });
        cx.update(|_, cx| assert!(page.read(cx).edit_mode));

        // 添加弹窗：标签来自文字资源；输入框已注册。
        cx.update(|window, cx| {
            window.click("startup-add", cx);
            window.render_frame(cx);
        });
        cx.update(|window, _cx| {
            let texts = rendered_texts(window);
            assert!(has(&texts, text::text(CommonText::Save)), "{texts:?}");
            assert!(has(&texts, text::text(CommonText::Cancel)));
            assert!(has(&texts, text::text(StartupText::SelectFile)));
            assert!(window.try_find("launcher-name").is_some());
            assert!(window.try_find("launcher-path").is_some());
        });

        // 取消关闭弹窗。
        cx.update(|window, cx| window.click("launcher-cancel", cx));
        cx.update(|_, cx| assert!(page.read(cx).dialog.is_none()));

        // 删除确认弹窗：确认按钮标签来自共享条目。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.dialog = Some(DialogKind::Delete {
                    launcher: launcher(1, "记事本", "C:\\notepad.exe"),
                });
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let texts = rendered_texts(window);
            assert!(has(&texts, text::text(CommonText::ConfirmDelete)), "{texts:?}");
        });

        // 空态：行消失（`texts` 每帧重置，启动按钮不再出现）。
        cx.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.dialog = None;
                page.launchers = LoadState::Ready(vec![]);
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            // 文本注册表跨帧累积，只验证元素注册表：行已消失。
            assert!(window.try_find("launcher-row-0").is_none(), "空态下行仍存在");
            assert!(window.try_find("launcher-row-1").is_none());
            assert!(window.try_find("startup-edit-toggle").is_none());
            assert!(window.try_find("startup-add").is_some());
        });
    }
}
