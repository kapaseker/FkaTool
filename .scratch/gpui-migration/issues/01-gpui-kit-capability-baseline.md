# 01 · gpui-kit 能力基线与定制边界

Type: research
Status: resolved
Blocked by: —

## Question

以官方文档（<https://gpui-kit.com/docs/>）与源码（<https://github.com/longbridge/gpui-kit>）为唯一依据，确认本项目能用什么、不能用什么：

1. crate 分层与实际语义版本：`gpui-kit` / `gpui-base` / `gpui-component` / `gpui-shell` 各自职责、当前稳定版、绑定的 GPUI 版本、MSRV、License。
2. Windows 支持程度：编译目标、已知限制、是否需要额外系统依赖（DirectX / WebView2 等）。
3. 应用启动方式：`Application` 入口、窗口参数（尺寸/最小尺寸/图标/无边框标题栏）、资源注册。
4. 状态模型：`Entity` / `View` / `Context` / `Window` 的职责；页面如何定义；跨 entity 通信与重绘触发；与 iced 的 `State + Message + update` 的对应关系。
5. 交互模型：Action、KeyBinding、事件冒泡、焦点管理的用法。
6. **定制边界（关键）**：`gpui-base` 与 `gpui-component` 的分界。哪些组件可完全换肤（颜色/圆角/字号/间距），哪些尺寸或字体是硬编码；能否只用 `gpui-base` 自建设计系统而继续复用 `gpui-component` 的行为。

产出：可行性结论 + 风险清单 + 最小启动骨架（文档片段或伪代码即可），写入 `.scratch/gpui-migration/research/01-gpui-kit-capability-baseline.md`，并附来源链接。

## Answer

完整调查见 [research/01-gpui-kit-capability-baseline.md](../research/01-gpui-kit-capability-baseline.md)。

- `gpui-kit 0.9.1`（2026-11-09，Apache-2.0，edition 2024），精确绑定 `gpui-pre = 0.3.12`；`gpui-base` / `gpui-component` / `gpui-shell` 同版本，均已上 crates.io。
- Windows：Win10+，需 VS2022 C++ 工作负载（MSVC + Windows SDK）与 CMake；文档要求 Rust ≥1.92，本机 1.99.1 满足。
- 启动：`application().run(|cx| { init(cx); open_window(opts, cx, ...) })`，`open_window` 自动套 Base `Root`。
- 状态模型与 iced 同构（Entity / Context::notify / Window / App），但无内建路由，需要自建。
- **定制边界**：颜色/字体/圆角/明暗可整套换；组件内部尺寸与间距是代码常量。「base 自绘 + 复用 component 行为」不成立，正确路径是 `default-features = false`（GPUI + base）并用 base 的无样式原语自研视觉。
- 风险：`WindowOptions.icon` 仅 X11 生效，Windows 运行时窗口图标无 API，需走 EXE 资源。
