# 迁移切片与验收标准（`09` 冻结稿）

> 依据：[spec-parity.md](spec-parity.md)（唯一验收口径）、[spec-architecture.md](spec-architecture.md)（目标架构）、[prototype/design-spec.md](prototype/design-spec.md)（视觉）、`issues/10`（构建环境前置）。
> 口径：v2 IA 只有 4 个一级页（设备 / 启动 / APK / 仓库），切片按 parity 分组收敛为 **7 片**，不按旧 App 的 10 页机械拆分。工单原文的 S2–S10 九页已被 `06` 的 IA 合并，照搬会产生空切片。
> 本文件冻结后，`S0`–`S6` 可直接转成后续 effort 的执行工单。

---

## 0. 前置与总原则

- **前置**：`10` 构建环境完成并给出「`gpui-kit` 可编译」结论后，`S0` 才能开工。`10` 未完成时只做 `S0` 的文档与资源准备，不写代码。
- **每片必须可独立编译、可独立验收**：main 上的每个提交都要求 `cargo build` 通过，不提交半坏状态。
- **严格顺序**：`S0 → S1 → S2 → S3 → S4 → S5 → S6`。`S2` 与 `S3` 文件不重叠，可由不同 session 并行，但默认串行。
- **每个切片结束打 tag**：`migrate-s0` … `migrate-s6`，作为可回滚点。
- **验收只认 [spec-parity.md](spec-parity.md)**，不认旧 App 页面数；视觉只认 [prototype/06-app.html](prototype/06-app.html) 与 [prototype/design-spec.md](prototype/design-spec.md)。

---

## 1. 切片总览

| 切片 | 名称 | 覆盖 parity | 依赖 | 关键风险 |
|---|---|---|---|---|
| **S0** | 基座与壳 | G1–G8 | `10` | gpui 能否编译 / 主题与字体 / Root 弹窗 / 截图可行性 |
| **S1** | Device 端到端试点 | G2–G5、D1–D6、P1–P8、K1–K4、R1–R9、M1–M4 | S0 | 5000 行进程表 + 1s 刷新的帧表现 |
| **S2** | 启动页 | S1–S6、M4 | S1（复用 dialog/list_row） | 低 |
| **S3** | APK 页 | A1–A3 | S1（复用 dialog/panel） | 低 |
| **S4** | 仓库列表 | W1–W7、M4 | S1（复用 dialog/list_row） | 低 |
| **S5** | 仓库详情 + 内联 git status | E1–E5、T1–T5 | S4 | Manifest 解析 / 19 项目分支扫描 / 取消 |
| **S6** | 收尾与全量回归 | 全部 12 组 | S1–S5 | 残留引用 / 全量状态回归 |

**旧基线 → 切片映射**（防止按旧页面漏项）：

| 旧基线页 | 落在 |
|---|---|
| Home（工具检测） | S0（G6 / G7） |
| Device / Prop / Disk / Runtime | S1（同页 4 Tab） |
| Startup 工具页 | S2 |
| APK 工具页 | S3 |
| Repo | S4 |
| RepoDetail / GitDetail | S5（详情 + 内联右栏） |

---

## 2. 逐片定义

### S0 · 基座与壳

**覆盖**：G1 rail 四项、G6 工具可用性、G7 状态栏、G8 装置边界；为后续页面提供窗口、主题、组件与路由。

