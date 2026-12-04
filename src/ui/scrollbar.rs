//! 公共自绘滚动条：`[箭头][轨道+滑块][箭头]`，横竖两向同一实现。
//! 横竖条带默认可见厚度 6px，悬停/拖拽时在 150ms 内扩展至 10px。
//! 固定预留 10px，端头箭头点击区域 10px 见方，
//! 轨道色 `t.hover`、滑块 4px 圆角且两端各留 1px、最短 24px、箭头步进 40px。
//!
//! 与 `track_scroll` 的 `ScrollHandle` 联动：滑块位置由 `offset / max_offset` 驱动，
//! 拖拽仅在鼠标按下时触发——move/up 走窗口级 Capture 监听（等价原型 thumb 的
//! setPointerCapture），条带外拖拽不丢事件、条带外松手不漏拖拽态。

use crate::ui::interaction::PressFeedbackExt;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::motion::{Easing, Transition, transition};

use gpui_kit::TestSupportExt;
use gpui_kit::gpui::prelude::FluentBuilder;
use gpui_kit::gpui::{
    self, AnyElement, App, ClickEvent, CursorStyle, DispatchPhase, Entity, Hsla,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, ScrollHandle, StatefulInteractiveElement, Styled, Window,
    point, px, rgb,
};

use crate::resource::icons::Icon;
use crate::ui::theme::AppTokens;

/// 预留最大厚度，避免悬停时内容重新排版。
pub const STRIP: Pixels = px(10.);
const IDLE_THICKNESS: f32 = 6.;
const ARROW: Pixels = px(10.);
const INSET: Pixels = px(1.);
const STEP: Pixels = px(40.);
const THUMB_MIN: f32 = 24.;
/// 条带与滚动内容之间的间隙（原型 `.hscroll` 与内容端的间距）。
const GAP: Pixels = px(4.);

/// 滚动条方向。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// 滚动条各部件的 ElementId，ui-test 与离屏断言按此定位，接入方必须给出稳定值。
pub struct ScrollbarIds {
    pub bar: &'static str,
    pub track: &'static str,
    pub thumb: &'static str,
    /// 始端箭头：横向为左端、竖向为上端。
    pub start: &'static str,
    /// 末端箭头：横向为右端、竖向为下端。
    pub end: &'static str,
}

/// 滑块拖拽态：`Some(抓取点在滑块内的轴向偏移，窗口像素)`。
/// 由宿主实体与控件的事件闭包共享。
pub type DragState = Rc<Cell<Option<f32>>>;

/// 普通纵向滚动容器的滚动状态，复用公共条带并跟随布局更新显隐。
#[derive(Default)]
pub struct VerticalScroll {
    pub handle: ScrollHandle,
    drag: DragState,
    overflow: Rc<Cell<bool>>,
}

impl VerticalScroll {
    pub fn render<T: 'static>(
        &self,
        ids: ScrollbarIds,
        viewport: gpui::Stateful<gpui::Div>,
        t: &AppTokens,
        cx: &mut gpui::Context<T>,
    ) -> gpui::Div {
        let weak = cx.entity().downgrade();
        let notify: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
            let _ = weak.update(cx, |_, cx| cx.notify());
        });
        let scroll = self.handle.clone();
        let overflow = self.overflow.clone();
        let notify_layout = notify.clone();
        gpui::div()
            .flex()
            .flex_1()
            .min_h(px(0.))
            .min_w(px(0.))
            .on_children_prepainted(move |_, _, cx| {
                let next = scroll.max_offset().y > px(0.5);
                if overflow.replace(next) != next {
                    notify_layout(cx);
                }
            })
            .child(
                viewport
                    .flex_1()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .overflow_y_scroll()
                    .track_scroll(&self.handle)
                    .test_support(),
            )
            .children(self.overflow.get().then(|| {
                scrollbar(
                    ids,
                    Axis::Vertical,
                    &self.handle,
                    self.drag.clone(),
                    notify,
                    t,
                )
            }))
    }
}

