# 01 · gpui-kit 能力基线与定制边界（research 结果）

- 调查日期：2026-11-11
- 工单：[`issues/01-gpui-kit-capability-baseline.md`](../issues/01-gpui-kit-capability-baseline.md)
- 来源级别：crates.io API（元数据/依赖）、gpui-kit.com 官方文档、GitHub `main` 源码、docs.rs（`gpui-pre` 0.3.12 API）
- 约束：只读调查。未修改 `Cargo.toml`、未安装依赖、未改源码。

---

## 结论摘要

1. **依赖形态可用**：只引一个 `gpui-kit = "0.9.1"`（Apache-2.0）即可获得 GPUI + gpui-base + gpui-component + 默认图标。当前最新版 **0.9.1（2026-11-09 发布）**，精确绑定 **`gpui-pre = =0.3.12`**（Zed GPUI 的快照发布名，不是分支实现）。
2. **分层清晰且可裁剪**：`gpui-kit` 默认特性 `["component", "assets"]`；`default-features = false` 时只剩 **GPUI + gpui-base**，`gpui_kit::init` 自动落到 `gpui_base::init`，`open_window` 仍可用。→ 与项目「自研视觉、只借行为」的策略天然匹配。
3. **Windows 是一等公民**：要求 Windows 10+、VS2022 C++ 工作负载（MSVC + Windows SDK）、CMake、MSVC Rust 工具链；文档未要求额外安装 DirectX/WebView2。GPUI 本身在 Windows 用 Win32 + DirectWrite（文字），渲染需要 **DX11 兼容 GPU**（Zed 文档口径，Kit 文档未复述）。
4. **启动模型简单**：`application().with_assets(..).run(|cx| { init(cx); open_window(opts, cx, |_, cx| cx.new(View::new)) })`；`open_window` 总会套一层 Base `Root`（承接 dialog/sheet/notification 等 overlay）。
5. **窗口参数够用**：`WindowOptions` 支持初始 bounds、最小尺寸、可缩放、`titlebar.appears_transparent`（Windows/macOS 隐藏系统标题栏做自绘）、`app_id`。**但 `WindowOptions.icon` 文档标注仅 X11 生效**，`Window` 上也没有 `set_window_icon` → Windows 任务栏/EXE 图标需走可执行文件资源，目前**未确认** Kit 提供运行时方案。
6. **状态模型 = Entity 持久化 + 每帧重建元素树**：`Entity<T>`（可为纯 model，也可实现 `Render` 成为 View）+ `Context<Self>`（`notify`/订阅/任务）+ `Window`（焦点、派发、绘制、窗口控制）+ `App`（全局/开窗/绑定快捷键）。与 iced 的 `State + Message + update + view` 是**结构性同构**，但消息从「单一枚举」变为「方法 + 类型化 Event」。
7. **交互模型完整**：`actions!` / `#[derive(Action)]` + `KeyBinding::new(keys, action, Some("Context"))` + `cx.bind_keys` + `.track_focus/.key_context/.on_action`；capture→bubble 两阶段传播，`cx.propagate()`/`cx.stop_propagation()`；焦点陷阱 `.focus_trap`；AccessKit 无障碍内建。
8. **定制边界（关键结论）**：
   - **颜色/圆角/字号/字体/明暗**可通过 `Theme` 全面换肤（含 JSON 主题与 `ThemeRegistry`，20+ 内置主题）。
   - **组件内部尺寸/间距是代码常量**（`sizing.rs` 的 26/30/32/40px 行高、`input_px/py`；`TitleBar` 34px 高、34px 控制按钮、12px 内边距），只能按 `Size::{XSmall,Small,Medium,Large,Size(px)}` 选档或在外层追加样式，**不能逐部件重排**。
   - **「只用 gpui-base 自建视觉 + 复用 gpui-component 行为」不成立**：component 的视觉与结构在同一套类型里，未暴露可替换的「皮肤 trait」。可复用行为的方式是改用 **gpui-base 的无样式原语**（Button/Input/Select/Table/Tree/Dialog/Sheet/NavStack…），它们本就是 component 的下层。
   - 对本项目的建议基线：`default-features = false`（GPUI + base，可选 `assets`），自研 token；确需复杂件（虚拟表格/树/停靠/代码编辑器）时再单独评估是否引入 component。

---

## 1. crate 分层与版本事实

### 1.1 分层职责（官方文档）

| crate | 定位（原文摘要） | 何时用 |
|---|---|---|
| `gpui` | 底层 UI 运行时：entity 模型、窗口、element、布局、渲染 | 不直接依赖 |
| `gpui-kit` | 应用入口，重导出 GPUI，并聚合 Base/Component/Assets | 应用只依赖它 |
| `gpui-base` | 无样式行为、受控状态、焦点、overlay、虚拟列表、dock 基础设施、语义设计 token | 自建设计系统 |
| `gpui-component` | 完整带样式组件库（文档称 75+，crates.io 描述写 60+）、主题、数据表格、dock、代码编辑器 | 要现成控件 |
| `gpui-shell` | Rust 宿主 + JS 扩展运行时（QuickJS / WebView），按能力授权 | 本项目**不需要** |

来源：<https://gpui-kit.com/docs/>、<https://github.com/longbridge/gpui-kit#framework-architecture>、<https://gpui-kit.com/base>。

依赖方向单向：`gpui-component` → `gpui-base`；两层都可被应用直接使用（<https://gpui-kit.com/base>）。

### 1.2 版本 / License / 发布状态

