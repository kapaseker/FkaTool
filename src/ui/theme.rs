use gpui_kit::base::{
    ColorTokens, RadiusTokens, ShadowTokens, TextStyleToken, Theme, ThemeAppearance,
    TypographyTokens,
};
use gpui_kit::gpui::{App, BoxShadow, FontWeight, Global, Hsla, SharedString, point, px, rgb};

fn c(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

fn style(size: f32, line_height: f32) -> TextStyleToken {
    let mut token = TextStyleToken::default();
    token.size = px(size);
    token.line_height = px(line_height);
    token.weight = FontWeight::NORMAL;
    token
}

/// 设计稿 2.1 的深色 token。`gpui_base::Theme` 只承载语义角色，
/// 这里保留设计稿里更细的层级色（rail/表头/行分隔等）。
#[derive(Clone)]
pub struct AppTokens {
    pub bg: Hsla,
    pub panel: Hsla,
    pub chrome_bg: Hsla,
    pub device_column_bg: Hsla,
    pub inspector_bg: Hsla,
    pub input_bg: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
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
    pub git_added: Hsla,
    pub git_modified: Hsla,
    pub git_deleted: Hsla,
    pub git_renamed: Hsla,
    pub git_copied: Hsla,
    pub git_unmerged: Hsla,
    pub git_untracked: Hsla,
    pub shadow_lg: Vec<BoxShadow>,
    pub sans: SharedString,
    pub mono: SharedString,
}

impl Global for AppTokens {}

impl AppTokens {
    fn dark() -> Self {
        Self {
            bg: c(0x0d0f11),
            panel: c(0x101316),
            chrome_bg: c(0x0a0c0e),
            device_column_bg: c(0x0f1215),
            inspector_bg: c(0x0c0f11),
            input_bg: c(0x0b0e10),
            hover: c(0x14181c),
            selected: c(0x191e23),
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
            primary_fg: c(0x1a1200),
            success: c(0x5fe0b0),
            success_bg: c(0x12312a),
            info: c(0x4c9ff0),
            info_bg: c(0x12283d),
            warning: c(0xf5c451),
            warning_bg: c(0x2b2310),
            error: c(0xff9a90),
            error_bg: c(0x3a1e1c),
            git_added: c(0x5fe0b0),
            git_modified: c(0x4c9ff0),
            git_deleted: c(0xff9a90),
            git_renamed: c(0xb39df1),
            git_copied: c(0x9b8cf0),
            git_unmerged: c(0xf5c451),
            git_untracked: c(0x8b949e),
            shadow_lg: vec![BoxShadow {
                color: c(0x000000).alpha(0.55),
                offset: point(px(0.), px(16.)),
                blur_radius: px(48.),
                spread_radius: px(0.),
                inset: false,
            }],
            sans: "Microsoft YaHei UI".into(),
            mono: "Cascadia Mono".into(),
        }
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(AppTokens::dark());

    let theme = Theme::global_mut(cx);
    theme.appearance = ThemeAppearance::Dark;

    let mut colors = ColorTokens::dark();
    colors.background = c(0x0d0f11);
    colors.foreground = c(0xe8eaed);
    colors.surface = c(0x101316);
    colors.surface_foreground = c(0xcfd5da);
    colors.primary = c(0xf2a93b);
    colors.primary_foreground = c(0x1a1200);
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
    theme.tokens.colors = colors;

    let mut radius = RadiusTokens::default();
    radius.sm = px(3.);
    radius.md = px(4.);
    radius.lg = px(6.);
    radius.xl = px(8.);
    theme.tokens.radius = radius;

    let mut typography = TypographyTokens::default();
    typography.sans = "Microsoft YaHei UI".into();
    typography.mono = "Cascadia Mono".into();
    typography.xs = style(11., 16.);
    typography.sm = style(12., 18.);
    typography.md = style(13., 20.);
    typography.lg = style(16., 24.);
    typography.xl = style(20., 28.);
    typography.mono_md = style(11., 18.);
    theme.tokens.typography = typography;

    let mut shadow = ShadowTokens::elevations(c(0x000000).alpha(0.35));
    shadow.lg = vec![BoxShadow {
        color: c(0x000000).alpha(0.55),
        offset: point(px(0.), px(16.)),
        blur_radius: px(48.),
        spread_radius: px(0.),
        inset: false,
    }];
    theme.tokens.shadow = shadow;
}

pub fn app(cx: &App) -> AppTokens {
    cx.global::<AppTokens>().clone()
}