**范围**
- 依赖切换：`gpui-kit = "=0.9.1"` + `default-features = false`；移除 `iced` / `tokio`；`main.rs` 改为 GPUI 入口。
- `lib.rs` 不再声明旧模块（`message`、`widget/*`、旧 `pages/*`）；旧文件暂留不编译，S6 删除。
- 窗口：1180×760（最小 960×640）、自绘标题栏 34px、可拖动 / 双击最大化 / 最小化 / 关闭；关最后一个窗口退出。
- 主题：`ui/theme.rs` 落地 `gpui_base::Theme` token + `AppTokens`；`ui/metrics.rs`；`resource/strings.rs` 清理 Home 文案。
- 资产：`resource/assets.rs` 实现 `AssetSource`，`resource/icons.rs` 的 `Icon` 枚举 + `build.rs` 现有字节常量；1 个图标 spike 验证 `svg().path()` + `text_color`。
- 壳组件：`ui/{button,dialog,toast,rail,title_bar,status_bar,panel}`。`input` / `table` / `progress` / `list_row` 不提前建，随首个使用切片落地（避免空组件）。
- `AppShell` + `enum Page` + 4 个页面实体（占位内容）+ `on_activate` / `on_deactivate` 骨架。
- 工具检测：启动后 `background_spawn` 探测 adb / keytool / apksigner / git；状态栏 adb 点 → G6 弹窗，支持刷新。
- **离屏截图链路（实验）**：按 §4 先验证，成功则接入每片视觉闸门，失败则回退人工目视并记录。

**不包含**：任何真实页面内容、表格、轮询、文件选择。

**验收**
- [ ] `cargo build` 通过；`cargo clippy --all-targets` 无新增警告。
- [ ] `Cargo.lock` 中无 `iced` / `tokio`；编译图无 iced。
- [ ] rail 四项可切换，4 个占位页可进出，`on_activate` / `on_deactivate` 日志成对出现。
- [ ] 标题栏拖动、双击最大化、最小化、关闭、DPI 100% / 125% / 150% 走查通过。
- [ ] 主题与设计规范一致（背景 / 面板 / 文字 / 琥珀主色 / 状态四色）；字体实际为 Microsoft YaHei UI / Cascadia Mono。
- [ ] G6 弹窗显示四项 ✓/✗ 与探测路径，刷新可用；G7 状态栏版本号右置、无 serial。
- [ ] toast 冒烟：成功 / 失败两条，右下角 5s 消失；弹窗遮罩点击与 ✕ 关闭（M4）。
- [ ] 窗口内无规范浮层、无数据状态切换器（G8）。
- [ ] 连续操作 5 分钟无 panic。
- [ ] 截图链路结论写入工单（成功 / 失败 + 回退方案）。

**回滚点**：`migrate-s0`

---

### S1 · Device 端到端试点

**覆盖**：G2 设备列常驻、G3 仅在线可选、G4 刷新、G5 在线计数；D1–D6；P1–P8；K1–K4；R1–R9；M1–M4。

**范围**
- `pages/device/*`：设备列 232px（搜索 + 刷新 + WiFi 入口 + 在线计数）、概览 / 属性 / 磁盘 / 性能 4 Tab。
- 概览：7 项设备信息、系统签名（空 → loading → SHA1/SHA256 + 复制）、HOME/BACK/设置/开发者选项。
- 属性 / 权限：双 Tab、双搜索、protectionLevel 过滤、状态态。
- 磁盘：`df -h` 六列 + 全列排序 + 使用率条与阈值色。
- 性能：CPU 双色堆叠条、内存条、1/2/5s 间隔、进程表（7 列 + 搜索 + 排序 + 结束进程二次确认）、包列表提示。
- WiFi ADB 弹窗（IP 输入 + 历史 + 连接中回显 + 错误）。
- 新增 `ui/input`、`ui/table`、`ui/progress`、`ui/list_row`（设备列用）。
- 轮询生命周期：切 Tab / 切页 / 换设备三处停止。

**风险闸门（硬性）**
- 5000 行进程表 + 1s 刷新连续 60s。
- 每次轮询的 `update` 闭包耗时 p99 < 16ms；可见区域外不渲染行；无明显掉帧。
- 若 `VirtualList` 达不到：**停止 S1，按 §5 新开票**，不带缺口硬推。

**验收**
- [ ] parity：G2–G5、D1–D6、P1–P8、K1–K4、R1–R9、M1–M4 全绿，逐条注明证据。
- [ ] 视觉与原型设备页 4 Tab、WiFi 弹窗、结束进程确认一致；截图基线通过（若 S0 链路成功）。
- [ ] offline / unauthorized 行禁用且 hover 无响应（G3）。
- [ ] 签名获取失败、`top` 失败、`df` 失败均落在对应区域态并可重试。
- [ ] 切 Tab / 切页 / 换设备后，轮询任务停止（日志 + 任务字段为空）。
- [ ] 结束进程无论哪个进程都出二次确认（R7）；确认后 toast 成功 / 失败。
- [ ] 刷新间隔 1/2/5s 持久化；进程排序持久化。
- [ ] 5 分钟反复切页 / 轮询无 panic、无内存持续增长。
- [ ] 5000 行闸门数据与结论写入工单。

