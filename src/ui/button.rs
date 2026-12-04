use crate::ui::interaction::PressFeedbackExt;

use gpui_kit::base::Button;
use gpui_kit::gpui::{
    self, App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Styled, Window, px, relative,
};

use gpui_kit::base::TestTextExt;

use super::metrics::{
    CONTROL_H, CONTROL_H_SM, GAP, GAP_SM, ICON_LG, PAD, RADIUS, RADIUS_SM, TEXT_LINE_HEIGHT,
    TEXT_MD, TEXT_SM, TINY_H,
};
use super::theme::AppTokens;
use crate::resource::icons::Icon;

/// 自绘主按钮：琥珀底、深色文字。
pub fn primary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    // test_text 在 test-support 关闭时为空操作，开启时让离屏测试可查按钮标签文字。
    let label: SharedString = label.into();
    primary_base(id, t, on_click).child(label.clone().test_text(label))
}

/// 列表工具栏主操作：前置图标，32px 高、14px 横向内边距、8px 图文间距。
pub fn primary_icon(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    primary_base(id, t, on_click)
        .h(px(32.))
        .px(px(super::metrics::PAD_X))
        .text_size(px(13.))
        .gap(px(GAP))
        .child(svg_icon(icon, ICON_LG, t.primary_fg))
        .child(label.clone().test_text(label))
}

fn primary_base(
    id: impl Into<ElementId>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .h(px(CONTROL_H))
        .px(px(PAD))
        .rounded(px(RADIUS))
        .bg(t.primary)
        .text_color(t.primary_fg)
        .font_family(t.sans.clone())
        .text_size(px(TEXT_MD))
        .line_height(relative(TEXT_LINE_HEIGHT))
        .cursor_pointer()
        .hover(|s| s.bg(t.primary_hover))
        .press_feedback(t.primary_pressed)
        .on_click(on_click)
}

/// 自绘次级按钮：`#171c21` 底 + 控件描边。
pub fn secondary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    secondary_base(id, t, on_click).child(label.clone().test_text(label))
}

/// 带前置 16px 图标的次级按钮（原型「刷新」）。
pub fn secondary_icon(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    secondary_base(id, t, on_click)
        .flex()
        .items_center()
        .gap(px(GAP_SM))
        // svg 不继承父级 text.color，必须显式着色，否则整块不绘制。
        .child(
            gpui::svg()
                .path(icon.path())
                .size(px(ICON_LG))
                .text_color(t.text_secondary),
        )
        .child(label.clone().test_text(label))
}

fn secondary_base(
    id: impl Into<ElementId>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .h(px(CONTROL_H))
        .px(px(PAD))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(t.control_border)
        .bg(t.control_bg)
        .text_color(t.text_secondary)
        .font_family(t.sans.clone())
        .text_size(px(TEXT_MD))
        .line_height(relative(TEXT_LINE_HEIGHT))
        .cursor_pointer()
        .hover(|s| {
            s.bg(t.selected)
                .border_color(t.control_border_hover)
                .text_color(t.text)
        })
        .press_feedback(t.pressed)
        .on_click(on_click)
}

