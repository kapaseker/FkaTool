# GPUI 跨平台支持调查

调查日期：2026-11-26。依据公开的一手文档、源码及本项目锁定依赖；未构建或运行 Android/iOS 示例。网页和 main 分支会变化，不同文档中的示例版本也不一致，以下保留各自版本范围。

## 结论

GPUI 的跨平台能力已经超出桌面：官方源码已有 iOS 和 Web 后端，Android 有社区维护的原生平台层与可安装示例。不过，“有后端”“组件可复用”“完整应用适合发布”是三个不同层次。GPUI Kit 明确以桌面为主，移动端仍属实验性，Web 主要用于组件展示。[官方平台选择器](https://github.com/zed-industries/zed/blob/main/crates/gpui_platform/src/gpui_platform.rs)、[Kit Mobile](https://gpui-kit.com/docs/mobile/)、[Kit WebAssembly](https://gpui-kit.com/docs/webassembly/)

## 平台概览

| 平台 | 已有实现及支持边界 |
| --- | --- |
| macOS / Windows / Linux | GPUI 与 Kit 的主要桌面目标；Linux 支持 Wayland/X11，需要可工作的 Vulkan 驱动。Kit 文档记录其桌面组件已有生产使用。 |
| iOS | 官方已有 `gpui_ios`，接入 UIKit、CoreText、Metal，处理生命周期、原生文本输入、安全区、键盘 inset 和触摸。Kit 另有基于 gpui-mobile 的嵌入方案，仍为实验性。 |
| Android | 所查官方 `gpui_platform` 无 Android 分支；社区 gpui-mobile 实现平台层，Kit 可由该外部平台承载。 |
| Web / WASM | 官方有 Web 后端，Kit 可共用 Rust 视图。文档标记 Showcase only；支持 WebGPU 并回退 WebGL2，当前只支持单 canvas、单顶层窗口。 |
| FreeBSD | 官方平台选择器进入 Linux 后端；不能据此推定所有组件、系统集成都经过完整产品验证。 |
| OpenHarmony 等 | 本次未建立可直接用于当前项目的支持证据。选择器还显式排除了 `target_env = "ohos"`，不能把 Linux 支持直接外推过去。 |

来源：[平台选择器](https://github.com/zed-industries/zed/blob/main/crates/gpui_platform/src/gpui_platform.rs)、[iOS crate](https://github.com/zed-industries/zed/blob/main/crates/gpui_ios/src/gpui_ios.rs)、[Kit 安装要求](https://gpui-kit.com/docs/installation/)、[Kit 成熟度说明](https://github.com/longbridge/gpui-kit/blob/main/website/docs/index.md)、[Web 指南](https://gpui-kit.com/docs/webassembly/)。iOS 的平台实现中仍有文件选择/保存对话框等未完成接口，后端存在不等于系统功能齐备：[iOS platform](https://github.com/zed-industries/zed/blob/main/crates/gpui_ios/src/ios/platform.rs)。

## Android：原生路径已存在

`itsbalamurali/gpui-mobile` 实现 GPUI 的 `Platform`，Android 使用 wgpu 的 Vulkan/GL 后端及 cosmic-text + swash 文本栈。仓库给出 Motorola Edge 50 Pro 实机截图；README 标示 arm64、API 26+，armv7/x86_64 列为未测试。它提供触摸、惯性滚动、软键盘等能力。这里是 Rust 视图树由 GPU 绘制，不要求用 WebView 承载页面。[原始项目 README](https://github.com/itsbalamurali/gpui-mobile)

接入大致为：

```text
Android Activity / 宿主 View
  → JNI / NDK、Surface、生命周期与 IME
  → gpui-mobile 平台层
  → GPUI 视图树和布局
  → wgpu → Vulkan / GLES
```

Rust 部分构建为 `cdylib`，通过 cargo-ndk 输出 `.so`，Gradle 负责 APK。项目要求自定义 Activity 使用提供的 `GpuiInputActivity` 以接收多阶段 IME composition，并配置对应 Java 桥接文件；不是仅改一个 Rust target。[构建及宿主要求](https://github.com/itsbalamurali/gpui-mobile#custom-android-hosts)

Kit 官方对移动端的定位比较克制：主要支持将部分组件嵌入原生界面，例如聊天富文本区；已报告验证 TextView、Button、Menu、Popover、Scrollbar、Input、Textarea 和文本选择。完整移动应用布局与其他组件尚未全面验证，且没有将移动端发展为 Flutter 式完整应用框架的计划。Android 的宿主路径也不在其主要 iOS 示例教程范围内。[Kit Mobile 当前范围](https://gpui-kit.com/docs/mobile/)

另一个可复核证据是 [GPUI Kit Mobile Lab](https://github.com/Bombatomica64/Gpui-android)：有可下载的 APK、组件页面、事件日志与压力场景。但该应用使用维护者自己的 Kit、GPUI 与 mobile forks，不应当作未修改上游的全面支持证明。[实际 Cargo 配置](https://github.com/Bombatomica64/Gpui-android/blob/main/Cargo.toml)

其历史 [Android 问题报告 #3310](https://github.com/longbridge/gpui-kit/issues/3310) 记录过软键盘、触摸拖动和窄屏问题；测试环境是 Android 13 Redroid + SwiftShader，因此不能拿它推定真实设备性能。其 [组件矩阵](https://github.com/Bombatomica64/Gpui-android/blob/main/COMPONENT_MATRIX.md) 与 [补丁说明](https://github.com/Bombatomica64/Gpui-android/blob/main/MOBILE_PATCHES.md) 还反映了 IME、TalkBack、安全区、弹层和桌面式布局所需的适配工作。这些材料跨多个版本，部分修复已合入上游，不能把历史缺陷全部认定为当前版本仍存在，也不能将旧矩阵计数用于当前 0.9.1。

## 当前 FkaTool 能否直接移植

不能直接换 target。以下是本次静态核对所得，不是 Android 编译结果：

1. 根目录和浏览器预览均锁定 `gpui-kit = 0.9.1`，各自 `Cargo.lock` 中 `gpui-pre = 0.3.12`。未启用 `gpui-fast`；lockfile 出现可选后端不代表实际使用它。
2. 已发布 Kit 0.9.1 的源码对 Android/iOS 屏蔽桌面 `application()` 和 `platform` 导出；注释要求移动宿主提供 `Application::with_platform`。现有桌面 `src/main.rs` 入口不能照搬。
3. `src/lib.rs` 对非 Windows 目标直接 `compile_error!`；`src/platform.rs` 无条件使用 Windows `CommandExt` 和 `creation_flags`，并调用本机 adb/git。
4. 主窗口最小尺寸是 960×640，属于桌面布局；手机需要独立评估导航、触摸目标、键盘遮挡与弹层。
5. `ue/preview/src/lib.rs` 已通过路径引用复用正式页面，演示后端替换真实平台能力。这说明已有 UI 复用接点，但不证明 Android 原生后端可用。

本地依据：`Cargo.toml`、`Cargo.lock`、`ue/preview/Cargo.toml`、`ue/preview/Cargo.lock`、`src/lib.rs`、`src/main.rs`、`src/platform.rs`、`ue/preview/src/lib.rs`、`ue/preview/README.md`，以及 Cargo 缓存中的 `gpui-kit-0.9.1/src/lib.rs` / `Cargo.toml.orig`。

### 依赖版本尤其需要先对齐

| 所查组合 | GPUI 核心版本 |
| --- | --- |
| FkaTool Kit 0.9.1 | gpui-pre 0.3.12 |
| Kit Mobile 文档固定的复现示例 | gpui-pre 0.3.4 |
| longbridge/gpui-mobile 所查 main 清单 | gpui-pre / gpui-pre-wgpu 0.3.10 |
| Android Mobile Lab 所查 Cargo 配置 | GPUI 0.3.13 + Kit 0.10.0 系 forks |

外部版本来源：[Kit Mobile 依赖说明](https://gpui-kit.com/docs/mobile/#dependencies)、[Longbridge mobile Cargo.toml](https://github.com/longbridge/gpui-mobile/blob/main/Cargo.toml)、[Lab Cargo.toml](https://github.com/Bombatomica64/Gpui-android/blob/main/Cargo.toml)。Lab 的标题/description 仍写 0.9.1，依赖注释与配置已指向更新组合，应以实际清单为准。

这些组合不能直接混搭。GPUI 核心、renderer、平台层和 Kit 需要类型兼容；Cargo 同时解析出多个 GPUI 版本不等于它们的 `Window`、`App`、`Platform` 可以互传。官方移动文档也明确提醒这一点。此处没有给出“改一下版本即可编译”的承诺。

## 对后续选型的判断

- 延续桌面工具：GPUI 适合继续使用，跨 macOS/Linux 的障碍要分别检查本项目 Windows 绑定和宿主工具链。
- Android 局部界面复用：可以做小规模验证，先用原生 Activity 承载一个 GPUI 页面，验证中文输入、选择复制、滚动、键盘遮挡及后台恢复。
- 完整 Android 产品：需要承担实验性平台集成、版本跟进与移动交互适配的成本；当前证据不足以把它视为与桌面相同的交付能力。
- 仅移动浏览器预览：现有 WASM 入口是可研究的路径，但移动浏览器本身未在本次验证；也不会自动获得真实 adb/git/文件系统后端。

以上为基于源码和项目结构的工程判断。此次只新增调查文档，没有修改依赖或产品代码，没有构建 APK，也没有开展设备、性能或视觉验证。
