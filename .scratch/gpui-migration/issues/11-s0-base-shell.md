# 11 · S0 基座与壳（执行）

- 类型: 施工切片
- 依据: [spec-slices.md](../spec-slices.md) §S0、[spec-architecture.md](../spec-architecture.md)
- 状态: 已 resolve（提交 `0f04e5a`，tag `migrate-s0`）

## 范围（已落地）

| 项 | 落点 |
|---|---|
| 依赖切换 | [Cargo.toml](file:///e:/Workspace/Code/Rust/FkaTool/Cargo.toml)：`gpui-kit = "=0.9.1"` + `default-features = false`；移除 `iced` / `tokio` 直接依赖；`gpui-pre` / `gpui-base` 等 dev profile opt-level=3 |
| 入口 | [main.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/main.rs)：`application().with_assets(Assets).run` + `init(cx)` + `ui::init(cx)` + `open_window`；1180×760 / 最小 960×640 / 透明 34px 标题栏；关最后一个窗口退出 |
| 模块图 | [lib.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/lib.rs)：只声明 `app` / `db` / `pages` / `platform` / `resource` / `ui` / `util`；旧 `widget/*`、`message.rs`、旧 `pages/*`、`colors.rs`、`dimens.rs` 留在磁盘不编译（S6 删除） |
| 主题 | [theme.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/theme.rs)：`AppTokens`（Global）+ 写入 `gpui_base::Theme` 的 colors / radius / typography / shadow；sans = Microsoft YaHei UI，mono = Cascadia Mono |
| 尺寸 | [metrics.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/metrics.rs) |
| 资产 | [assets.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/resource/assets.rs) 实现 `AssetSource`（路径 → `build.rs` 字节常量）、[icons.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/resource/icons.rs) `Icon` 枚举；新增 5 个 24×24 单色 SVG |
| 壳组件 | `ui/{button, dialog, toast, rail, title_bar, status_bar, panel, state}`；`input/table/progress/list_row` 按 spec 不提前建 |
| 路由 | [app.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/app.rs)：`enum Page` 四项 + 4 个常驻实体，`switch_page` 成对调用 `on_activate/on_deactivate` |
| 工具检测 | 启动后 `background_spawn` 探测 adb / keytool / apksigner / git（`cmd /c where`），generation 丢弃过期结果；状态栏 adb 点 → G6 弹窗，"刷新" 重新探测 |
| 状态栏 | 左 adb 三态圆点（绿/红/灰）+ 右 `FkaTool 0.1.0`，无 serial |

## 实现中发现的两处 base 行为（后续切片复用要点）

1. **toast 必须自建**：base-only（`default-features = false`）下 `gpui_base::ToastManager` 只提供状态与渲染插槽，无开箱 UI；`window.push_notification` 不存在。S0 用自研 [ToastHost](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/toast.rs) 作为 `RootPlugin`（overlay 绝对定位、5s 自动消失、右下角栈）。
2. **`Dialog` 的两个必做事项**：
   - popup 必须用 `DialogPopup`（自带 `occlude()`）或自行 `occlude()`，否则点在弹窗内容区空白处会穿透到 backdrop，把弹窗误关。
   - `escape` → `Cancel` 只在焦点位于 dialog 子树内时才路由到 `Dialog` 上下文；`Dialog::new(cx)` 的 focus handle 不会自动聚焦，需调用方在打开时 `window.focus(&fh, cx)` 并把同一 handle 通过 `Dialog::focus_handle(fh)` 交给 dialog。否则 Esc 无效。

## 验收结果

- [x] `cargo build` 通过（增量 7.3s）。
- [x] `cargo clippy --all-targets` 无新增警告：S0 代码新增的 5 条（4× `new_without_default`、1× `too_many_arguments`）已清零；剩余 5 条均在未改动的 [platform.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/platform.rs)（`if_same_then_else` / `collapsible_if` / `map_or`），S0 前即存在。
- [x] 编译图无 iced；`cargo tree -i tokio`（Windows 目标）为空。**注**：`Cargo.lock` 仍含 `tokio v1.54.1`，仅由 `gpui-pre-web` / `gpui-pre-linux` / `gpui-pre-wgpu` 在非 Windows 平台引入，Windows 构建不参与。
- [x] rail 四项可切换；`device/startup/apk/repo: activate|deactivate` 日志成对（实测 Device→Startup→…→Device）。
- [x] G6 弹窗：四项 ✓ + 探测路径（超长省略号），刷新可用。
- [x] G7 状态栏：版本号右置、无 serial；adb 缺失时圆点转红。
- [x] toast 冒烟：成功（"已刷新工具状态" + OK）、失败（精简 PATH 启动 → "未检测到 adb，请检查环境变量" + ERR），5s 自动消失。
- [x] 弹窗关闭三路：✕ / Esc / 点击遮罩 均通过。
- [x] 主题视觉与 design-spec 一致（深色底、面板、琥珀主色、状态四色）；字体实测 `Use Microsoft YaHei UI as UI font`。
- [x] 窗口内无规范浮层、无数据状态切换器（G8）。
- [x] 连续操作无 panic（多轮启停 + 点击/按键，退出均为主动 kill）。
- [ ] 标题栏双击最大化 / DPI 125% / 150% 走查：本轮只验证了 100% 缩放下的拖动区与最小化/最大化/关闭按钮，高 DPI 需人工走查（未阻塞）。
- [ ] Windows EXE 图标资源（build.rs / `.rc`）：S0 未做，留到 S6。

## 截图链路结论（实验项）

**采用方案二：窗口捕获，判定可行，不回退人工目视。**

- 首选（GPUI `test-support` + 离屏渲染）：未采用。需引入 `test-support` 特性并搭 `VisualTestContext`，对「验收壳外观」而言成本高于收益，且与真实 D3D11/DirectComposition 合成结果可能有差异。
- 实测可行方案：
  - **像素**：`PrintWindow(hwnd, hdc, PW_RENDERFULLCONTENT=2)` 能正确抓到 GPUI 窗口内容（DirectComposition 表面有效），**不要求窗口在前台**，可与 z-order 无关地抓图。
  - **输入**：`PostMessage(WM_MOUSEMOVE/WM_LBUTTONDOWN/WM_LBUTTONUP)` 直接投递客户区坐标即可驱动 GPUI 点击；键盘（Esc 等）需窗口真实前台，用 `AttachThreadInput` + 先发一次 ALT 键解除前台锁后 `SetForegroundWindow`，并校验 `GetForegroundWindow() == hwnd`。
  - 脚本：`%TEMP%\fka_drive.ps1`（真实输入 + 屏幕抓取）、`%TEMP%\fka_post.ps1`（PostMessage + PrintWindow）。
- 回退方式：若后续切片发现 PrintWindow 对某类内容（如硬件合成层）失真，退回人工目视 + parity 清单，并在对应切片工单记录。

## 后续切片注意事项

- 新页面直接复用 `ui/button`、`ui/panel`、`ui/dialog`（已修正 occlude + focus）、`ui/toast`。
- `LoadState<T>` 已就位，异步探测沿用 `background_spawn` + generation 丢弃旧结果的模式。
- `platform.rs` / `db.rs` / `util/sort.rs` 仍为零改动。