| crate | crates.io 最新版 | 发布时间 | License | edition | `rust-version` |
|---|---|---|---|---|---|
| `gpui-kit` | **0.9.1** | 2026-11-09 | Apache-2.0 | 2024 | 未声明（`null`） |
| `gpui-base` | 0.9.1 | 2026-11-09 | Apache-2.0 | 2024 | 未声明 |
| `gpui-component` | 0.9.1 | 2026-11-09 | Apache-2.0 | 2024 | 未声明 |
| `gpui-shell` | 0.9.1 | 2026-11-09 | Apache-2.0 | 2024 | 未声明 |

- 0.9.0 发布于 2026-11-02，0.9.1 与之相隔 7 天；更早 0.8.1（10-26）、0.7.x…可见**发版节奏非常快**。
- 所有 crate 均已正式发布到 crates.io（非 git 依赖）。
- 文档 prose 采用 CC BY 4.0，**代码与示例为 Apache-2.0**（<https://github.com/longbridge/gpui-kit#license>）。
- 来源：<https://crates.io/api/v1/crates/gpui-kit>、<https://crates.io/api/v1/crates/gpui-base>、<https://crates.io/api/v1/crates/gpui-component>、<https://crates.io/api/v1/crates/gpui-shell>。

### 1.3 绑定的 GPUI 版本

`gpui-kit` 0.9.1 的实际依赖（crates.io 依赖表）：

```
gpui-pre            = 0.3.12   （精确 pin，package 名）
gpui-pre-platform   = 0.3.12    features: font-kit, x11, wayland, runtime_shaders
gpui-pre-macros     = 0.3.12
gpui-pre-web        = 0.3.12   （仅 wasm target）
gpui-base           ^ 0.9.1
gpui-component      ^ 0.9.1    （可选，默认开启）
gpui-kit-assets     ^ 0.9.1    （可选，默认开启）
```

- `gpui-pre` 是 **Zed GPUI 在 crates.io 上的快照发布名**（同一套源码，仅改名/对齐版本），不是另一个渲染实现。官方明确：「a newer `gpui-pre` snapshot does not by itself mean that the current GPUI Kit release supports it」。
- 源码 `Cargo.toml` 注释说明必须**整套快照一起升**，并用 `script/check-gpui-pin.ts` 在 CI 检查精确 pin。
- 小瑕疵：部分文档页仍引用 `gpui-pre` **0.3.11** 的链接/描述（如 Window 页），而 Kit 0.9.1 实为 0.3.12；以依赖表与 `focus`/`action` 页（已写 0.3.12）为准。

来源：<https://crates.io/api/v1/crates/gpui-kit/0.9.1/dependencies>、<https://github.com/longbridge/gpui-kit/blob/main/Cargo.toml>、<https://gpui-kit.com/docs/installation#why-the-dependency-is-named-gpui-pre>。

### 1.4 特性开关（影响裁剪策略）

`gpui-kit` 特性（源码 <https://github.com/longbridge/gpui-kit/blob/main/crates/kit/Cargo.toml>）：

| 特性 | 作用 |
|---|---|
| `default = ["component", "assets"]` | 带样式组件 + 默认 Lucide 图标集 |
| `component` | 启用 `gpui_kit::component`（同时初始化 base） |
| `assets` | 启用 `gpui_kit::assets`（101 个默认图标） |
| `gpui-fast` | 换用 GPUI Fast 后端（渲染/布局/平台整体切换），**默认不启用** |
| `test-support` | headless 窗口 UI 集成测试（`#[gpui_kit::test]`） |
| `inspector` / `profiler` / `syntax` 相关 | 调试、性能、tree-sitter/syntect 高亮 |

`crates/kit/src/lib.rs` 的模块表明确写死：`gpui_kit::*` = GPUI（always）、`base`（always）、`component`（feature）、`assets`（feature）。`init()` 在关闭 component 时调用 `gpui_base::init`。

### 1.5 MSRV

- 四个 crate 的 crates.io 元数据均**未声明 `rust-version`**。
- 安装文档要求 **Rust 1.92 或更高**（原因：Linux 侧 GPUI 平台依赖链中的 `oo7 0.6.0`）。
- 本机实测：`rustc 1.99.1 (2026-10-13)`，默认 `stable-x86_64-pc-windows-msvc` → 满足要求（本地环境事实，非文档）。
- 结论：**官方基线 1.92；crate 层 MSRV 未声明**，如需精确下限需实测。

来源：<https://gpui-kit.com/docs/installation#rust-and-cargo>。

---

## 2. Windows 支持程度

### 2.1 官方要求（Windows 标签页原文要点）

- 操作系统：**Windows 10 或更高**
- **Visual Studio 2022 Build Tools 或 Community**，需勾选 **Desktop development with C++**（含 MSVC 与 Windows SDK）
- Rust 工具链必须是 **MSVC**，不能用 GNU
- **CMake** 需在 `PATH`
- 未列 DirectX / WebView2 / 其他运行时安装步骤

来源：<https://gpui-kit.com/docs/installation#platform-requirements>。

### 2.2 渲染与文字后端

- GPUI README（Zed 仓库）：`gpui_platform` 在 **Windows 无需任何 feature**；**Windowing 用 Win32，文字用 DirectWrite**；`font-kit` 在 Windows 无效果。
- Zed 官方 Windows 文档：**需要 DirectX 11 兼容 GPU**（Zed 的 Windows 渲染后端基于 D3D11）。
  - 这是 GPUI 层的运行时要求；**gpui-kit 文档未提**，属于按上游推断（可信但非 Kit 文档承诺）。
- `gpui-fast` 特性另有 `windows-manifest-provided-by-host` 之类约定（Fast 后端专属），默认不涉及。

来源：<https://raw.githubusercontent.com/zed-industries/zed/refs/heads/main/crates/gpui/README.md>、<https://zed.dev/docs/windows>。

