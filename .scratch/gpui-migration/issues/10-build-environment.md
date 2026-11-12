# 10 · 构建环境准备（CMake / MSVC / Windows SDK）

Type: task
Status: resolved
Blocked by: —

## Progress

- 2026-11-12 认领。完成 CMake 安装与 gpui-kit 0.9.1 最小项目编译 / 开窗验证，结果写入 `research/10-build-environment.md`，工单关闭。

## Question

gpui-kit 0.9.1 在 Windows 上要求 VS2022 C++ 工作负载（MSVC + Windows SDK）与 CMake。当前机器 Rust 1.99.1 已满足文档要求的 ≥1.92，但 `cmake` 不在 PATH（已实测）。

需要完成并记录：

1. 安装 CMake（`winget install Kitware.CMake` 或官方安装器），确认 `cmake --version` 可用。
2. 确认 VS2022 C++ 桌面开发工作负载与 Windows SDK 已安装（可用 `vswhere` / `cl.exe` 验证）。
3. 在临时目录用 `gpui-kit = "0.9.1"` 建最小项目执行 `cargo build`，确认能编译通过（需 DX11 兼容 GPU）。
4. 记录：CMake 版本、MSVC 版本、Windows SDK 版本、编译耗时、编译警告。

产出：结果写入 `.scratch/gpui-migration/research/10-build-environment.md`，并给出 S0 是否可直接开工的结论。若需要管理员权限或人工安装，交给用户按清单执行。

## Answer

2026-11-12 完成，结果见 [research/10-build-environment.md](../research/10-build-environment.md)。

- **CMake**：3.31.8 已通过 winget 系统安装，`C:\Program Files\CMake\bin` 已写入 Machine PATH；`cmake --version` 验证通过。
- **VS / MSVC**：VS2022 Community 17.14.29，MSVC 14.44.35207，VC++ 工作负载 `Microsoft.VisualStudio.Component.VC.Tools.x86.x64` 已安装。
- **Windows SDK**：10.0.26100.0，Include / Lib / `d3d11.h` 齐全。
- **最小项目**：`gpui-kit = "=0.9.1"` + `default-features = false`；首次全量 689 包 **3.15 分钟**、增量 **4.65 秒**、**0 警告**；探针窗口运行 6 秒无崩溃、无 stderr，DX11 开窗成功。
- **代理**：`http://127.0.0.1:33210` 生效，Cargo 与 git 均走代理。
- **实测 API**：`gpui` 走 `gpui_kit::gpui::*`；`cx.new` 需 `gpui_kit::AppContext`；`application().run(...)` 不强制 `with_assets`。

**结论：S0 可开工，无阻塞。** 唯一注意：Machine PATH 只对新进程生效，已打开的终端 / IDE 需重启，或在构建前显式追加 CMake bin 路径。