**回滚点**：`migrate-s1`

---

### S2 · 启动页

**覆盖**：S1–S6、M4。

**范围**
- 启动器列表（名称 + 路径）、启动 / 编辑 / 删除、编辑模式开关。
- 添加 / 编辑弹窗（名称 + 路径 + `*.exe` 文件选择）、删除确认。
- `rfd::FileDialog` 同步调用放进 `background_spawn`。

**验收**
- [ ] parity S1–S6 全绿。
- [ ] 编辑模式关闭时仅「启动」可见（S2）。
- [ ] 文件选择取消不报错；保存 / 删除成功与失败均有 toast。
- [ ] 空态「暂无启动器」时添加按钮仍可用。
- [ ] 视觉与原型启动页、添加 / 编辑 / 删除弹窗一致。
- [ ] 5 分钟增删改与弹窗开关无 panic。

**回滚点**：`migrate-s2`

---

### S3 · APK 页

**覆盖**：A1–A3、M4。

**范围**
- 只读路径输入 + `*.apk` 文件选择；签名面板 SHA1 / SHA256 + 逐行复制；loading / 错误 / 重试。

**验收**
- [ ] parity A1–A3 全绿。
- [ ] 选择取消不改变当前状态；读取失败显示错误与重试。
- [ ] 复制成功 / 失败 toast。
- [ ] 视觉与原型 APK 页三态一致。
- [ ] 5 分钟重复选择与失败重试无 panic。

**回滚点**：`migrate-s3`

---

### S4 · 仓库列表

**覆盖**：W1–W7、M4。

**范围**
- 仓库列表（名称 + 路径）、打开目录 / 进入详情 / 编辑 / 删除、编辑模式开关。
- 添加 / 编辑弹窗（名称 + 目录选择 + hint）、删除确认。
- git 未安装时：页面不显示 banner；命令失败 toast 兜底（W7 归档）。

**验收**
- [ ] parity W1–W7 全绿（W7 按归档结论验收：无页内 banner，失败 toast）。
- [ ] 非 Git 目录保存后标记「不是仓库目录」。
- [ ] 打开目录 / 删除只影响登记项，不改磁盘文件。
- [ ] 视觉与原型仓库列表、弹窗一致。
- [ ] 5 分钟增删改与进入 / 返回详情无 panic。

**回滚点**：`migrate-s4`

---

### S5 · 仓库详情 + 内联 git status

**覆盖**：E1–E5、T1–T5。

**范围**
- 页头：面包屑 `仓库 / {名称}`、返回箭头、标题、Manifest chip、`default.xml` 路径、刷新。
- Manifest 解析：项目表五列（路径 / 名称 / L / R / W）、加载 / 无 Manifest / 解析失败（含行号）。
- 分支扫描：`chunks(4)` 并发、进度 `12 / 19 个项目` + 当前项目、可取消。
- 主从联动：点项目行 → 右栏内联 git status（clean / dirty / M·D·T·??）、symlink 忽略开关、刷新、错误态。
- 返回：面包屑 / 返回箭头清空 `selected_repo`，不产生路由栈。

**风险闸门**
- 19 项目、并发 4 的分支扫描：扫描期间页面可交互，进度持续更新；切仓库 / 离开详情后任务停止且无 panic。
- Manifest 解析失败必须定位到行号，不能只给泛化错误。

**验收**
- [ ] parity E1–E5、T1–T5 全绿。
- [ ] 扫描中 / 无 Manifest / 解析失败 / git clean / dirty / 错误 六态与原型一致。
- [ ] 点项目行即出右栏，无额外按钮（T5）。
- [ ] symlink 开关切换后列表刷新（T3）。
- [ ] 扫描中途返回列表 / 切仓库，任务停止且无过期结果回写。
- [ ] 视觉与原型仓库详情、右栏一致。
- [ ] 5 分钟反复扫描 / 切换项目无 panic。