### 2.3 已知限制（与 Windows 相关）

| 项 | 事实 | 来源 |
|---|---|---|
| 自绘标题栏 | `TitlebarOptions.appears_transparent` 标注 **macOS 与 Windows only**；Linux 用 `WindowOptions.window_decorations` | docs.rs `TitlebarOptions` / `WindowOptions` |
| `TitleBar` 组件成熟度 | 文档标记 **Platform-dependent**；Windows 下用 `WindowControlArea` 做系统集成，控制按钮**固定 34px 宽**，左内边距 12px，`TITLE_BAR_HEIGHT = 34px` | <https://gpui-kit.com/component/title-bar> |
| 窗口图标 | `WindowOptions.icon` 字段说明为 **「Icon image (X11 only)」**；`Window`（0.3.12）无 `set_window_icon` 方法 | docs.rs `WindowOptions`、`Window` |
| `window_decorations` | 说明「on X11 and Wayland」，Windows 不适用 | docs.rs `WindowOptions` |
| WebView2 | 仅 `gpui-shell` 的 `webview` 特性（`wry`）需要；本项目不用 | crates.io `gpui-shell` 特性表 |
| 交叉编译 | 文档只给原生 MSVC 路径；无 mingw/GNU 支持说明 | 安装文档 |

> 关于「无边框标题栏 + 自绘」：GPUI 在 Windows 上的推荐路径是 `appears_transparent: true` + 自己画标题栏（`TitleBar` 或自建，拖动可用 `Window::start_window_move`，见 `Window` 文档的 `app_owns_titlebar_drag` 说明与窗口拖动 API）。

---

## 3. 应用启动方式与窗口参数

### 3.1 启动四步

```rust
gpui_kit::application()          // 创建平台 Application（desktop）
    .with_assets(...)           // 注册应用级 AssetSource（图标/图片）
    .run(|cx| {                 // &mut App
        gpui_kit::init(cx);     // 初始化已启用层（component::init 或 base::init），必须一次，且在开窗前
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| MyView::new(window, cx))   // 返回内容 View，不要返回 Root
        }).expect("open window");
    });
```

事实点：
- `open_window` 内部把内容 View 包进 **`gpui_kit::base::Root`**，由 Root 托管 overlay（dialog/sheet/notification），返回 `(AnyWindowHandle, Entity<V>)`。
- `init(cx)` 必须在 `open_window` 之前调用；它同时注册 component 的快捷键与主题。
- `with_assets` 只接受**一个**应用级 `AssetSource`；默认 `Assets` 含 101 个组件图标；要加自定义图标需实现 `AssetSource` 做组合（或 `icon_assets!` 宏）。仅加依赖**不会**注册任何资源。
- 单窗口关闭不会自动退出；文档给出的模式是：`window.on_window_should_close` 拦截 + `cx.on_window_closed` 里检查 `cx.windows().is_empty()` 后 `cx.quit()`。

来源：<https://gpui-kit.com/docs/getting-started>、<https://gpui-kit.com/docs/window#open-and-own-a-window>、<https://gpui-kit.com/docs/window#window-lifetime>、<https://gpui-kit.com/docs/assets>、<https://github.com/longbridge/gpui-kit/blob/main/crates/kit/src/lib.rs>。

### 3.2 `WindowOptions` 全字段（gpui-pre 0.3.12）

| 字段 | 类型 | 用途 / 限制 |
|---|---|---|
| `window_bounds` | `Option<WindowBounds>` | `Windowed/Maximized/Fullscreen(Bounds<Pixels>)`；`Maximized/Fullscreen` 的 bounds 是**还原尺寸** |
| `titlebar` | `Option<TitlebarOptions>` | `title`, `appears_transparent`（macOS/Windows）, `traffic_light_position`（macOS） |
| `focus` / `show` | `bool` | 创建时是否聚焦 / 是否显示 |
| `kind` | `WindowKind` | 窗口类型 |
| `is_resizable` / `is_minimizable` / `is_movable` | `bool` | 可缩放 / 可最小化 / 可拖动 |
| `window_min_size` | `Option<Size<Pixels>>` | **最小尺寸** |
| `window_decorations` | `Option<WindowDecorations>` | `Server`/`Client`，仅 X11/Wayland |
| `icon` | `Option<Arc<RgbaImage>>` | **仅 X11** |
| `app_id` | `Option<String>` | 应用标识（桌面环境分组用） |
| `window_background` | `WindowBackgroundAppearance` | 背景呈现方式（透明/不透明等） |
| `tabbing_identifier` | `Option<String>` | macOS 原生标签页分组 |
| `inactive/low_power/thermal_frame_interval` | `Option<Duration>` | 帧率节流（默认约 30fps） |
| `use_display_p3`, `display_id`, `app_owns_titlebar_drag` | — | 色彩、显示器、macOS 标题栏拖动归属 |

尺寸构造：`Bounds::new(origin: Point<Pixels>, size: Size<Pixels>)`，字段 `origin`/`size` 均公开；`WindowBounds::Windowed(bounds)`。
来源：<https://docs.rs/gpui-pre/0.3.12/gpui/struct.WindowOptions.html>、<https://docs.rs/gpui-pre/0.3.12/gpui/struct.TitlebarOptions.html>、<https://docs.rs/gpui-pre/0.3.12/gpui/enum.WindowBounds.html>、<https://docs.rs/gpui-pre/0.3.12/gpui/struct.Bounds.html>。

> 注：`WindowOptions` 实现了 `Default`（文档示例统一用 `WindowOptions::default()`），因此可用 `..Default::default()` 做增量配置。

### 3.3 资源注册

