use gpui_kit::TestSupportExt;
use gpui_kit::base::TestTextExt;
use gpui_kit::gpui::{
    self, Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    WindowAppearance, px,
};

use crate::resource::icons::Icon;
use crate::resource::text::{self, SettingsText, ShellText};
use crate::ui::{button, metrics, panel, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Light,
    Dark,
    System,
}

impl Mode {
    fn dark(self, appearance: WindowAppearance) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        }
    }
}

pub struct SettingsPage {
    mode: Mode,
    save: Box<dyn Fn(&str) -> bool>,
}

impl SettingsPage {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn native(
        db: std::sync::Arc<crate::db::Db>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let saved = db.get_setting("theme").unwrap_or_else(|err| {
            log::warn!("读取主题设置失败: {err}");
            None
        });
        Self::new(
            saved.as_deref(),
            move |mode| db.set_setting("theme", mode).is_ok(),
            window,
            cx,
        )
    }

    pub fn new(
        saved: Option<&str>,
        save: impl Fn(&str) -> bool + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mode = match saved {
            Some("light") => Mode::Light,
            Some("system") => Mode::System,
            _ => Mode::Dark,
        };
        theme::set_dark(cx, mode.dark(window.appearance()));
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.mode == Mode::System {
                theme::set_dark(cx, this.mode.dark(window.appearance()));
            }
        })
        .detach();
        Self {
            mode,
            save: Box::new(save),
        }
    }

    fn appearance_panel(&self, t: &theme::AppTokens, cx: &Context<Self>) -> gpui::Div {
        use SettingsText::*;
        let header = gpui::div()
            .flex()
            .items_center()
            .gap(px(metrics::GAP_SM))
            .child(button::svg_icon(Icon::Setting, metrics::ICON_LG, t.primary))
            .child(panel::title(text::text(Appearance), t));
        let mut options = gpui::div()
            .flex()
            .p(px(2.))
            .rounded(px(metrics::RADIUS))
            .border_1()
            .border_color(t.control_border)
            .bg(t.control_bg);
        for (mode, key, label) in [
            (Mode::Light, "light", Light),
            (Mode::Dark, "dark", Dark),
            (Mode::System, "system", System),
        ] {
            let click = cx.listener(move |this, _, window, cx| {
                this.mode = mode;
                theme::set_dark(cx, mode.dark(window.appearance()));
                if !(this.save)(key) {
                    crate::ui::toast::error(window, cx, text::text(SaveFailed));
                }
            });
            let choice = if self.mode == mode {
                button::primary(key, text::text(label), t, click)
            } else {
                button::secondary(key, text::text(label), t, click).border_0()
            };
            options = options.child(
                choice
                    .h(px(metrics::CONTROL_H_SM))
                    .rounded(px(metrics::RADIUS_SM)),
            );
        }
        let active = if cx.global::<gpui_kit::base::Theme>().appearance
            == gpui_kit::base::ThemeAppearance::Dark
        {
            Dark
        } else {
            Light
        };
        let current = text::format(Current, &[("theme", text::text(active))]);
        panel::panel(t)
            .child(panel::head(t, header, gpui::div()))
            .child(
                gpui::div()
                    .flex()
                    .items_center()
                    .gap(px(metrics::PAD))
                    .px(px(metrics::PAD))
                    .py(px(metrics::GAP_LG))
                    .text_size(px(metrics::TEXT_MD))
                    .text_color(t.text_secondary)
                    .child(text::text(Theme))
                    .child(options)
                    .child(current.clone().test_text(current)),
            )
    }
}

