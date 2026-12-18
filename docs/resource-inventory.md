# 资源清单（资源管理规格 · 工单 07 验收）

日期：2026-11-17 · 分支：`feat/resource-management`（工单 01–06 已全部合入）
验收规格为 `.scratch/resource-management/spec.md`（决策依据 `map.md`）。当前资源变更可在 [GPUI 浏览器预览](../ue/preview/README.md) 中评审，视觉约定见 [设计规范](../ue/preview/design-spec.md)。

本文是应用预定义资源的总清单与维护规则：文字（`src/resource/text/`，跨页共享通用词收在 `text/common.rs`）、不参与翻译的可执行文件标识（`src/resource/strings.rs`）、颜色主题（`src/ui/theme.rs`）、设计值（`src/ui/metrics.rs`）、图片图标（`src/resource/icons.rs` + `assets/image/`）。

## 1. 文字资源机制

- 类型化 ID：每个领域在 `src/resource/text/<domain>.rs` 定义枚举实现 `TextEntry`，变体即 ID，不存在的 ID 编译期报错。
- 获取入口（`text/mod.rs`）：`text(id)` 按当前语言取；`translate(id, lang)` 指定语言，缺译文回退中文（`Lang::Zh` 落地，`En` 预留）；`format(id, &[("name", 值)])` 具名参数替换 `{name}`，参数不匹配 debug 断言失败。
- 模板中除占位符外不出现字面 `{` `}`；每个领域带 `ALL` 数组与两条遍历单测（模板↔参数一致、En 回退），断言逻辑收在 `text/mod.rs` 的 `#[cfg(test)]` 共享助手（`assert_templates_match_params` / `assert_falls_back_to_zh`），各域只调用；页面离屏测试的 `rendered_texts` / `has` 助手同样共享于此。
- OS 差异文字在 `zh()` 定义处 `cfg!` 选择（如 `StartupText::FileFilterHint` 的 `*.exe`、`RepoText::ManifestFile` 的路径分隔符），调用方使用同一 ID。

### 领域清单（共 246 条）

| 领域 | 文件 | 条目 | 覆盖范围 | 消费方 |
|---|---|---|---|---|
| `StartupText` | `text/startup.rs` | 19 | 启动页列表/弹窗/占位符/校验与保存删除 toast 错误 | `pages/startup.rs` |
| `ShellText` | `text/shell.rs` | 15 | 应用名/版本模板、rail 导航 4 项、工具弹窗、状态栏轮播、adb 缺失错误 | `app.rs`、`ui/rail.rs`、`ui/status_bar.rs` |
| `CommonText` | `text/common.rs` | 15 | 共享组件通用词（重试/刷新/关闭）+ 原 `strings` 跨页共享词（保存/取消/编辑/删除/确认/编辑模式/名称/目录/条目计数/已复制/SHA1/SHA256） | `ui/table.rs`、工具弹窗、`pages/*` |
| `DeviceText` | `text/device.rs` | 124 | 设备页 Tab/设备列/概览/签名/WiFi/属性/权限/磁盘/性能/结束进程、文件右键菜单，及 platform 设备域全部错误 | `pages/device/*`、`platform.rs` |
| `ApkText` | `text/apk.rs` | 32 | APK 页 picker/签名/组件/权限面板、表头、tag、空态，及 aapt2/dumpsys 错误 | `pages/apk.rs`、`platform.rs` |
| `RepoText` | `text/repo.rs` | 41 | 仓库列表/详情/Manifest/git status/弹窗/toast 错误、分支列头、OS 差异 manifest 路径 | `pages/repo/*`、`platform.rs` |

用户可见业务错误全部归入所属页面领域（`platform.rs` 对 `strings::` 零引用；错误经 `text::format` 的 `{error}` 参数拼接命令原始输出，原始输出是运行时数据不入资源）。工单 07 核对补齐 1 条：`RepoText::ErrManifestRead`「读取 {path} 失败」（原 `platform.rs` `parse_repo_manifest` 内 `format!` 硬编码，经 `ErrManifestParse{error}` 对用户可见）。

## 2. 有意保留的例外（`src/resource/strings.rs`，5 条）

评审后原 12 条跨页共享词（`SAVE` `CANCEL` `EDIT` `DELETE` `CONFIRM_DELETE` `EDIT_MODE` `FIELD_NAME` `FIELD_DIR` `ITEM_COUNT` `COPIED` `SHA1_LABEL` `SHA256_LABEL`）已迁入 `text::common::CommonText` 走语言接口；`ITEM_COUNT` 位置模板 `"{} 项"` 同步改为具名 `{count}`。`strings.rs` 仅剩：

