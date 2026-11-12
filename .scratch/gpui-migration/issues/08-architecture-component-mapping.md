# 08 · 目标架构与组件映射

Type: grilling
Status: resolved
Blocked by: 01, 02, 03, 04

## Progress

- 2026-11-12 认领。已读 `01`–`04` research、`06`/`07` 产物与现有 `src/`（app / pages / widget / resource / platform / db / util）。三项结构决策经用户确认后产出 [spec-architecture.md](../spec-architecture.md)，工单关闭。

## Question

基于四张 research 票的结论，定下迁移后的目标架构。

已确定的技术基线（来自 `01`–`04`）：`gpui-kit = "0.9.1"` 且 `default-features = false`（GPUI + gpui-base）；设计 token 落 `gpui_base::Theme`；弹窗/浮层必须挂 Root 层；库中没有 IconButton / SearchInput；无内建路由；阻塞命令只走 `background_spawn`；rusqlite 用 `Arc<Db>` + `Mutex<Connection>`。

1. **模块结构**：`app` / `pages/*` / `widget/*` / `resource/*` 如何对应到 gpui 的 entity 与 view；是否需要新的分层（如 `ui/` 与 `domain/`）。
2. **状态归属**：顶层 App 持有全部页面 entity，还是页面按需创建/销毁；设备上下文（当前 serial）存在哪里，跨页面如何订阅。
3. **路由与 action**：页面切换的表达方式（无内建路由，需基于 NavStack 或自建）；深链接（Repo → RepoDetail → GitDetail）的状态传递；返回栈。
4. **异步**：后台任务由谁发起、结果回到哪个 entity、过期结果如何丢弃（依据 `02`）。
5. **错误与反馈**：toast / inline banner / 弹窗的判定规则；现有 `status_message` / `error_message` 如何统一。
6. **资源策略**：`strings.rs` 是否保留（建议保留，作为文案单一来源）；`colors.rs` / `dimens.rs` 是否被自研 token 取代。
7. **自研 widget 清单**：`gray_button`、`icon_button`、`list_item`、`overlay_sheet`、`search_input`、`sort_header`、`title_bar` 分别用 base 原语自绘，还是组合 `Button.ghost().icon()` / `Input` 等现成件。
8. **复用边界**：`platform.rs` / `db.rs` / `util/sort.rs` 是否原样保留；需要为 gpui 改动的最小接口。

产出：目标架构说明（含模块图）写入 `.scratch/gpui-migration/spec-architecture.md`，并附「组件映射表」。

## Answer

产出：[spec-architecture.md](../spec-architecture.md)（2026-11-12 冻结）。

八问结论：

1. **模块结构**：新增 `ui/` 设计系统层（base 原语 + 自研样式 + token），`pages/*` 按 5 个页面重组（device 拆 4 Tab 文件、repo 拆 list/detail/git/dialogs），`widget/*` 与 `message.rs` 删除；不新增 `domain/`，`platform.rs` / `db.rs` / `util/` 即服务层。
2. **状态归属**：4 个页面实体常驻，`AppShell` 持有并只做路由；设备 serial 存在 `DevicePage` 内，4 个 Tab 同属一个 entity，无需跨页订阅；仓库主从同理，无跨页深链接。
3. **路由与 action**：自建 `enum Page` 四项，无 NavStack / 返回栈；页内 Tab 与 `selected_repo` / `selected_project` 都是字段。不建全局 Message 与 Action 总线，交互直接 `cx.listener`。
4. **异步**：一次性结果用 `cx.spawn` + `background_spawn` + `WeakEntity::update`；性能轮询存 `Task` 字段，随 Tab / 页面 / 设备切换显式停止；每区域一个 generation 丢弃过期结果；分支扫描复用 `chunks(4)`。
5. **错误与反馈**：区域态（可重试的加载失败）/ toast（一次性动作结果）/ 弹窗内联（表单错误）三通道；`status_message` / `error_message` 拆成 `LoadState<T>` 与 toast，不使用页顶 banner。
6. **资源策略**：`strings.rs` 保留并扩充；`colors.rs` 由 `gpui_base::Theme` + `AppTokens` 取代；`dimens.rs` 由主题 token + `ui/metrics.rs` 取代；图标经 `build.rs` 字节常量 + 自研 `AssetSource` 加载。
7. **自研 widget**：`ui/button`（含 icon）、`ui/input`、`ui/table`（自绘 + `VirtualList`）、`ui/dialog`、`ui/toast`、`ui/rail`、`ui/title_bar`、`ui/status_bar`、`ui/panel`、`ui/progress`、`ui/list_row`；弹窗 / toast 一律挂 Root。
8. **复用边界**：`platform.rs` / `db.rs` / `util/sort.rs` 零改动；`rfd` 改同步调用并放进 `background_spawn`；删除 `tokio`；`quick-xml` 保留。

Grilling 确认：页面常驻 + 显式前后台、自建 `Page` 枚举、自绘表格 + base `VirtualList`。

遗留（写入 spec §10）：base Dialog/Toast/Input/Select 的精确 API 与 `VirtualList` 5000 行性能在 S0/S1 验证，全部封装在 `ui/` 内，页面不直接依赖。
