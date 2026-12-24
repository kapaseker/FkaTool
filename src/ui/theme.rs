use super::metrics;
use gpui_kit::base::{
    ColorTokens, RadiusTokens, ShadowTokens, TextStyleToken, Theme, ThemeAppearance,
    TypographyTokens,
};
use gpui_kit::gpui::{App, BoxShadow, FontWeight, Global, Hsla, SharedString, point, px, rgb};

/// 全平台统一内嵌 MiSans（Regular + Semibold），许可证见 `assets/fonts/MiSans-LICENSE.pdf`。
pub const FONT_SANS: &str = "MiSans";

/// 数值列等宽数字（MiSans `tnum` 特性，数字宽度统一 0.6em）。
pub fn tnum_features() -> gpui_kit::gpui::FontFeatures {
    gpui_kit::gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".to_string(), 1)]))
}

struct MiSansRegistered;

impl Global for MiSansRegistered {}

/// 每个 App 实例只注册一次 MiSans（测试上下文各自独立）。
fn register_fonts(cx: &mut App) {
    if cx.try_global::<MiSansRegistered>().is_some() {
        return;
    }
    cx.text_system()
        .add_fonts(vec![
            std::borrow::Cow::Borrowed(include_bytes!(
                "../../assets/fonts/MiSans-Regular.otf"
            )),
            std::borrow::Cow::Borrowed(include_bytes!(
                "../../assets/fonts/MiSans-Semibold.otf"
            )),
        ])
        .expect("register MiSans fonts");
    cx.set_global(MiSansRegistered);
}

/// 弹窗投影（design-spec §2.5）：`0 16px 48px rgba(0,0,0,.55)`，两主题共用同一定义。
fn shadow_lg() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: c(0x000000).alpha(0.55),
        offset: point(px(0.), px(16.)),
        blur_radius: px(48.),
        spread_radius: px(0.),
        inset: false,
    }]
}

// 投影需在 Toast 滚动容器的 8px 内边距内淡出。
fn toast_shadow(opacity: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: c(0x000000).alpha(opacity),
        offset: point(px(0.), px(2.)),
        blur_radius: px(5.),
        spread_radius: px(0.),
        inset: false,
    }]
}