- 图标：`gpui_kit::assets::Assets`（默认 101 个 SVG，Lucide 1.43）；`AllAssets` 会内嵌 1,830 个 SVG（+约 1 MiB）；自定义图标实现 `AssetSource` 组合，先查自定义源再回退 `Assets`（默认源对未知路径返回错误）。
- 字体：桌面端可直接用系统已安装字体名（Windows 走 DirectWrite）；主题默认 UI 字体 `.SystemUIFont` 16px、等宽 Windows 为 `Consolas` 13px；通过 `Theme::update` 改 `font_family` / `font_size` / `mono_font_family` / `mono_font_size`。
- 图片：走同一套 `AssetSource`（项目现有 `assets/image/*.svg` 可迁为自定义 AssetSource 的 key 前缀）。

来源：<https://gpui-kit.com/docs/assets>、<https://gpui-kit.com/docs/fonts>。

---

## 4. 状态模型：Entity / Context / Window / App

### 4.1 四类上下文职责

| 类型 | 作用域 | 能做什么 | 不能做什么 |
|---|---|---|---|
| `App` | 整个应用 | Globals、`cx.new` 建 Entity、开窗、`bind_keys`、应用级 Action/任务 | 没有窗口焦点/绘制状态 |
| `Window` | 单个系统窗口 | 焦点（focus/blur/focus_next）、`dispatch_action`、`refresh`、`defer`、`spawn`、`on_next_frame`、`set_window_title`、几何（bounds/viewport_size/scale_factor） | 跨 `await` 持有（临时借用）；不持有业务状态 |
| `Context<T>` | 当前正在更新的 `Entity<T>` | `cx.notify()`、`cx.listener`、`subscribe/observe`、`emit`、`spawn/spawn_in`、`defer_in` | 在回调里对同一 Entity 再 `update` |
| `Entity<T>` | 一份带身份的共享状态 | `read(cx)` / `update(cx, ..)` / `downgrade()`；`T: Render` 时可直接作为 View 放进元素树 | 不直接渲染；克隆是句柄克隆 |

`AsyncApp` / `AsyncWindowContext` 是 `await` 之后重入 `App` / `Entity+Window` 的句柄，`update_in` 失败表示对象已释放。

来源：<https://gpui-kit.com/docs/context>、<https://gpui-kit.com/docs/entity>、<https://gpui-kit.com/docs/window>。

### 4.2 页面如何定义

- 页面 = 实现 `Render` 的 `Entity<T>`（持久 View），`fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement`。
- 每次重绘**重建元素树**；持久状态留在 Entity 字段里（输入框文本等需要 `Entity<InputState>` 这类子状态）。
- 复用的小部件用 `RenderOnce`（按值构造、无长期身份）；需要跨帧元素的局部状态用 `ElementId` / `window.use_keyed_state`。
- 官方架构建议（Coding Guides）：app shell（窗口+feature crate 组合）/ feature crate（model、services、views、commands、dialogs 一个边界）/ app component / gpui-component / gpui-base，依赖指向下层；不要为共享而滥用 Global。

来源：<https://gpui-kit.com/docs/render>、<https://gpui-kit.com/docs/getting-started#a-small-mental-model>、<https://gpui-kit.com/docs/coding-guides>。

### 4.3 跨 Entity 通信与重绘触发

| 需求 | 机制 |
|---|---|
| 让某个 Entity 重绘 | 改状态后 `cx.notify()`（只标脏该 Entity） |
| 让整个窗口重绘 | `window.refresh()`（窗口级变化，如平台状态） |
| 类型化「已发生的事实」 | `impl EventEmitter<MyEvent> for Chat {}` + `cx.emit(MyEvent{..})`；订阅方 `cx.subscribe(&chat, |this, src, ev, cx| { ..; cx.notify() })`，需长期保存返回的 `Subscription` |
| 只需知道「变了」 | `cx.observe(&entity, |this, e, cx| { let v = e.read(cx).x; ... })` |
| 订阅回调里需要 `&mut Window` | `cx.subscribe_in(&entity, window, ...)` |
| 应用级共享 | `Global`（谨慎，官方建议 feature 内部私有） |
| 事件不走焦点 | Event 与 Focus/KeyBinding/Dispatch Path 无关；`emit` 不触发重绘，`notify` 不产生 Event |

来源：<https://gpui-kit.com/docs/event>。

### 4.4 与 iced 的对应关系

当前项目（`src/app.rs`）是 iced 0.14 的 `App { state..., update(Message) -> Task<Message> }` + 每页 `ViewModel<Msg>::update` + `ActivePage` 手写路由。映射：

| iced | gpui / gpui-kit | 说明 |
|---|---|---|
| `App` 根状态 | `AppShell` Entity（实现 `Render`）+ 各页面 `Entity<XxxPage>` | 页面实体常驻，切换只改 `Page` 枚举 |
| `ActivePage` + `Task::map` 路由 | 自建 `enum Page { .. }` + `match`（或 base `NavStack`） | **Kit 无内建路由**；NavStack 提供 push/pop/replace + 转场 + `NavStackEvent`，路由语义仍需自定 |
| `Message` 枚举 | ①直接方法调用 `page.update(cx, \|p, cx\| p.refresh())` ②类型化 `Event` | 不再需要全局单枚举 + `from_xxx` 转换函数 |
| `update(&mut self, msg) -> Task<Msg>` | `fn handler(&mut self, .., cx: &mut Context<Self>)`，内部 `cx.notify()` | 无返回值，副作用即时 |
| `Task<Message>` / `Task::perform` | `cx.spawn` / `cx.spawn_in` / `cx.background_spawn`，得到 `Task<()>`；**Drop 即取消**，需 `.detach()` 才独立运行 | 用 `this.update_in(cx, ..)` 回写状态 |
| `Subscription`（iced） | `cx.subscribe/observe` 返回的 `Subscription`（存字段，Drop 即断） | 生命周期绑定到持有者 |
| `view(&self) -> Element` | `impl Render::render(&mut self, ..)` | 每帧重建 |
| `theme::Palette` / 自定义 style | `Theme` / `ColorTokens` / 自研 token | 见第 6 节 |
| `Element::map` / 组合 | `cx.listener` 闭包 + `Entity` 句柄 | 回调拿到 `&mut Self, &mut Window, &mut Context<Self>` |

