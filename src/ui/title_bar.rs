use crate::ui::interaction::PressFeedbackExt;

use gpui_kit::TestSupportExt;
use gpui_kit::gpui::{
    self, App, ClickEvent, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, px,
};

use super::metrics::{GAP, ICON_MD, PAD, TEXT_MD, TITLEBAR_H};
use super::theme::AppTokens;
use crate::resource::icons::Icon;
use crate::resource::text::{self, ShellText};

/// 自绘 34px 标题栏：品牌 + 可拖动区 + 三枚窗口按钮（透明标题栏模式）。
/// `maximized` 决定放大按钮绘制「还原」还是「最大化」图标。
pub fn title_bar(t: &AppTokens, maximized: bool) -> gpui::Div {
    gpui::div()
        .flex()
        .items_center()
        .h(px(TITLEBAR_H))
        .w_full()
        .bg(t.chrome_bg)
        .border_b_1()
        .border_color(t.border)
        .child(
            gpui::div()
                .flex()
                .items_center()
                .gap(px(GAP))
                .h_full()
                .pl(px(PAD))
                .child(
                    gpui::img("app/icon_fkatool_small.png")
                        .w(px(20.))
                        .h(px(20.)),
                )
                .child(
                    gpui::div()
                        .text_size(px(TEXT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .font_family(t.sans.clone())
                        .text_color(t.text_secondary)
                        .child(text::text(ShellText::AppTitle)),
                ),
        )
        .child(
            gpui::div()
                .id("titlebar-drag")
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                    if cfg!(target_os = "linux") {
                        window.start_window_move();
                    }
                }),
        )
        .child(window_controls(t, maximized))
}