/// 26px 图标按钮，图标 16px；hover 时底色与图标一起提亮。
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: Icon,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .size(px(CONTROL_H_SM))
        .rounded(px(RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(t.text_weak)
        .hover(|s| s.bg(t.selected).text_color(t.text))
        .press_feedback(t.pressed)
        .on_click(on_click)
        .child(
            gpui::svg()
                .path(icon.path())
                .size(px(ICON_LG))
                .text_color(t.text_weak),
        )
}

/// 24px 小按钮色相变体（原型 `.btn.tiny` 基础款 + `.primary` / `.danger` 修饰类），
/// 尺寸与字体族统一，只差配色与字重。
#[derive(Clone, Copy)]
enum TinyTone {
    Neutral,
    Primary,
    Danger,
}

/// 24px 小按钮族公共骨架：原型 `.btn.tiny` 统一规格
/// （h24 / padding 0 8px / font-size 11 / radius 3），修正尺寸只改这里。
fn tiny_base(
    id: impl Into<ElementId>,
    tone: TinyTone,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let b = Button::new(id)
        .h(px(TINY_H))
        .px(px(GAP))
        .rounded(px(RADIUS_SM))
        .border_1()
        .font_family(t.sans.clone())
        .text_size(px(TEXT_SM))
        .line_height(relative(TEXT_LINE_HEIGHT))
        .cursor_pointer();
    let b = match tone {
        TinyTone::Neutral => b
            .border_color(t.control_border)
            .text_color(t.text_secondary)
            .hover(|s| s.bg(t.hover).border_color(t.control_border_hover))
            .press_feedback(t.pressed),
        // 原型 `.btn.tiny.primary`：琥珀底、深色文字、半粗。
        TinyTone::Primary => b
            .border_color(t.primary)
            .bg(t.primary)
            .text_color(t.primary_fg)
            .font_weight(FontWeight::SEMIBOLD)
            .hover(|s| s.bg(t.primary_hover).border_color(t.primary_hover))
            .press_feedback(t.primary_pressed),
        // 原型 `.btn.tiny.danger`：错误色描边与文字。
        TinyTone::Danger => b
            .border_color(t.error_border)
            .text_color(t.error)
            .hover(|s| s.bg(t.error_bg).border_color(t.error_border))
            .press_feedback(t.danger_pressed),
    };
    b.on_click(on_click)
}

/// 带前置图标的 24px 行操作按钮，图文间距 4px。
pub fn tiny_icon(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    tiny_base(id, TinyTone::Neutral, t, on_click)
        .gap(px(super::metrics::GAP_XS))
        .child(svg_icon(icon, super::metrics::ICON_SM, t.text_secondary))
        .child(label.clone().test_text(label))
}

/// 带前置图标的 24px 行操作按钮，图文间距 4px。
pub fn tiny_danger_icon(
    id: impl Into<ElementId>,
    icon: Icon,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    tiny_base(id, TinyTone::Danger, t, on_click)
        .gap(px(super::metrics::GAP_XS))
        .child(svg_icon(icon, super::metrics::ICON_SM, t.error))
        .child(label.clone().test_text(label))
}

/// 24px 小按钮：表内重试、Tab 条快捷操作。
pub fn tiny(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    tiny_base(id, TinyTone::Neutral, t, on_click).child(label.clone().test_text(label))
}

/// 24px 主色小按钮（原型 `.btn.tiny.primary`）：琥珀底、深色文字、半粗。
pub fn tiny_primary(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    tiny_base(id, TinyTone::Primary, t, on_click).child(label.clone().test_text(label))
}

/// 30px 危险按钮：错误色描边与文字（删除确认）。
pub fn danger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    Button::new(id)
        .h(px(CONTROL_H))
        .px(px(PAD))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(t.error_border)
        .text_color(t.error)
        .font_family(t.sans.clone())
        .text_size(px(TEXT_MD))
        .cursor_pointer()
        .hover(|s| s.bg(t.error_bg).border_color(t.error_border))
        .press_feedback(t.danger_pressed)
        .on_click(on_click)
        .child(label.clone().test_text(label))
}

/// 24px 危险小按钮（列表行删除），原型 `.btn.tiny.danger`。
pub fn tiny_danger(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let label: SharedString = label.into();
    tiny_base(id, TinyTone::Danger, t, on_click).child(label.clone().test_text(label))
}

/// 22px 图标按钮，图标 13px（表内复制 / 结束进程）。
pub fn icon_small(
    id: impl Into<ElementId>,
    icon: Icon,
    color: gpui::Hsla,
    t: &AppTokens,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .size(px(22.))
        .rounded(px(RADIUS_SM))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.bg(t.hover))
        .press_feedback(t.pressed)
        .on_click(on_click)
        .child(svg_icon(icon, 13., color))
}

