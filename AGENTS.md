# AGENTS.md

## 依赖版本锁定（`=` 三位钉死）

- **主 crate 与 `ue/preview` 的所有直接依赖（含 `[dev-dependencies]`、`[build-dependencies]`）必须以 `=x.y.z` 钉死三位版本**，禁止 `"1.0"` 这类范围约束；新增依赖时先查 crates.io 当时最新三位版本再写入。
- 目的：主 crate 的 `Cargo.lock` 不入库、CI 每次自由解析，靠顶层钉死保证不同机器解析出一致的直接依赖版本。已知缺口：传递依赖仍可能随时间漂移（方案经确认接受）；`ue/preview/Cargo.lock` 入库，预览侧一致性由 lock 保证。
- 升级流程：改版本线 → `cargo update` → `cargo check`/`cargo test` + 预览 wasm 编译 + ui-test 场景验证通过后，把新版本重新以 `=` 钉死；禁止在未验证状态下留宽松约束。
- gpui-kit 0.13 起后端为 feature（`gpui-pre`/`gpui-fast`），`default-features = false` 时必须显式带 `features = ["gpui-pre"]`；`open_window` 返回 `Task`，生产代码用 `detach_and_log_err(cx)`，测试用 `src/test_window.rs` 的 `open_test_window`（同步挂载 `base::Root`，对齐上游 gpui-kit fixtures）。

## 效果验证（原型优先，断言走离屏）

**元素/状态/条数类断言以离屏用例为准，用例通过即视为完成，不再起浏览器重复验证同一逻辑**；需要目检渲染观感（像素、动画、间距）时才走原型网页：按 [预览说明](ue/preview/README.md) 启动浏览器预览，演示状态用全局 hook `set_device_scenario(scope, state)` 直达（入口与取值表见预览 README「浏览器驱动演示状态」），实际操作并检查改动涉及的按下、松开、选中、禁用等状态；仅确认网页加载成功不算完成验证。Windows 专属行为或原型无法覆盖的内容，再补充原生 App 验证，并说明补充验证的原因。

按验证内容选择方式：

- **逻辑与布局断言**（元素树结构、文本内容、组件状态、列表行数、弹窗开关）→ 离屏验证：用 `gpui-kit` 的 `test-support`（`TestAppContext` / `HeadlessAppContext`），窗口 `show: false`，`render_frame` 后用 `find` / `try_find` / `find_by_label` 查询 `ElementSnapshot` 做断言，写入 `cargo test`。
- **像素级视觉验证**（截图对比、实际渲染效果）→ 优先在原型网页中操作、截图验证；需要补充原生验证时，开真实窗口。Windows 的 DirectX 渲染器没有 headless 实现，原生 `capture_screenshot` 在 Windows 上不可用（仅 macOS/Linux 支持）。
- **非 UI 逻辑**（adb、git、数据库等）→ 纯 Rust `#[cfg(test)]` 单测，不涉及窗口。

## 点击注入（不动真实鼠标）

需要"点一下看效果"时，禁止用 computer-use 移动真实光标去点，按验证内容选路：

- **逻辑与交互断言** → `cargo test` 里的离屏用例，用 `gpui_kit::test::TestWindowExt` 的 `click` / `click_at` / `hover` / `press` / `input`；底层是 `Window::dispatch_event` + 合成事件，不经过系统输入队列。
- **原型网页交互验证** → 使用浏览器内的合成输入操作共用 GPUI 页面，不移动系统光标；需要检查按下效果时，捕获按住期间和松开后的画面。
- **补充原生窗口视觉验证** → `cargo run --features ui-test -- --ui-test <场景>`：进程内注入 `MouseMove` / `MouseDown` / `MouseUp`，光标不动。步骤按 ElementId 定位，元素渲染时必须包一层 `.test_support()`（如 `ui/rail.rs`）才会注册；新场景加到 `src/ui_test.rs` 的 `SCENARIOS` 表。
- **原生窗口截图** → Windows 无 headless 渲染器，`capture_screenshot` / `render_to_image` 不可用；用 PowerShell `CopyFromScreen` 抓窗口区域，脚本末尾的 `hold` 时间就是留给抓图的窗口。步骤日志写在 `%TEMP%\fka-tool-ui-test.log`（程序是 windows 子系统，stderr 通常看不到）。
- `ui-test` 是可选特性，默认构建不包含 test-support 代码，发布行为与性能不受影响。

## UI 评审

- **改原型界面与交互**：编辑 `src/` 中的共用 GPUI 实现。调整页面布局、状态或视觉样式时查阅 [设计规范](ue/preview/design-spec.md)。
- **改演示数据或浏览器外壳**：编辑 `ue/preview/src/` 中的演示后端，或 `ue/preview/web/index.html` 中的 Dock 和模拟窗口控件。
- **评审**：遵循上文“效果验证”的原型优先规则，用 Dock 走通改动涉及的状态；原生验证作为必要补充。

## 发布流程（GitHub Actions）

- **版本唯一事实源是 `Cargo.toml` 的 `version`**（App 内 `CARGO_PKG_VERSION` 与 MSI ProductVersion 都来自它）。
- 发版步骤：先修改 `Cargo.toml` 的 `version` 并提交 → 打 tag → 推送 tag。
- tag 必须严格匹配 `vMAJOR.MINOR.PATCH`（如 `v0.2.0`），**不允许预发布后缀**（MSI 版本只接受三段数字）。
- CI 会校验 tag 去 `v` 后与 `Cargo.toml` 版本完全相等，不一致直接失败；**两者不匹配时禁止推送发版 tag**，任何自动化流程 bump 版本号时必须同步修改 `Cargo.toml`。
- 推送 `v*` tag 触发 `.github/workflows/release.yml`：windows-latest、`rust-toolchain.toml` 钉死工具链、`cargo test --release` → `cargo build --release` → cargo-wix 打 per-user MSI（免 UAC）→ 自动发布 GitHub Release（产物名 `FkaTool-<version>-win-x64.msi`）。
- **MSI 安装布局以入库的 `wix/main.wxs` 为准**（per-user、装到 `%LOCALAPPDATA%\FkaTool`、开始菜单快捷方式、无 EULA、无 PATH 修改），cargo-wix 自动优先使用该文件；改安装行为要直接编辑它，`Cargo.toml` 的 `[package.metadata.wix]` 仅控制显示名与产物名。
- `workflow_dispatch` 手动触发仅产出 artifact，不发布 Release，用于流水线调试。

## Agent skills

### Issue tracker

Issues live as local markdown under `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default canonical labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.