fn c(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

fn style(size: f32) -> TextStyleToken {
    let mut token = TextStyleToken::default();
    token.size = px(size);
    token.line_height = px(size * metrics::TEXT_LINE_HEIGHT);
    token.weight = FontWeight::NORMAL;
    token
}

/// 设计稿 2.1/2.2 的语义 token，按主题各存一份定义。
/// `gpui_base::Theme` 只承载语义角色，这里保留设计稿里更细的层级色
/// （rail/表头/行分隔等）。
#[derive(Clone)]
pub struct AppTokens {
    pub bg: Hsla,
    pub panel: Hsla,
    pub chrome_bg: Hsla,
    pub rail_hover: Hsla,
    pub rail_selected: Hsla,
    pub inspector_bg: Hsla,
    pub input_bg: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
    pub selected_fg: Hsla,
    pub pressed: Hsla,
    pub primary_pressed: Hsla,
    pub danger_pressed: Hsla,
    pub table_head_bg: Hsla,
    pub border_strong: Hsla,
    pub border: Hsla,
    pub border_row: Hsla,
    pub control_bg: Hsla,
    pub control_border: Hsla,
    pub control_border_hover: Hsla,
    pub input_border: Hsla,
    pub progress_track: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_weak: Hsla,
    pub text_faint: Hsla,
    pub text_dim: Hsla,
    pub text_placeholder: Hsla,
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_fg: Hsla,
    pub success: Hsla,
    pub success_bg: Hsla,
    pub info: Hsla,
    pub info_bg: Hsla,
    pub warning: Hsla,
    pub warning_bg: Hsla,
    pub error: Hsla,
    pub error_bg: Hsla,
    /// 危险按钮描边（原型 `.btn.danger` `#6b2f2c`）。
    pub error_border: Hsla,
    pub git_added: Hsla,
    pub git_modified: Hsla,
    pub git_deleted: Hsla,
    pub git_renamed: Hsla,
    pub git_copied: Hsla,
    pub git_unmerged: Hsla,
    pub git_untracked: Hsla,
    /// 右键菜单模态拦截层的压暗底色（比 Dialog 遮罩 0.5 轻一档）。
    pub menu_scrim: Hsla,
    pub shadow_lg: Vec<BoxShadow>,
    pub toast_shadow: Vec<BoxShadow>,
    pub sans: SharedString,
}

impl Global for AppTokens {}

impl AppTokens {
    /// 深色主题（design-spec §2.1）。
    fn dark() -> Self {
        Self {
            bg: c(0x0d0f11),
            panel: c(0x101316),
            chrome_bg: c(0x0a0c0e),
            rail_hover: c(0x14181c),
            rail_selected: c(0x191e23),
            inspector_bg: c(0x0c0f11),
            input_bg: c(0x0b0e10),
            hover: c(0x14181c),
            selected: c(0x191e23),
            selected_fg: c(0xf2a93b),
            pressed: c(0x252d35),
            primary_pressed: c(0xd99128),
            danger_pressed: c(0x542a26),
            table_head_bg: c(0x0e1114),
            border_strong: c(0x1d2227),
            border: c(0x1f252b),
            border_row: c(0x171c21),
            control_bg: c(0x171c21),
            control_border: c(0x2a323a),
            control_border_hover: c(0x38424c),
            input_border: c(0x232a31),
            progress_track: c(0x1d242a),
            text: c(0xe8eaed),
            text_secondary: c(0xcfd5da),
            text_weak: c(0x8b949e),
            text_faint: c(0x6d7681),
            text_dim: c(0x5b646d),
            text_placeholder: c(0x4f5a63),
            primary: c(0xf2a93b),
            primary_hover: c(0xffbc55),
            primary_fg: c(0x0d0f11),
            success: c(0x5fe0b0),
            success_bg: c(0x12312a),
            info: c(0x4c9ff0),
            info_bg: c(0x12283d),
            warning: c(0xf5c451),
            warning_bg: c(0x2b2310),
            error: c(0xff9a90),
            error_bg: c(0x3a1e1c),
            error_border: c(0x6b2f2c),
            git_added: c(0x5fe0b0),
            git_modified: c(0x4c9ff0),
            git_deleted: c(0xff9a90),
            git_renamed: c(0xb39df1),
            git_copied: c(0x9b8cf0),
            git_unmerged: c(0xf5c451),
            git_untracked: c(0x8b949e),
            menu_scrim: c(0x000000).alpha(0.40),
            shadow_lg: shadow_lg(),
            toast_shadow: toast_shadow(0.36),
            sans: FONT_SANS.into(),
        }
    }

    /// 浅色主题（design-spec §2.2）：与深色各存一份定义，数值相等的条目
    /// （强调色、状态前景、git 语义色、字体、投影）也独立书写，避免两主题互相引用。
    fn light() -> Self {
        Self {
            bg: c(0xf7f6f3),
            panel: c(0xffffff),
            chrome_bg: c(0xefede8),
            rail_hover: c(0xe3e0da),
            rail_selected: c(0xf6dfb6),
            inspector_bg: c(0xf2f0ea),
            input_bg: c(0xf7f6f3),
            hover: c(0xeceae4),
            selected: c(0xf0ede6),
            selected_fg: c(0x804600),
            pressed: c(0xdcd7cc),
            primary_pressed: c(0xd99128),
            danger_pressed: c(0xff9a90).alpha(0.24),
            table_head_bg: c(0xf0ede6),
            border_strong: c(0xd9d4c9),
            border: c(0xd1cbbf),
            border_row: c(0xe3ded3),
            control_bg: c(0xf0ede6),
            control_border: c(0xc9c3b7),
            control_border_hover: c(0xb8b0a0),
            input_border: c(0xcfc9bc),
            progress_track: c(0xe3ded3),
            text: c(0x1b1d21),
            text_secondary: c(0x3a3d42),
            text_weak: c(0x6b7078),
            text_faint: c(0x8a8f96),
            text_dim: c(0x9ba0a7),
            text_placeholder: c(0xaeb3b9),
            // 强调色不随主题翻转（§2.2）；主按钮前景沿用近黑墨色。
            primary: c(0xf2a93b),
            primary_hover: c(0xffbc55),
            primary_fg: c(0x0d0f11),
            // 状态四色前景不翻转；浅色底 = 同色 10-14% alpha。
            success: c(0x5fe0b0),
            success_bg: c(0x5fe0b0).alpha(0.12),
            info: c(0x4c9ff0),
            info_bg: c(0x4c9ff0).alpha(0.12),
            warning: c(0xf5c451),
            warning_bg: c(0xf5c451).alpha(0.12),
            error: c(0xff9a90),
            error_bg: c(0xff9a90).alpha(0.12),
            error_border: c(0x6b2f2c),
            git_added: c(0x5fe0b0),
            git_modified: c(0x4c9ff0),
            git_deleted: c(0xff9a90),
            git_renamed: c(0xb39df1),
            git_copied: c(0x9b8cf0),
            git_unmerged: c(0xf5c451),
            git_untracked: c(0x8b949e),
            menu_scrim: c(0x000000).alpha(0.18),
            shadow_lg: shadow_lg(),
            toast_shadow: toast_shadow(0.12),
            sans: FONT_SANS.into(),
        }
    }
}

/// 深色下 gpui-kit 基础组件的语义色投影。
fn colors_dark() -> ColorTokens {
    let mut colors = ColorTokens::dark();
    colors.background = c(0x0d0f11);
    colors.foreground = c(0xe8eaed);
    colors.surface = c(0x101316);
    colors.surface_foreground = c(0xcfd5da);
    colors.primary = c(0xf2a93b);
    colors.primary_foreground = c(0x0d0f11);
    colors.secondary = c(0x191e23);
    colors.secondary_foreground = c(0xe8eaed);
    colors.muted = c(0x0f1215);
    colors.muted_foreground = c(0x8b949e);
    colors.accent = c(0x191e23);
    colors.accent_foreground = c(0xe8eaed);
    colors.destructive = c(0xff9a90);
    colors.destructive_foreground = c(0x1a0f0e);
    colors.border = c(0x1f252b);
    colors.input = c(0x232a31);
    colors.ring = c(0x4c9ff0);
    colors.selection = c(0x4c9ff0).alpha(0.3);
    colors
}

/// 浅色下 gpui-kit 基础组件的语义色投影（与深色独立定义，§2.2 映射）。
fn colors_light() -> ColorTokens {
    let mut colors = ColorTokens::light();
    colors.background = c(0xf7f6f3);
    colors.foreground = c(0x1b1d21);
    colors.surface = c(0xffffff);
    colors.surface_foreground = c(0x3a3d42);
    colors.primary = c(0xf2a93b);
    colors.primary_foreground = c(0x0d0f11);
    colors.secondary = c(0xf0ede6);
    colors.secondary_foreground = c(0x1b1d21);
    colors.muted = c(0xf4f2ec);
    colors.muted_foreground = c(0x6b7078);
    colors.accent = c(0xf0ede6);
    colors.accent_foreground = c(0x1b1d21);
    colors.destructive = c(0xff9a90);
    colors.destructive_foreground = c(0x1a0f0e);
    colors.border = c(0xd1cbbf);
    colors.input = c(0xcfc9bc);
    colors.ring = c(0x4c9ff0);
    colors.selection = c(0x4c9ff0).alpha(0.3);
    colors
}

/// 圆角阶梯（design-spec §2.4）：tag/小控件 3、控件 4、rail 项 6、弹层 8。
fn radius_tokens() -> RadiusTokens {
    let mut radius = RadiusTokens::default();
    radius.sm = px(3.);
    radius.md = px(4.);
    radius.lg = px(6.);
    radius.xl = px(8.);
    radius
}

/// 排版阶梯：字号/行高对（base 组件按角色取用）。
fn typography_tokens() -> TypographyTokens {
    let mut typography = TypographyTokens::default();
    typography.sans = FONT_SANS.into();
    typography.mono = FONT_SANS.into();
    typography.xs = style(metrics::TEXT_XS);
    typography.sm = style(metrics::TEXT_SM);
    typography.md = style(metrics::TEXT_MD);
    typography.lg = style(metrics::TEXT_LG);
    typography.xl = style(metrics::TEXT_XL);
    typography.mono_md = style(metrics::TEXT_SM);
    typography
}

fn shadow_tokens() -> ShadowTokens {
    let mut shadow = ShadowTokens::elevations(c(0x000000).alpha(0.35));
    shadow.lg = shadow_lg();
    shadow
}

fn apply(cx: &mut App, tokens: AppTokens, colors: ColorTokens, appearance: ThemeAppearance) {
    register_fonts(cx);
    cx.set_global(tokens);

    let theme = Theme::global_mut(cx);
    theme.appearance = appearance;
    theme.tokens.colors = colors;
    theme.tokens.radius = radius_tokens();
    theme.tokens.typography = typography_tokens();
    theme.tokens.shadow = shadow_tokens();
}

pub fn init(cx: &mut App) {
    apply(cx, AppTokens::dark(), colors_dark(), ThemeAppearance::Dark);
}

pub fn set_dark(cx: &mut App, dark: bool) {
    if dark {
        init(cx);
    } else {
        apply_light(cx);
    }
    cx.refresh_windows();
}

pub fn apply_light(cx: &mut App) {
    apply(
        cx,
        AppTokens::light(),
        colors_light(),
        ThemeAppearance::Light,
    );
}

pub fn app(cx: &App) -> AppTokens {
    cx.global::<AppTokens>().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 内嵌的是合法 CFF OTF（OTTO 头），且同一 App 重复/浅色初始化只注册一次、字体 token 为 MiSans。
    /// 注：无头 TestAppContext 的 PlatformTextSystem 不存 all_font_names，真实字体度量已由原生端验证。
    #[gpui_kit::test]
    fn misans_fonts_registered_once(cx: &mut gpui_kit::TestAppContext) {
        assert!(include_bytes!("../../assets/fonts/MiSans-Regular.otf").starts_with(b"OTTO"));
        assert!(include_bytes!("../../assets/fonts/MiSans-Semibold.otf").starts_with(b"OTTO"));
        cx.update(|cx| {
            init(cx);
            assert!(cx.try_global::<MiSansRegistered>().is_some());
            apply_light(cx);
            assert_eq!(app(cx).sans.as_str(), "MiSans");
        });
    }

    /// 原型对齐：主按钮前景 `#0d0f11`、危险描边 `#6b2f2c`（两主题一致）。
    #[test]
    fn dark_prototype_alignment() {
        let t = AppTokens::dark();
        assert_eq!(t.rail_hover, t.hover);
        assert_eq!(t.rail_selected, t.selected);
        assert_eq!(t.selected_fg, t.primary);
        assert_eq!(t.primary_fg, c(0x0d0f11));
        assert_eq!(t.error_border, c(0x6b2f2c));
    }

    /// 浅色映射（design-spec §2.2）：明度阶梯整体翻转，文字由深到浅排列。
    #[test]
    fn light_palette_follows_spec_mapping() {
        let t = AppTokens::light();
        assert_eq!(t.bg, c(0xf7f6f3));
        assert_eq!(t.panel, c(0xffffff));
        assert_eq!(t.chrome_bg, c(0xefede8));
        assert_eq!(t.rail_hover, c(0xe3e0da));
        assert_eq!(t.rail_selected, c(0xf6dfb6));
        assert_eq!(t.selected_fg, c(0x804600));
        assert_eq!(t.hover, c(0xeceae4));
        assert_eq!(t.selected, c(0xf0ede6));
        assert_eq!(t.border_strong, c(0xd9d4c9));
        assert_eq!(t.control_border, c(0xc9c3b7));
        assert_eq!(t.text, c(0x1b1d21));
        assert_eq!(t.text_secondary, c(0x3a3d42));
        assert_eq!(t.text_weak, c(0x6b7078));
        assert_eq!(t.text_faint, c(0x8a8f96));
        assert_eq!(t.text_dim, c(0x9ba0a7));
        // 文字层级在浅色下依旧单调变淡（亮度递增）。
        let ladder = [
            t.text,
            t.text_secondary,
            t.text_weak,
            t.text_faint,
            t.text_dim,
        ];
        for pair in ladder.windows(2) {
            assert!(
                pair[0].l < pair[1].l,
                "文字层级亮度未递增：{:?} -> {:?}",
                pair[0],
                pair[1]
            );
        }
    }

    /// 状态四色前景不随主题翻转；浅色底 = 同色 10-14% alpha。
    #[test]
    fn light_status_colors_do_not_flip() {
        let dark = AppTokens::dark();
        let light = AppTokens::light();
        for (d, l) in [
            (dark.success, light.success),
            (dark.info, light.info),
            (dark.warning, light.warning),
            (dark.error, light.error),
            (dark.primary, light.primary),
            (dark.primary_fg, light.primary_fg),
        ] {
            assert_eq!(d, l);
        }
        for (bg, fg) in [
            (light.success_bg, light.success),
            (light.info_bg, light.info),
            (light.warning_bg, light.warning),
            (light.error_bg, light.error),
        ] {
            assert_eq!((bg.h, bg.s, bg.l), (fg.h, fg.s, fg.l));
            assert!(
                (0.10..=0.14).contains(&bg.a),
                "浅色状态底 alpha 越界：{}",
                bg.a
            );
        }
    }

    #[test]
    fn typography_follows_the_shared_scale() {
        let t = typography_tokens();
        let sizes = [
            t.xs.size,
            t.sm.size,
            t.md.size,
            t.lg.size,
            t.xl.size,
            px(metrics::TEXT_2XL),
        ];
        assert_eq!(sizes, [12., 14., 16., 18., 20., 22.].map(px));
        assert_eq!(t.mono_md.size, t.sm.size);
        for token in [t.xs, t.sm, t.md, t.lg, t.xl, t.mono_md] {
            assert_eq!(token.line_height, token.size * metrics::TEXT_LINE_HEIGHT);
        }
    }

    /// 字体/投影集中定义，两主题引用同一来源。
    #[test]
    fn design_values_are_centralized() {
        let dark = AppTokens::dark();
        let light = AppTokens::light();
        assert_eq!(dark.sans, light.sans);
        assert_eq!(dark.sans, SharedString::from(FONT_SANS));
        assert_eq!(dark.shadow_lg, light.shadow_lg);
    }
}