/// 构建与 `scroll` 联动的自绘滚动条。
/// `notify` 在拖拽起止时触发宿主实体重绘；箭头步进直接走 `ScrollHandle`，
/// 其读取会注册响应式依赖，布局完成后自动补出/收起条带。
pub fn scrollbar(
    ids: ScrollbarIds,
    axis: Axis,
    scroll: &ScrollHandle,
    drag: DragState,
    notify: Rc<dyn Fn(&mut App)>,
    t: &AppTokens,
) -> AnyElement {
    Scrollbar {
        ids,
        axis,
        scroll: scroll.clone(),
        drag,
        notify,
        tokens: t.clone(),
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct Scrollbar {
    ids: ScrollbarIds,
    axis: Axis,
    scroll: ScrollHandle,
    drag: DragState,
    notify: Rc<dyn Fn(&mut App)>,
    tokens: AppTokens,
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = window.use_keyed_state(
            (gpui::ElementId::from(self.ids.bar), "hovered"),
            cx,
            |_, _| false,
        );
        let expanded = *hovered.read(cx) || self.drag.get().is_some();
        let thickness = transition(
            (self.ids.bar, "thickness"),
            if expanded {
                f32::from(STRIP)
            } else {
                IDLE_THICKNESS
            },
            Transition::new(Duration::from_millis(super::metrics::ANIM_MS)).easing(Easing::Ease),
            window,
            cx,
        );
        render_scrollbar(
            self.ids,
            self.axis,
            &self.scroll,
            self.drag,
            self.notify,
            &self.tokens,
            thickness,
            hovered,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn render_scrollbar(
    ids: ScrollbarIds,
    axis: Axis,
    scroll: &ScrollHandle,
    drag: DragState,
    notify: Rc<dyn Fn(&mut App)>,
    t: &AppTokens,
    thickness: f32,
    hovered: Entity<bool>,
) -> AnyElement {
    let inset = px((f32::from(STRIP) - thickness) / 2.);
    // 转成拥有值：事件闭包要求 `'static`，不能捕获借用。
    let scroll = scroll.clone();
    let (_track_start, _track_len, thumb_len, thumb_pos) = geom(&scroll, axis);
    let (offset, scrollable) = offsets(&scroll, axis);
    let at_start = offset >= 0.0;
    let at_end = offset <= -scrollable;

    let on_start = {
        let scroll = scroll.clone();
        let notify = notify.clone();
        move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
            step(&scroll, axis, f32::from(STEP));
            notify(cx);
        }
    };
    let on_end = {
        let scroll = scroll.clone();
        let notify = notify.clone();
        move |_: &ClickEvent, _w: &mut Window, cx: &mut App| {
            step(&scroll, axis, -f32::from(STEP));
            notify(cx);
        }
    };
    let on_thumb_down = {
        let scroll = scroll.clone();
        let drag = drag.clone();
        let notify = notify.clone();
        move |e: &MouseDownEvent, _w: &mut Window, cx: &mut App| {
            let (track_start, _track_len, thumb_len, pos) = geom(&scroll, axis);
            let pointer = match axis {
                Axis::Horizontal => f32::from(e.position.x),
                Axis::Vertical => f32::from(e.position.y),
            };
            drag.set(Some((pointer - track_start - pos).clamp(0.0, thumb_len)));
            notify(cx);
        }
    };
    // 拖拽中的 move/up 走窗口级监听：div 的 on_mouse_move/on_mouse_up 只在
    // is_hovered（即条带内）时分发——拖出条带丢事件=卡顿，条带外松手拖拽态
    // 泄漏=hover 即拖。on_mouse_event 只能在 paint 阶段调用，借 0 尺寸 canvas
    // 挂进去；未拖拽时闭包内短路，代价可忽略。
    let drag_listeners = gpui::canvas(
        |_, _, _| (),
        move |_, _, window, _cx| {
            let (scroll_move, drag_move, notify_move) =
                (scroll.clone(), drag.clone(), notify.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _w, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let Some(grab) = drag_move.get() else { return };
                let (track_start, track_len, thumb_len, _pos) = geom(&scroll_move, axis);
                let travel = (track_len - thumb_len).max(0.0);
                let pointer = match axis {
                    Axis::Horizontal => f32::from(e.position.x),
                    Axis::Vertical => f32::from(e.position.y),
                };
                let new_pos = (pointer - track_start - grab).clamp(0.0, travel);
                let progress = if travel > 0.0 { new_pos / travel } else { 0.0 };
                let (_offset, scrollable) = offsets(&scroll_move, axis);
                let off = px(-(progress * scrollable));
                let cur = scroll_move.offset();
                scroll_move.set_offset(match axis {
                    Axis::Horizontal => point(off, cur.y),
                    Axis::Vertical => point(cur.x, off),
                });
                notify_move(cx);
            });
            let (drag_up, notify_up) = (drag.clone(), notify.clone());
            window.on_mouse_event(move |e: &MouseUpEvent, phase, _w, cx| {
                if phase != DispatchPhase::Capture || e.button != MouseButton::Left {
                    return;
                }
                if drag_up.take().is_some() {
                    notify_up(cx);
                }
            });
        },
    );

    let track = gpui::div()
        .id(ids.track)
        .flex_1()
        .relative()
        .when(axis == Axis::Horizontal, |d| d.h(STRIP))
        .when(axis == Axis::Vertical, |d| d.w(STRIP))
        .child(
            gpui::div()
                .id((gpui::ElementId::from(ids.track), "visual"))
                .absolute()
                .when(axis == Axis::Horizontal, |d| {
                    d.left_0().right_0().top(inset).h(px(thickness))
                })
                .when(axis == Axis::Vertical, |d| {
                    d.top_0().bottom_0().left(inset).w(px(thickness))
                })
                .bg(t.hover)
                .test_support(),
        )
        .child(
            gpui::div()
                .id(ids.thumb)
                .absolute()
                .when(axis == Axis::Horizontal, |d| {
                    d.top(inset + INSET)
                        .bottom(inset + INSET)
                        .left(px(thumb_pos))
                        .w(px(thumb_len))
                })
                .when(axis == Axis::Vertical, |d| {
                    d.left(inset + INSET)
                        .right(inset + INSET)
                        .top(px(thumb_pos))
                        .h(px(thumb_len))
                })
                .rounded(px(4.))
                .bg(Hsla::from(rgb(0x39434d)))
                .hover(|s| s.bg(Hsla::from(rgb(0x4d5966))))
                .cursor(CursorStyle::PointingHand)
                .press_feedback(t.pressed)
                .on_mouse_down(MouseButton::Left, on_thumb_down)
                .test_support(),
        );

    let (icon_start, icon_end) = match axis {
        Axis::Horizontal => (Icon::CaretLeft, Icon::CaretRight),
        Axis::Vertical => (Icon::CaretUp, Icon::CaretDown),
    };
    // 横向条绝对钉在滚动容器底部、不随内容滚动；竖向条作为弹性兄弟列钉在内容右侧。
    let bar = match axis {
        Axis::Horizontal => gpui::div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(STRIP)
            .flex()
            .items_center(),
        Axis::Vertical => gpui::div().flex_none().w(STRIP).ml(GAP).flex().flex_col(),
    };
    bar.id(ids.bar)
        .on_hover(move |entered, _, cx| {
            hovered.update(cx, |value, cx| {
                *value = *entered;
                cx.notify();
            });
        })
        .child(scroll_arrow(
            ids.start, icon_start, at_start, on_start, t, thickness,
        ))
        .child(track)
        .child(scroll_arrow(
            ids.end, icon_end, at_end, on_end, t, thickness,
        ))
        .child(drag_listeners)
        .test_support()
        .into_any_element()
}

/// 滚动条几何（窗口像素）：(轨道始沿, 轨道长, 滑块长, 滑块相对轨道始沿偏移)。
fn geom(scroll: &ScrollHandle, axis: Axis) -> (f32, f32, f32, f32) {
    let b = scroll.bounds();
    let (viewport, origin, scrollable, offset) = match axis {
        Axis::Horizontal => (
            f32::from(b.size.width),
            f32::from(b.origin.x),
            f32::from(scroll.max_offset().x),
            f32::from(scroll.offset().x),
        ),
        Axis::Vertical => (
            f32::from(b.size.height),
            f32::from(b.origin.y),
            f32::from(scroll.max_offset().y),
            f32::from(scroll.offset().y),
        ),
    };
    let (track, thumb, pos) = thumb_geom(viewport, scrollable, offset, f32::from(ARROW));
    (origin + f32::from(ARROW), track, thumb, pos)
}

/// (当前偏移, 可滚动距离)：`max_offset` 是非负的可滚动距离（gpui-fast 语义），
/// `offset` 沿轴向为负表示已滚动。
fn offsets(scroll: &ScrollHandle, axis: Axis) -> (f32, f32) {
    match axis {
        Axis::Horizontal => (
            f32::from(scroll.offset().x),
            f32::from(scroll.max_offset().x),
        ),
        Axis::Vertical => (
            f32::from(scroll.offset().y),
            f32::from(scroll.max_offset().y),
        ),
    }
}

/// 箭头步进：沿轴向移动 `delta`（正向回始端、负向往末端），钳到 [-可滚动, 0]，
/// 另一轴保持原值。
fn step(scroll: &ScrollHandle, axis: Axis, delta: f32) {
    let cur = scroll.offset();
    match axis {
        Axis::Horizontal => {
            let nx = (f32::from(cur.x) + delta).clamp(-f32::from(scroll.max_offset().x), 0.0);
            scroll.set_offset(point(px(nx), cur.y));
        }
        Axis::Vertical => {
            let ny = (f32::from(cur.y) + delta).clamp(-f32::from(scroll.max_offset().y), 0.0);
            scroll.set_offset(point(cur.x, px(ny)));
        }
    }
}

/// 滑块几何：视口长、可滚动距离、当前偏移 → (轨道长, 滑块长, 滑块偏移)。
/// 滑块长 = 轨道长 × 视口 / 内容长，最短 24px，两端留出移动距离。
fn thumb_geom(viewport: f32, scrollable: f32, offset: f32, arrow: f32) -> (f32, f32, f32) {
    let track = (viewport - arrow * 2.0).max(0.0);
    let content = viewport + scrollable;
    let frac = if content > 0.0 {
        (viewport / content).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let thumb = (track * frac).max(THUMB_MIN).min(track);
    let travel = (track - thumb).max(0.0);
    let progress = if scrollable > 0.0 {
        (-offset / scrollable).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (track, thumb, progress * travel)
}

/// 滚动条端头箭头按钮（10×10，横竖两向通用）：禁用态置灰且不可点，可点态 hover 提亮。
/// 箭头用 SVG 实心三角（`Icon::Caret*`）而非 `◀` 字形——
/// 字形墨迹随回退字体在 6~8px 下浮动，实测 6px 只有 2px 高。
fn scroll_arrow(
    id: &'static str,
    icon: Icon,
    disabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    t: &AppTokens,
    thickness: f32,
) -> AnyElement {
    let color = if disabled { t.text_dim } else { t.text_faint };
    let base = gpui::div()
        .id(id)
        .flex_none()
        .w(ARROW)
        .h(STRIP)
        .flex()
        .items_center()
        .justify_center()
        .bg(t.panel)
        // 图标与条带同步缩放，点击区域固定为 10×10px。
        .child(crate::ui::button::svg_icon(icon, thickness, color));
    if disabled {
        base.test_support().into_any_element()
    } else {
        base.hover(|s| s.bg(t.hover))
            .cursor(CursorStyle::PointingHand)
            .press_feedback(t.pressed)
            .on_click(on_click)
            .test_support()
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::thumb_geom;

    use super::*;
    use gpui_kit::AppContext;
    use gpui_kit::gpui::{Context, Render, WindowOptions};
    use gpui_kit::test::TestWindowExt;

    struct Harness(Axis);
    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = crate::ui::theme::app(cx);
            gpui::div()
                .size_full()
                .child(
                    gpui::div()
                        .relative()
                        .flex()
                        .w(px(200.))
                        .h(px(200.))
                        .child(scrollbar(
                            ScrollbarIds {
                                bar: "test-bar",
                                track: "test-track",
                                thumb: "test-thumb",
                                start: "test-start",
                                end: "test-end",
                            },
                            self.0,
                            &ScrollHandle::default(),
                            DragState::default(),
                            Rc::new(|_| {}),
                            &t,
                        )),
                )
                .child(gpui::div().id("outside").size(px(40.)).test_support())
        }
    }

    fn thickness(window: &Window, axis: Axis) -> f32 {
        let bounds = window
            .find((gpui::ElementId::from("test-track"), "visual"))
            .bounds();
        match axis {
            Axis::Horizontal => f32::from(bounds.size.height),
            Axis::Vertical => f32::from(bounds.size.width),
        }
    }

    #[gpui_kit::test]
    fn scrollbar_thickness_animates_on_hover(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let (window, _) = cx.update(|cx| {
                gpui_kit::open_window(
                    WindowOptions {
                        show: false,
                        ..Default::default()
                    },
                    cx,
                    |_, cx| cx.new(|_| Harness(axis)),
                )
                .unwrap()
            });
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                assert_eq!(thickness(window, axis), 6.);
                window.hover("test-bar", cx);
                window.render_frame(cx);
            })
            .unwrap();
            cx.executor().advance_clock(Duration::from_millis(75));
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                let value = thickness(window, axis);
                assert!(value > 6. && value < 10., "{value}");
            })
            .unwrap();
            cx.executor().advance_clock(Duration::from_millis(100));
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                assert_eq!(thickness(window, axis), 10.);
                window.hover("outside", cx);
                window.render_frame(cx);
            })
            .unwrap();
            cx.executor().advance_clock(Duration::from_millis(200));
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                assert_eq!(thickness(window, axis), 6.);
            })
            .unwrap();
        }
    }

    #[test]
    fn thumb_geom_tracks_scroll_position() {
        // 无溢出：滑块铺满轨道、不移动。
        assert_eq!(thumb_geom(400.0, 0.0, 0.0, 10.0), (380.0, 380.0, 0.0));
        // 视口 400、内容 800：滑块占轨道一半，滚到底贴住轨道末端。
        assert_eq!(thumb_geom(400.0, 400.0, 0.0, 10.0), (380.0, 190.0, 0.0));
        assert_eq!(thumb_geom(400.0, 400.0, -400.0, 10.0).2, 190.0);
        // 内容长到滑块不足 24px 时保底 24px。
        assert_eq!(thumb_geom(400.0, 7000.0, 0.0, 10.0).1, 24.0);
    }
}