**回滚点**：`migrate-s5`

---

### S6 · 收尾与全量回归

**覆盖**：全部 12 组 parity。

**范围**
- 删除旧文件：`message.rs`、`widget/*`、旧 `pages/*`、`resource/colors.rs`、`resource/dimens.rs`。
- 清理不再使用的 `platform` 函数（如 `fetch_project_branches` 已无调用方则删）。
- 全仓库搜索 `iced` / `tokio` / `message::` / `ViewModel` / 旧模块名，清零。
- `cargo build` / `cargo clippy` / `cargo fmt --check`；`Cargo.lock` 不再含 iced。
- 全量 parity 回归（约 55 条）+ 全状态走查（空 / 加载 / 错误 / 弹窗）。
- 视觉基线全量重跑（若链路成功）。
- 删除实验性 fixture / snapshot 入口？保留为 dev-only（`cfg` / feature），不进入发布路径。

**验收**
- [ ] [spec-parity.md](spec-parity.md) 12 组全部勾选，无「部分通过」。
- [ ] `rg -i "iced|tokio|ViewModel" src Cargo.toml` 无结果。
- [ ] `cargo build --release` 通过；启动、切页、5 页主流程各一遍无 panic。
- [ ] 旧页面功能无遗漏（按 §1 映射表逐项对照）。
- [ ] 视觉与原型全量一致；截图基线全绿（若链路成功）。
- [ ] 无 UI 线程阻塞调用（review：所有 `Command` / DB / 文件遍历都在 `background_spawn`）。
- [ ] 5 分钟全功能 soak 无 panic、无明显卡顿。

**回滚点**：`migrate-s6`

---

## 3. 每片通用 DoD

每张执行工单结束必须满足：

1. `cargo build` 通过；`cargo clippy --all-targets` 无新增警告。
2. 对应 parity ID 全绿，工单内逐条写明证据（截图 / 操作记录）。
3. 视觉与原型一致；截图链路可用时基线通过，否则人工目视记录。
4. 新代码无 iced 引用；阻塞调用全部在 `background_spawn`。
5. 5 分钟交互无 panic；有轮询 / 长任务的切片检查停止与过期丢弃。
6. 新文案进 `strings.rs`，新颜色优先 `Theme` token，结构尺寸进 `metrics.rs`。
7. 结束时提交并打 `migrate-sX` tag。

---

## 4. 离屏截图检测（S0 实验，用户指定“尝试”）

**目标**：每片可自动 / 半自动对比关键界面与基线，抓到布局与视觉漂移。

**S0 验证顺序（时间盒，不阻塞主流程）**
1. **首选：GPUI 测试上下文离屏渲染**。确认 `TestAppContext` / `VisualTestContext` 能否把一帧渲染到图像 buffer。
2. **次选：窗口捕获**。用 `windows` crate 的 Windows Graphics Capture（或 `PrintWindow(PW_RENDERFULLCONTENT)`）抓 1180×760 客户区；窗口需可见但不要求置前。
3. **兜底：人工目视 + parity 清单**。记录为已知缺口，不阻塞 S1–S6。

**统一前提**
- 固定数据：`#[cfg(feature = "fixtures")]` 的页面 fixture 构造器，注入固定设备 / 进程 / 仓库数据；不启动 adb / git / DB。
- 固定窗口 1180×760、深色主题、系统字体；基线按本机 DPI 生成，仅本机回归，不做 CI 跨机比对。
- 基线场景（8–10 张）：设备概览 / 属性 / 磁盘 / 性能、启动、APK、仓库列表、仓库详情、git dirty、工具可用性弹窗。
- 基线目录：`tests/visual/baselines/`（仅链路成功时提交）；diff 输出写 `.scratch/`，不提交。
- 比对：`image` dev-dependency；逐像素通道容差 8，差异像素占比 ≤ 0.3% 为通过；输出 diff 图便于定位。

