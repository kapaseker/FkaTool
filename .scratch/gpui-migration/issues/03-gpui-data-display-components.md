# 03 · gpui-kit 数据展示与交互组件盘点

Type: research
Status: resolved
Blocked by: —

## Question

盘点 gpui-kit 中能承载本项目界面的组件，并判断可定制程度。至少覆盖：

- **数据展示**：DataTable（列定义、排序、虚拟滚动、行高、自定义单元格、选中态）、List、Table、Badge、Progress、Chart（磁盘/CPU 可能会用到）。
- **容器与导航**：Tabs、Sidebar、Dock、TitleBar、Split、Scrollable。
- **浮层与反馈**：Modal / Dialog / Sheet / Popover、Tooltip、Toast / Notification、Menu / Dropdown。
- **输入**：TextInput、Search、ComboBox、Select、Button、IconButton。

对每一项给出：API 形态、性能上限（重点：5000 行进程表滚动是否可行）、能否自定义视觉、是否支持键盘操作。

最后产出一张**组件映射表**：我们的页面/控件 → 候选组件 → 定制方式 → 能力缺口。

写入 `.scratch/gpui-migration/research/03-gpui-data-display-components.md`，并附来源链接。

## Answer

完整调查见 [research/03-gpui-data-display-components.md](../research/03-gpui-data-display-components.md)。

- DataTable 用 `uniform_list` 行虚拟化，官方有 5,000 / 1,000,000 行档位 → 5000 行进程表可行；行高统一（默认 32px），排序与过滤需自实现，尚未实测。
- List 内置搜索；RepoDetail 这类多行卡片应改用 VirtualList（逐项尺寸）。
- 弹窗必须挂 Root 层（`window.open_dialog` / `open_sheet`），页面内遮罩不生效；`Dialog.footer` 接收 `IntoElement` 而非闭包。
- 库中没有 IconButton / SearchInput：用 `Button.ghost().icon()` 与 `Input + prefix/cleanable` 组合。
- Sidebar / Dock / Tabs 不建议引入（当前为 Home 磁贴 + 返回的单层路由）；`TitleBar` 可直接参考，但 34px 属其默认观感。
- 未确认：实际 FPS、Select/Menu 具体按键、Windows IME/DPI 表现。
