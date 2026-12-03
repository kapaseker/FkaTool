use gpui_kit::base::TestTextExt;
use gpui_kit::TestSupportExt;
use gpui_kit::gpui::{
    self, Context, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window, px,
};

use crate::resource::icons::Icon;
use crate::resource::text::{self, SettingsText, ShellText};
use crate::ui::{button, metrics, panel, theme};

/// 设置页：「关于软件」与「实验性」两栏，均平铺面板（无左右结构）。
/// 名称/版本为静态信息，无 backend、无异步加载。
#[derive(Default)]
pub struct SettingsPage;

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
                |_, _, cx| {
                    // 先拉起新实例再退出当前进程；无单实例锁，重叠瞬间无冲突。
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe).spawn();
                    }
                    cx.quit();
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
            .child(panel::panel(&t).child(head).child(body).id("settings-about").test_support())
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
    use gpui_kit::gpui::{Bounds, WindowBounds, WindowOptions, point, size};
    use gpui_kit::test::TestWindowExt;

    /// 关于面板渲染出名称/描述/版本三行，版本号取自 Cargo.toml；
    /// 实验性面板含「重启应用」按钮。
    #[gpui_kit::test]
    fn about_panel_renders_cargo_info(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(
                WindowOptions {
                    show: false,
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(1000.), px(800.)),
                    })),
                    ..Default::default()
                },
                cx,
                |_window, cx| cx.new(|_| SettingsPage),
            )
            .unwrap()
        });
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("settings-about").is_some());
            assert!(window.try_find("settings-restart").is_some());
            let texts = crate::resource::text::rendered_texts(window);
            assert!(crate::resource::text::has(&texts, "FkaTool"));
            assert!(crate::resource::text::has(&texts, env!("CARGO_PKG_VERSION")));
            assert!(crate::resource::text::has(&texts, env!("CARGO_PKG_DESCRIPTION")));
            assert!(crate::resource::text::has(&texts, "重启应用"));
        })
        .unwrap();
    }
}