impl Render for SettingsPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme::app(cx);
        let head = panel::head(
            &t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(metrics::GAP_SM))
                .child(button::svg_icon(Icon::Info, metrics::ICON_LG, t.primary))
                .child(panel::title(text::text(SettingsText::AboutTitle), &t)),
            gpui::div(),
        );
        let body = gpui::div()
            .flex()
            .flex_col()
            .child(panel::kv(
                text::text(SettingsText::AboutName),
                text::text(ShellText::AppTitle).test_text(text::text(ShellText::AppTitle)),
                &t,
                false,
            ))
            .child(panel::kv(
                text::text(SettingsText::AboutDesc),
                env!("CARGO_PKG_DESCRIPTION").test_text(env!("CARGO_PKG_DESCRIPTION")),
                &t,
                false,
            ))
            .child(panel::kv(
                text::text(SettingsText::AboutVersion),
                env!("CARGO_PKG_VERSION").test_text(env!("CARGO_PKG_VERSION")),
                &t,
                true,
            ))
            .child(panel::kv(
                text::text(SettingsText::AboutFont),
                text::text(SettingsText::AboutFontNotice)
                    .test_text(text::text(SettingsText::AboutFontNotice)),
                &t,
                false,
            ));
        let exp_head = panel::head(
            &t,
            gpui::div()
                .flex()
                .items_center()
                .gap(px(metrics::GAP_SM))
                .child(button::svg_icon(Icon::Flask, metrics::ICON_LG, t.primary))
                .child(panel::title(
                    text::text(SettingsText::ExperimentalTitle),
                    &t,
                )),
            gpui::div(),
        );
        let exp_body = gpui::div()
            .flex()
            .items_center()
            .px(px(metrics::PAD))
            .py(px(metrics::GAP_LG))
            .child(button::secondary(
                "settings-restart",
                text::text(SettingsText::RestartApp),
                &t,
                |_, _, _cx| {
                    #[cfg(target_arch = "wasm32")]
                    crate::browser::restart();
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        // 先拉起新实例再退出当前进程；无单实例锁，重叠瞬间无冲突。
                        if let Ok(exe) = std::env::current_exe() {
                            let _ = std::process::Command::new(exe).spawn();
                        }
                        _cx.quit();
                    }
                },
            ));
        gpui::div()
            .flex()
            .flex_col()
            .size_full()
            .pt(px(metrics::PAGE_PT))
            .px(px(metrics::PAGE_PX))
            .pb(px(metrics::PAGE_PX))
            .gap(px(metrics::GAP))
            .child(self.appearance_panel(&t, cx))
            .child(
                panel::panel(&t)
                    .child(head)
                    .child(body)
                    .id("settings-about")
                    .test_support(),
            )
            .child(
                panel::panel(&t)
                    .child(exp_head)
                    .child(exp_body)
                    .id("settings-experimental")
                    .test_support(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::AppContext;
    use gpui_kit::gpui::size;
    use gpui_kit::test::TestWindowExt;

    /// 关于面板渲染出名称/描述/版本/字体四行，版本号取自 Cargo.toml，注明内嵌 MiSans 字体；
    /// 实验性面板含「重启应用」按钮。
    #[gpui_kit::test]
    fn about_panel_renders_cargo_info(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = std::sync::Arc::new(crate::db::Db::in_memory().unwrap());
        let (window, _) = crate::test_window::open_test_window(
            cx,
            Some(size(px(1000.), px(800.))),
            |window, cx| cx.new(|cx| SettingsPage::native(db.clone(), window, cx)),
        );
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("settings-about").is_some());
            assert!(window.try_find("settings-restart").is_some());
            let texts = crate::resource::text::rendered_texts(window);
            assert!(crate::resource::text::has(&texts, "FkaTool"));
            assert!(crate::resource::text::has(
                &texts,
                env!("CARGO_PKG_VERSION")
            ));
            assert!(crate::resource::text::has(
                &texts,
                env!("CARGO_PKG_DESCRIPTION")
            ));
            assert!(crate::resource::text::has(
                &texts,
                "本软件使用 MiSans 字体，字体版权归小米所有。"
            ));
            assert!(crate::resource::text::has(&texts, "重启应用"));
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn theme_switches_and_restores_system_preference(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let db = std::sync::Arc::new(crate::db::Db::in_memory().unwrap());
        let open = |cx: &mut gpui_kit::TestAppContext| {
            crate::test_window::open_test_window(cx, None, |window, cx| {
                cx.new(|cx| SettingsPage::native(db.clone(), window, cx))
            })
        };
        let (window, _) = open(cx);
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let texts = crate::resource::text::rendered_texts(window);
            assert!(crate::resource::text::has(&texts, "当前主题：深色"));
            for (key, expected) in [
                ("light", "当前主题：浅色"),
                ("dark", "当前主题：深色"),
                ("system", "当前主题：浅色"),
            ] {
                window.click(key, cx);
                assert_eq!(db.get_setting("theme").unwrap().as_deref(), Some(key));
                window.render_frame(cx);
                assert!(crate::resource::text::has(
                    &crate::resource::text::rendered_texts(window),
                    expected
                ));
            }
        })
        .unwrap();

        cx.update(|cx| theme::init(cx));
        let (restored, page) = open(cx);
        cx.update(|cx| assert!(page.read(cx).mode == Mode::System));
        cx.update_window(restored, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(crate::resource::text::has(
                &crate::resource::text::rendered_texts(window),
                "当前主题：浅色"
            ));
        })
        .unwrap();
    }
}
