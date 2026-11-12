# 13 · S2 启动页（执行）

- 类型: 施工切片
- 依据: [spec-slices.md](../spec-slices.md) §S2、[spec-parity.md](../spec-parity.md) §5（S1–S6）
- 状态: 已实施并验证，待提交 + 打 tag `migrate-s2`

## 覆盖

- parity: S1 启动器列表 / S2 编辑模式 / S3 添加弹窗 / S4 编辑弹窗 / S5 删除确认 / S6 启动器态
- 视觉: [prototype/06-app.html](../prototype/06-app.html) 启动页（面板 `#lPanel`、弹窗 2 / 3）

## 范围

- `src/pages/startup.rs` 由占位改为真实页面：单面板（标题 + 计数 + 编辑模式开关 + 「添加启动器」）。
- 列表行：名称（150px）/ 路径（等宽，占满）/ 操作（启动；编辑模式开启后追加编辑、删除）。
- 数据：`Db::get_launchers` / `add_launcher` / `update_launcher` / `delete_launcher`，全部在 `background_spawn`。
- 弹窗：添加 / 编辑（名称 + 路径 + 选择文件 + 文件过滤提示）、删除确认（名称 + 路径 + 不可恢复提示）。
- 文件选择：`rfd::FileDialog` 过滤 `*.exe`，放 `background_spawn`。
- 启动：`platform::new_command(path).spawn()`，失败 toast。
- 状态：加载骨架 / 空态「暂无启动器」/ 加载失败可重试。
- 新增 `ui/switch`（编辑模式开关，S4/S5 复用）；`ui/button` 增 `danger` / `tiny_danger`。
- 图标：`icon_play` / `icon_edit` / `icon_trash`（与原型 row 操作一致）。

## 不包含

- 搜索框（原型启动页无搜索）。
- 启动器去重 / 路径有效性校验（基线无）。
- Repo 页、APK 页（S3/S4）。

## 验收

- [x] S1–S6 全绿：列表 / 编辑模式显隐 / 添加 / 编辑回填 / 删除确认 / 空态按钮可用。
- [x] 保存、删除成功与失败均有 toast；文件选择取消不报错（取消分支仅 return）。
- [x] 视觉与原型启动页、弹窗 2 / 3 一致。
- [x] 阻塞调用（DB / 文件对话框 / 进程启动）全部在 `background_spawn`。
- [x] 5 分钟增删改与弹窗开关无 panic（`ui-test startup` / `startup-full` 各跑通）。
- [ ] `cargo build` / `cargo clippy` 无新增警告；打 tag `migrate-s2`（等用户确认提交）。

## 实现记录

文件：

- `src/pages/startup.rs`：占位页替换为真实页面（面板 + 列表 + 编辑模式 + 3 弹窗 + 启动器态）。
- `src/ui/switch.rs`：34×20 编辑模式开关（S4/S5 复用）。
- `src/ui/button.rs`：新增 `danger`（30px）/ `tiny_danger`（24px）。
- `src/ui/input.rs`：`field` 返回 `impl IntoElement` 并挂 `test_support`（供 ui-test 点击输入框）。
- `src/resource/{icons,assets}.rs` + `assets/image/icon_{play,edit,trash}.svg`：行内操作图标。
- `src/resource/strings.rs`：补 12 条启动页文案（列表标题、空态、字段、toast 模板等）。
- `src/app.rs`：`StartupPage::new(db, window, cx)` 注入 `Arc<Db>`。
- `src/ui_test.rs`：新增 `Step::Type`、`startup`（切页/开关/弹窗开关）、`startup-full`（新增→编辑回填→删除，结束自清理数据）两个场景。

验证：

- `cargo test --features ui-test`：1 passed（`trimmed` 名称/路径去空白与必填）。
- `cargo clippy --all-targets --features ui-test`：新增文件 0 警告（仅 `platform.rs` 既有 4 处）。
- `fka_tool.exe --ui-test startup`：10 步全部命中元素，无跳过、无 panic。
- `fka_tool.exe --ui-test startup-full`：23 步全部命中；截屏确认列表行（名称/路径/启动）、编辑模式开关与行内编辑/删除、编辑弹窗回填、删除确认（红色风险提示）、删除后空态与两条 toast。

未覆盖：

- 「选择文件」系统对话框无法脚本化，仅代码路径审查；点「启动」会拉起外部程序，未纳入自动场景。

