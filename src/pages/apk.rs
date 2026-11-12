use std::path::Path;

use gpui_kit::AppContext;
use gpui_kit::TestSupportExt;
use gpui_kit::gpui::{
    self, AnyElement, ClickEvent, Context, Div, ElementId, InteractiveElement, IntoElement,
    ParentElement, Render, StatefulInteractiveElement, Styled, Task, Window, px,
};

use crate::platform;
use crate::resource::icons::Icon;
use crate::resource::strings;
use crate::ui::state::LoadState;
use crate::ui::{button, panel, table, theme, toast};

/// APK 页：选择 APK + 签名信息（SHA1 / SHA256）。
#[derive(Default)]
pub struct ApkPage {
    apk_path: Option<String>,
    signature: LoadState<(String, String)>,
    generation: u64,
    task: Option<Task<()>>,
}

impl ApkPage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn on_activate(&mut self, cx: &mut Context<Self>) {
        log::info!("apk: activate");
        cx.notify();
    }

    pub fn on_deactivate(&mut self) {
        log::info!("apk: deactivate");
        self.task = None;
    }

    /// ui-test 专用：跳过系统文件对话框直接读取指定路径。
    #[cfg(feature = "ui-test")]
    pub fn open_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.apk_path = Some(path.clone());
        self.read_signature(path, cx);
    }

    fn pick_file(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let picked = cx
                .background_spawn(async {
                    rfd::FileDialog::new()
                        .set_title(strings::SELECT_APK_FILE)
                        .add_filter(strings::FILE_FILTER_APK, &["apk"])
                        .pick_file()
                        .map(|path| path.to_string_lossy().to_string())
                })
                .await;
            let Some(path) = picked else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.apk_path = Some(path.clone());
                this.read_signature(path, cx);
            });
        })
        .detach();
    }

    fn read_signature(&mut self, path: String, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.signature = LoadState::Loading;
        cx.notify();

        self.task = Some(cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    platform::get_apk_signature(Path::new(&path)).map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.signature = match result {
                    Ok(signature) => LoadState::Ready(signature),
                    Err(error) => LoadState::Failed(error),
                };
                cx.notify();
            });
        }));
    }

    fn retry(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.apk_path.clone() else {
            return;
        };
        self.read_signature(path, cx);
    }

    // ---- 渲染 ----

    fn picker_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Div {
        let head = panel::head(
            t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(panel::title(strings::SELECT_APK_FILE, t))
                .child(panel::meta(strings::APK_FILTER_HINT, t)),
            gpui::div(),
        );

        let has_path = self.apk_path.is_some();
        let path_text = self
            .apk_path
            .clone()
            .unwrap_or_else(|| strings::APK_FILE_PLACEHOLDER.to_string());

        let body = gpui::div().p(px(14.)).child(
            gpui::div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    gpui::div()
                        .id("apk-path")
                        .flex_1()
                        .min_w(px(0.))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .px(px(8.))
                        .rounded(px(4.))
                        .border_1()
                        .border_color(t.input_border)
                        .bg(t.input_bg)
                        .overflow_hidden()
                        .text_size(px(11.))
                        .font_family(t.mono.clone())
                        .text_color(if has_path {
                            t.text_secondary
                        } else {
                            t.text_placeholder
                        })
                        .text_ellipsis()
                        .child(path_text),
                )
                .child(probe(
                    "apk-pick",
                    button::secondary(
                        "apk-pick-button",
                        strings::SELECT_APK_FILE,
                        t,
                        cx.listener(|this, _: &ClickEvent, _window, cx| this.pick_file(cx)),
                    )
                    .child(button::svg_icon(
                        Icon::Folder,
                        12.,
                        t.text_secondary,
                    )),
                )),
        );

        panel::panel(t).child(head).child(body)
    }

    fn signature_panel(&self, t: &theme::AppTokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.signature {
            LoadState::Idle => None,
            LoadState::Loading => Some(
                panel::panel(t)
                    .child(panel::head(
                        t,
                        panel::title(strings::APK_SIGNATURE_TITLE, t),
                        panel::meta(strings::TOOL_APKSIGNER, t),
                    ))
                    .child(
                        gpui::div()
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .p(px(14.))
                            .child(
                                gpui::div()
                                    .text_size(px(11.))
                                    .font_family(t.mono.clone())
                                    .text_color(t.text_weak)
                                    .child(strings::READING_SIGNATURE),
                            )
                            .child(table::skeleton(t, &[0.62, 0.9, 0.84])),
                    )
                    .into_any_element(),
            ),
            LoadState::Failed(error) => {
                let retry = cx.listener(|this, _: &ClickEvent, _window, cx| this.retry(cx));
                Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            panel::title(strings::APK_SIGNATURE_TITLE, t),
                            panel::meta(strings::TOOL_APKSIGNER, t),
                        ))
                        .child(
                            gpui::div()
                                .p(px(14.))
                                .child(table::error(t, error.clone(), retry)),
                        )
                        .into_any_element(),
                )
            }
            LoadState::Ready((sha1, sha256)) => {
                let path = self.apk_path.clone().unwrap_or_default();
                let meta = file_name(&path);

                let copy = |id: &'static str,
                            value: String,
                            t: &theme::AppTokens,
                            cx: &mut Context<Self>| {
                    let listener = cx.listener(move |_this, _: &ClickEvent, window, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value.clone()));
                        toast::success(window, cx, strings::COPIED);
                    });
                    button::icon_small(ElementId::from(id), Icon::Copy, t.text_weak, t, listener)
                };

                let rows = gpui::div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(14.))
                    .child(signature_row(
                        strings::APK_PATH_LABEL,
                        path.clone(),
                        t,
                        copy("apk-copy-path", path, t, cx).into_any_element(),
                    ))
                    .child(signature_row(
                        strings::SHA1_LABEL,
                        sha1.clone(),
                        t,
                        copy("apk-copy-sha1", sha1.clone(), t, cx).into_any_element(),
                    ))
                    .child(signature_row(
                        strings::SHA256_LABEL,
                        sha256.clone(),
                        t,
                        copy("apk-copy-sha256", sha256.clone(), t, cx).into_any_element(),
                    ));

                Some(
                    panel::panel(t)
                        .child(panel::head(
                            t,
                            panel::title(strings::APK_SIGNATURE_TITLE, t),
                            panel::meta(meta, t),
                        ))
                        .child(rows)
                        .into_any_element(),
                )
            }
        }
    }
}

