# FkaTool

Android 源码开发与设备调试的 Windows 和 Linux 桌面工具。基于 Rust + [GPUI](https://github.com/zed-industries/zed)（`gpui-kit`）构建，把日常散落在终端里的 adb / git / 签名命令收拢到一个工作台里。

## Linux 安装

面向 Ubuntu 24.04 和 Linux Mint 22.x 的 amd64 桌面环境。下载 [GitHub Releases](https://github.com/kapaseker/FkaTool/releases) 中的 deb，在下载目录执行以下命令（将文件名替换为实际版本）。

```bash
sudo apt install ./fkatool_0.2.0-1_amd64.deb
```

从应用菜单打开 FkaTool，或在终端执行 `fkatool`。用 `sudo apt remove fkatool` 卸载，用户数据库会保留。

## 功能

左侧 rail 四个入口：设备 / 启动 / APK / 仓库。底部状态栏实时展示 adb 状态，点击可打开「工具可用性」弹窗，检测 `adb`、`keytool`、`apksigner`、`git` 是否在 PATH 中。

### 设备

- 设备列表来自 `adb devices -l`，支持搜索、重新加载；offline / unauthorized 设备不可选中。
- WiFi ADB 连接：输入 IP 直连，历史地址持久化。
- 四个 Tab：
  - **概览**：`getprop` 节选、系统签名（拉取设备 `framework-res.apk` 后计算 SHA1 / SHA256，可复制）、快捷操作（HOME / BACK / 系统设置 / 开发者选项）。
  - **属性**：设备属性与权限双 Tab，支持搜索与 `protectionLevel` 过滤（`pm list permissions -f`）。
  - **磁盘**：`df -h` 表格，支持列排序与使用率条。
  - **性能**：`top` 采集 CPU / 内存指标，1 / 2 / 5 秒刷新间隔；进程表支持搜索、排序，结束进程走二次确认（`am force-stop`）。

### 启动

- 启动器列表（名称 + 可执行文件路径），支持新增 / 编辑 / 删除 / 启动，路径通过文件选择器选取。
- 数据存 SQLite。

### APK

- 选择 APK 文件读取签名信息（SHA1 / SHA256），优先 `apksigner verify --print-certs`，失败回退 `keytool -printcert`，带加载 / 错误态。

### 仓库

- 登记本地 Git 仓库目录，列表会标记目录是否仍是仓库根。
- 详情为主从结构：
  - 左列解析 `.repo/manifests/default.xml`，展示项目路径、名称与 L / R / W（本地分支 / 远端实际分支 / Manifest 分支），并发扫描并显示进度。
  - 右列展示选中项目的 `git status -s`，可切换忽略 symlink。

## 环境要求

- Windows 或 Linux 桌面环境，Linux 需要可用的图形驱动。
- 从源码构建时使用 rustup 和仓库 `rust-toolchain.toml` 指定的工具链。
- 按需安装并在 PATH 中可用：
  - `adb`（Android SDK platform-tools）
  - `keytool`（JDK）
  - `apksigner`、`aapt2`（Android SDK build-tools）
  - `git`

## 构建与运行

```powershell
# 调试运行
cargo run

# 发布构建
cargo run --release
cargo build --release
```

Windows 数据库存放在 `%LOCALAPPDATA%\FkaTool\data.db`，Linux 存放在 `$XDG_DATA_HOME/fkatool/data.db`，默认是 `~/.local/share/fkatool/data.db`。Linux 缓存目录为 `$XDG_CACHE_HOME/fkatool`，默认是 `~/.cache/fkatool`。

### Linux 构建与打包

```bash
sudo apt update
sudo apt install build-essential pkg-config libssl-dev libfontconfig-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev desktop-file-utils dpkg-dev
cargo install cargo-deb --version 3.8.0 --locked
./scripts/package-deb.sh
```

安装包会写入 `target/debian/`。手动运行 Release 工作流可分别下载 MSI 和 deb 构建产物。推送与 `Cargo.toml` 版本一致的 `vMAJOR.MINOR.PATCH` 标签后，两个平台均构建成功才会一起发布。

Linux 使用 `xdg-open` 打开仓库目录，启动器支持可执行文件和脚本，也可通过 `gio launch` 打开可信的 `.desktop` 文件。Android SDK、JDK 和 Git 按需自行安装。

Linux 优先搜索 `PATH`，再依次从 `ANDROID_HOME`、`ANDROID_SDK_ROOT` 和 `~/Android/Sdk` 查找 Android 工具。找不到 `keytool` 时还会检查 `$JAVA_HOME/bin`。从桌面菜单启动时，确保环境变量在图形会话中生效，仅在交互式 shell 中配置可能无效。

设备应用列表使用内嵌的 [设备端 JAR](device-helper/app-inventory.jar)。修改 [Java 源码](device-helper/AppInventory.java) 后，用 JDK、Android SDK 36 及 PATH 中的 `d8` 运行 `./scripts/build-app-inventory.ps1` 重新生成 JAR。

## 测试与 UI 验证

日常 UI 评审使用 GPUI 浏览器预览。它从同一份 Rust 源码构建界面，由 Dock 切换演示状态。保存源码后会重建 WASM，构建成功后浏览器自动刷新。 [浏览器预览说明](ue/preview/README.md)

```powershell
node ue/preview/serve.mjs
```

启动后打开 [本机预览](http://127.0.0.1:18332/)。

```powershell
# 单元测试（adb / git 解析、页面逻辑等离屏用例）
cargo test
```

真实窗口的交互验证通过可选的 `ui-test` 特性完成：在进程内注入合成鼠标事件，不移动真实光标。

```powershell
cargo run --features ui-test -- --ui-test smoke
```

内置场景：`smoke`、`startup`、`startup-full`、`apk`、`apk-error`、`repo`、`repo-dialog`、`repo-detail`、`repo-detail-git`。场景定义见 [src/ui_test.rs](src/ui_test.rs)，步骤日志写入 `%TEMP%\fka-tool-ui-test.log`。

> 该特性默认关闭，不影响发布构建的行为与性能。

## 目录结构

```
src/
├── main.rs          # 入口：窗口、数据库、AppShell
├── app.rs           # 应用壳：rail 路由、工具探测、状态栏
├── db.rs            # SQLite 访问层
├── os/              # 宿主系统的路径、工具查找与进程启动
├── platform/        # adb / git / keytool / apksigner 命令封装与解析
├── pages/           # 四个页面：device / startup / apk / repo
├── ui/              # 自绘组件与设计 token（按钮、表格、弹窗、toast 等）
├── resource/        # 文案、图标、内嵌资源
└── ui_test.rs       # --ui-test 场景与事件注入
ue/preview/          # 浏览器预览入口、演示数据、Dock 和设计规范
docs/agents/         # 面向 agent 的工作流约定
assets/image/        # SVG 图标与位图，build.rs 自动生成资源常量
```

## 开发约定

- **界面和交互共用一份实现**。修改 `src/` 中的 GPUI 页面，用浏览器预览评审。页面布局、视觉样式和交互约定见 [设计规范](ue/preview/design-spec.md)。
- 验证方式、点击注入、原型维护等约定见 [AGENTS.md](AGENTS.md)。
- Issue 以 Markdown 形式记录在 `.scratch/<feature>/` 下，约定见 [docs/agents/issue-tracker.md](docs/agents/issue-tracker.md)。
