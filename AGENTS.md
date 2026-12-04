# AGENTS.md

## 效果验证（原型优先，断言走离屏）

**UI 效果与交互尽量优先在 GPUI 原型网页中验证**：按 [预览说明](ue/preview/README.md) 启动浏览器预览，用 Dock 配置演示状态，实际操作并检查改动涉及的按下、松开、选中、禁用等状态；仅确认网页加载成功不算完成验证。Windows 专属行为或原型无法覆盖的内容，再补充原生 App 验证，并说明补充验证的原因。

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

## Agent skills

### Issue tracker

Issues live as local markdown under `.scratch/<feature>/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default canonical labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.
