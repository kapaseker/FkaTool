# gpui-kit 数据展示与交互组件调研

> 调研对象：`longbridge/gpui-kit`（crate `gpui-kit` / `gpui-component`）
> 版本：仓库 `0.9.1`，commit `7cd921d`（2026-11-11）；内部依赖 `gpui-pre = 0.3.12`
> 目的：为 FkaTool（Windows-only Android 源码工具，10 个页面）从 iced 迁移到 gpui-kit 做组件选型
> 结论口径：**仅代表 gpui-kit，不代表上游 zed `gpui` 的组件能力**

## TL;DR

- **主表格用 `DataTable`**：行/列双虚拟化，官方 story 提供 100/500/5,000/10,000/1,000,000 行档位，**5000 行进程表可用**；但行高统一（默认 32px），排序/过滤要自己实现。
- **列表用 `List`**：内置搜索（`searchable(true)` + `perform_search`）、Enter/Esc 语义、可变内容但**统一行高**（测量代表项后套用全表）。
- **变高行（RepoDetail 卡片）用 `VirtualList`**：自己传每项 `Size<Pixels>`，仍是虚拟滚动。
- **`Dialog`/`AlertDialog`/`Sheet` 覆盖全部弹窗**，但必须挂在 `Root` 层（`window.open_dialog/open_sheet`），现有的页面内自绘遮罩要拆掉；builder 会被重复调用，必须幂等。
- **`Button` + `Tooltip` + `Input` + `Select` + `Notification`** 足以替换 `gray_button/icon_button/search_input/pick_list/status_message`；库中**没有** `IconButton`、`SearchInput` 类型，按约定组合即可。
- **Sidebar / Dock / Tabs 不需要**：当前是「Home 磁贴 + 返回」的单层路由，引入只会增加复杂度。`TitleBar` 值得直接替换自绘标题栏。

## 0. 调研方法与信息可信度