页面定义示例（官方语义，非本项目代码）：

```rust
struct DevicePage { devices: Vec<Device>, focus: FocusHandle }
impl Render for DevicePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().track_focus(&self.focus)
            .child(format!("{} devices", self.devices.len()))
    }
}
// 外壳持有：device: Entity<DevicePage>，切页时 match self.page
```

---

## 5. 交互模型：Action / KeyBinding / 事件 / 焦点

### 5.1 Action（命令）

```rust
actions!(fkatool, [RefreshDevices, ConnectWifi]);           // 单元 Action，命名空间 fkatool

#[derive(Action, Clone, PartialEq)]
#[action(namespace = fkatool)]
struct SelectDevice { serial: String }                       // 带数据 Action（需 Clone+PartialEq；要 JSON 键位再加 Deserialize+JsonSchema）

fn on_refresh(&mut self, _: &RefreshDevices, _: &mut Window, cx: &mut Context<Self>) { ...; cx.notify(); }
```

- 一个 Action 可同时被快捷键、按钮、菜单、命令面板触发；按钮走 `window.dispatch_action(Box::new(RefreshDevices), cx)` 或 `focus_handle.dispatch_action(&a, window, cx)`。
- 派发路径 = 焦点元素 → 祖先；`.key_context("X")` 决定哪些绑定可用；`.on_action(cx.listener(..))` 是处理器。
- 传播：**capture**（根→目标，`capture_action`）→ **bubble**（目标→根，`on_action` → 全局 `cx.on_action`）。bubble 处理器默认已停止传播，要让父级继续需 `cx.propagate()`；capture 要截断用 `cx.stop_propagation()`。

来源：<https://gpui-kit.com/docs/action>。

### 5.2 KeyBinding

```rust
cx.bind_keys([KeyBinding::new("ctrl-r", RefreshDevices, Some("Device"))]);  // 必须在 init(cx) 之后
```

- `context: Option<&'static str>`：`None` = 全局；`Some("Device")` 要求焦点路径上存在该 key context。
- 按键串为 `&'static str`，平台判断可用 `cx.platform_info().is_mac()`，`secondary-` 是跨平台修饰键写法。
- 组件库自带的绑定在 `init(cx)` 时注册，应用绑定在其后追加（顺序有意义）。

来源：<https://gpui-kit.com/docs/keybinding>。

### 5.3 焦点

| 操作 | API | 注意 |
|---|---|---|
| 创建句柄 | `cx.focus_handle()` | 默认 `tab_stop = false` |
| 进入 Tab 序 | `cx.focus_handle().tab_stop(true)` | 需显式开启 |
| 挂到元素 | `.track_focus(&handle)` | 仅挂载不聚焦；鼠标按下默认会把焦点移到该元素 |
| 主动聚焦 | `handle.focus(window, cx)` / `window.focus(&h, cx)` | |
| 判断 | `handle.is_focused(window)` / `contains_focused(window, cx)` | 含后代 |
| 焦点陷阱 | `.focus_trap(id, &handle)` | 弹窗/面板内 Tab 循环 |
| 阻止祖先抢焦点 | 内层 mouse down 里 `window.prevent_default()` | |
| 覆盖层关闭后还焦点 | `cx.subscribe_in(&child, window, ..)` + `window.defer(...)` + `window.focus(..)` | 不能在同一 update 里更新同一 Entity |

来源：<https://gpui-kit.com/docs/focus>、<https://gpui-kit.com/docs/window#focus-and-action-dispatch>。

### 5.4 输入事件

- 元素级：`.on_click(cx.listener(...))`、hover/active 样式、`on_mouse_down/up` 等 GPUI 常规事件；原始指针/键盘值在文档里也叫 "event"，与 Entity 间 `Event` 机制**不同**。
- 内部控件要保留焦点时，在其 mouse down 里 `window.prevent_default()`。
- 无障碍：AccessKit role/name/state 内建于交互层。

来源：<https://gpui-kit.com/docs/event#pointer-and-keyboard-input-are-also-events>、<https://gpui-kit.com/docs/action#focus-selects-the-route>。

---

## 6. 定制边界（关键）

### 6.1 分界线一句话

- **gpui-base = 行为 + 状态 + 语义 + token，不预设 padding/颜色/圆角**；primitives 暴露可组合的「部件」（header/trigger/panel、track/indicator/thumb 等）。
- **gpui-component = base 之上的整套视觉**；每个控件把「行为 + 默认外观」打包成 `RenderOnce` builder，通过 variant/size/rounded 等有限旋钮调节。

官方原话：`gpui-component builds on gpui-base`；Base「intentionally have no product-specific padding, colors, or radius」；Base 的每个 primitive 页面都写明「supplies behavior and semantic structure without imposing a product visual language」。改动 Base 的配色只需替换 `ColorTokens`。

来源：<https://gpui-kit.com/base>、<https://gpui-kit.com/base/getting-started>、<https://gpui-kit.com/base/primitives/button>。

### 6.2 可完全换肤的部分（gpui-component）

`Theme` 字段（0.9.1，`#[non_exhaustive]`）：

