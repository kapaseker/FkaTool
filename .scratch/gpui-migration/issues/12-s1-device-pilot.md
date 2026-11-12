# 12 · S1 Device 端到端试点（执行）

- 类型: 施工切片
- 依据: [spec-slices.md](../spec-slices.md) §S1、[spec-parity.md](../spec-parity.md)（G2–G5、D1–D6、P1–P8、K1–K4、R1–R9、M1–M4）
- 状态: 已实施，自查通过；待用户批准后提交（tag `migrate-s1`）

## 范围（已落地）

| 项 | 落点 |
|---|---|
| 设备列 | [device/mod.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/pages/device/mod.rs)：232px、搜索（按 serial/model）、刷新、在线计数、WiFi ADB 入口；offline / unauthorized 行 disabled |
| 设备数据 | [platform.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/platform.rs)：`DeviceState` + `DeviceInfo { serial, state, model }`；`adb devices -l` 解析 state 与 `model:`，不再过滤非 online |
| Tab 条 | 概览 / 属性 / 磁盘 / 性能；概览右侧快捷操作（HOME / BACK / 系统设置 / 开发者选项），其余 Tab 右侧单刷新按钮 |
| 概览 | [overview.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/pages/device/overview.rs)：设备信息 6 项 + 传输方式（serial 含 `:` → WiFi）、系统签名（Idle/Loading/Failed/Ready 四态、SHA1/SHA256 复制 + toast） |
| 属性 | [props.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/pages/device/props.rs)：属性 / 权限子 Tab、独立搜索、protectionLevel 过滤、`N 项` 计数 |
| 磁盘 | [disk.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/pages/device/disk.rs)：六列全排序、使用率条（≥80% warning、≥95% error） |
| 性能 | [perf.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/pages/device/perf.rs)：CPU 双色堆叠条 + 图例、内存条、1/2/5s 间隔（持久化 `runtime_refresh_interval`）、进程表 7 列 + 搜索 + 全列排序（持久化 `runtime_proc_sort`）+ `v_virtual_list`、结束进程二次确认 + toast、`pm list packages` 加载提示条 |
| 通用组件 | 新增 [input.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/input.rs)、[table.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/table.rs)、[progress.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/progress.rs)、[list_row.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/list_row.rs)、[select.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/ui/select.rs)；`panel` 重写、`button` 增 `tiny` / `icon_small` |

## 轮询停止（三处）

`PerfTab` 用 `session: u64` 守卫：

1. 切 Tab：`DevicePage::set_tab` → `perf.on_deactivate()`，`session += 1` 并 `poll_task = None`（drop 即取消）。
2. 切页面：`DevicePage::on_deactivate` → 当前 Tab 的 `on_deactivate`。
3. 换设备：`select_device` → 旧 Tab `on_deactivate`，新设备 `on_activate` 换新 session 重启循环。

实测：性能 Tab 运行中切回概览后，`perf-gate` 采样立即停止（8s 窗口内 0 次更新）。

## 风险闸门（硬性）实测

方法：假 adb（`%TEMP%\faketools\adb.exe`，输出 5000 行 `top` + 6 项 getprop + 3 行 `df` + `pm list packages`）注入 `FAKE001` 在线设备；debug 构建；1s 轮询；在轮询 update 闭包内 `Instant` 计时并打日志（测量后已删除该埋点）。

| 指标 | 结果 |
|---|---|
| 采样数 / 时长 | 53 次 / 65s（1s 间隔，含排序 + 过滤 + 行高缓存重建） |
| p50 / p99 / max | 0.9ms / **3.28ms** / 4.2ms（闸门 16ms） |
| 进程 CPU 占用 | 65s 内 2.9s CPU（≈4.5% 单核，debug） |
| 常驻内存 | 76 MB |
| 可见区域外行 | 不渲染（`v_virtual_list` 固定行高 28） |
| panic | 无 |

结论：**通过**，可继续 S1 之后切片。

## 自查记录（真实窗口 + 假 adb）

- [x] G3：三条设备（online / offline / unauthorized）可见；点 offline / unauthorized 行不改变选中。
- [x] G2：启动后自动选中首个在线设备并触发激活。
- [x] D1–D6：四个 Tab 全部渲染；磁盘 6 列排序、使用率条三色；属性 7 项 / 权限 2 项与过滤下拉。
- [x] P1–P8：CPU 15%（用户 12% + 系统 2%）、内存 5.1/11.1 GB；间隔下拉 1/2/5s，选 5s 后轮询节奏变为 5s，重启后保持。
- [x] R1–R9：搜索 `app1` 过滤到 11 项；CPU% 表头点击切换排序并显示箭头；包列表加载提示条出现后消失。
- [x] K1–K4：结束进程 → 二次确认弹窗（命令 / PID·USER / 风险提示）→ 确认后 toast「已停止进程: com.example.app0」。
- [x] M1–M4：WiFi ADB 弹窗打开正常（标题、输入、历史区、按钮）。
- [x] 修掉的真问题：`assets.rs` 未注册新增 4 个 SVG（alert/copy/search/stop）导致图标不可见；表格行未铺满可用宽度（`table::row` 补 `w_full`）；进程表缺 ARGS 表头。

## 遗留（不阻塞）

- WiFi ADB 弹窗内文本输入与「历史 IP 点击填入」未做按键级验证（假 adb 无 `connect` 行为），留待 S1 后走查。
- 设备搜索框输入后过滤逻辑仅在真机/假设备各一次验证，未做逐字符回归。
- `select.rs` 未实现点击外部关闭下拉（`ponytail:` 已标注），当前两处用法可接受。
