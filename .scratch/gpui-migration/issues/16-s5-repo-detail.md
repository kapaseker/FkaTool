# 16 · S5 仓库详情 + 内联 git status（执行）

- 类型: 施工切片
- 依据: [spec-slices.md](../spec-slices.md) §S5、[spec-parity.md](../spec-parity.md) §8–§9（E1–E5、T1–T5）
- 状态: 施工中

## 覆盖

- parity: E1 页头、E2 Manifest 五列表、E3 点行内联右栏、E4 五态（加载 / 扫描 / 无 Manifest / 解析失败含行号 / 正常）、E5 刷新；T1 面板头、T2 clean / dirty、T3 忽略 symlink 开关、T4 面板内刷新、T5 内联入口（已确认）
- 视觉: [prototype/06-app.html](../prototype/06-app.html) `data-page="repodetail"`（左表 + 288px 右栏）

## 范围

- 页头：面包屑 `仓库 / {名称}`、返回箭头、标题、`Manifest` chip、`default.xml` 路径、刷新。
- Manifest 解析：`platform::parse_repo_manifest`；项目表五列（路径 / 名称 / L / R / W）；L/R/W 缺失显示 `-`；R 与 W 不一致时警告色（旧 App 行为）。
- 分支扫描：并发 4（工作队列 + 4 个 worker），进度 `n / total 个项目` + 当前项目 + 进度条；离开详情 / 切仓库 / 刷新时旧任务取消，generation 守卫丢弃过期回写。
- 右栏：点项目行即选中并加载 `git status -s`；clean / dirty（首两字符状态码着色 + 路径）；`忽略 symlink` 开关（默认开，旧 App 唯一模式）切换后重载；面板内刷新；失败态含重试。
- Manifest 解析失败带行号（`platform` 用 `Reader::error_position()` 换算行号）；文件缺失与解析失败分开呈现。
- 复用 S4 详情壳位置，返回 / 面包屑清空 `selected`，无路由栈。
- `ui-test`：`repo-detail` 场景保留并验证新页；新增 `repo-detail-git`（真实 fixture 目录，点击项目行看右栏）。

## 不包含

- 新的 git 操作（commit / diff / 分支切换）。
- RepoDetail → GitDetail 三级页（T5 已确认改为内联）。
- 旧 `repo_detail_page.rs` / `git_detail_page.rs` 删除（S6）。

## 关键文件

- `src/pages/repo/mod.rs`
- `src/platform.rs`（`parse_repo_manifest` 行号；status 行函数返回 `Result`）
- `src/resource/strings.rs`
- `src/ui_test.rs`
- `.scratch/gpui-migration/fixtures/`（ui-test 用 manifest 仓库）

## 验收

- [x] E1 页头：面包屑（两处均可返回）/ 返回箭头 / 标题 / `Manifest` chip / `default.xml` 路径 / 刷新。
- [x] E2 项目表五列（路径 / 名称 / L / R / W），R 与 W 不一致时警告色，缺失显示 `-`。
- [x] E3 点项目行选中并加载右栏 git status；首次加载自动选中首行（与 `06` 原型一致）。
- [x] E4 加载 / 扫描（进度 + 当前项目 + 进度条）/ 无 Manifest / 解析失败（含行号 + 刷新）/ 正常。
- [x] E5 页头刷新重新解析 + 扫描，保留仍存在的选中项。
- [x] T1 面板头：路径名 + `git status` + 忽略 symlink 开关 + 变更计数。
- [x] T2 加载 / clean / dirty（M / D / T / ?? 着色逐行）。
- [x] T3 忽略 symlink 开关切换后重载（默认开，对齐旧 App 唯一模式）。
- [x] T4 面板内刷新。
- [x] T5 内联入口，无额外按钮。
- [x] 扫描并发 4（工作队列 + 4 worker）；离开 / 切仓库 / 刷新时 generation 递增，过期回写全部丢弃。
- [x] `cargo check --all-targets` / `cargo clippy --all-targets` 无新增警告；`cargo test` 通过。
- [x] 阻塞调用（Manifest 读取 / git / 文件模式检测）全部在 `background_spawn`。
- [x] 截图：`shots/s5-repo-detail.png`（正常 + dirty）、`shots/s5-repo-detail-empty.png`（无 Manifest）。

## 风险闸门

- 19 项目、并发 4 扫描期间卡顿 / 取消 panic → 停止 S5 新开票（[spec-slices.md](../spec-slices.md) §5 G3）。**未触发**：3 项目 fixture 扫描瞬时完成，返回 / 刷新无 panic。

## 实现记录

- `src/pages/repo/mod.rs`：详情状态机（`projects` / 扫描进度 / `selected_project` / `git_status`）、页头、五列表、右栏；`RepoPage::open_detail` 改为走真实加载。
- `src/platform.rs`：`parse_repo_manifest` 解析错误改为带行号（`Reader::error_position()` 前置换行计数），不再静默返回半截项目；两个 status 行函数改为 `Result`，新增 `manifest_parse_error_reports_line_number` 单测。
- `src/resource/strings.rs`：详情 / Manifest / git status 文案。
- `src/ui_test.rs`：新增 `repo-detail-git` 场景；fixture 在 `.scratch/gpui-migration/fixtures/demo-repo`（3 个真实 git 项目，不进版本库）。
- 取舍：扫描中按原型隐藏表格，只显示进度；取消是协作式的——已发出的 `git` 子进程会跑完，但结果因 generation 不匹配被丢弃，不会回写 UI。
