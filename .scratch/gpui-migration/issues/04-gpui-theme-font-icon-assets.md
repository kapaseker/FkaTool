# 04 · 主题、字体、图标与资源定制

Type: research
Status: resolved
Blocked by: —

## Question

本项目的视觉要自研，不能采用 gpui-component 默认外观。需要确认技术上的可行边界：

1. `Theme` 的结构：颜色、圆角、阴影、字号、间距分别在哪里定义；运行时切换主题的方式；能否注册一整套完全自定义的主题。
2. 能否绕开 `gpui-component` 的样式层、直接用 `gpui-base` + 自绘 `Element`/`Style` 实现自研设计系统；两条路线的成本对比。
3. 字体：Windows 上如何加载与回退中文字体（如思源黑体 / 微软雅黑 / 等宽字体）；字体是否可随应用打包；字号与行高的设置方式。
4. 图标：现有 `assets/image/*.svg` 在 gpui 中如何渲染（SVG 支持程度）；`gpui-component` 的图标系统（IconName / 图标资源）能否替换为自研图标集。
5. DPI 与缩放：布局单位的语义（px / rem / 逻辑像素），Windows 125% / 150% 缩放下的表现。
6. 窗口外观：自绘标题栏与系统标题栏的取舍；无边框窗口的拖拽、最大化、关闭按钮实现方式。

产出：定制边界结论 + 自研 token 的落地建议 + 已知坑，写入 `.scratch/gpui-migration/research/04-gpui-theme-font-icon-assets.md`，并附来源链接。

## Answer

完整调查见 [research/04-gpui-theme-font-icon-assets.md](../research/04-gpui-theme-font-icon-assets.md)。

- `gpui_base::Theme` 正是自研设计系统的落点：20 个语义色、圆角 0/3/6/8/12、间距 2~32、5 档字号+行高、3 档阴影，刻意不含组件名；`gpui_component::Theme` 是 400+ 组件级 token。
- 两者都是 `Global` 单例，运行时用 `Theme::update` / `Theme::change(mode, ...)` 整套替换。
- 官方支持 base-only（关默认 features），`open_window` 仍挂 Base Root；自研只做视觉层，成本低于覆盖 component 的写死样式。
- 字体：Windows 走 DirectWrite 按 family 名取；主字体建议 `Microsoft YaHei UI`；`add_fonts` 必须在第一帧前；`font_size` 兼任 rem 缩放。
- 图标：单色 SVG，颜色来自 `text_color`；`IconName` 可整套替换或不用；关掉 `assets` 会让 component 内部图标空白。
- DPI：布局为逻辑像素，125% 即 1.25，不要手乘 `scale_factor`。
- 标题栏：`TitlebarOptions.appears_transparent = true` + `WindowControlArea`（Drag/Min/Max/Close）。
