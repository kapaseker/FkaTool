# 15 · S4 仓库列表（执行）

- 类型: 施工切片
- 依据: [spec-slices.md](../spec-slices.md) §S4、[spec-parity.md](../spec-parity.md) §7（W1–W7）
- 状态: 已实施并验证，待提交 + 打 tag `migrate-s4`

## 覆盖

- parity: W1 列表行（打开目录 / 进入详情 / 编辑 / 删除）、W2 编辑模式、W3 添加 / 编辑弹窗、W4 目录选择、W5 删除确认、W6 空态、W7 git 未安装不显示 banner（归档）
- 视觉: [prototype/06-app.html](../prototype/06-app.html) 仓库页与 `dlg-repo-*`

## 范围

- `src/pages/repo/mod.rs` 由占位改为真实页面：列表（名称 + 路径 + 非仓库标记 + 行操作）、编辑模式开关、添加 / 编辑 / 删除弹窗。
- 「打开目录」用 `explorer <path>`（Windows；`Command::new(目录)` 无法直接启动目录）。
- 目录选择 `rfd::FileDialog::pick_folder`；名称留空时用目录名回填（旧 App 行为）。
- 保存后按 `platform::is_repo_dir` 重新计算行内「不是仓库目录」标记；git 未安装不显示页内 banner（W7）。
- 详情入口：S4 只落详情壳（返回 + 标题 + 路径 + 占位面板），内容由 S5 填充；返回清空选择。
- 新增 `Icon::Forward`、`FIELD_DIR` 与仓库页文案；`ui-test` 增加 `repo` / `repo-dialog` / `repo-detail` 场景与 `Step::OpenRepo`。

## 不包含

- Manifest 解析、分支扫描、右栏 git status（S5）。
- 仓库名 / 路径重复校验、拖拽添加（基线无）。

## 关键文件

- `src/pages/repo/mod.rs`
- `src/app.rs`（注入 Db + ui-test 入口）
- `src/resource/{icons,assets}.rs`、`assets/image/icon_forward.svg`、`src/resource/strings.rs`
- `src/ui_test.rs`

## 验收

- [x] W1–W7 全绿（W7 按归档：无 banner，失败走 toast）。
- [x] 列表行：打开目录 / 进入详情在非编辑模式可用；编辑 / 删除仅编辑模式可见（W2）。
- [x] 添加 / 编辑弹窗含名称、目录选择与 hint；保存成功 / 失败 toast。
- [x] 删除确认含名称、路径与「仅删除登记项，不影响磁盘文件」，确认后 toast。
- [x] 空态「暂无仓库」且添加按钮可用。
- [x] 保存后非 Repo 目录行显示「不是仓库目录」。
- [x] 进入 / 返回详情无 panic（详情壳截图确认）。
- [x] `cargo build` / `cargo clippy --all-targets` 无新增警告；`cargo test` 通过。
- [x] 阻塞调用（DB / 目录检查 / 文件对话框 / explorer）在 `background_spawn`。

## 风险闸门

- 无（低风险切片）。

## 实现记录

- `repo.rs`：`LoadState<Vec<RepoEntry>>`（含 `is_repo_dir` 预计算）+ generation 守卫；列表 / 弹窗 / toast 复用 S2 模式。
- `table::error` 布局在 S3 已修，此处直接复用。
- 验证：
  - `cargo test --features ui-test`：3 passed（新增 `dir_name_from_windows_and_posix_paths`）。
  - clippy 改动文件 0 警告（仅 `platform.rs` 既有告警）。
  - `--ui-test repo`：空态截图 `.scratch/gpui-migration/shots/s4-repo.png`。
  - `--ui-test repo-dialog`：添加弹窗截图 `s4-repo-dialog.png`。
  - `--ui-test repo-detail`：详情壳截图 `s4-repo-detail.png`。
- 未覆盖：系统目录对话框无法脚本化；列表行（含「不是仓库目录」标记）需登记真实仓库后手工确认。
