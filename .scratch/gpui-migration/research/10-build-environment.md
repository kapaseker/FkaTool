# 10 · 构建环境准备结果

> 工单：`issues/10-build-environment.md`（task）
> 日期：2026-11-12
> 目的：确认 gpui-kit 0.9.1 在本机可编译，给出 S0 是否可开工的结论。

## 结论

**S0 可直接开工。** Rust / VS2022 / MSVC / Windows SDK / CMake / 代理全部就绪；`gpui-kit 0.9.1`（`default-features = false`）最小项目在本机全量构建 **3.15 分钟**、增量 **4.65 秒**、**0 警告**；探针窗口正常运行 6 秒无崩溃、无 stderr，DX11 开窗成功。

唯一操作注意：CMake 写入的是 **Machine PATH**，已打开的终端 / IDE 需要重启才能继承；未重启时在构建命令前显式追加 `C:\Program Files\CMake\bin` 即可（本次验证即如此）。

## 1. 环境清单

| 项 | 值 | 状态 |
|---|---|---|
| OS | Windows 11 专业版 10.0.26300 | ✅ |
| CPU | Intel Core i7-14700KF（20C / 28T） | ✅ |
| GPU | NVIDIA GeForce RTX 4060（驱动 32.0.16.1088） | ✅ DX11 兼容 |
| Rust | 1.99.1（2026-10-13），`x86_64-pc-windows-msvc` | ✅ 满足 ≥1.92 |
| Cargo | 1.99.1 | ✅ |
| Visual Studio | Community 2022 17.14.29 | ✅ |
| MSVC | 14.44.35207（`cl.exe` Hostx64/x64 存在） | ✅ |
| VC++ 工作负载 | `Microsoft.VisualStudio.Component.VC.Tools.x86.x64` 已安装 | ✅ |
| Windows SDK | 10.0.26100.0（Include / Lib / `d3d11.h` 齐全） | ✅ |
| CMake | 3.31.8（`C:\Program Files\CMake\bin\cmake.exe`） | ✅ 本次安装 |
| Ninja | 未安装 | 非必需（CMake 用 VS 生成器） |
| 代理 | `http://127.0.0.1:33210`（HTTP_PROXY / HTTPS_PROXY / ALL_PROXY 均已设置） | ✅ |

## 2. CMake 安装记录

- 安装方式：`winget install --id Kitware.CMake -e --version 3.31.8 --accept-source-agreements --accept-package-agreements --silent`
- 安装类型：MSI（系统级，写入 `C:\Program Files\CMake`）
- 版本选择：3.31.8（3.x 末版；避免 CMake 4.x 对旧 policy 的兼容性风险）
- PATH：已写入 **Machine PATH**（`C:\Program Files\CMake\bin`）
- 验证：
  - `cmake --version` → `cmake version 3.31.8`
  - `where.exe cmake` → `C:\Program Files\CMake\bin\cmake.exe`
- 备注：当前已打开的终端/IDE 需要重启才能继承新的 Machine PATH；未重启时可用绝对路径。

## 3. 最小项目验证

目录：`C:\Users\PC\AppData\Local\Temp\gpui-probe-0.9.1`（临时目录，不进入仓库）

`Cargo.toml`：

```toml
[package]
name = "gpui_probe"
version = "0.1.0"
edition = "2024"

[dependencies]
gpui-kit = { version = "=0.9.1", default-features = false }

[profile.dev.package]
gpui-pre = { opt-level = 3 }
gpui-base = { opt-level = 3 }
rustybuzz = { opt-level = 3 }
taffy = { opt-level = 3 }
ttf-parser = { opt-level = 3 }
resvg = { opt-level = 3 }
```

`src/main.rs`：

```rust
use gpui::{div, Context, IntoElement, ParentElement, Render, Styled, Window, WindowOptions};
use gpui_kit::{application, init, open_window};

struct Probe;

impl Render for Probe {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child("gpui-kit probe")
    }
}

fn main() {
    application().run(|cx| {
        init(cx);
        let (_window, _view) =
            open_window(WindowOptions::default(), cx, |_window, cx| cx.new(|_| Probe))
                .expect("failed to open window");
    });
}
```

构建命令（显式注入代理）：

```powershell
$env:HTTP_PROXY="http://127.0.0.1:33210"
$env:HTTPS_PROXY="http://127.0.0.1:33210"
$env:ALL_PROXY="http://127.0.0.1:33210"
cargo build
```

### 结果

- 首次全量：**689 个包**，13:23:56 → 13:27:05，约 **3.15 分钟**（含 crates.io 索引与下载，28 线程）。
- 增量构建（修正探针 import 后）：**4.65 秒**。
- 警告：**0**；最终错误：**0**。
- 依赖版本：`gpui-kit 0.9.1` / `gpui-base 0.9.1` / `gpui-pre 0.3.12`。
- 运行验证：启动 `target/debug/gpui_probe.exe`，窗口存活 6 秒，无 stdout / stderr，手动结束；确认 DX11 开窗成功。

### 实测 API 备注（供 S0 直接使用）

1. 探针不需要单独依赖 `gpui`：用 `gpui_kit::gpui::{div, Render, WindowOptions, ...}`。
2. `cx.new(...)` 需要 `use gpui_kit::AppContext;`，否则报 trait 不在作用域。
3. `application().run(...)` 不强制 `with_assets`；纯窗口验证可先不注册资产（SVG 资产链路仍归 S0）。
4. `init(cx)` 在 `open_window` 之前调用正常；`open_window(WindowOptions::default(), cx, ...)` 可直接开窗。
5. CMake 在构建过程中未报错，说明 `cmake` crate 能找到 3.31.8 与 VS 生成器。

## 4. 代理说明

- 本机代理：`http://127.0.0.1:33210`，HTTP / HTTPS / ALL_PROXY 均已设置，git `http.proxy` / `https.proxy` 也已指向该地址。
- Cargo 通过 `HTTPS_PROXY` 使用代理；实测构建期间与 `127.0.0.1:33210` 建立多条 Established 连接。
- 后续 S0 及日常 `cargo build` 应在同一代理环境下执行；若新开终端丢失环境变量，需重新设置或写入用户级环境变量。

## 5. 注意事项

1. **PATH 生效**：CMake 写入 Machine PATH 后，新终端自动生效；已打开的 IDE / 终端需重启。
2. **CMake 版本**：本次选 3.31.8。若后续依赖要求 CMake 4.x，再评估升级；升级前先确认 gpui-pre 的 `cmake_minimum_required` 不受 4.x 旧 policy 移除影响。
3. **DX11**：渲染要求 DX11 兼容 GPU；本机 RTX 4060 满足。MuMu 虚拟显示适配器同时存在，实际渲染设备以系统默认 GPU 为准，S0 开窗时需确认不是落在虚拟适配器上。
4. **编译耗时**：首次构建包含全部 GPUI 依赖，耗时明显高于日常增量构建；`profile.dev.package` 只优化框架依赖，自己的代码仍保持 Debug。
5. **临时项目**：`gpui-probe-0.9.1` 仅用于验证，验证后可删除，不进入仓库。