| 组 | 字段 | 可控内容 |
|---|---|---|
| 颜色 | `colors: ThemeColor`、`tokens: ThemeTokens` | 全部语义色 + 组件 token；支持 CSS 风格 `linear-gradient(...)` |
| 明暗 | `mode: ThemeMode`、`light_theme/dark_theme: Rc<ThemeConfig>` | 明暗切换、按名称加载内置主题（20+ 个 JSON） |
| 字体 | `font_family`（默认 `.SystemUIFont`）、`font_size`（默认 **16px**）、`mono_font_family`、`mono_font_size` | 中文字体（如 `Microsoft YaHei UI`）可在此设置 |
| 圆角 | `radius`、`radius_lg`、`window_radius` | 全局圆角 |
| 视觉开关 | `shadow`、`focus_ring`、`transparent`、`scrollbar_mode` | 阴影/焦点环/滚动条模式 |
| 其它 | `notification`、`list`、`sheet`、`motion`、`cursor_blink` | 通知、列表、抽屉、动效、光标闪烁 |

换肤入口：`Theme::update(cx, |t| ...)`、`current.apply_config(&config)`、`ThemeRegistry::watch_dir(...)` 热加载 JSON。
来源：<https://docs.rs/gpui-component/0.9.1/gpui_component/theme/struct.Theme.html>、<https://gpui-kit.com/component/theme>、<https://gpui-kit.com/docs/fonts>。

### 6.3 硬编码 / 只能选档的部分（证据）

| 位置 | 常量 | 能否改 |
|---|---|---|
| `crates/component/src/sizing.rs` `Size` | 表格行高 `XSmall 26 / Small 30 / Medium 32 / Large 40 px`；单元格 padding `2/4`、`3/6`、`8/12`、`4/8` | 只能选档；`Size::Size(px)` 仅对**部分**方法（如表格行高）生效 |
| 同文件 | `input_px` = 12/10/8/4，`input_py` = 10/8/2/0；`DROPDOWN_LIST_PADDING = 4px` | 代码常量，`Sizable` 只能选档 |
| `crates/component/src/styled.rs` | `FOCUS_RING_WIDTH = 3px`、`FOCUS_RING_OPACITY = 0.5`、`FOCUS_LINE_GAP = 0.125rem`、shadcn 阴影 ink 0.1 | 代码常量 |
| `TitleBar` 组件 | 高度 **34px**、Windows 控制按钮 **34px**/个、左内边距 **12px** | 文档明列为常量 |
| `Button` | `ButtonRounded::{None,Small,Medium,Large,Size(px)}` 可选；内部 focus line、图标与文字间距不对外 | 外层可叠加 `Styled` 方法，内部不可逐件改 |

结论：**颜色/字体/圆角/明暗是「数据」；尺寸/间距/内部结构是「代码」**。因此「完全换肤」只对色彩与字体成立，对版式不成立。

来源：<https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/sizing.rs>、<https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/styled.rs>、<https://gpui-kit.com/component/title-bar>、<https://gpui-kit.com/component/button>。

### 6.4 能否「只用 gpui-base 自建视觉 + 复用 gpui-component 行为」？

**不能按字面实现**：component 没有暴露「皮肤 trait」或「parts 钩子」，其视觉逻辑与类型绑定；`Sizable`/`ButtonVariants`/`ButtonRounded` 只是参数，不是替换点。

**但等价目标可达**：base 已经提供了同样行为的无样式原语，component 就是它们之上的一层皮肤。base 原语目录（节选，共 40+）：

- 输入与选择：`Button`、`Input`、`Textarea`、`Checkbox`、`Switch`、`Radio` / `Radio Group`、`Select`、`Combobox`、`Slider`、`Number Input`、`Otp Input`、`Date Picker`、`Time Field`
- 容器与浮层：`Dialog`、`Alert Dialog`、`Sheet`、`Popover`、`Popup`、`Hover Card`、`Tooltip`、`Toast`、`Accordion`、`Collapsible`、`Tabs`、`Nav Stack`
- 数据展示：`Table`（语义化 header/body/row/cell）、`Tree`（虚拟化层级列表）、`Virtual List`、`Scrollbar`、`Pagination`、`Progress`、`Avatar`
- 布局与工程化：`Resizable`、`Grid Layout`、`Dock`（纯数据布局 + renderer trait）、`Motion`、`History`/`UndoHistory`、`Plot`
- Token：`ColorTokens::light()/dark()` 语义角色（background/foreground/surface/primary/secondary/muted/accent/destructive/border/input/ring/selection 及各自 foreground），`Theme::global_mut(cx).tokens.colors = ...`

对 `FkaTool` 的直接意义：Device/Disk/Runtime 的表格、Prop 的虚拟列表、Repo 的树、各页弹窗，都能在 base 层用「自研样式 + 官方行为」实现；只有 **Editor / Dock / 富文本 / 图表** 这类重组件若自研成本过高，才值得引入 component（并将 `Theme` 调到本项目色板）。

来源：<https://gpui-kit.com/base/primitives>、<https://gpui-kit.com/base/primitives/nav-stack>、<https://gpui-kit.com/base/getting-started>。

### 6.5 两种依赖策略对比

| 策略 | 依赖写法 | 优点 | 代价 |
|---|---|---|---|
| A. 纯 base（推荐基线） | `gpui-kit = { version = "0.9.1", default-features = false, features = ["assets"] }` | 视觉 100% 自研；无 component 主题/尺寸常量干扰；编译面更小；`init` 自动走 `base::init` | 表格/树/编辑器等需自己拼（base 提供行为）；`assets` 只给 `AssetSource` 与 SVG 数据，`Icon` 渲染组件属于 component，base 下需自行绘制 |
| B. base + component | `gpui-kit = "0.9.1"` | 复杂件现成 | 两套主题（`component::Theme` 会投影到 base token）；默认视觉/尺寸需覆盖；升级受更大 API 面影响 |
| C. 全 component | 同上 + 尽量用 component 控件 | 最快出活 | 与「自研视觉」目标冲突，偏离 map 的已锁定决策 |