fn window_controls(t: &AppTokens, maximized: bool) -> gpui::Div {
    let control = |id: &'static str,
                   icon: gpui::AnyElement,
                   hover_bg: gpui::Hsla,
                   action: fn(&ClickEvent, &mut Window, &mut App)| {
        gpui::div()
            .id(id)
            .test_support()
            .group(id)
            .w(px(46.))
            .h(px(TITLEBAR_H))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .press_feedback(if id == "win-close" {
                t.danger_pressed
            } else {
                t.pressed
            })
            .on_click(action)
            .child(icon)
    };

    // svg 图标走 alpha-mask 着色：颜色取自身 text_color，group_hover 切到 hover 色。
    let fg = t.text;
    let icon = |group: &'static str, path: Icon, hover_fg: gpui::Hsla| {
        gpui::svg()
            .path(path.path())
            .size(px(ICON_MD))
            .text_color(t.text_weak)
            .group_hover(group, move |s| s.text_color(hover_fg))
            .into_any_element()
    };

    let max_icon = if maximized {
        gpui::div()
            .id("win-max-restore")
            .test_support()
            .child(icon("win-max", Icon::WinRestore, fg))
            .into_any_element()
    } else {
        icon("win-max", Icon::WinMaximize, fg)
    };

    gpui::div()
        .flex()
        .items_center()
        .h_full()
        .child(control(
            "win-min",
            icon("win-min", Icon::WinMinimize, fg),
            t.hover,
            |_, window, _| window.minimize_window(),
        ))
        .child(control("win-max", max_icon, t.hover, |_, window, _| {
            window.zoom_window()
        }))
        .child(control(
            "win-close",
            icon("win-close", Icon::WinClose, t.error),
            t.error_bg,
            |_, window, _| window.remove_window(),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::gpui::{Context, Render};
    use gpui_kit::test::{TestQueryExt, TestWindowExt};
    use gpui_kit::{AppContext, TestAppContext};

    struct Probe(bool);
    impl Render for Probe {
        fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = crate::ui::theme::app(cx);
            title_bar(&t, self.0)
        }
    }

    /// 放大按钮图标随窗口最大化状态切换：还原态才存在双框结构容器。
    #[gpui_kit::test]
    fn max_button_icon_follows_window_state(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        for maximized in [false, true] {
            let (_view, cx) = cx.add_window_view(|_, _| Probe(maximized));
            cx.update(|window, cx| {
                window.render_frame(cx);
                assert!(window.try_find("win-max").is_some(), "缺少 win-max 按钮");
                assert_eq!(
                    window.try_find("win-max-restore").is_some(),
                    maximized,
                    "放大按钮图标未随 maximized={maximized} 切换"
                );
            });
        }
    }

    struct HoverProbe;
    impl Render for HoverProbe {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            gpui::div()
                .id("hb")
                .test_support()
                .group("hb")
                .w(px(46.))
                .h(px(34.))
                .child(
                    gpui::div()
                        .id("hb-icon")
                        .test_support()
                        .w(px(10.))
                        .h(px(10.))
                        .group_hover("hb", |s| s.w(px(20.))),
                )
        }
    }

    struct CountProbe {
        renders: std::cell::Cell<usize>,
    }
    impl Render for CountProbe {
        fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let t = crate::ui::theme::app(cx);
            title_bar(&t, false)
        }
    }

    /// 实验：真实标题栏结构里，鼠标悬停 win-min 应触发按钮 hover 命中（表现为视图重绘）。
    #[gpui_kit::test]
    fn hovering_real_win_min_button_triggers_repaint(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (view, cx) = cx.add_window_view(|_, _| CountProbe {
            renders: Default::default(),
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            let before = view.read(cx).renders.get();
            window.hover("win-min", cx);
            window.render_frame(cx);
            let after = view.read(cx).renders.get();
            assert!(after > before, "悬停 win-min 未触发重绘：hover 命中失效");
        });
    }

    /// 实验：父按钮 group_hover 是否能传导到子元素（用尺寸变化做可观测断言）。
    #[gpui_kit::test]
    fn group_hover_reaches_child_of_button(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_v, cx) = cx.add_window_view(|_, _| HoverProbe);
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("hb-icon").bounds().size.width, px(10.));
            window.hover("hb", cx);
            window.render_frame(cx);
            assert_eq!(
                window.find("hb-icon").bounds().size.width,
                px(20.),
                "group_hover 未传导到子元素"
            );
        });
    }

    struct GlyphVsBorderProbe;
    impl Render for GlyphVsBorderProbe {
        fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            gpui::div()
                .flex()
                .child(
                    // 复刻 glyph 子：含文字子节点的 div，group_hover 改宽度。
                    gpui::div()
                        .id("g-text")
                        .test_support()
                        .group("g-text")
                        .w(px(46.))
                        .h(px(34.))
                        .child(
                            gpui::div()
                                .id("g-text-icon")
                                .test_support()
                                .w(px(10.))
                                .group_hover("g-text", |s| s.w(px(20.)))
                                .child("—"),
                        ),
                )
                .child(
                    // 复刻 max 子：纯边框 div，group_hover 改宽度。
                    gpui::div()
                        .id("g-border")
                        .test_support()
                        .group("g-border")
                        .w(px(46.))
                        .h(px(34.))
                        .child(
                            gpui::div()
                                .id("g-border-icon")
                                .test_support()
                                .w(px(10.))
                                .group_hover("g-border", |s| s.w(px(20.)))
                                .border_1(),
                        ),
                )
        }
    }

    /// 实验：group_hover 改 text_color 后，绘制期子节点继承到的文字颜色是否变化
    /// （glyph 字形变色走的就是这条继承链，与宽度/边框细化是不同路径）。
    #[gpui_kit::test]
    fn group_hover_text_color_reaches_paint(cx: &mut TestAppContext) {
        use std::cell::Cell;
        struct ColorProbe {
            paints: std::rc::Rc<Cell<Vec<gpui::Hsla>>>,
        }
        impl Render for ColorProbe {
            fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
                let paints = self.paints.clone();
                gpui::div().flex().child(
                    gpui::div()
                        .id("gc")
                        .test_support()
                        .group("gc")
                        .w(px(46.))
                        .h(px(34.))
                        .text_color(gpui::black())
                        .group_hover("gc", |s| s.text_color(gpui::red()))
                        .child(gpui::canvas(
                            move |_, window, _| {
                                let mut prev = paints.take();
                                prev.push(window.text_style().color);
                                paints.set(prev);
                            },
                            |_, _, _, _| {},
                        )),
                )
            }
        }
        cx.update(crate::ui::init);
        let (view, cx) = cx.add_window_view(|_, _| ColorProbe {
            paints: std::rc::Rc::new(Cell::new(Vec::new())),
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.hover("gc", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            let paints = view.read(cx).paints.take();
            println!("paints={paints:?}");
            assert_eq!(
                paints.first(),
                Some(&gpui::black()),
                "常态文字色未按基础样式绘制"
            );
            assert_eq!(
                paints.last(),
                Some(&gpui::red()),
                "group_hover 的 text_color 未传导到绘制期"
            );
        });
    }

    /// 实验：文字子与边框子在 group_hover 传导上是否有差异（宽度变化做断言）。
    #[gpui_kit::test]
    fn group_hover_text_child_vs_border_child(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_v, cx) = cx.add_window_view(|_, _| GlyphVsBorderProbe);
        cx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("g-text-icon").bounds().size.width, px(10.));
            assert_eq!(window.find("g-border-icon").bounds().size.width, px(10.));
            window.hover("g-text", cx);
            window.render_frame(cx);
            let text_w = window.find("g-text-icon").bounds().size.width;
            window.hover("g-border", cx);
            window.render_frame(cx);
            let border_w = window.find("g-border-icon").bounds().size.width;
            println!("text_w={text_w:?} border_w={border_w:?}");
            assert_eq!(text_w, px(20.), "文字子元素 group_hover 未生效");
            assert_eq!(border_w, px(20.), "边框子元素 group_hover 未生效");
        });
    }
}