**结论记录**：S0 工单写「采用方案 / 失败原因 / 回退方式」；后续切片按结论执行。

---

## 5. 风险闸门与升级路径

| 闸门 | 触发 | 处理 |
|---|---|---|
| G0 构建环境 | `10` 未通过 | 不开始 S0；先解决 CMake / MSVC / Windows SDK |
| G1 虚拟列表性能 | S1 5000 行 / 1s 下 p99 ≥ 16ms 或明显掉帧 | 停止 S1；新开票评估分页 / 行高固定 / 刷新节流；不得硬推 |
| G2 弹窗 / toast Root | S0 无法在 Root 层挂载 | 新开票确认 base API；页面内禁止自绘遮罩 |
| G3 分支扫描 | S5 扫描期间卡顿 / 取消 panic | 停止 S5；新开票评估降低并发或改单项目串行 |
| G4 视觉链路 | S0 截图不可行 | 回退人工目视，记录缺口；不阻塞切片 |
| G5 能力缺口 | 任一 parity 项无法在 base-only 下实现 | 停止当前切片，回到本图新开票；禁止引入 component 或改需求绕过 |

**规则**：闸门失败只在工单里记录现象、复现步骤、测量值，然后新开票；不在当前切片里临时加复杂度。

---

## 6. 提交策略（已确认：直接在 main）

- **不建长期分支**；按切片在 `main` 上提交，每个提交必须 `cargo build` 通过。
- **提交粒度**：一片 3–7 个原子提交，按「依赖 / 主题 / 组件 / 页面 / 验收」拆分；避免一个提交混多个页面。
- **提交信息**：沿用仓库现有简短中文风格，加切片前缀，例如：
  - `迁移 S0：切换 gpui 入口并移除 iced`
  - `迁移 S0：主题 token 与尺寸基座`
  - `迁移 S1：设备列与在线选择`
  - `迁移 S1：性能轮询与进程表`
- **切片边界打 tag**：`migrate-s0` … `migrate-s6`；tag 是本地的，是否推送按需。
- **回滚**：优先 `git revert <切片首提交>..<切片末提交>`；禁止未经确认的 `reset --hard`。
- **不提交**：`.scratch/`（规划与截图 diff）、`target/`、临时日志。执行工单只提交 `src/`、`Cargo.toml`、`Cargo.lock`、`assets/`、`tests/visual/baselines/`（若启用）。
- **每个切片结束**：更新对应执行工单的状态与验收证据，再进入下一片。

---

## 7. 执行工单模板（复制即用）

```markdown
# Sx · <切片名称>

Type: task
Status: open
Blocked by: <上一片 / 10>

## 覆盖
- parity: <ID 列表>
- 前置产物: spec-architecture.md / spec-parity.md / design-spec.md

## 范围
- <做什么>

## 不包含
- <明确排除，避免范围蔓延>

## 关键文件
- <src/...>

## 验收
- [ ] cargo build / clippy
- [ ] parity 逐条全绿（附证据）
- [ ] 视觉与原型一致（截图基线或人工记录）
- [ ] 无 iced 引用进入编译图
- [ ] 阻塞调用在 background_spawn
- [ ] 5 分钟无 panic / 卡顿
- [ ] 打 tag migrate-sX

## 风险闸门
- <本片特有闸门；失败则新开票>
```

---

## 8. 冻结结论（2026-11-12 用户确认）

1. **切片粒度**：按 v2 IA 收敛为 7 片（S0–S6），不保留旧 12 片。
2. **双框架过渡**：S0 直接切 GPUI 主入口并移除 iced 依赖；旧文件暂留不编译，S6 删除。
3. **验收方式**：尝试离屏截图检测；S0 做可行性验证，失败回退人工目视 + parity 清单。
4. **提交策略**：直接在 `main` 提交，每提交可编译，切片边界打 tag。

→ 本文件冻结，作为后续编码迁移 effort 的切片与验收依据。执行中发现能力缺口，按 §5 新开票，不在本文件就地改口径。
