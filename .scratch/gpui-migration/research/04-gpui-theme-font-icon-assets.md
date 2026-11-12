# 04 · 主题、字体、图标与资源定制 — 调查报告

- 调查对象：gpui-kit 0.9.x（内核 `gpui-pre` 0.3.12 快照）+ gpui-base + gpui-component
- 资料源：<https://gpui-kit.com/docs/>、<https://github.com/longbridge/gpui-kit>、docs.rs
- 结论以官方文档与 crate 源码为准；无法从一手材料证实的，统一标注「未确认」。

---

## 结论摘要

1. **可以完全自研视觉，且官方支持这条路。** gpui-kit 明确分成 `gpui-base`（无样式行为 + 语义 token）与 `gpui-component`（styled 层），文档原话是 *"Behavior belongs to the foundation. Presentation belongs to the application."*（[README](https://github.com/longbridge/gpui-kit#framearchitecture)）。`gpui-base::theme_tokens` 就是给我们这种「应用自己拥有设计系统」的场景准备的，而且刻意不含 button/table/sidebar 这类组件名。
2. **存在两套 `Theme`，必须区分。** `gpui_base::Theme` 是 token 容器（colors/radius/spacing/typography/shadow），`gpui_component::theme::Theme` 是 styled 层主题（含 400+ 语义色 `ThemeColor`、`radius`、`font_family` 等）。两者都是 `Global`，同名不同物。
3. **主题可在运行时整体替换**：`Theme::update` 直接改字段、`Theme::change(mode, …)` 切明暗、`ThemeRegistry::watch_dir` 监听 JSON 目录热加载。没有「注册自定义主题类型」的 API，但也不需要——token 结构本身可赋值，`ThemeConfig` 可从 JSON 反序列化。
4. **中文字体**：系统已装的按 family 名直接用（Windows 走 DirectWrite）；要固定视觉就必须 `add_fonts(include_bytes!(...))` 打包，且必须在第一帧之前。缺字形不报错，只换 face 画。
5. **图标**：底层就是 `<svg>` 元素，支持 `path`（走 AssetSource）和 `data`（直接塞字节）两条路；gpui-component 的 `IconName` 只是「名字 → `icons/xxx.svg` 路径」的映射表，可以整套换成自研 SVG，也可以完全不用它。
6. **DPI**：布局单位是逻辑像素 `Pixels`，GPUI 内部转 `ScaledPixels`。125%/150% 缩放=1.25/1.5，布局数值不变，不需要手乘 `scale_factor`。
7. **标题栏**：`TitlebarOptions::appears_transparent = true` 即可隐藏系统标题栏（Windows 生效）；拖拽/最小化/最大化/关闭交给 `WindowControlArea` 让系统处理，是最省事且保留系统行为的做法。gpui-component 的 `TitleBar` 34px 高度/34px 按钮宽属于它的默认观感，自研需自绘。

**推荐路线**：`gpui-base` + 自研 token + 自绘元素；只从 `gpui-component` 借 `Icon`/`TitleBar` 的实现思路，不引入其外观。细节见下。

---

## 1. Theme 结构

### 1.1 `gpui_base::Theme`（推荐作为自研 token 的载体）

来源：<https://docs.rs/gpui-base/latest/gpui_base/struct.Theme.html>

```rust
#[non_exhaustive]
pub struct Theme {
    pub appearance: ThemeAppearance,
    pub tokens: SemanticThemeTokens,
    pub scrollbar: ScrollbarTheme,
    pub resizable: ResizableTheme,
    pub plot: PlotTheme,
    pub cursor_blink: CursorBlink,
}
```

- 文档注释：*"Construct with `Theme::default` and assign fields; new fields may be added without a breaking change."*
- 是 `Global`：`Theme::global(cx)` / `Theme::global_mut(cx)`。
- 因为是 `#[non_exhaustive]`，外部 crate 不能用结构体字面量整体构造，只能 `Theme::default()` 后逐字段赋值（或 `..Default::default()` 不行——non_exhaustive 下 update 语法也不行）。这点会影响自研 token 的写法。

token 明细（源码：<https://docs.rs/gpui-base/latest/src/gpui_base/theme_tokens.rs.html>）：

| 组 | 字段 | 默认值 |
|---|---|---|
| `ColorTokens` | background / foreground / surface / surface_foreground / primary(+_foreground) / secondary(+_foreground) / muted(+_foreground) / accent(+_foreground) / destructive(+_foreground) / border / input / ring / selection | 提供 `light()` / `dark()` 两套，与 gpui-component Default 主题对齐 |
| `RadiusTokens` | none / sm / md / lg / xl / full | 0 / 3 / 6 / 8 / 12 / 9999 px |
| `SpacingTokens` | xxs / xs / sm / md / lg / xl / xxl | 2 / 4 / 8 / 12 / 16 / 24 / 32 px |
| `TypographyTokens` | sans（默认 `.SystemUIFont`）/ mono（Win=Consolas）/ xs 12·16 / sm 14·20 / md 16·24 / lg 18·28 / xl 20·28 / mono_md 13·20 | `TextStyleToken { size, line_height, weight }` |
| `ShadowTokens` | sm / md / lg : `Vec<BoxShadow>` | `ShadowTokens::elevations(color)` → `box_shadow(0,1,2,0)`、`(0,4,8,-2)`、`(0,12,24,-4)` |

要点：
- **行高是 token 的一等公民**（`TextStyleToken.line_height`），不是靠 `.line_height()` 临时拍。
- **没有** z-index、边框宽度、动效时长/缓动、图标尺寸、控件高度这些 token——需要自建扩展。
- 颜色全是 `Hsla`，`selection` 带 `serde(default)`，便于主题文件向后兼容。

### 1.2 `gpui_component::theme::Theme`

来源：<https://docs.rs/gpui-component/latest/gpui_component/theme/struct.Theme.html>

```rust
pub struct Theme {
    pub colors: ThemeColor,            // 数百个语义色 token
    pub highlight_theme: Arc<HighlightTheme>,
    pub light_theme: Rc<ThemeConfig>,
    pub dark_theme: Rc<ThemeConfig>,
    pub mode: ThemeMode,
    pub font_family: SharedString,     // 默认 .SystemUIFont
    pub font_size: Pixels,             // 默认 16
    pub mono_font_family: SharedString,// Win 默认 Consolas
    pub mono_font_size: Pixels,        // 默认 13
    pub radius: Pixels,                // 通用圆角
    pub radius_lg: Pixels,             // Dialog/Notification
    pub shadow: bool,
    pub transparent: Hsla,
    pub scrollbar_show: ScrollbarShow,
    pub tile_grid_size / tile_shadow / tile_radius,
}
```

- 通过 `ActiveTheme` trait 取色：`cx.theme().primary` / `cx.theme().background`（<https://gpui-kit.com/component/theme>）。
- `Theme` 内部 `Deref<Target = ThemeColor>`，所以 `cx.theme().xxx` 直接是颜色字段。
- **没有 spacing token**：间距靠 gpui 的 rem helper（`gap_2` = 0.5rem 等）或组件内常量。

### 1.3 运行时切换

| 需求 | API | 来源 |
|---|---|---|
| 明暗切换 | `Theme::change(impl Into<ThemeMode>, Option<&mut Window>, &mut App)` | docs.rs Theme |
| 跟随系统 | `Theme::sync_system_appearance(window, cx)` | 同上 |
| 改任意字段 | `Theme::update(cx, \|theme\| { ... })` | [docs/fonts](https://gpui-kit.com/docs/fonts) |
| 从 JSON 应用 | `theme.apply_config(&ThemeConfig)` | [component/theme](https://gpui-kit.com/component/theme) |
| 监听主题目录热加载 | `ThemeRegistry::watch_dir(path, cx, callback)` | 同上 |

`ThemeConfig`（<https://docs.rs/gpui-component/latest/gpui_component/theme/struct.ThemeConfig.html>）：

```rust
pub struct ThemeConfig {
    pub is_default: bool,
    pub name: SharedString,
    pub mode: ThemeMode,
    pub font_size: Option<f32>,
    pub font_family: Option<SharedString>,
    pub mono_font_family: Option<SharedString>,
    pub mono_font_size: Option<f32>,
    pub radius: Option<usize>,
    pub radius_lg: Option<usize>,
    pub shadow: Option<bool>,
    pub colors: ThemeConfigColors,   // 键为 "button.primary.background" 这类点分名
    pub highlight: Option<HighlightThemeStyle>, // 兼容 Zed theme 的 syntax 段
}
```

仓库自带 20+ 主题 JSON：<https://github.com/longbridge/gpui-kit/tree/main/themes>。

**能否注册「完全自定义」主题？** 能，但形式是「一份完整的 token 值」，不是「一个新的主题类型」：
- 走 base-only：直接对 `gpui_base::Theme` 的 `tokens` 逐字段赋值即可，无注册表概念，也无需 JSON。
- 走 component：写一份 `ThemeConfig` JSON（`name` + `mode` + `colors` 全覆盖 + `radius`/`font_*`），`ThemeRegistry` 建索引后 `apply_config`。
- 注意 `Theme` 是应用级 `Global` 单例，**不是 per-window**，多窗口共享同一主题。

---

## 2. 绕开 gpui-component 样式层

### 2.1 可行性：官方明确支持

- 分层定义：`gpui-base` = *"Unstyled behavior, controlled state, focus, overlays, virtual lists, dock infrastructure, and semantic design tokens"*；`gpui-component` = *"complete styled component library"*（<https://gpui-kit.com/docs/>）。
- README 的架构图把 "Your Design System" 与 `gpui-component` 并列为 `gpui-base` 之上的两条平行路线。
- 与 shadcn 生态对照：`gpui-base` ≈ Base UI（无样式），`gpui-component` ≈ shadcn 的 styled 层。
- 依赖层面：`gpui-kit` 默认 features 含 `component` 与 `assets`，**可关默认 features 只留 gpui + base**（<https://github.com/longbridge/gpui-kit#usage>）。
- `gpui_kit::open_window` 始终挂载 Base `Root`；`gpui_kit::init(cx)` 的 component 初始化只是「注册 styled window facilities」（README Basic Example 注）。

### 2.2 gpui-base 到底给了什么（决定自研成本）

来源：<https://docs.rs/gpui-base/latest/gpui_base/>（模块与类型索引）

- 交互原语（有行为、无外观）：`Button`、`Checkbox`(+Indicator)、`Radio`/`RadioGroup`、`Switch`(+Track/Thumb)、`Toggle`/`ToggleGroup`、`Tab`/`Tabs`、`Toolbar`、`Link`
- 弹层：`Popover`、`Popup`/`Positioner`、`Dialog`/`AlertDialog`/`Sheet`、`Tooltip`(+Positioner/Overlay)、`HoverCard`、`Toast`/`ToastStack`/`ToastManager`
- 数据/虚拟化：`VirtualList`、`Table`(语义表)、`Tree`、`ListSettings`、`Paginator`/`Pagination`
- 输入：`InputBase`/`Input`/`Textarea`/`NumberInput`/`OtpInput`/`Combobox`/`Select`/`Calendar`/`DatePicker`/`TimeField`/`Slider`
- 布局：`ResizablePanel(Group)`、`Root`、`ScrollableMask`、`ScrollBounce`、`RoundedFrameCover`
- 文本：`TextSelection`（窗口级跨元素选择）、`SelectableText`、Markdown/HTML 解析
- 主题：`theme_tokens`（即 1.1）
- 动效：`motion`（Easing/Keyframes/Spring/Presence/Transition）—— 独立于 component

也就是说**焦点管理、键盘可达、弹层定位/翻转、dialog 焦点陷阱、虚拟滚动、跨元素文本选择**这些「写起来最烦、最容易出 bug」的部分 base 都有；缺的是「长什么样」。这正好是我们「视觉自研」的最小成本切口。

### 2.3 两条路线的成本对比（判断，非文档原文）

| 维度 | A：全用 gpui-component + 主题覆盖 | B：gpui-base + 自研元素 |
|---|---|---|
| 视觉可控度 | 受限于组件内部写死的 padding/高度/状态色；`TitleBar` 34px、按钮 34px 宽这类常量不可配 | 100%，每个像素自己写 |
| 覆盖工作量 | 每个组件都要「反样式」，且要跟它的默认 token 打架（`button.primary.background` 等 400+ token） | 无覆盖成本，但控件外观、hover/active/disabled/loading/focus 状态矩阵要自写 |
| 交互成本 | 0 | base 已覆盖绝大部分；仍需自己拼装 |
| 升级风险 | 高：跟随上游视觉改动、DOM 结构变动 | 低：只依赖 base 行为 API |
| 与「不得采用 gpui-component 默认观感」的契合 | 差（本质仍是它的设计系统） | 好 |
| 本项目适配 | 10 页里大量表格/列表/输入，覆盖 12+ 控件，覆盖量 > 自写量 | 复用 base 行为，自写视觉层，约等于「设计系统 + 一套 widget」 |

**结论**：走 B。可以把 `gpui-component` 当成**参考实现**（尤其是 `TitleBar`、`Icon`、`DataTable` 的交互细节），代码层面不依赖；或只开 `assets` feature 复用 Lucide 图标（见 §4）。

---

## 3. 中文字体

来源：<https://gpui-kit.com/docs/fonts>

### 3.1 加载与回退

- 桌面端可用**任何系统已安装字体**，按 family 名解析，运行时查系统字体集合：macOS CoreText / **Windows DirectWrite** / Linux fontconfig。
  ```rust
  div().font_family("Microsoft YaHei UI")
  ```
- 解析失败的处理链：`TextSystem::resolve_font` 先试 GPUI 默认字体栈；**全部失败会 panic**（布局期）。
- 主 family 加载成功但缺某个字形 → 由 `Font::fallbacks` 或平台的 glyph fallback 换 face 绘制。文档明确说：*"glyph fallback may draw that character in another face"*，且 `Font::fallbacks` **不能**让一个不存在的主 family 变得可用。
- 自检：`cx.text_system().all_font_names()` 列出 GPUI 当前能看到的 family（含 `add_fonts` 注册的），但「列出了」不等于「有你要的字形/字重」。
- 缺字回调：`App::on_missing_glyphs(callback) -> Subscription`，返回 `MissingGlyph::grapheme()` / `font_class()`。文档注明这是**加载提示而非完整清单**，且 Canvas fallback 已能画出的字不会上报（桌面端是否同样行为「未确认」）。

### 3.2 打包字体

```rust
cx.text_system()
    .add_fonts(vec![Cow::Borrowed(
        include_bytes!("../fonts/SourceHanSansSC-Regular.otf").as_slice(),
    )])
    .expect("Failed to load fonts");
```

- **必须在第一帧之前**调用（开窗前、任何文本测量前）。
- family 名用**字体文件内部的名字**，可能与文件名不同（文档举例：`Inter-Regular.ttf` 内部叫 `Inter Variable`）。
- 每个需要用到字重/斜体都要单独注册，一个 Regular 不代表有 Bold。
- 已经开窗后再注册：`add_fonts` 会失效字体解析与行布局缓存，但需 `cx.refresh_windows()` 才会重排。
- 字体体积直接进二进制（`include_bytes!`）；仓库 web gallery 用 42KB 的思源黑体子集做示例，源字体约 1.2MB。
- 许可证要随应用分发：思源黑体/Noto Sans SC 为 SIL OFL，可再分发（**这是项目侧判断，非 gpui 文档**）。

### 3.3 字号与行高

- 全局：`Theme::update(cx, |t| { t.font_size = px(18.); })`。
- **`font_size` 同时是缩放开关**：`Root` 会调 `window.set_rem_size(cx.theme().font_size)`，所有 rem 尺寸跟着变（[docs/fonts](https://gpui-kit.com/docs/fonts)、[docs/style](https://gpui-kit.com/docs/style) 的 "Theme and scale"）。
- 元素级：`.font_family(..)`、`.text_size(px(..))`、`.font_weight(..)`、`.line_height(..)`（<https://gpui-kit.com/docs/style> 文本方法表）。
- 结构化：`TypographyTokens` 的 `TextStyleToken { size, line_height, weight }` 可作为「语义字号档」直接取用。

### 3.4 Windows 中文字体的实践结论

- **主 UI family**：`Microsoft YaHei UI`（Win7+ 自带，中英文混排最稳）；退路 `Microsoft YaHei` / `Segoe UI`。用 family 名直取，无需打包。
- **思源黑体默认不预装**（Windows 只自带雅黑/等线等）。要保证视觉一致，必须打包子集或全量。
- **等宽**：默认 Consolas **无中文字形**，中文会落到 fallback face（通常是雅黑），造成中英宽度/基线不一致。中文日志/表格建议 `Sarasa Mono SC`（须打包）或接受混排。
- 字号档位建议（结合现有 `src/resource/dimens.rs` 的 10/12/14/18/24）：自建 6 档，不套用 base 的 12/14/16/18/20。
- 中文行高经验值 1.5~1.6×（设计建议，非文档）。
- **未确认**：DirectWrite 对同一 family 多语言名（如「微软雅黑」vs「Microsoft YaHei」）的匹配细节；gpui 是否内置一条 CJK fallback 链（文档只说「可能换 face 绘制」）。

---

## 4. 图标与资源

### 4.1 底层：gpui 的 `svg` 元素

来源：<https://docs.rs/gpui-pre/latest/gpui/fn.svg.html>、`crates/gpui/src/elements/svg.rs`（zed main）

```rust
pub fn svg() -> Svg
// Svg:
pub fn path(impl Into<SharedString>)        // 走 AssetSource 解析
pub fn external_path(...)                   // 文件路径
pub fn data(&[u8])                          // 直接给 SVG 字节，不需要 AssetSource
pub fn with_transformation(Transformation)   // 只影响绘制，不影响布局/命中区
```

关键实现细节（源码 `paint` 分支）：绘制时把 `style.text.color` 作为**单一 color** 传给 `window.paint_svg(bounds, path, data, transformation, color, cx)`。

- 因此 **gpui 的 SVG 是「单色图标」模型**：颜色由 `text_color` 决定。
- 多色插画/渐变/滤镜 SVG 是否能保留原样 —— **未确认**（API 只暴露一个 color，且 gpui 以 usvg 类渲染器解析路径；Zed 生态的 SVG 资产几乎都是单色图标）。

### 4.2 gpui-kit 的 Icon 与 IconName

来源：<https://gpui-kit.com/component/icon>、<https://gpui-kit.com/docs/assets>

- `Icon::new(IconName::Search)`；`Icon::default().path("icons/my.svg")`；`Icon::default().data(include_bytes!("search.svg"))`。
- 尺寸档：`xsmall/small/medium/large` 或 `with_size(px(20.))`；颜色 `text_color(...)`；旋转 `rotate/transform`。
- `IconName` 只是枚举 → 路径的映射：`IconName::Accessibility.path() == "icons/accessibility.svg"`。
- 默认 `Assets` 只嵌 **101 个** component 图标（`crates/assets/default-icons.txt`）；`IconName::ALL` 有 **1830** 个名字但**不等于**都能从当前 source 加载。
- `AllAssets` 才会嵌入全部 1830 个（+1.02MiB）。
- 应用自定义资源需要自己实现 `AssetSource`（`load` + `list`），用 `rust-embed` 嵌入目录，`with_assets(AppAssets)` 在开窗前注册；`load` 对未知路径的返回语义要与默认 `Assets` 对齐（默认 source 对未知路径返回 Err，所以要先查自己的 source 再 fallback）。

### 4.3 能否替换为自研图标集？

**能，三条路，按侵入程度排序：**

1. **完全不用 IconName**（推荐）：自研 `icons/` 目录 + `rust-embed` 的 `AssetSource`，绘制用 `svg().path("icons/x.svg").text_color(...)`，或 `Icon::default().path(...)`。与 gpui-component 零耦合。
2. **同名替换**：README 明确写了 *"To ship your own icons instead, leave that feature out and name the SVG files as defined in IconName"*——关掉 `assets` feature，在自己的 `AssetSource` 里按 `icons/<lucide-name>.svg` 放自研 SVG。适合「保留部分 Lucide 名称」的过渡期。
3. **只关 feature 不换源**：**会出事**。gpui-component 内部若干控件会引用 `IconName` 路径（复选框勾、滚动条箭头、清空按钮等），source 缺失时它们会渲染空白。要么保留 `Assets`，要么不用 component。

**现有 14 个 SVG 的迁移**（`assets/image/icon_*.svg`）：

- 放入 `assets/icons/`，`#[derive(RustEmbed)] #[folder = "./assets"] #[include = "icons/**/*.svg"]`，键为 `icons/icon_add.svg` 这类**相对嵌入根的路径**（不是进程工作目录，也不是 URL）。
- 或最省事：`Icon::default().data(include_bytes!("../../assets/image/icon_add.svg"))`，零 AssetSource。
- 建议统一到 24×24 视框、单色（`currentColor` 无效，用 `text_color` 着色）、stroke 1.5~2，与 Lucide 网格对齐，后续可直接复用 Lucide 名字。

---

## 5. DPI 与缩放

来源：<https://gpui-kit.com/docs/geometry>、<https://gpui-kit.com/docs/window>

- **布局单位**：`Pixels(f32)` = **逻辑像素**，不是物理像素。`Pixels::scale(f)` → `ScaledPixels`；`DevicePixels` 是整数物理像素。
- **长度类型**：
  - `px(12.)` → 固定像素
  - `rems(1.5)` → 基于 root rem（= 主题 `font_size`）
  - `relative(0.5)` → 父容器百分比
  - `auto()` → 交给布局引擎
- **缩放**：`window.scale_factor()` 把逻辑像素换算成物理像素，**2.0 表示 1 逻辑像素 = 2×2 设备像素**；窗口跨显示器时可能变化。文档明确：*"Do not multiply GPUI layout sizes by it; use it at a boundary that actually needs device pixels"*。
- 内部设备像素对齐由 `window.rs` 的 `ScaledPixels` / `round_to_device_pixel` / `snap_stroke` / `snap_border_widths` 完成。
- **Windows 125% / 150%**：`scale_factor = 1.25 / 1.5`；逻辑布局尺寸**不变**，栅格与线宽由后端按比例对齐（1px 边框在 1.25 下会被 snap，可能呈现 1 或 2 物理像素的差）。
- 截图里「同一窗口换显示器后字号没变、边界变粗」属预期。
- **未确认**：gpui 在 Windows 上设置的进程 DPI awareness 级别（Per-Monitor V2 等）未在文档中给出；也不确定 `WindowControlArea` 是否触发 Win11 Snap Layouts 的悬停浮层。

---

## 6. 窗口外观（自绘 vs 系统标题栏）

来源：<https://gpui-kit.com/component/title-bar>、docs.rs `WindowOptions` / `TitlebarOptions` / `WindowControlArea`

### 6.1 隐藏系统标题栏

`TitlebarOptions`（<https://docs.rs/gpui-pre/latest/gpui/struct.TitlebarOptions.html>）：

```rust
pub struct TitlebarOptions {
    pub title: Option<SharedString>,
    pub appears_transparent: bool,   // "Should the default system titlebar be hidden
                                     //  to allow for a custom-drawn titlebar? (macOS and Windows only)"
    pub traffic_light_position: Option<Point<Pixels>>, // macOS
}
```

配置方式：

```rust
WindowOptions {
    titlebar: Some(TitlebarOptions { appears_transparent: true, ..Default::default() }),
    ..Default::default()
}
```

`WindowOptions` 其余相关字段：`window_bounds`、`window_min_size`、`is_resizable`、`is_minimizable`、`focus`、`show`、`kind`、`window_decorations`（**仅 X11/Wayland**）、`app_owns_titlebar_drag`（**仅 macOS**）。

### 6.2 拖拽 / 最小化 / 最大化 / 关闭

- **推荐：交给系统命中测试。** `WindowControlArea`（<https://docs.rs/gpui-pre/latest/gpui/enum.WindowControlArea.html>）：

  ```rust
  pub enum WindowControlArea { Drag, Close, Max, Min }
  ```

  元素上挂 `.window_control_area(WindowControlArea::Drag)`（`crates/gpui/src/elements/div.rs` 中 `Interactivity` 的 fluent 封装）。系统据此处理窗口拖动、双击、最小化/最大化/关闭，**保留 aero snap 等原生行为**。
- **手动 API 兜底**（已从 gpui 源码确认存在）：
  - `window.start_window_move()`（拖拽）
  - `window.minimize_window()`
  - `window.zoom_window()`
  - `window.remove_window()`
  - `window.titlebar_double_click()`
  - `window.is_maximized()` / `window.is_fullscreen()` / `window.window_bounds()`
  - `window.on_window_should_close(cx, cb)` 拦截关闭（未保存确认流）
  - `window.set_window_title(&str)`
- **gpui-component 的 `TitleBar` 现成实现**（仅作参考）：
  - `TitleBar::window_options()` 一站式返回可用 `WindowOptions`；或 `TitleBar::title_bar_options()` + `app_owns_titlebar_drag: true`。
  - Windows：自绘 3 个控制按钮（固定宽 **34px**），左内边距 **12px**，`TITLE_BAR_HEIGHT = 34px`，内部用 `WindowControlArea`。
  - macOS：用系统红绿灯，`traffic_light_position = (9,9)`。
  - Linux：自己处理事件，支持 `on_close_window`。

### 6.3 取舍（判断）

| | 系统标题栏 | 自绘标题栏 |
|---|---|---|
| 成本 | 0 | 需自画 + 处理拖拽/双击/最大化状态 |
| 视觉统一 | 割裂（系统色跟随 Win 强调色） | 完全统一 |
| 原生能力 | Snap、Aero Shake、高对比度 | 取决于是否用 `WindowControlArea`（用了基本保留） |
| 本项目 | 不满足「自研视觉」 | 推荐 |

**推荐做法**：自绘 32~36px 标题栏，**拖拽区与三个按钮都用 `WindowControlArea`**，仅在需要自定义关闭确认时叠加 `on_window_should_close`。不要手写 `start_window_move` 除非要做「拖拽分离出新窗口」。

---

## 7. 自研 token 落地建议

### 7.1 结构

```
src/ui/tokens.rs        // 唯一真源：primitive palette + semantic tokens
src/ui/theme.rs         // 装载：写入 gpui_base::Theme.tokens；明暗切换
src/ui/widgets/*.rs     // 消费 tokens 的自绘 widget
```

- 用 `gpui_base::Theme` 作为运行期容器（已是 `Global`，所有元素 `cx.theme()` 可取）。
- **不要把 `gpui_component::Theme` 拉进来**：它的 `ThemeColor` 是 400+ 组件级 token，会让设计系统反向被组件库定义。
- 自研结构建议直接照抄 base 的五个分组（colors/radius/spacing/typography/shadow），另加两组 base 没有的：
  - `motion: { fast, base, slow, ease_out, ease_in_out }`
  - `metrics: { border, focus_ring, control_h, icon }`
- 序列化成 JSON 存 `assets/themes/*.json`，`serde` 反序列化后写入 `Theme.tokens`；不依赖 `ThemeRegistry`。

### 7.2 token 档位（对齐现有 `dimens.rs`）

| 组 | 建议档位 |
|---|---|
| 字号 | 10 / 12 / 14 / 16 / 20 / 24（沿用现状 5 档 + 正文 16） |
| 行高 | 1.55×（10→16、12→18、14→22、16→24、20→30、24→36） |
| 间距 | 2 / 4 / 6 / 8 / 12 / 16 / 24 / 32 |
| 圆角 | 2 / 4 / 6 / 8 / 12 / full（对齐 base） |
| 阴影 | sm / md / lg 三档，`ShadowTokens::elevations()` 已给基线 |
| 颜色 | 语义名而非组件名：`bg` / `surface` / `surface_raised` / `border` / `border_strong` / `text` / `text_muted` / `text_inverted` / `accent` / `accent_hover` / `accent_active` / `danger` / `warning` / `success` / `selection` / `overlay` |
| 业务色 | `git_added/modified/deleted/renamed/copied/unmerged/untracked` 作为**语义扩展**保留（来自现有 `colors.rs`），不塞进 base 的 20 色 |

### 7.3 单位策略

- **文字字号与间距用 `rems()`**：主题 `font_size` 一变，整体等比缩放（GPUI 的 zoom 语义）。
- **控件尺寸、边框、图标、圆角用 `px()`**：避免缩放时行高抖动、1px 线消失。
- 不要用 `scale_factor()` 参与布局计算。

### 7.4 字体策略

- 主 UI：`Microsoft YaHei UI`（不打包，装机率最高）。
- 若要跨机一致：打包 `SourceHanSansSC`（Regular + Medium/Bold 两个 face）子集，`add_fonts` 在 `open_window` 前调用。
- 等宽：`Consolas` 仅用于纯 ASCII（PID、哈希、路径）；含中文的表格列改用 UI 字体或打包 Sarasa Mono SC。

---

## 8. 已知坑

1. **两个 `Theme` 同名**：`gpui_base::Theme` 与 `gpui_component::theme::Theme`，同时 `use` 必须 alias。
2. **`Theme` 是 `Global` 单例**，不是 per-window；多窗口只能共享一套。
3. **`#[non_exhaustive]`**：不能用结构体字面量构造 `Theme` / token 结构，只能 `default()` 后逐字段改；跨 crate 时字段新增会静默保留默认值。
4. **`font_size` 兼任 zoom**：`Root` 用 `set_rem_size(font_size)`，改字号会同时改所有 rem 尺寸（间距/宽度）。想只放大文字、不动布局，必须全用 `px()`——但那就失去了缩放能力，需要二选一。
5. **`add_fonts` 时序**：必须第一帧前；已开窗要 `refresh_windows()`。family 名以字体文件内部名为准。
6. **缺字形不报错**：中文出现方块只能肉眼验收；`on_missing_glyphs` 只是提示，不是完整清单。
7. **字体变化会改布局**：不同 face 的 advance/ascent 不同，换字体后换行、控件高度、光标位置都会变（文档专门有一节 "Font changes affect layout"）。
8. **SVG 是单色模型**：颜色来自 `text_color` 传进 `paint_svg`；多色/渐变图标表现未确认，设计阶段应假定「图标必须单色」。
9. **关掉 `assets` feature 会让 gpui-component 内部图标空白**（复选框、清空按钮等）。要么保留默认 `Assets`，要么彻底不用 component。
10. **`all_font_names()` 只证明 family 存在**，不证明字重/字形齐全。
11. **自绘标题栏不挂 `WindowControlArea` 就不可拖动**；手写按钮会丢原生最大化/贴靠行为。
12. **gpui-component 的 34px 标题栏/34px 按钮宽是写死的**，自研必须自己定 `--titlebar-h`。
13. **`WindowDecorations` 只对 X11/Wayland 生效**，Windows 无边框走的是 `titlebar.appears_transparent`。
14. **`ThemeRegistry::watch_dir` 属于 component 层**；走 base-only 需自己实现 JSON 热加载。
15. **未确认项**：Windows DPI awareness 级别、Win11 Snap Layouts 是否被 `WindowControlArea::Max` 触发、多色 SVG 支持程度、`.SystemUIFont` 在 Windows 具体映射到哪个 family（文档只说「系统 UI 字体」，未给名字）。

---

## 来源清单

- gpui-kit 文档首页 / 架构分层：<https://gpui-kit.com/docs/>
- Fonts：<https://gpui-kit.com/docs/fonts>
- Style（rem / 文本方法）：<https://gpui-kit.com/docs/style>
- Geometry（Pixels / ScaledPixels / rem / Hsla）：<https://gpui-kit.com/docs/geometry>
- Window（scale_factor / remove_window / on_window_should_close）：<https://gpui-kit.com/docs/window>
- Icons & Assets（AssetSource / rust-embed / icon_assets!）：<https://gpui-kit.com/docs/assets>
- Icon 组件：<https://gpui-kit.com/component/icon>
- Theme（component）：<https://gpui-kit.com/component/theme>
- TitleBar：<https://gpui-kit.com/component/title-bar>
- `gpui_base::Theme`：<https://docs.rs/gpui-base/latest/gpui_base/struct.Theme.html>
- `theme_tokens` 源码：<https://docs.rs/gpui-base/latest/src/gpui_base/theme_tokens.rs.html>
- `gpui_component::theme::Theme`：<https://docs.rs/gpui-component/latest/gpui_component/theme/struct.Theme.html>
- `ThemeConfig`：<https://docs.rs/gpui-component/latest/gpui_component/theme/struct.ThemeConfig.html>
- `WindowOptions` / `TitlebarOptions` / `WindowControlArea`：docs.rs/gpui-pre/latest/gpui
- `svg()`：<https://docs.rs/gpui-pre/latest/gpui/fn.svg.html>；`crates/gpui/src/elements/svg.rs`（zed main）
- 仓库 README / 主题目录 / window_title 示例：<https://github.com/longbridge/gpui-kit>