> 混用 A/B 时注意：`gpui_component::init` 会把当前主题投影到 Base 的 `ColorTokens`；若只用 base，需在明暗切换时自行 `Theme::global_mut(cx).tokens.colors = ColorTokens::dark()`。

---

## 7. 风险与未知

| # | 风险 / 未知 | 影响 | 处置建议 |
|---|---|---|---|
| R1 | **Windows 窗口图标**：`WindowOptions.icon` 仅 X11，`Window` 无 `set_window_icon` | 任务栏/标题栏图标可能只能靠 EXE 资源（`winres`/`embed-resource`），运行时切换未确认 | 施工前做 10 行 spike 验证；备选：资源脚本嵌入 .ico |
| R2 | **无内建路由 / 多页导航** | 10 页 + 子页（Device→Prop/Disk/Runtime）需自建 shell | 自建 `enum Page` 或 base `NavStack`；把 `ActivePage` 语义原样迁移 |
| R3 | **发版极快**（0.9.0→0.9.1 仅 7 天；0.7→0.9 数周） | API/行为漂移，尤其 pin 的 `gpui-pre` 快照 | 锁定 `=0.9.1` 与 Cargo.lock；升级作为独立任务评估 |
| R4 | **组件尺寸不可细调** | 若用 component 做表格/标题栏，34px/32px 等常量会与自制设计冲突 | 走策略 A；确需 component 时接受其密度或用 `Size::Size(px)` 可控项 |
| R5 | **DX11 GPU 要求**（Zed 口径，Kit 未复述） | 老旧机器/虚拟机/RDP 可能白屏；无软件回退说明 | 目标机实机冒烟；必要时记录最低配置 |
| R6 | **中文/DPI 排版未验证** | 默认 16px 基准、`.SystemUIFont`；CJK 字重/行高需实测 | 主题设 `Microsoft YaHei UI`，在 100%/125%/150% 缩放下走查（对应开放问题） |
| R7 | **Debug 构建极慢** | `cargo run` 开发体验差 | 按官方建议在**根** Cargo.toml 加 `[profile.dev.package] gpui-pre/gpui-component/... opt-level = 3` |
| R8 | **`gpui-base::Theme` 与 `gpui-component::Theme` 同名** | 同时引入时易混淆/投影覆盖 | 策略 A 下只出现 base 的 `Theme`；混用时显式限定路径 |
| R9 | **文档与发布版本漂移** | 文档示例仍写 `0.9.0`、部分页引用 `gpui-pre 0.3.11` | 以 crates.io 依赖表 + `main` 源码为准；升级时复核 |
| R10 | **`gpui-shell` 不需要** | 若误启用会引入 QuickJS/WebView2 | 不添加该依赖 |
| R11 | **`use gpui_kit::*` 覆盖 or 宏路径** | 部分 GPUI 宏以 `gpui::` 展开 | 官方已提供 `actions!` / `#[gpui_kit::test]` 等 Kit 版本，按文档用 Kit 宏 |
| U1 | 未确认：Windows 下 `TitleBar` + `appears_transparent` 与 DPI 缩放的实际表现 | 自绘标题栏可能有 1px/缩放假象 | 施工首切片实测 |
| U2 | 未确认：`WindowOptions.icon` 在 Windows 被忽略后，GPUI 是否读取 EXE 图标 | 影响图标方案 | spike 验证 |
| U3 | 未确认：`rusqlite` 连接在 Entity 间共享的具体模式 | 影响 `db.rs` 迁移 | 归工单 02（异步/阻塞命令） |

---

## 8. 最小启动骨架

> 目标：验证「能编译、能开窗、能画一页、能关窗退出」。不涉及业务逻辑。
> 版本以 `gpui-kit 0.9.1`（pin `gpui-pre = 0.3.12`）、Rust ≥ 1.92、`stable-x86_64-pc-windows-msvc` 为前提。

### 8.1 Cargo.toml（策略 A：仅 GPUI + base + 图标）

```toml
[package]
name = "fka_tool"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1.0"
env_logger = "0.11"
log = "0.4"
gpui-kit = { version = "=0.9.1", default-features = false, features = ["assets"] }
quick-xml = "0.37"
rfd = "0.17.2"
rusqlite = { version = "0.39.0", features = ["bundled"] }
tokio = { version = "1", features = ["sync", "rt"] }

# 官方建议：只给框架依赖开优化，自己的代码仍保持 Debug
[profile.dev.package]
gpui-pre = { opt-level = 3 }
gpui-base = { opt-level = 3 }
rustybuzz = { opt-level = 3 }
taffy = { opt-level = 3 }
ttf-parser = { opt-level = 3 }
resvg = { opt-level = 3 }
```

（若走策略 B，把依赖改成 `gpui-kit = "=0.9.1"`，并把 `gpui-component` 一并加入 `profile.dev.package`。）

### 8.2 `src/main.rs`（骨架，伪代码级）

