# 07 · 原型评审与 parity 验收清单冻结

Type: grilling
Status: resolved
Blocked by: 06（resolved）

## Question

逐页对照地图中的 parity 基线评审原型，回答：

1. 每个现有功能在新原型里是否有落点？没有落点的是遗漏还是有意删除（有意删除必须用户确认）。
2. 每个页面的状态是否齐全：加载、空、错误、无匹配、成功/失败提示、进行中。
3. 现有交互是否退化：例如编辑模式、批量行为、键盘操作、返回路径、跨页跳转（Device → Prop/Runtime/Disk、Repo → RepoDetail → GitDetail）。
4. 视觉自研是否成立：是否又滑回了 iced 版观感或 gpui 默认观感。

产出：**冻结的 parity 验收清单**（按页面分组的可勾选检查项），作为 `09` 拆工单的唯一依据。清单写入 `.scratch/gpui-migration/spec-parity.md`。

## Progress

- 2026-11-12 认领。按基线 10 项逐条对照 `06-app.html` 全部页面/弹窗/状态分支，产出 [spec-parity.md](../spec-parity.md)：12 个分组、约 55 条可勾选验收项，含「基线 → v2 差异台账」与待确认项。
- 结论：基线 10 项功能全部有落点，无遗漏；差异均为结构性收敛（已确认项见 spec-parity §11 台账）。
- grilling 确认三项并落地：
  1. GitDetail 内联入口 → 接受，不加显式按钮（原型不变）；
  2. 结束进程 → **全部加二次确认**，原型新增「结束进程确认」弹窗（弹窗 7），按钮 title 统一为「结束进程」；实机验收 5 项全 PASS；
  3. 设备计数 → 只显示在线数「2 台设备在线」，去掉离线/未授权分段。
- **清单已冻结**（spec-parity §12），状态 → resolved。`09` 拆工单与验收以此文件为唯一依据，后续变更走新工单。
