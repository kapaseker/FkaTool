/// 设计稿 2.4 的尺寸阶梯（单位为像素）。
pub const TITLEBAR_H: f32 = 34.;
pub const STATUS_H: f32 = 24.;
pub const RAIL_W: f32 = 64.;
pub const RAIL_ITEM_H: f32 = 46.;
pub const RAIL_ITEM_W: f32 = 56.;
pub const CONTROL_H: f32 = 30.;
pub const CONTROL_H_SM: f32 = 26.;
pub const TINY_H: f32 = 24.;
pub const TABLE_ROW_H: f32 = 28.;
pub const LIST_ROW_H: f32 = 30.;
pub const DEVICE_COL_W: f32 = 232.;
pub const TAB_H: f32 = 30.;
pub const DEVICE_ROW_H: f32 = 60.;
pub const PANEL_HEADER_H: f32 = 38.;
pub const LIST_TOOLBAR_H: f32 = 48.;
pub const PAGE_HEADER_H: f32 = 76.;
pub const PROGRESS_H: f32 = 4.;
/// 仓库详情右栏宽（原型 `.inspector` 288，与 DEVICE_COL_W 同类结构宽）。
pub const INSPECTOR_W: f32 = 288.;
/// 仓库详情右栏头高（原型 `.insp-head` 42）。
pub const INSP_HEAD_H: f32 = 42.;
/// 徽标高（原型 `.chip` 19）。
pub const CHIP_H: f32 = 19.;
/// 徽标圆点直径（原型 `.chip .dot` 6）。
pub const CHIP_DOT: f32 = 6.;
/// 徽标左右内边距（原型 `.chip` 7，repo/device 两页复用后入阶梯）。
pub const CHIP_PX: f32 = 7.;
/// 空态图标（原型 `.ph .ic` 22）。
pub const EMPTY_ICON: f32 = 22.;
pub const GAP: f32 = 8.;
pub const PAD: f32 = 12.;
pub const PAD_X: f32 = 14.;
pub const RADIUS: f32 = 4.;
pub const RADIUS_SM: f32 = 3.;
pub const RADIUS_XS: f32 = 2.;
pub const RAIL_RADIUS: f32 = 6.;

/// 字号阶梯（原型 design-spec §2.3：面板题/正文 12、辅助 11、标签 10；页面标题 19）。
pub const TEXT_XL: f32 = 19.;
pub const TEXT_MD: f32 = 12.;
pub const TEXT_SM: f32 = 11.;
pub const TEXT_XS: f32 = 10.;

/// 文字行高倍数：Microsoft YaHei UI 自然行高约 1.34em（ascent 1.06 + descent 0.28），
/// 取 1.35 与浏览器 `line-height: normal` 等价。默认 `line_height(1)` 行盒装不下完整墨迹、
/// 基线沉底导致文字视觉偏下，flex 居中的图标也会显得靠下；文字盒包住墨迹后再居中才对。
pub const TEXT_LINE_HEIGHT: f32 = 1.35;

/// 间距阶梯（原型 design-spec §2.4：4/6/8/10/12/14/18；GAP/PAD/PAD_X 沿用旧名）。
pub const GAP_XS: f32 = 4.;
pub const GAP_SM: f32 = 6.;
pub const GAP_LG: f32 = 10.;
pub const GAP_XL: f32 = 12.;
pub const PAGE_PT: f32 = 14.;
pub const PAGE_PX: f32 = 18.;

/// 图标尺寸（按钮内嵌 11/12，主操作按钮 16）。
pub const ICON_SM: f32 = 11.;
pub const ICON_MD: f32 = 12.;
pub const ICON_LG: f32 = 16.;

/// 签名行高（原型 `.sig-row`，design-spec §2.4 签名行 36）。
pub const SIG_ROW_H: f32 = 36.;

/// UI 过渡/退出动画的统一时长（毫秒）：滚动条、开关、状态栏轮播淡出、结果条退出。
/// 不含消息驻留时长与循环动画周期，那些按各自语义定义。
pub const ANIM_MS: u64 = 150;
