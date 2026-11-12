# AGENTS.md

## 效果验证（离屏优先）

做效果验证时，先判断验证内容能否离屏完成，按以下分界选择方式：

- **逻辑与布局断言**（元素树结构、文本内容、组件状态、列表行数、弹窗开关）→ 离屏验证：用 `gpui-kit` 的 `test-support`（`TestAppContext` / `HeadlessAppContext`），窗口 `show: false`，`render_frame` 后用 `find` / `try_find` / `find_by_label` 查询 `ElementSnapshot` 做断言，写入 `cargo test`。
- **像素级视觉验证**（截图对比、实际渲染效果）→ 开真实窗口验证。原因：Windows 的 DirectX 渲染器没有 headless 实现，`capture_screenshot` 在 Windows 上不可用（仅 macOS/Linux 支持）。
- **非 UI 逻辑**（adb、git、数据库等）→ 纯 Rust `#[cfg(test)]` 单测，不涉及窗口。