```rust
use gpui_kit::*;

#[derive(Clone, Copy, PartialEq)]
enum Page { Home, Device }

struct AppShell {
    page: Page,
    focus: FocusHandle,
}

actions!(fkatool, [GoHome, GoDevice]);

impl AppShell {
    fn new(cx: &mut Context<Self>) -> Self {
        Self { page: Page::Home, focus: cx.focus_handle().tab_stop(true) }
    }

    fn on_go_home(&mut self, _: &GoHome, _: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Home;
        cx.notify();
    }

    fn on_go_device(&mut self, _: &GoDevice, _: &mut Window, cx: &mut Context<Self>) {
        self.page = Page::Device;
        cx.notify();
    }
}

impl Render for AppShell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .track_focus(&self.focus)
            .key_context("App")
            .on_action(cx.listener(Self::on_go_home))
            .on_action(cx.listener(Self::on_go_device))
            .child(match self.page {
                Page::Home => "Home",
                Page::Device => "Device",
            })
    }
}

fn window_options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(120.), px(80.)),
            size(px(1280.), px(820.)),
        ))),
        window_min_size: Some(size(px(960.), px(640.))),
        // Windows/macOS: 隐藏系统标题栏，改由自绘 TitleBar 负责拖动与窗口按钮
        titlebar: Some(TitlebarOptions {
            title: Some("FkaTool".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        app_id: Some("com.fkatool.app".into()),
        ..Default::default()
    }
}

fn main() {
    application()
        .with_assets(assets::Assets)
        .run(|cx| {
            init(cx); // component 关闭时 = gpui_base::init

            cx.bind_keys([
                KeyBinding::new("ctrl-1", GoHome, Some("App")),
                KeyBinding::new("ctrl-2", GoDevice, Some("App")),
            ]);

            let (window, _view) = open_window(window_options(), cx, |window, cx| {
                let shell = cx.new(AppShell::new);
                // 关闭窗口 → 退出进程（Kit 不自动退出）
                cx.on_window_closed(|cx, _window_id| {
                    if cx.windows().is_empty() {
                        cx.quit();
                    }
                })
                .detach();
                window.activate_window();
                shell
            })
            .expect("failed to open window");
            let _ = window;
        });
}
```

需要按实际 API 复核的点（不要照抄未验证部分）：
- `cx.on_window_closed` 的返回类型与 `.detach()` 是否适用（文档只说明它返回 `Subscription`，且回调参数为 `&mut App, WindowId`）。
- `point(px(..), px(..))` / `size(px(..), px(..))` 辅助函数来自 GPUI 几何模块；若版本已改名，直接用 `Point { x, y }` / `Size { width, height }`（`Bounds` 字段公开）。
- 自绘标题栏需另写组件（策略 A 时不能用 `component::TitleBar`）：拖动用 `window.start_window_move()`，双击最大化走 `window.titlebar_double_click()`（见 `Window` API 与 `TitleBar` 文档）。

---

## 附：来源清单

**元数据 / 版本**
- <https://crates.io/api/v1/crates/gpui-kit>（0.9.1，2026-11-09，Apache-2.0，edition 2024）
- <https://crates.io/api/v1/crates/gpui-kit/0.9.1/dependencies>（`gpui-pre =0.3.12` 等）
- <https://crates.io/api/v1/crates/gpui-base>、<https://crates.io/api/v1/crates/gpui-component>、<https://crates.io/api/v1/crates/gpui-shell>
- <https://github.com/longbridge/gpui-kit/blob/main/Cargo.toml>（workspace 版本与精确 pin）
- <https://github.com/longbridge/gpui-kit/blob/main/crates/kit/Cargo.toml>（特性表）
- <https://github.com/longbridge/gpui-kit/blob/main/crates/kit/src/lib.rs>（模块表、`init`、`open_window`）

**文档**
- <https://gpui-kit.com/docs/>（分层、成熟度、Quick Example、License）
- <https://gpui-kit.com/docs/installation>（平台要求、Rust 1.92、gpui-pre 说明、troubleshooting）
- <https://gpui-kit.com/docs/getting-started>（启动三步、心智模型）
- <https://gpui-kit.com/docs/window>、<https://gpui-kit.com/docs/entity>、<https://gpui-kit.com/docs/context>、<https://gpui-kit.com/docs/render>
- <https://gpui-kit.com/docs/action>、<https://gpui-kit.com/docs/keybinding>、<https://gpui-kit.com/docs/event>、<https://gpui-kit.com/docs/focus>
- <https://gpui-kit.com/docs/assets>、<https://gpui-kit.com/docs/fonts>、<https://gpui-kit.com/docs/coding-guides>
- <https://gpui-kit.com/base>、<https://gpui-kit.com/base/getting-started>、<https://gpui-kit.com/base/primitives>、<https://gpui-kit.com/base/primitives/button>、<https://gpui-kit.com/base/primitives/nav-stack>
- <https://gpui-kit.com/component/theme>、<https://gpui-kit.com/component/button>、<https://gpui-kit.com/component/title-bar>

**源码 / API**
- <https://docs.rs/gpui-component/0.9.1/gpui_component/theme/struct.Theme.html>
- <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/sizing.rs>
- <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/styled.rs>
- <https://docs.rs/gpui-pre/0.3.12/gpui/struct.WindowOptions.html>
- <https://docs.rs/gpui-pre/0.3.12/gpui/struct.TitlebarOptions.html>
- <https://docs.rs/gpui-pre/0.3.12/gpui/enum.WindowBounds.html>
- <https://docs.rs/gpui-pre/0.3.12/gpui/enum.WindowDecorations.html>
- <https://docs.rs/gpui-pre/0.3.12/gpui/struct.Bounds.html>
- <https://docs.rs/gpui-pre/0.3.12/gpui/struct.Window.html>

**Windows / 渲染**
- <https://raw.githubusercontent.com/zed-industries/zed/refs/heads/main/crates/gpui/README.md>（Windows: Win32 + DirectWrite，无额外 feature）
- <https://zed.dev/docs/windows>（DX11 GPU 要求）