| 级别 | 说明 |
|---|---|
| 文档 | [gpui-kit.com/docs/components](https://gpui-kit.com/docs/components/) 对应仓库 `website/component/*.md` |
| 源码 | 仓库 `crates/component/src/**`（本次为 `git clone --depth 1` 到临时目录静态阅读，未参与编译） |
| 示例 | 仓库 `crates/story/src/stories/*`（官方 storybook） |
| 未确认 | 文档与源码均无法支撑，或需要实机压测才能得出结论的内容 |

未做任何基准测试，因此所有性能结论都是**实现机制推断 + 官方声明**，不是实测 FPS。
5000 行进程表的判断依据是虚拟滚动实现方式与官方 story 的行数档位，落库前建议用 `cargo run -p story` 实测一次。

## 1. 数据展示

### 1.1 DataTable（核心组件）

文档：<https://gpui-kit.com/docs/components/data-table>
源码：`crates/component/src/table/{data_table.rs,state.rs,column.rs,delegate.rs}`

#### API 形态

三段式，与 iced 的「自己拼 row/column」完全不同：

1. **`TableDelegate` trait**（你实现数据与渲染）
   - 必需：`columns_count(&App)`、`rows_count(&App)`、`column(col_ix, &App) -> Column`
   - 单元格：`render_td(row_ix, col_ix, &mut Window, &mut Context<TableState<Self>>) -> impl IntoElement`
   - 整行自定义：`render_tr(...) -> Option<impl IntoElement>`（返回 `Some` 时跳过逐列渲染）
   - 表头自定义：`render_th(...)` / `render_header(...)`
   - 排序：`perform_sort(col_ix, ColumnSort, ...)`，**排序逻辑由业务侧实现**（`Ascending / Descending / Default`）
   - 右键菜单：`context_menu(row_ix, PopupMenu, ...) -> PopupMenu`
   - 可见区变化：`visible_rows_changed(Range<usize>, ...)`（滚动时回调，适合按需拉数据）
   - 分页/无限加载：`has_more`、`load_more_threshold`、`load_more`、`loading`
   - 列宽自适应：`fit_column`（双击列边界按内容自适应，可选）
   - 无障碍：`cell_label` / `row_label`（`render_td` 画的文本屏幕阅读器读不到，必须回填 label）

2. **`TableState<D>`**（状态）
   - `TableState::new(delegate, window, cx)`
   - 选择：`.row_selectable(true)` / `.col_selectable(true)` / `.cell_selectable(true)` / `.select_on_modifier_click(false)`
   - 列：`.col_resizable(true)` / `.col_movable(true)` / `.sortable(true)`
   - 读写选择：`selection() -> TableSelection`、`set_selection(...)`、`selected_row() / selected_col() / selected_cell()`、`clear_selection()`
   - 滚动：`scroll_to_row(row_ix, cx)`、`visible_range()`
   - 列宽：`fit_col(col_ix, window, cx)`、`col_width(col_ix)`

3. **`DataTable::new(&state)`**（渲染）+ `Sizable`
   - `.with_size(px(32.))` 设**表体行高**；`.header_row_height(px(48.))` 单独设表头行高
   - `.stripe(true)` 斑马纹、`.bordered(true)` 外框、`.fixed_cols_border(true)` 固定列分隔线
   - `.scrollbar_visible(bool, bool)`（竖向、横向）

#### 列定义（`Column`）

```rust
Column::new("cpu", "CPU%")
    .width(80.)            // 固定宽；不设则 flex
    .sortable()            // 表头出现排序箭头
    .text_right()          // 数字列右对齐
    .fixed(ColumnFixed::Left)   // 冻结列
    .resizable(false)      // 禁止拖宽
    .movable(false)        // 禁止拖动换位
    .selectable(false)     // 该列单元格不可选中（操作列常用）
    .min_width(..) / .max_width(..)
    .ascending() / .descending()   // 默认排序方向
```

#### 性能上限（5000 行进程表的关键）

- **行虚拟化**：`state.rs` 直接使用 GPUI 的 `uniform_list`，只渲染可见行；源码注释与文档均写明「Only visible rows are rendered」，`visible_rows_changed` 在滚动时回调。
- **列虚拟化**：`TableVisibleRange` 同时维护 `rows` 与 `cols` 两个可见区间，横向滚动时只渲染可见列。
- **行高是统一的**：`uniform_list` + `options.size.table_row_height()`（`sizing.rs` 默认 32px，`small` 30 / `large` 40 / 可自定义）。
  - 含义：**不能按行变高**。进程表、磁盘表这类单行内容完全没问题；RepoDetail 那种「三行分支信息 + badge」的卡片行不适合 DataTable。
- 官方 README 声明 DataTable 支持「hundreds of thousands of rows」；官方 story 的行数档位为 100 / 500 / **5,000** / 10,000 / 1,000,000（`data_table_story.rs` 的 `ChangeRows` 菜单）。
- 结论：**5000 行正好是官方 story 覆盖的档位，可用**。真正的成本在业务侧：每次刷新都对 5000 条做 filter + sort（现有代码已经是这样），这部分与组件无关。
- 注意：`render_td` 每次滚动/重绘都会对可见行调用，单元格里避免做重计算，状态请放在 delegate 字段里；刷新数据时改 delegate 后 `cx.notify()`，**不要重建 `TableState`**（会丢滚动位置与选中态——这是实现推断，未见文档明文）。

#### 自定义视觉

- 单元格返回任意 `impl IntoElement`：文档示例里有 badge、进度条、操作按钮、头像，全部是 `div()` 自由拼装。
- 行/表头可整行接管：`render_tr` / `render_th`。
- 表格外层是 `Styled`（GPUI 的 Tailwind 风格 API），可 `.border_0().rounded_none()` 等；行/表头底色来自主题 token（`table`、`table_head`、`table_even`、`table_active` 等）。
- 单元格内可直接用 `Button`、`Icon`、`Progress`（见 §1.6）。

#### 键盘操作

- 文档明确「Keyboard Navigation: Full keyboard support for all selection modes」；方向键在行/列/单元格之间移动，`Down` 会记住上次的行列位置。
- 选择事件（`state.rs` 的 `TableEvent`）：`SelectRow(usize)`、`DoubleClickedRow(usize)`、`SelectColumn(usize)`、`SelectCell(usize, usize)`、`DoubleClickedCell(usize, usize)`、`ColumnWidthsChanged(Vec<Pixels>)`、`MoveColumn(usize, usize)`、`RightClickedRow(Option<usize>)`、`RightClickedCell(usize, usize)`、`ClearSelection`。
- 双击有专门事件（`DoubleClickedRow` / `DoubleClickedCell`），「双击打开详情」可直接用。
- **未确认**：Enter 触发「打开详情」没有内置语义，需要自己加 action；表头排序的键盘触发方式文档未写。

### 1.2 Table（轻量静态表）

文档：<https://gpui-kit.com/docs/components/table>

- 纯声明式、无状态的组合件：`Table / TableHeader / TableBody / TableFooter / TableRow / TableHead / TableCell / TableCaption`。
- 无虚拟滚动、无排序、无列管理、无选择、无键盘导航（文档对比表明确列出）。
- 用法：`Table::new().child(TableHeader::new().child(TableRow::new().child(TableHead::new().child("Name"))))...`
- 全部实现 `Styled`，可直接改边框、圆角、底色、单元格 padding。
- 适用：**设置页里的固定小表**（如签名结果摘要、字段对照），不要用于进程表。

### 1.3 List（虚拟化列表 + 内置搜索）

文档：<https://gpui-kit.com/docs/components/list>
源码：`crates/component/src/list/{list.rs,list_delegate.rs,list_item.rs}`

#### API 形态

- `ListDelegate` trait：`type Item`、`items_count(section, &App)`、`render_item(IndexPath, &mut Window, &mut Context<ListState<Self>>) -> Option<Self::Item>`
- 可选能力（trait 默认实现即可用）：
  - 分组：`sections_count` / `items_count(section)` / `render_section_header` / `render_section_footer`（空 section 自动隐藏）
  - **搜索**：`ListState::new(...).searchable(true)` 会在列表顶部内置一个搜索框；实现 `perform_search(query, window, cx) -> Task<()>` 自行过滤
  - 加载态：`loading()` + `render_loading()`；空态：`render_empty()`
  - 无限滚动：`has_more` / `load_more_threshold` / `load_more`
  - 选中：`set_selected_index(Option<IndexPath>, window, cx)`
- `ListItem::new(ix).child(...).suffix(|_,_| ...).selected(bool).disabled(bool).check_icon(..).confirmed(bool).on_click(...)`
- `List::new(&state).max_h(px(400.)).scrollbar_visible(false).paddings(Edges::all(px(8.)))`
- 滚动控制：`scroll_to_item(IndexPath, ScrollStrategy::Center, window, cx)`、`scroll_to_selected_item`、`set_selected_index`

#### 性能

- 源码使用 `v_virtual_list`，只构建可见项。
- **行高统一**：`prepare_items_if_needed` 只测量一个「代表项」（默认各 section 第一项，可用 `set_item_to_measure_index` 指定），把该高度套用到所有行；分组头/尾高度单独测量。列表项外层还有 `overflow_hidden`。
  - 含义：**List 不支持逐行不同高度**。内容更高的行会被裁切；RepoDetail 若某些行多一行分支信息，应该用 VirtualList 或自己保证行高一致。
- 官方示例以 5000 项起步，没有专门的行数上限声明；单屏可见 10–20 项时开销很小。

#### 视觉定制

- 每个 item 是完全自定义的 `div()` 树（可放多行文本、badge、按钮、进度条）。
- `ListItem` 自带 hover / selected / disabled / confirmed 状态样式，且实现 `Styled`，可覆盖。
- 列表背景、边框、分割线通过主题与 `Styled` 控制。

#### 键盘

- 源码中的 keybinding：`up` / `down` 选择、`enter` 确认、`escape` 取消、`shift-enter` 次级确认（`list.rs` 顶部 `KeyBinding` 块）。
- `ListState::focus()` 在有搜索框时直接把焦点给搜索框；搜索框内打字即过滤，`Enter` 选中。
- 事件 `ListEvent::{Select(IndexPath), Confirm(IndexPath), Cancel}`。

### 1.4 VirtualList（自绘表格的兜底方案）

文档：<https://gpui-kit.com/docs/components/virtual-list>
源码：`crates/component/src/virtual_list.rs`

- 函数式 API：
  ```rust
  v_virtual_list(cx.entity().clone(), "id", item_sizes /* Rc<Vec<Size<Pixels>>> */,
      |view, visible_range, window, cx| visible_range.map(|ix| ...).collect())
      .track_scroll(&scroll_handle)
  ```
- `item_sizes` 由业务侧预先计算（`size(px(width), px(height))`），因此**支持每一行不同高度**；`h_virtual_list` 为横向版本。
- 文档示例：5000 项、变高行、以及「多列类表格布局」示例。
- 性能：只渲染 `visible_range`，与 DataTable 同一套虚拟化思路；没有单元格选中/排序等表格语义，全部自己写。
- 键盘：无内置导航，需要自己实现 action 与焦点管理。
- 用途：**RepoDetail 这类「多行卡片 + badge」的变高行**，或将来需要「表头吸顶 + 自定义行高分配」而 DataTable 不够用时。

### 1.5 Badge

文档：<https://gpui-kit.com/docs/components/badge>

- `Badge::new().count(3).child(Icon::new(IconName::Bell))`，`count > 0` 才显示，默认上限 99（`.max(n)` 可改）。
- 变体：数字（默认）、`.dot()` 小红点、`.icon(IconName::X)`。
- `Sizable`：`.small() / .large()`；颜色 `.color(cx.theme().blue)`。
- 定位是「附着在图标/头像角上的角标」，**不是状态标签（Tag/Pill）**。RepoDetail 的 L/R/W 分支状态更适合用 `Label` + 主题色，或自己用 `div().px_2().rounded()` 拼一个 pill（官方示例里 badge 风格单元格就是这么写的）。

### 1.6 Progress

文档：<https://gpui-kit.com/docs/components/progress>

- 线性：`Progress::new("id").value(75.0)`（0–100 的 f32）；不确定态 `.loading(true)`。
- 尺寸：`.xsmall()` 4px / `.small()` 6px / 默认 8px / `.large()` 10px；也可 `.h(px(16.))`。
- 视觉：实现 `Styled`，`.rounded(px(2.))`、`.color(cx.theme().green_light)`、`.border_2()` 均可改。
- 圆形：`ProgressCircle`（同页文档）。
- 注意：`Progress` 是独立组件，**不能直接叠加文字**；现有进程表那种「进度条 + 居中小字」需要 `stack`/相对定位包一层（DataTable 的 `render_td` 里可以这么做）。
- 动画：值变化是否有过渡动画**未确认**（文档未描述）；5000 行只会渲染可见行，即使有动画也只影响可见单元格。

### 1.7 Chart

文档：<https://gpui-kit.com/docs/components/chart>

- 类型：`LineChart / BarChart / AreaChart / PieChart / RadarChart / CandlestickChart / SankeyChart`。
- API：`LineChart::new(data).x(|d| d.x.clone()).y(|d| d.y)`；`.linear() / .step_after() / .dot() / .stroke(color)`；`.tick_margin(n)`；坐标轴 `y_axis`、`y_tick_count`、`y_tick_format`、`x_tick_count`、`grid_columns`、`reference_line`、`y_padding`；支持动画、tooltip、legend、主题自适应。
- 数据规模：面向几十到几百个点（时间序列/分类），**无虚拟化**，不适合大规模数据。
- 当前 FkaTool 没有图表页面；若要给运行时页加「CPU/内存历史曲线」，用 `LineChart` + 最近 60–120 个采样点是合适量级。**性能上限未确认**（未做实测）。

#### 数据展示小结

| 需求 | 结论 |
|---|---|
| 5000 行进程表（PID/USER/CPU%/MEM%/TIME/ARGS + 搜索 + 排序 + 行内进度条/杀进程按钮） | **DataTable 可用**：虚拟滚动 + 固定行高（默认 32px）+ `render_td` 自定义单元格；搜索/排序业务侧实现（正好复用现有逻辑） |
| 磁盘表格、APK 签名结果 | DataTable（若行数大）或 Table（行数小、纯展示） |
| 属性/权限长列表 + 搜索 | List（`searchable(true)` + `perform_search`） |
| Repo 列表（名称 + 路径 + 操作按钮） | List（行高一致时最省事） |
| RepoDetail 项目表（3 行分支 + L/R/W 状态） | VirtualList（逐行自定义高度）；List 仅在所有卡片同高时可用 |
| CPU/内存进度显示 | Progress（叠文字需自包一层） |
| 分支状态角标 | 自绘 pill 或 Badge（Badge 更偏角标语义） |

## 2. 容器与导航

### 2.1 Tabs

文档：<https://gpui-kit.com/docs/components/tabs>
源码：`crates/component/src/tab/`

- `TabBar::new(id).selected_index(0).on_click(|ix, _, _| ...).child(Tab::new().label("Account"))`
- 变体：默认 / `.underline()` / `.pill()` / `.outline()` / `.segmented()` / `.folder()`（浏览器式文件夹页签）。
- 尺寸：`.xsmall() / .small() / .large()`（`Sizable`）。
- 附属：`.prefix(el)` / `.suffix(el)` / `.last_empty_space(el)`；每个 `Tab` 也可 `.prefix(IconName)` / `.suffix(Element)` / `.disabled(true)`。
- 多页签：`.menu(true)` 在末尾加下拉菜单；`.max_width(px(100.))` 截断长标题；`.track_scroll(&handle)` 支持横向滚动。
- 关闭按钮：没有内置 `closable`，官方示例用 `Tab::suffix(Button::new(...).icon(IconName::Close))` 自己挂。
- 视觉：实现 `Styled`，变异体 + 主题 token。
- 键盘：**未确认**（文档未提方向键切换，源码仅在 story 中演示点击；TabBar 本身没有 `KeyBinding` 段落）。
- 适用判断：当前 10 个页面是「首页 → 页面 → 详情」路由，不是页签式；Tabs 只有在 GitDetail 想拆「文件/提交」时才有价值。

### 2.2 Sidebar

文档：<https://gpui-kit.com/docs/components/sidebar>
源码：`crates/component/src/sidebar/`

- 结构：`Sidebar::new().header(SidebarHeader).child(SidebarGroup::new("Nav").child(SidebarMenu::new().child(SidebarMenuItem::new("Dashboard").icon(..).active(true).on_click(..)))).footer(SidebarFooter)`
- 折叠：`.collapsed(bool)` + `.collapsible(true)`，配合 `SidebarToggleButton::new().collapsed(bool)`。
- 嵌套项：`SidebarMenuItem::children([...])`，用于二级菜单。
- 右侧附加：`.suffix(Badge::new().count(5))`。
- 视觉：`Styled` + 主题；可整体换底色/宽度。
- 键盘：**未确认**（文档无键盘说明，未见 `KeyBinding`）。
- 适用判断：**不建议引入**。FkaTool 是「Home 磁贴 → 各页 + 顶部返回」的窄工具流，没有多级导航；引入 Sidebar 只会增加一列常驻空间和一套菜单状态。现有 `title_bar` 自绘件可平移到 `TitleBar`。

### 2.3 Dock

文档：<https://gpui-kit.com/docs/components/dock>
源码：`crates/base/src/dock/**` + `crates/component/src/dock/**`

- 面向 IDE 类多面板工作区：`DockSkin::dock_area(id, version, window, cx)` 返回 `(Entity<DockArea>, Rc<DockSkin>)`。
- 面板需要实现 `BasePanel`（`panel_name`、持久化）+ `Panel`（`title`、tab、toolbar）+ `Render`，并用 `panel_handle(panel)` 包一层。
- 布局是值类型：`DockLayout::h_split().child(DockLayout::tabs().panel_view(handle, cx), Some(px(240.))).child(..., None)`，`None` 表示占满剩余空间；支持 tabs / 水平 / 垂直嵌套，左/右/底部 `DockPlacement`。
- 持久化：`DockAreaState` 可 Serde 存盘，`dump(cx)` / `load(state, window, cx)`；面板用 `register_panel(cx, "Name", factory)` 注册以便恢复。
- 运行期操作：增删、激活、zoom、移动面板，事件 `DockEvent::LayoutChanged`。
- 视觉：`DockSkin::set_panel_style(PanelStyle::default(), cx)`、`set_toggle_button_visible(bool, cx)`；要彻底换皮可实现 `gpui-base` 的 renderer trait。
- 键盘：仓库有 `examples/dock` 演示键盘操作（文档提及 keyboard actions），具体绑定**未确认**。
- 适用判断：**严重过度设计**。我们是 10 个固定页面、单窗口、无多面板拖拽/布局持久化需求。唯一可能的用途是未来「进程表 + 详情」左右分栏，但那用 `h_resizable` 就够。

### 2.4 TitleBar

文档：<https://gpui-kit.com/docs/components/title-bar>
源码：`crates/component/src/title_bar.rs`

- `TitleBar::new().child(left).child(right)`，自带平台窗口控件；Windows 下为自绘按钮（最小化/还原/最大化/关闭，每个固定 35px 宽），标题栏高 34px（`TITLE_BAR_HEIGHT`）。
- 窗口接入：
  ```rust
  WindowOptions { window_bounds: Some(bounds), ..TitleBar::window_options() }
  ```
  或手写 `titlebar: Some(TitleBar::title_bar_options())` + `app_owns_titlebar_drag: true`。
- `.on_close_window(|_, window, cx| ...)` 可拦截关闭（文档标注 Linux only；Windows 上是否生效**未确认**）。
- 视觉：`Styled`，可改底色/边框；文档示例用主题色。
- 键盘：不涉及。
- 结论：**直接替换现有 `widget/title_bar.rs`**。Windows 的 34px 控件和拖拽区已经处理，避免自己实现 `WM_NCHITTEST`。

### 2.5 Split（Resizable）

文档：<https://gpui-kit.com/docs/components/resizable>
源码：`crates/component/src/resizable/`

- `h_resizable("id").child(resizable_panel().size(px(200.)).child(left)).child(right.into_any_element())`；`v_resizable` 为纵向；`ResizablePanel::size_range(Range<Pixels>)` 设 min/max。
- `on_resize(|state, window, cx| state.read(cx).sizes())` 读取尺寸；`ResizablePanelEvent` 可用。
- 独立拖拽条：`resize_handle("sidebar-edge", Axis::Horizontal).inside(HandleEdge::Trailing).on_drag(...)`，可用于「拖动侧栏宽度」而不必用整套 group。
- 视觉：拖拽条自带 hairline + hover/press 指示器，可 `with_handle_appearance(..)` 替换；动画遵循主题 motion token 与系统「减少动态效果」。
- 键盘：**未确认**（未见键盘调整面板宽度的绑定）。
- 适用判断：当前页面是单列流式布局，**不需要**；若将来做「左进程表 / 右详情」，这是正确选择。

### 2.6 Scrollable

文档：<https://gpui-kit.com/docs/components/scrollable>
源码：`crates/component/src/scroll/`

- 任何元素加 `.id("x")` 后可 `.overflow_scrollbar()`（双轴）/ `.overflow_y_scrollbar()` / `.overflow_x_scrollbar()`，在 GPUI 原生 `overflow_scroll` 基础上叠加滚动条。
- 手动模式：`.track_scroll(&ScrollHandle)` + `.vertical_scrollbar(&handle)` / `.horizontal_scrollbar(..)`。
- 滚动条可配 `ScrollbarAxis`、`ScrollbarMode`（文档 import 中出现），支持自定义宽度/颜色（**具体 setter 未逐项确认**）。
- 替代现有 `iced::widget::scrollable`；List / DataTable / VirtualList 已内置滚动与滚动条，不需要再包一层。

### 2.7 小结（容器与导航）

| 组件 | 是否引入 | 理由 |
|---|---|---|
| Tabs | 可选/暂不 | 现有路由不是页签；仅在 GitDetail 分栏时考虑 |
| Sidebar | 否 | 单层导航，Home 磁贴已足够 |
| Dock | 否 | 无多面板/布局持久化需求，接入成本远高于收益 |
| TitleBar | **是** | 直接替换自绘 `title_bar`，Windows 控件已实现 |
| Resizable | 暂不 | 单列布局；未来左右分栏再用 |
| Scrollable | **是（按需）** | 替换所有 `scrollable` 调用；表格/列表自带滚动 |

## 3. 浮层与反馈

> 共同前提：Dialog / Sheet / Notification 都渲染在窗口的 `Root` 层。必须用 `gpui_kit::open_window(...)` 开窗，或把根视图包进 `Root::new`；**页面自己不需要也不应该再画遮罩层**。这与现有 `overlay_sheet`（页面内 `stack!` 自绘遮罩）是根本差异。

### 3.1 Dialog / AlertDialog

文档：<https://gpui-kit.com/docs/components/dialog>、<https://gpui-kit.com/docs/components/alert-dialog>
源码：`crates/component/src/dialog/`

```rust
window.open_dialog(cx, |dialog, window, cx| {
    dialog
        .title("Add Repo")
        .child(v_flex().gap_3().child(Input::new(&name_input)))
        .footer(
            h_flex().justify_end().gap_2()
                .child(Button::new("cancel").label("Cancel")
                    .on_click(|_, w, cx| w.close_dialog(cx)))
                .child(Button::new("ok").primary().label("Save")
                    .on_click(|_, w, cx| { w.close_dialog(cx); /* 保存 */ })),
        )
        .overlay(true)            // 遮罩，默认 true
        .overlay_closable(true)   // 点遮罩关闭，默认 true
        .keyboard(true)           // ESC 关闭，默认 true
        .close_button(true)       // 右上角 X，默认 true
});
```

- `footer` 接收 `impl IntoElement`（**不是**闭包），所以按钮要自己拼；不写 `footer` 时用默认的 OK/Cancel，`on_ok` / `on_cancel` + `button_props(DialogButtonProps)` 配置文案与样式。

- 程序化关闭：`window.close_dialog(cx)`（关闭最上层）。
- 尺寸/滚动：`.w(..) / .max_w(..) / .h(..) / .margin_top(..)`；`.centered()` 垂直居中。对话框永不超出窗口（左右各留 16px，底部留 16px），正文区自动滚动。
- 入/退场动画：`DialogEntrance::{SlideDown(默认), Fade, FadeSlide, None}`；尊重系统「减少动态效果」。
- **重要坑**：`open_dialog` 的 builder 在浮层重建时会被**重复调用**，必须幂等、轻量；持久状态（`InputState` 等）要在打开前创建并捕获句柄。初始焦点要用 `Cell<bool>` 一次性 guard，不能每次 rebuild 都抢焦点。
- `AlertDialog`：Dialog 的预设版——默认点遮罩不关闭、无关闭按钮、footer 居中；适合「删除确认」。声明式写法 `AlertDialog::new(cx).trigger(..).content(|content, _, cx| ...)`；`DialogClose` 会触发 `on_cancel`。
- 键盘：ESC 关闭由 `.keyboard(true)` 控制；Enter 由 `on_ok` / footer 主按钮决定（文档「on_ok and on_cancel decide what Enter and Esc do」）。
- 视觉：`Styled`（`.rounded(..).bg(..).text_color(..).p_3()`），footer 可放任意元素。

**映射**：添加/编辑 Repo、添加/编辑启动器、WiFi ADB → `Dialog` + `Input`/`Select`；删除确认 → `AlertDialog`。

### 3.2 Sheet

文档：<https://gpui-kit.com/docs/components/sheet>

```rust
window.open_sheet_at(Placement::Bottom, cx, |sheet, _, _| {
    sheet.title("WiFi ADB").size(px(420.))
         .overlay(true).overlay_closable(true)
         .resizable(true)
         .child(form).footer(buttons)
         .on_close(|_, window, cx| { ... })
});
```

- `Placement::{Left, Right, Top, Bottom}`；`open_sheet(cx, ..)` 等价于 `open_sheet_at(Placement::Left, ..)`；`.size(px(..))` 对左右为宽、对上下为高。
- 顶部留白不是 builder 参数，来自主题 `sheet.margin_top`（默认等于标题栏高度）。
- 可放 List/任意视图；有 `footer` 槽。
- 视觉：`Styled`；`overlay(false)` 可做成常驻侧栏。
- 键盘：文档未列 ESC 绑定；`.overlay_closable(true)` 只约束点击遮罩（**未确认** ESC 行为）。
- 结论：现有 `overlay_sheet` 若是「从底部升起的面板」→ 用 `Sheet(Placement::Bottom)`；若是居中表单 → 用 `Dialog`。

### 3.3 Popover

文档：<https://gpui-kit.com/docs/components/popover>

- `Popover::new("id").trigger(Button::new(..)).anchor(Anchor::TopLeft).offset(px(8.)).arrow(true).child(content)`
- `trigger` 需实现 `Selectable`（Button 可以）；内容可以是任意 `RenderOnce`/`Render` 或 `Entity<T>`。
- 定位：`Top*` 锚点开在触发元素下方，`Bottom*` 开在上方；超出窗口时**夹紧而不翻转**。
- 视觉：`Styled`，箭头颜色回落到 `theme.popover`。
- 键盘：**未确认**（文档未提 ESC 关闭/方向键）。
- 用途：`icon_button` 的说明气泡/轻量操作面板；复杂表单请用 Dialog。

### 3.4 Tooltip

文档：<https://gpui-kit.com/docs/components/tooltip>

- 两种：GPUI 原生 `div().id(..).tooltip(|window, cx| Tooltip::new("...").build(window, cx))`，或组件内置 `.tooltip("...")`（Button、Switch、Checkbox、InputGroupButton 等）。
- 富内容：`Tooltip::element(|_, cx| h_flex()...)`。
- 快捷键提示：`Button::tooltip_with_action("Save", &SaveDocument, Some("Context"))`，或 `Tooltip::new("Delete").key_binding(Some(Kbd::new("Delete")))`。
- 触发：hover 或 focus；有 `tooltip_show_delay`（Button/Toggle/Switch/Checkbox/Radio/InputGroupButton）。
- 键盘：focus 可触发，满足可访问性；无额外导航。
- 结论：替换现有 `icon_button` 上的 hover 文案最合适，零自绘。

### 3.5 Notification（Toast）

文档：<https://gpui-kit.com/docs/components/notification>

- `window.push_notification("...", cx)`；带类型：`window.push_notification((NotificationType::Error, "msg"), cx)`。
- Builder：`Notification::new().title(..).message(..).with_type(NotificationType::Success).autohide(false).action(|_, cx| Button::new(..))`。
- 位置：默认右上，`Anchor` 可全局或逐条改；同位置的堆叠独立。
- 默认 5s 自动消失；鼠标悬停或键盘聚焦时倒计时暂停。
- 视觉：主题色 + 自定义内容。
- 键盘：可聚焦、可操作 action 按钮；无全局快捷键。
- 结论：替换现有 `status_message` 文本行，用于 adb 执行结果、签名成功/失败等一次性反馈。

### 3.6 Menu / Dropdown

文档：<https://gpui-kit.com/docs/components/menu>

- 右键菜单：`div().id("x").context_menu(|menu, window, cx| menu.menu("Copy", Box::new(Copy)).separator().menu("Delete", Box::new(Delete)))`
- 下拉：`Button::new("menu").dropdown_menu(|menu, window, cx| ...)`；`dropdown_menu_with_anchor(Anchor::TopRight, ..)`。
- 菜单项：`.menu(label, Box<dyn Action>)`、`.menu_with_icon`、`.menu_with_disabled`、`.menu_with_check`、`.link`、`.label`（分组标题）、`.separator()`；不想用 `Action` 时用 `PopupMenuItem::new("x").on_click(...)`。
- **设计要点**：菜单项以 GPUI `Action` 为一等公民，因此能自动显示对应快捷键；需要先 `actions!(...)` 声明。
- 键盘：文档明确「Built with accessibility and keyboard navigation in mind」；具体按键（上下/Enter/Esc）**未逐项确认**，但 `Action` 体系会参与 GPUI 的 keybinding 分发。
- 结论：DataTable 的 `context_menu` 与 `Button.dropdown_menu` 可直接承载「杀进程 / 删除 Repo / 更多操作」。

### 3.7 小结（浮层与反馈）

| 现有控件/场景 | 采用 | 备注 |
|---|---|---|
| `overlay_sheet`（自绘遮罩+面板） | `Dialog` 或 `Sheet` | 必须改用 `Root` 层，删除自绘遮罩 |
| 删除确认 | `AlertDialog` | 默认点遮罩不关闭 |
| 添加/编辑 Repo、启动器、WiFi ADB | `Dialog` + `Input`/`Select` | builder 必须幂等 |
| 操作提示 | `Tooltip` | hover/focus 均可 |
| 状态/结果提示 | `Notification` | 取代 `status_message` 单行文本 |
| 行内「更多」/右键 | `PopupMenu` / `context_menu` | 用 `Action` 声明可显示快捷键 |

## 4. 输入

### 4.1 Input（TextInput）

文档：<https://gpui-kit.com/docs/components/input>
源码：`crates/component/src/input/`

```rust
let input = cx.new(|cx| InputState::new(window, cx).placeholder("Repo name"));
Input::new(&input).cleanable(true).prefix(Icon::new(IconName::Search).small())
```

- 状态在 `InputState`，渲染件 `Input::new(&state)`（与 iced 的「受控 value + on_input」相反：文本由 `InputState` 自己持有）。
- 能力：`placeholder` / `default_value` / `cleanable` / `prefix` / `suffix` / `masked` + `content_type(InputContentType::Password)` + `mask_toggle()` / `small|large` / `disabled` / `readonly` / `clean_on_escape` / `validate(fn)` / `pattern(regex)` / `mask_pattern(..)` / `.appearance(false)` 去掉默认皮肤 / 自定义右键菜单（内置 Cut/Copy/Paste/SelectAll action）。
- 事件：`InputEvent::{Change, PressEnter { secondary, shift }, Focus, Blur}`，通过 `cx.subscribe_in(&input, window, ...)` 订阅；`state.read(cx).value()` 取值。
- 键盘：标准文本编辑（方向键、Home/End、Shift 选择、Ctrl+C/X/V/A）；`clean_on_escape()` 开启后 ESC 清空；`PressEnter` 是独立事件，可以直接当搜索提交。
- 视觉：`appearance(false)` 后完全交给你包一层容器，适合复刻现有 `search_input` 的观感。

### 4.2 Search（没有独立组件）

- 组件目录中**不存在** `SearchInput`；`input/search.rs` 是 Editor 内部的查找面板，不对外导出的通用搜索框（源码未见 `pub struct SearchInput`）。
- 两种做法：
  1. `Input` + `.prefix(Icon::new(IconName::Search).small())` + `.cleanable(true)` + `InputEvent::Change` 里过滤，最贴近现有 `search_input`；
  2. 列表场景直接用 `List` 的 `.searchable(true)` + `perform_search`，搜索框由列表自己管理。
- 输入防抖：库内没有内置 debounce，需要自己在 `Change` 事件里 `cx.spawn` + `Timer` 或复用现有逻辑。

### 4.3 Select

文档：<https://gpui-kit.com/docs/components/select>

- `SelectState::new(items, initial: Option<IndexPath>, window, cx)` + `Select::new(&state)`；`items` 需实现 `SelectItem`（`String`/`SharedString`/`&'static str` 已内置）。
- 搜索：`SelectState::new(SearchableVec::new(vec![..]), None, window, cx).searchable(true)`。
- 分组：`SearchableVec` 中放 `SelectGroup::new("A").items(vec![..])`。
- 样式：`.placeholder(..)` / `.icon(..)` / `.menu_width(..)` / `.menu_max_h(..)` / `.appearance(false)` / `.cleanable(true)` / `.disabled(true)` / `.empty(element)` / `.accessibility_label(..)`；自身宽度用 `Styled` 的 `.w(..)`。
- 事件：`SelectEvent::Confirm(Option<Value>)`；`state.set_selected_index(..)`。
- 键盘：文档称「Built with keyboard navigation and accessibility in mind」，可访问性支持「打开/关闭弹层」；具体按键表未列出（**未确认**是否是 ↑/↓/Enter/Esc，但内部是 List 弹层，极可能沿用）。
- 适用：设备选择（替换 `pick_list`）、排序字段选择等。

### 4.4 Combobox

文档：<https://gpui-kit.com/docs/components/combobox>

- `ComboboxState::new(SearchableVec::new(vec![..]), vec![], window, cx).searchable(true)` + `Combobox::new(&state)`。
- 比 Select 多的：`.multiple(true)` 多选（点选切换，Esc 或点外部关闭）、完全自定义 trigger（`ComboboxTriggerCtx`）、自定义 item 渲染、footer action 槽。
- 事件：`ComboboxEvent`。
- 键盘：搜索框输入 + Esc 关闭（多选模式文档明确）；方向键导航**未确认**。
- 适用：需要「可搜索 + 多选」的场景（如批量选择进程/应用）；单一选择用 Select 即可。

### 4.5 Button

文档：<https://gpui-kit.com/docs/components/button>

- `Button::new("id").label("Save").on_click(|_, window, cx| ...)`。
- 变体：`primary / danger / warning / success / info / ghost / link / text`，可叠加 `.outline()`；`.compact()` 减 padding。
- 尺寸：`xsmall / small / medium / large`（`Sizable`）。
- 图标：`.icon(IconName::X)`、`.icon(Icon::new(..))`、`.icon(Spinner::new())`、`.icon(ProgressCircle::new(..))`；`.loading(true)` 时普通图标自动换成 Spinner（异步操作很实用）。
- 其它：`.disabled(true)`、`.selected(bool)`（进度文档示例中出现，用于 toggle 态）、`.tooltip("..")` / `.tooltip_with_action(..)`、`.dropdown_menu(..)` / `.dropdown_caret()`、`ButtonGroup`。
- 键盘：文档未单列按键表；**Enter/Space 激活与 Tab 顺序是否自动可用未确认**（源码中按钮主要走 `on_click`）。
- 变体方法来自 `ButtonVariants` trait，需要 `use gpui_kit::component::ButtonVariants`。

### 4.6 IconButton（无独立组件）

- 组件库中**没有** `IconButton` 类型（源码 grep 无匹配）。
- 约定写法：`Button::new("id").ghost().xsmall().icon(IconName::Trash).tooltip("删除")`。
- 需要「图标 + 自定义颜色/尺寸」时用 `.icon(Icon::new(IconName::X).text_color(..))` 或直接 `Icon` 包在可点击容器里。
- 现有效果（`icon_button`）可以无损映射；注意点击热区建议至少 `.small()`，`xsmall` 在表格行内更紧凑。

### 4.7 键盘支持总览

| 组件 | 键盘 | 依据 |
|---|---|---|
| DataTable | 方向键在行/列/单元格间移动，修饰键点击可配置 | data-table 文档 + `state.rs` |
| List | ↑/↓ 选择、Enter 确认、Esc 取消、Shift+Enter 次级确认 | `list.rs` KeyBinding |
| Input | 标准编辑键 + `clean_on_escape` + `PressEnter` 事件 | input 文档/事件 |
| Select / Combobox | 文档称支持键盘导航，具体按键**未确认** | select/combobox 文档 |
| Menu | 文档称内建键盘导航；菜单项绑定 `Action` 后自动显示快捷键 | menu 文档 |
| Dialog | Esc 关闭（`.keyboard(true)` 默认开）；Enter 由 `on_ok/on_cancel` 决定 | dialog 文档 |
| Sheet / Popover / Tooltip / Tabs / Sidebar | **未确认**（文档未列按键） | — |
| Button | 文档未列按键；Enter/Space 激活**未确认** | — |

## 5. 组件映射表（FkaTool → gpui-kit）

> 「能力缺口」只写**组件本身给不了、必须自己写**的部分；迁移工作量（状态模型从 iced 的 `Message` 改为 gpui `Entity/Context`）不在此列。

### 5.1 自绘 widget

| 现有控件 | 候选组件 | 定制方式 | 能力缺口 |
|---|---|---|---|
| `gray_button` | `Button` | `.primary()/.ghost()/.danger()`、`.small()/.large()`、`.loading(true)`、`Styled` 改圆角/底色 | 无 |
| `icon_button` | `Button.ghost().icon(IconName::X)` / `Icon` | `.xsmall()/.small()`、`.tooltip("..")`、`.text_color(..)` | 库无 `IconButton` 专门类型；按钮内边距需按需微调 |
| `list_item` | `ListItem`（放在 `List` 内）或普通 `div` 卡片 | `.child(..)` 多行文本、`.suffix(|_,_| Button..)`、`.selected(bool)`、`.on_click(..)` | `list_item` 的「edit_mode 无底色」需自己用 `.when()` 切样式 |
| `overlay_sheet` | `Dialog` 或 `Sheet(Placement::Bottom)` | `.title/.child/.footer/.overlay/.size/.resizable` | **必须**改用 `Root` 层与 `window.open_dialog/open_sheet`；删除 `stack!` 遮罩；builder 必须幂等 |
| `search_input` | `Input`（`prefix(Search)` + `cleanable(true)` + `.appearance(false)`） | 订阅 `InputEvent::Change`，在回调里过滤 | 无内置 debounce；文本状态从页面 state 移到 `InputState`；Enter 用 `InputEvent::PressEnter` |
| `sort_header` | `Column::sortable()` + `TableDelegate::perform_sort` | 排序方向图标由表头内置；列宽用 `.width(px)` / `.min_width`；对齐 `.text_right()` | 无 `FillPortion` 比例列：只能固定像素或 flex，且**所有行同一高度**；表头排序的键盘触发**未确认** |
| `title_bar` | `TitleBar` | `.child(left/right)`、`Styled`、`WindowOptions { ..TitleBar::window_options() }` | Windows 关闭拦截（`on_close_window` 文档标 Linux only）**未确认** |

### 5.2 页面

| 页面 / 场景 | 候选组件 | 定制方式 | 能力缺口 |
|---|---|---|---|
| **Home**（功能磁贴 + 工具检测状态） | `Button`/`div` 网格 + `Scrollable` | `v_flex/h_flex` 自排；状态用 `Badge`/自绘 pill | 无现成「磁贴网格」组件，需自己写 2×N 布局 |
| **Device**（设备下拉 + 设备列表 + WiFi ADB 弹层） | `Select` + `List(searchable)` + `Dialog` | `SelectItem` 自定义设备显示；`ListItem.suffix` 放操作按钮 | 原 `pick_list` 的紧凑外观需 `.appearance(false)` 或尺寸调参 |
| **Prop**（属性表 + 搜索 + 勾选） | `List(searchable)` + `Checkbox`；顶部设备信息可用 `DescriptionList` | `perform_search`；`ListItem.child(h_flex![Checkbox, key, value])` | 搜索为「整表过滤」，原有「高亮匹配」逻辑需自己保留 |
| **Disk**（文件系统表 + 排序 + 使用率条） | `DataTable` | `Column::sortable`；`render_td` 里 `Progress` + 文本；行高 `.with_size(px(32.))` | 使用率「进度条 + 百分比」需自叠；排序逻辑搬进 `perform_sort` |
| **Runtime**（5000 进程表 + 搜索 + 排序 + CPU/MEM 进度 + 杀进程） | **`DataTable`** + `Input` 搜索 + `Progress` + `Button(icon)` | 6 列 `Column`（PID/USER 固定宽，CPU/MEM 中等，ARGS flex）；`render_td` 按列 key 渲染；`context_menu` 或行内按钮杀进程；定时刷新只改 delegate 数据后 `cx.notify()` | ① 统一行高，32px 内放进度条+小字需压缩内边距；② 过滤/排序仍是业务代码；③ 行内按钮要防止触发行选中（`Column::selectable(false)` 只作用于单元格选择，需实测点击冒泡）**未确认** |
| **Startup**（启动器列表 + 搜索 + 添加/编辑表单） | `List(searchable)` + `Dialog` | `ListItem` 放名称/包名/操作按钮；表单用 `Input` + `Select` | 与 Repo 页同构，可共用一套 ListDelegate |
| **Apk**（文件路径输入 + 签名结果） | `Input(readonly)` + `Button` + `DescriptionList` | 签名字段用 `DescriptionList::vertical()`；执行中按钮 `.loading(true)` | 文件选择需接系统对话框（库不提供文件选择器）**未确认**是否有 `FileDialog`（本次未查） |
| **Repo**（Repo 列表 + 搜索 + 增删改） | `List(searchable)` + `Dialog` + `AlertDialog` | 同 Startup；删除用 `AlertDialog` | 无 |
| **RepoDetail**（项目卡片：L/R/W 分支 + 状态） | **`VirtualList`**（逐项尺寸）；全部卡片同高时可用 `List` | 自算 `item_sizes: Rc<Vec<Size<Pixels>>>`；行内 `v_flex` 三行 + 自绘 pill（`div().px_2().rounded()` + 主题色） | 不是表格：没有列对齐/排序/表头；表头需自己在列表上方画一行并保持列宽一致 |
| **GitDetail**（git 状态列表） | `List`/`Scrollable` + `div` | 同 RepoDetail | 无 |

### 5.3 关键风险与判断

1. **5000 行进程表：可用。** 依据是 `uniform_list` 虚拟滚动 + 官方「hundreds of thousands of rows」声明 + story 的 5,000 行档位；但**未实测**，落库前应在官方 story 或最小 demo 里跑 5000 行 + 1s 刷新一次。
2. **固定行高是最大约束。** DataTable 与 List 都是统一行高（List 用代表项测量后套用全表）；进程表/磁盘表没问题，RepoDetail 这类多行卡片用 `VirtualList` 传逐项尺寸。DataTable 也不支持「展开行详情」，那种交互只能改用 VirtualList 自绘。
3. **搜索/排序都不白送。** DataTable/List 只提供回调，过滤与排序代码仍是我们自己的（这部分可以从 iced 版本平移）。
4. **浮层要重构成 Root 层。** 这是迁移中最容易被低估的部分：`overlay_sheet` 的「页面内 stack」模型不再成立，所有弹窗改为 `window.open_dialog / open_sheet`，并处理 builder 幂等与初始焦点。
5. **导航组件基本不需要。** Sidebar/Dock/Tabs 都不匹配当前「Home 磁贴 + 返回」的单层路由；引入 Dock 会显著增加复杂度而无收益。
6. **依赖形态要确认。** gpui-kit 0.9.1 内部固定 `gpui-pre = 0.3.12`（不是 crates.io 上游 `gpui`），迁移前需确认该 fork 在 Windows 上的 IME/输入法、DPI、窗口行为满足要求（**未确认**）。这一点会直接影响所有 Input 类控件的可用性。

## 6. 来源

官方文档（组件页）：

- 组件总览 <https://gpui-kit.com/docs/components/>
- DataTable <https://gpui-kit.com/docs/components/data-table>
- Table <https://gpui-kit.com/docs/components/table>
- List <https://gpui-kit.com/docs/components/list>
- VirtualList <https://gpui-kit.com/docs/components/virtual-list>
- Badge <https://gpui-kit.com/docs/components/badge>
- Progress <https://gpui-kit.com/docs/components/progress>
- Chart <https://gpui-kit.com/docs/components/chart>
- DescriptionList <https://gpui-kit.com/docs/components/description-list>
- Tabs <https://gpui-kit.com/docs/components/tabs>
- Sidebar <https://gpui-kit.com/docs/components/sidebar>
- Dock <https://gpui-kit.com/docs/components/dock>
- TitleBar <https://gpui-kit.com/docs/components/title-bar>
- Resizable <https://gpui-kit.com/docs/components/resizable>
- Scrollable <https://gpui-kit.com/docs/components/scrollable>
- Dialog <https://gpui-kit.com/docs/components/dialog>
- AlertDialog <https://gpui-kit.com/docs/components/alert-dialog>
- Sheet <https://gpui-kit.com/docs/components/sheet>
- Popover <https://gpui-kit.com/docs/components/popover>
- Tooltip <https://gpui-kit.com/docs/components/tooltip>
- Notification <https://gpui-kit.com/docs/components/notification>
- Menu <https://gpui-kit.com/docs/components/menu>
- Input <https://gpui-kit.com/docs/components/input>
- Select <https://gpui-kit.com/docs/components/select>
- Combobox <https://gpui-kit.com/docs/components/combobox>
- Button <https://gpui-kit.com/docs/components/button>

源码（commit `7cd921d`，仓库 `main`）：

- `crates/component/src/table/state.rs` <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/table/state.rs>
- `crates/component/src/table/delegate.rs` <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/table/delegate.rs>
- `crates/component/src/table/column.rs` <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/table/column.rs>
- `crates/component/src/table/data_table.rs` <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/table/data_table.rs>
- `crates/component/src/sizing.rs`（`table_row_height` 默认 32px） <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/sizing.rs>
- `crates/component/src/list/list.rs`（KeyBinding） <https://github.com/longbridge/gpui-kit/blob/main/crates/component/src/list/list.rs>
- `crates/story/src/stories/data_table_story.rs`（行数档位 100/500/5,000/10,000/1,000,000） <https://github.com/longbridge/gpui-kit/blob/main/crates/story/src/stories/data_table_story.rs>
- `README.md`（「hundreds of thousands of rows」） <https://github.com/longbridge/gpui-kit/blob/main/README.md>

项目侧参考（本次只读）：

- `e:\Workspace\Code\Rust\FkaTool\src\app.rs`（10 个页面路由）
- `e:\Workspace\Code\Rust\FkaTool\src\pages\runtime_page.rs`（进程表：搜索/排序/进度条/杀进程）
- `e:\Workspace\Code\Rust\FkaTool\src\pages\{disk_page,prop_page,repo_page,repo_detail_page,startup_page,device_page,apk_page}.rs`
- `e:\Workspace\Code\Rust\FkaTool\src\widget\{gray_button,icon_button,list_item,overlay_sheet,search_input,sort_header,title_bar}.rs`