impl Render for ApkPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);

        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(14.))
            .px(px(18.))
            .pb(px(18.))
            .child(
                gpui::div()
                    .id("apk-scroll")
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .flex_1()
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .child(self.picker_panel(&t, cx))
                    .children(self.signature_panel(&t, cx)),
            )
    }
}

fn signature_row(
    label: &'static str,
    value: String,
    t: &theme::AppTokens,
    action: AnyElement,
) -> Div {
    gpui::div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            gpui::div()
                .w(px(84.))
                .flex_shrink_0()
                .text_size(px(10.))
                .font_family(t.mono.clone())
                .text_color(t.text_faint)
                .child(label),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w(px(0.))
                .overflow_hidden()
                .text_size(px(11.))
                .font_family(t.mono.clone())
                .text_color(t.text_secondary)
                .text_ellipsis()
                .child(value),
        )
        .child(action)
}

/// 路径末段，用作签名面板头说明；无分隔符时原样返回。
fn file_name(path: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn file_name_from_windows_and_posix_paths() {
        assert_eq!(file_name("E:\\FkaSamples\\demo.apk"), "demo.apk");
        assert_eq!(file_name("E:/FkaSamples/demo.apk"), "demo.apk");
        assert_eq!(file_name("demo.apk"), "demo.apk");
    }
}
