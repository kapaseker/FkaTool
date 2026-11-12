# 05 · 设计方向与信息架构

Type: prototype
Status: resolved
Assignee: PC
Blocked by: —

## Resolution

2026-11-11 用户评审三方向后锁定 **A · 工作台**。规范摘要见 [prototype/design-spec.md](../prototype/design-spec.md)，`06` 据此施工。IA 结论：自绘 64px 图标栏（不引入 gpui-component Sidebar）；设备列仅 Device 族页面常驻；Repo 上下文走页头面包屑钻取。

## Question

为「Android 源码开发工具」设计一套**自研视觉语言**，不参考 iced 现状，也不套用 gpui / gpui-component 的默认观感。

需要产出并被用户确认：

1. **2–3 个差异化的视觉方向**（同一主界面各出一版方向稿），每个方向说明：气质定位、色彩策略、字体层级、图标风格、信息密度取向。
2. **信息架构**：导航模型（侧边导航 / 命令面板 / 工作区思路）、设备上下文（当前设备）如何常驻、Repo 与设备两类上下文如何共存、返回与钻取关系。导航容器需重新判断：`03` 基于旧版「Home 磁贴 + 返回」的单层路由建议不引入 Sidebar，本次 IA 重做后需重新评估自绘侧边栏与 gpui-component Sidebar 的取舍。
3. **设计 token**：色板（深色为主 + 浅色映射）、字号阶梯、间距阶梯、圆角、描边、阴影、状态色（成功/警告/错误/进行中）。
4. 收敛到 **1 个方向**，输出可供 `06` 直接施工的规范摘要。

HITL：每个方向都要给用户看图再收敛，不得自行替用户拍板视觉风格。产物放在 `.scratch/gpui-migration/prototype/`。