/// `svg().path()` 的元素，颜色走 alpha-mask 着色。
pub fn svg_icon(icon: Icon, size: f32, color: gpui::Hsla) -> impl IntoElement {
    gpui::svg()
        .path(icon.path())
        .size(px(size))
        .text_color(color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::gpui::{Context, Render, div, px};
    use gpui_kit::test::{TestQueryExt, TestWindowExt};
    use gpui_kit::{AppContext, TestAppContext};

    struct Probe;
    impl Render for Probe {
        fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let t = crate::ui::theme::app(cx);
            div()
                .flex()
                .gap(px(8.))
                .child(tiny("probe-tiny", "获取设备签名", &t, |_, _, _| {}))
                .child(tiny_primary(
                    "probe-primary",
                    "获取设备签名",
                    &t,
                    |_, _, _| {},
                ))
                .child(primary_icon(
                    "probe-add-launcher",
                    Icon::Add,
                    "添加启动器",
                    &t,
                    |_, _, _| {},
                ))
                .child(primary_icon(
                    "probe-add-repo",
                    Icon::Add,
                    "添加仓库",
                    &t,
                    |_, _, _| {},
                ))
        }
    }

    /// 量文字盒与按钮盒的中心偏差：`Button` 自带 flex 居中，两向偏差应 ≤1px。
    #[gpui_kit::test]
    fn tiny_label_is_centered(cx: &mut TestAppContext) {
        cx.update(crate::ui::init);
        let (_view, cx) = cx.add_window_view(|_, _| Probe);
        cx.update(|window, cx| {
            window.render_frame(cx);
            let texts = gpui_kit::base::test_support::texts(window);
            for (id, tone) in [("probe-tiny", "tiny"), ("probe-primary", "tiny_primary")] {
                let button = window.find(id).bounds();
                let label = texts
                    .iter()
                    .find(|s| {
                        s.text() == "获取设备签名"
                            && s.bounds().origin.x > button.origin.x
                            && s.bounds().origin.x < button.origin.x + button.size.width
                    })
                    .unwrap_or_else(|| panic!("{tone}: 未找到文字"));
                let dx = f32::from(label.bounds().center().x - button.center().x).abs();
                let dy = f32::from(label.bounds().center().y - button.center().y).abs();
                assert!(dx <= 1.0, "{tone}: 水平不居中 dx={dx}");
                assert!(dy <= 1.0, "{tone}: 垂直不居中 dy={dy}");
                // 行高覆盖必须生效：文字盒 = 11px * 1.35 ≈ 14.9，若仍是 11 说明被 Button 根默认覆盖。
                let lh = f32::from(label.bounds().size.height);
                assert!(lh > 13.0, "{tone}: line_height 覆盖未生效，文字盒高 {lh}");
            }
        });
    }

    #[gpui_kit::test]
    fn primary_icon_spacing(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            crate::ui::init(cx);
        });
        let (window, _) = cx.update(|cx| {
            gpui_kit::open_window(
                gpui::WindowOptions {
                    show: false,
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| Probe),
            )
            .unwrap()
        });
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            let texts = gpui_kit::base::test_support::texts(window);
            for (id, label) in [
                ("probe-add-launcher", "添加启动器"),
                ("probe-add-repo", "添加仓库"),
            ] {
                let button = window.find(id).bounds();
                let label = texts
                    .iter()
                    .find(|text| text.text() == label)
                    .unwrap()
                    .bounds();
                assert_eq!(f32::from(button.size.height), 32.);
                // 左侧 14px 内边距 + 16px 图标 + 8px 间距。
                assert!((f32::from(label.origin.x - button.origin.x) - 38.).abs() <= 1.);
                assert!((f32::from(button.right() - label.right()) - 14.).abs() <= 1.);
                assert!(f32::from(label.center().y - button.center().y).abs() <= 1.);
            }
        })
        .unwrap();
    }
}