| 条目 | 原因 |
|---|---|
| `TOOL_ADB` `TOOL_KEYTOOL` `TOOL_APKSIGNER` `TOOL_AAPT2` `TOOL_GIT` | 可执行文件标识，参与命令探测与执行、不随语言翻译；出现在 UI 时（工具弹窗行、APK 签名面板 meta）是技术名原样展示 |
| `"AndroidManifest.xml"` 等文件名字面量（`pages/apk.rs`） | 技术标识符，非界面文案 |

其余例外：
- `lib.rs` 的 `compile_error!("FkaTool 目前只支持 Windows")`：编译期开发者信息，非运行时 UI。
- `ui_test.rs` 与各领域/页面 `#[cfg(test)]` 模块中的中文：测试夹具、断言消息与场景步骤，用户不可见，不入资源。
- `RepoText::GitStatusCommand` 保持「git status -s」：原型标注 `--porcelain -z` 与实际执行命令不符，提示以真实命令为准（工单 06 有意差异）。

## 3. 颜色与主题（`src/ui/theme.rs`）

- `AppTokens` 集中颜色；深/浅两套**分别定义**（`colors()` / `colors_light()`），值相同也不共享语义（规格要求）。浅色仅有定义与 `apply_light()`，**无界面切换入口**，启动固定深色。
- 字体：`FONT_SANS`（Microsoft YaHei UI）/ `FONT_MONO`（Cascadia Mono）常量；radius/typography/shadow 集中为独立函数，两主题共用同一定义。
- 状态色（success/warning/error/info 及 alpha 底）不随主题翻转，浅色下按 §2.2 映射（`theme.rs` 单测覆盖）。

## 4. 设计值（`src/ui/metrics.rs`）

阶梯收录标准：**被两个以上调用点复用、或对应 design-spec 明确规格**的尺寸/间距/字号/图标值进 `metrics.rs` 常量；**页面一次性结构值**留页面内 `const` 或就地字面量并注释；**零值布局约束**（`min_w(0.)`、`flex_shrink_0`）就地保留。

- 阶梯（44 项）：标题栏/状态栏/ rail（`TITLEBAR_H 34`、`STATUS_H 24`、`RAIL_W 64`、`RAIL_ITEM_H 46`、`RAIL_ITEM_W 56`、`RAIL_RADIUS 6`）、控件（`CONTROL_H 30`、`CONTROL_H_SM 26`、`TINY_H 24`、`PROGRESS_H 4`）、行高（`TABLE_ROW_H 28`、`LIST_ROW_H 30`、`DEVICE_ROW_H 60`、`TAB_H 30`、`SIG_ROW_H 36`、`PANEL_HEADER_H 38`、`PAGE_HEADER_H 76`、`INSP_HEAD_H 42`）、区块（`DEVICE_COL_W 232`、`INSPECTOR_W 288`、`CHIP_H 19`、`CHIP_DOT 6`、`CHIP_PX 7`、`EMPTY_ICON 22`）、字号（`TEXT_XL 19`、`TEXT_MD 12`、`TEXT_SM 11`、`TEXT_XS 10`）、间距（`GAP 8`、`GAP_XS 4`、`GAP_SM 6`、`GAP_LG 10`、`GAP_XL 12`、`PAD 12`、`PAD_X 14`、`PAGE_PT 14`、`PAGE_PX 18`）、圆角（`RADIUS 4`、`RADIUS_SM 3`、`RADIUS_XS 2`）、图标（`ICON_SM 11`、`ICON_MD 12`、`ICON_LG 16`）。
- 页内一次性值（保留在页面并注释）：startup `NAME_COL_W 150`；repo `NAME_COL_W 150`、`BRANCH_W 136`、`STATUS_CODE_W 44`；apk `SIG_KEY_W 64`；共享组件一次性结构值（弹窗宽 420/440、开关 34×20、标题按钮 46 等，工单 02 注明）；阶梯外个别值就地注释（repo `.sub mt3`、`.ph py36`、rail 图标间距 3 与图标 18）。评审后 repo 页内 `CHIP_PX 7` 因 device/repo 两页复用升入阶梯。

## 5. 图片与图标（`src/resource/icons.rs`）

- `Icon` 枚举 32 个变体 → `assets/image/` 相对路径，为图标唯一来源；`build.rs` `generated_images` 内嵌，缺失文件编译期失败。
- 单测 `every_icon_file_exists` 遍历 `Icon::ALL` 校验文件存在（图片缺失在测试期发现）。
- 单测 `assets_match_covers_icons_and_image_dir`（`resource/assets.rs`）：`Assets` match 分支、`Icon` 枚举与 `assets/image` 目录三者互相覆盖；`app/icon_app.png` / `icon_app_night.png` 为预留深浅应用图标分支（当前无调用点）。

