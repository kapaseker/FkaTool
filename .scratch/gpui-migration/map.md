# gpui-kit 迁移地图

- Tracker: 本地 markdown（`.scratch/gpui-migration/`）
- 起始日期: 2026-11-11
- 标签: `wayfinder:map`

## Destination

产出一份可直接执行的 gpui-kit 迁移三件套：

1. **高保真静态 HTML 原型**：覆盖 parity 基线的全部界面 + 关键弹窗 + 空态/加载态/错误态，使用自研视觉语言（`06` 按 v2 IA 收敛为 5 页，见 Decisions）。
2. **目标架构与组件映射规格**：设计 token、状态与路由模型、异步执行模型、自研 widget 清单、gpui-kit 组件映射。
3. **可执行的施工工单**：按垂直切片切分（S0 壳 → S1 Device 试点 → S2–S5 其余页面 → S6 收尾），每张工单带 parity 验收标准；切片、验收与提交策略见 [spec-slices.md](spec-slices.md)。

本图终点 = **方案与原型冻结，不含实际编码迁移**。编码迁移按图产出的工单另起 effort 执行。

## Notes

- **平台**：仅 Windows（[lib.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/lib.rs#L1-L2) 对非 Windows 直接 `compile_error!`）。不写跨平台兼容层。
- **范围**：严格 parity。只搬现有功能，不新增；`todo.md` 的日志框架与排序增强不在本次范围。
- **视觉**：自研。不得照搬 iced 现状，也不得直接采用 gpui-component 默认视觉；优先 gpui-base + 自研设计系统，组件行为可参考 gpui-component，但外观与信息架构由本次设计决定。
- **施工顺序**：垂直切片 —— 壳（窗口/侧边导航/主题/路由）→ Device 页端到端试点 → 其余 9 页批量 → 删除 iced。
- **节奏**：每个 session 最多解决 1 个非 research 工单。
- **资料源**：<https://gpui-kit.com/docs/>、<https://github.com/longbridge/gpui-kit>。
- **现状**：iced 0.14；`src/app.rs` 顶层路由 + `ViewModel` trait；`src/platform.rs` 同步阻塞命令（adb / keytool / apksigner / git / df / top / pm）；`src/db.rs` rusqlite（launcher / repo）；`src/resource/*`（strings / colors / dimens / image）；`src/widget/*` 6 个自绘 widget。
- **环境**：已就绪（`10` 实测）——Rust 1.99.1 MSVC、VS2022 Community 17.14.29、MSVC 14.44.35207、Windows SDK 10.0.26100.0、CMake 3.31.8；gpui-kit 0.9.1 最小项目可编译、DX11 可开窗。

### 已锁定决策（charted）

- 终点为规划终点：产出方案与原型，地图内不施工。
- 原型覆盖全部 10 页，重做信息架构，交付静态 HTML。
- 复用 `platform.rs` / `db.rs` / `resource` 的语义，重写 UI 层，最终删除 iced。
- 深色优先主题，浅色作为可切换项。
- 迁移期间严格 parity。
- 施工走垂直切片。
- 原型覆盖全量状态（弹窗 / 空 / 加载 / 错误）。
- 视觉由本次设计自研，不参考 iced 与 gpui 默认实现。

### Parity 基线（现有功能清单）

| # | 页面 | 现有能力 |
|---|------|----------|
| 1 | Home | 检测 adb / keytool / apksigner / git 是否可用；设备、启动工具、APK、Repo 四个入口（**06 评审确认：入口卡与 rail 重复，有意删除**；工具检测保留，迁移为状态栏 adb 点 → 检测对话框。`07` 冻结时 Home 页本身不在验收范围，功能按新位置对照） |
| 2 | Device | `adb devices` 列表与选择、刷新；WiFi ADB 连接（IP 输入、历史、连接中、错误）；系统签名拉取（framework-res → keytool → SHA1/SHA256）；HOME/BACK 键；打开系统设置 / 开发者选项；跳转 Prop / Runtime / Disk |
| 3 | Device / Prop | 属性 / 权限双 Tab；两个搜索框；属性名值列表；权限列表 + protectionLevel 过滤；加载 / 空 / 无匹配 |
| 4 | Device / Disk | `df -h` 表格（文件系统 / 总容量 / 已用 / 可用 / 使用率 / 挂载点）；列排序；使用率进度条；加载 / 空 / 错误 |
| 5 | Device / Runtime | CPU 使用率（用户 / 系统 / 空闲）与内存（已用 / 总计 / 空闲）；可调刷新间隔；进程表（PID / USER / CPU% / MEM% / TIME / ARGS）+ 搜索 + 排序 + 结束进程；包列表加载；成功 / 失败提示 |
| 6 | Startup | 启动器列表（名称 / 路径 / 启动 / 编辑 / 删除）；添加 / 编辑弹窗；文件选择；删除确认；编辑模式 |
| 7 | APK | 选择 APK 文件；apksigner 读取签名（SHA1 / SHA256）；加载 / 错误 |
| 8 | Repo | Repo 列表；添加 / 编辑（名称 + 目录选择）；删除确认；编辑模式；打开目录；进入详情；git 未安装提示 |
| 9 | RepoDetail | 解析 `.repo/manifests/default.xml` 项目列表；本地 / 远端 / Manifest 分支扫描进度（L/R/W）；错误提示；进入 GitDetail |
| 10 | GitDetail | 单项目 `git status`（含忽略 symlink 模式）；加载 / clean / dirty |

## Decisions so far

<!-- 每个已解决工单一行：名称 + 一句话结论 + 链接。 -->

- [01 · gpui-kit 能力基线与定制边界](issues/01-gpui-kit-capability-baseline.md)：gpui-kit 0.9.1 可用；采用 `default-features = false` + gpui-base 自研视觉；component 内部尺寸不可改；Windows 窗口图标需 EXE 资源。
- [02 · gpui 异步模型与阻塞命令执行](issues/02-gpui-async-blocking-commands.md)：阻塞命令走 `background_spawn` 并用 `this.update` 回传；定时用 `executor.timer` + 自持 Task；rusqlite 用 `Arc<Db>` + `Mutex<Connection>`；可移除 tokio。
- [03 · gpui-kit 数据展示与交互组件盘点](issues/03-gpui-data-display-components.md)：DataTable 虚拟化可承载 5000 行；弹窗必须挂 Root；无 IconButton / SearchInput；Sidebar 不引入（`05` 已复核确认，自绘图标栏）。
- [04 · 主题、字体、图标与资源定制](issues/04-gpui-theme-font-icon-assets.md)：设计 token 落 `gpui_base::Theme`；主字体 Microsoft YaHei UI；单色 SVG 图标；逻辑像素；自绘标题栏用 `WindowControlArea`。
- [05 · 设计方向与信息架构](issues/05-prototype-design-direction.md)：锁定方向 **A 工作台**；自绘 64px 图标栏不引入 Sidebar；施工规范见 [prototype/design-spec.md](prototype/design-spec.md)。
- [06 · 全量静态 HTML 原型](issues/06-prototype-full-html.md)：定稿 [prototype/06-app.html](prototype/06-app.html)。桌面舞台演示壳内嵌 **5 页**（设备 / 启动 / APK / 仓库 / 仓库详情）+ 7 弹窗 + 全状态；评审装置（规范浮层、数据状态切换器）全部位于 App 窗口外。评审反馈 1–25 已全部收敛，全量回归 7 项 PASS。
- [07 · 原型评审与 parity 验收清单冻结](issues/07-prototype-review-parity-freeze.md)：冻结 [spec-parity.md](spec-parity.md)（12 组约 55 条可勾选验收项 + 基线→v2 差异台账）。基线 10 项无遗漏；grilling 确认三项：GitDetail 内联不加按钮、结束进程一律二次确认（新增弹窗 7）、设备列只显示在线数。**`09` 拆工单与验收只认 spec-parity，不认旧 App 页面。**
- [08 · 目标架构与组件映射](issues/08-architecture-component-mapping.md)：锁定 4 个常驻页面实体 + 自建 `Page` 枚举（无 NavStack）；新增 `ui/` 设计系统层，删除 `widget/` / `message.rs`；表格自绘 + base `VirtualList`；`platform.rs` / `db.rs` / `util/sort.rs` 零改动。产出 [spec-architecture.md](spec-architecture.md)。
- [09 · 迁移切片与验收标准](issues/09-migration-slices-acceptance.md)：按 v2 IA 收敛为 **7 片**（S0 基座 → S1 Device 试点 → S2 启动 → S3 APK → S4 仓库列表 → S5 仓库详情+git → S6 收尾）；直接 main 提交 + 切片 tag；验收尝试离屏截图，失败回退人工目视。产出 [spec-slices.md](spec-slices.md)。
- [13 · S2 启动页](issues/13-s2-startup.md)：启动器列表 + 编辑模式 + 添加/编辑/删除弹窗落地；新增 `ui/switch`、按钮 danger 变体、play/edit/trash 图标；`ui-test` 增加 `Step::Type` 与 `startup-full` 端到端场景。待提交并打 tag `migrate-s2`。
- [14 · S3 APK 页](issues/14-s3-apk.md)：选择 APK（只读路径 + folder 图标按钮）+ 签名面板三态（正常三行逐行复制 / 骨架 / 错误重试）；新增 `Icon::Folder`、`ui-test` 的 `Step::OpenApk` 与 `apk` / `apk-error` 场景；顺带修正 `table::error` 左对齐内联布局。已提交并打 tag `migrate-s3`。
- [15 · S4 仓库列表](issues/15-s4-repo.md)：列表行（打开目录 / 进入详情 / 编辑 / 删除）+ 编辑模式 + 添加/编辑/删除弹窗 + 非仓库标记 + 详情壳；新增 `Icon::Forward`、`Step::OpenRepo` 与 `repo` / `repo-dialog` / `repo-detail` 场景。已提交并打 tag `migrate-s4`。
- [16 · S5 仓库详情 + 内联 git status](issues/16-s5-repo-detail.md)：面包屑页头 + Manifest 五列表 + 并发 4 分支扫描（进度 / 取消 / generation 防过期）+ 右栏内联 git status（clean / dirty / 忽略 symlink 开关 / 刷新 / 错误重试）；Manifest 解析失败带行号；新增 `repo-detail-git` 场景与本地 fixture。已提交并打 tag `migrate-s5`。
- [17 · S6 收尾与全量回归](issues/17-s6-cleanup.md)：删除全部旧 iced 实现（message / widget / 旧 pages 10 个 / colors / dimens）与 `platform` 无调用方函数；清理既有 clippy 警告并全仓 `cargo fmt`；release 构建与 9 个 ui-test 场景全绿。待提交并打 tag `migrate-s6`。
- [10 · 构建环境准备](issues/10-build-environment.md)：环境齐备，CMake 3.31.8 / MSVC 14.44 / SDK 10.0.26100；gpui-kit 0.9.1 最小项目全量 3.15 分钟、增量 4.65 秒、0 警告，DX11 开窗正常。**S0 可开工，无阻塞**。产出 [research/10-build-environment.md](research/10-build-environment.md)。
- [11 · S0 基座与壳（执行）](issues/11-s0-base-shell.md)：依赖切到 gpui-kit 0.9.1（base-only）、1180×760 无边框壳、`ui/` 8 个壳组件、4 个常驻占位页 + 成对生命周期、G6 工具弹窗、G7 状态栏、toast 成功/失败冒烟全部通过；截图链路结论 **可行**（PrintWindow 抓像素 + PostMessage 驱动点击，不要求前台）。两处 base 偏差已记录：toast 需自研 RootPlugin；`Dialog` 必须用 `DialogPopup`（occlude）+ 打开时手动 `window.focus`，否则误关 / Esc 无效。
- 原型 IA 独立设计（`06` 评审反馈 3）：**parity 基线只约束功能覆盖，不约束页面结构**。最终结构：rail 四项 设备/启动/APK/仓库（反馈 22，原工具页双 Tab 拆为独立入口）；设备页主从 + 概览/属性/磁盘/性能 Tab；启动页单页列表；APK 页单页（选择 + 签名面板）；仓库列表 + 详情主从（git status 内联）；无首页，工具检测在状态栏浮层。详见 design-spec §1.1。`07` 冻结验收清单时按「功能 × v2 界面位置」对照，勿按旧 App 页面数对照。**边界（反馈 5）：结构可自由设计，功能范围以 parity 基线为限，不得自创基线外功能**（已删自创的「最近操作」区块）。

## Not yet specified

- ~~导航容器的最终形态~~ 已定：自绘 64px 图标栏（`05` 关闭，不引入 gpui-component Sidebar）。
- ~~图标资产管线~~ 已定：沿用 `build.rs` 生成字节常量，新增 `resource/assets.rs` 实现 `AssetSource`；16px 单色 SVG，`text_color` 着色（`08`）。
- 运行时进程表的实测性能与刷新节流（5000 行，尚未实测）。
- Windows EXE 图标资源方式（build.rs / `.rc` 资源）——S0 未做，顺延到 S6。
- 高 DPI（125% / 150%）走查——S0 只验了 100%，随首个真实页面（S1）一并走查。
- ~~切片施工工单的具体粒度与顺序~~ 已定：7 片 S0–S6，验收与提交策略见 [spec-slices.md](spec-slices.md)；S0 前置为 `10` 构建环境。

## Out of scope

- `todo.md` 中的日志框架与排序增强（另起 effort）。
- macOS / Linux 支持。
- 业务逻辑重构、DB schema 变更、新增功能。
- 安装包、自动更新、CI 发布链路。