## 6. 维护规则（新增资源照此办理）

1. **新文字**：页面/领域专属 → 加到对应领域枚举（新领域则新建 `text/<domain>.rs`，带 `ALL` 与两条遍历单测，单测调用 `text/mod.rs` 共享助手）；确属跨页共享 → `text/common.rs` 的 `CommonText` 并在注释说明共享方。禁止在页面/平台代码里新写用户可见中文字面量。
2. **带参文字**用具名参数 `{name}`，在 `params()` 声明；调用 `text::format`。位置 `{}` 模板不再新增（存量 `ITEM_COUNT` 已改具名 `{count}`）。
3. **OS 差异**在 `zh()` 定义处 `cfg!` 选择，调用方同一 ID。
4. **新颜色**：进 `theme.rs` 的 `AppTokens`，深/浅分别定义，不因值相同共享。
5. **新设计值**：按 §4 阶梯收录标准判断——复用或 spec 明确规格 → `metrics.rs`；页面一次性 → 页内 `const` + 注释。
6. **新图标**：`Icon` 加变体 + `assets/image` 放文件 + 入 `ALL`（缺失由编译与单测兜底）。
7. 归属与例外通过**代码审查**维持；按规格**不引入全局硬编码扫描**（本次核对为逐文件人工检查）。

## 7. 验证记录（工单 07）

- **逻辑**：`cargo test -p fka_tool` 全量 **60 passed / 0 failed**（含各域模板↔参数一致性、En 回退、逐字渲染对比、OS 分隔符、图标存在性、Assets 三者互相覆盖、主题浅色映射等）。
- **离屏**：各页 `#[gpui_kit::test]` 用例覆盖元素注册、按钮标签来自资源、弹窗开关、空态切换（startup/device/apk/repo 四页 + 外壳接线）。
- **跨页面核对**：逐文件检查 `src/pages/`、`src/ui/`、`app.rs`、`platform.rs` 的中文串字面量——生产代码仅 `platform.rs:1085` 一处遗漏（见 §1），已修复迁入 `RepoText`；其余命中均在 `#[cfg(test)]` 模块或 `ui_test.rs` 测试基建内。
- **真实窗口截图**（`cargo run --features ui-test -- --ui-test <场景>` + CopyFromScreen，图存 `C:\Users\PC\.cache\fka-resource-notes\t07-shots\`）：
  - `shot-t07-device.png`：rail 琥珀激活、设备行两行+在线 chip、「1 台设备在线」、WiFi ADB 按钮、未选中空态 ✓
  - `shot-t07-startup-hover.png`：启动器列表/空态/编辑模式开关/琥珀添加按钮 ✓
  - `shot-t07-apk-manifest.png`：签名面板（APK 路径/SHA1/SHA256）、组件表头与入口/是/否 tag、「已授予 2 / 30」模板 ✓
  - `shot-t07-repo.png`：仓库列表空态与按钮 ✓
  - `shot-t07-repo-detail-git.png`：pagehead/面包屑「仓库 / demo-repo」/Manifest chip/Windows 反斜杠路径/L-R-W 表/inspector git clean 盾牌空态 ✓
  - `shot-t07-tools.png`：工具可用性弹窗 ✓✗ chip、刷新/关闭 ✓

## 8. 工单 07 验收时的实现差异与验证限制

| 项 | 状态 |
|---|---|
| 浅色主题 | 只有定义（`apply_light`），无切换入口；启动固定深色。运行时切换明确不在本次范围（规格）。浅色效果未做真实窗口验证 |
| 加载态 spinner | 原型 `.spin` 未实现；沿用静态文案 + 骨架屏（工单 01/06 记录） |
| `.field label` 的 `letter-spacing .08em` | gpui 无字距 API，无法实现（工单 01） |
| 路径输入框 mono 字体（原型 `.input.mono`） | `InputEditorStyle` 无字体族/字号字段，input 组件不支持 mono 变体（工单 04，共享组件级差距） |
| rail 图标 hover 变色 | svg 走 alpha 遮罩需显式着色，不继承文字色（工单 02，已注释） |
| toast 两段结构 | 原型「图标+文字+mono 路径」，实现为单行模板适配（工单 04） |
| `git status` 命令提示 | 有意保持真实命令 `git status -s`，不照抄原型标注（工单 06） |
| `repo-detail-git` 场景 fixture | ui_test.rs 内为机器特定绝对路径（`C:\Users\PC\.cache\fka-resource-notes\fixtures\demo-repo`），换机需重建（工单 06 遗留，待后续决定是否运行时可配置） |
