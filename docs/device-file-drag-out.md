# FkaTool 设备文件拖出到 Windows

Windows 原生应用可以把 Android 设备文件拖到资源管理器文件夹或桌面，交由目标创建 PC 上的文件。对于尚未下载的设备文件，Windows Shell 以虚拟文件的方式接收文件名、属性和内容。微软提供了将虚拟文件拖进资源管理器并生成本地文件的 `IStream` 示例。[Shell 数据传输格式](https://learn.microsoft.com/en-us/windows/win32/shell/clipboard) · [Microsoft 虚拟文件示例](https://devblogs.microsoft.com/oldnewthing/20080319-00/?p=23073)

## 两种接入方式

| 方式 | 用户操作与实现 | 难度 |
| --- | --- | --- |
| 本地文件 `CF_HDROP` | 先将文件拉到 PC，准备完成后发起系统拖拽。可以复用现有 `pull_files` 下载到临时目录。Shell 接收已存在的绝对路径，目标可在鼠标经过时读取这些路径。 | 低至中，适合确认 GPUI 能发起 Windows 拖拽，也适合已经缓存的文件。 |
| 虚拟文件 `FileGroupDescriptorW` + `FileContents` | 用户直接从设备列表发起拖拽。先提供文件描述，目标请求内容时拉取设备文件，并通过 `IStream` 交付。Shell 用 `FORMATETC.lindex` 将内容关联到对应文件描述。 | 中等偏高。单个普通文件的验证最小，多选、目录、取消、断连和慢速传输会增加状态与验证工作。 |

[Windows Shell 格式](https://learn.microsoft.com/en-us/windows/win32/shell/clipboard) · [Windows Shell 数据对象](https://learn.microsoft.com/en-us/windows/win32/shell/dataobject) · [Microsoft 对 CF_HDROP 延迟交付的说明](https://devblogs.microsoft.com/oldnewthing/20070918-00/?p=25083)

## FkaTool 已有的接点

- 文件页用 `ExternalPaths` 接收 Windows 交来的本地路径，然后调用 `push_dropped`。现有菜单拉取把文件行转成 `PullSource`，由 `DeviceBackend::pull_files` 接收设备序列号、远端路径、本地目录、进度和取消句柄。拖出可以复用这一拉取入口，把目的地换成由拖拽会话管理的临时目录。Explorer 负责最终落盘的位置和同名冲突处理。FkaTool 可用现有进度机制显示 ADB 拉取阶段。[文件页](../src/pages/device/files.rs) · [设备后端](../src/device.rs) · [ADB 传输执行](../src/platform.rs)
- 仓库锁定 `gpui-kit 0.9.1` 与 `gpui-pre 0.3.12`。核心已有 `.on_drag(...).external_drag_payload(...)`，且 `ExternalDragPayload::Files` 表达的是本地文件路径。核对本机 Cargo 缓存中的 `gpui-pre-0.3.12/src/{elements/div.rs,interactive.rs,platform.rs,window.rs}` 和 `gpui-pre-windows-0.3.12/src/{platform.rs,window.rs,events.rs}` 可见，Windows 后端已调用 `OleInitialize` 并通过 `RegisterDragDrop` 接收拖入，但没有实现 `can_start_external_drag` 或 `start_external_drag`，继承的默认值为 `false`。只在文件行声明这个 payload，Windows 也不会发起系统拖拽。[依赖清单](../Cargo.toml) · [锁文件](../Cargo.lock)
- 可先从 Windows 应用层接入 OLE，验证单个文件，不必先改 GPUI 依赖。GPUI `Window` 实现了 `HasWindowHandle`，与 `drag-rs` 的 Windows API 形状兼容，可把后者作为本地文件拖出验证的候选。它的 Windows 文件拖拽路径从本地路径构造 Shell 项，未提供按需读取 Android 远端文件的接口。接入时要验证鼠标捕获、拖回自身窗口以及 `DoDragDrop` 嵌套循环的重入，并避免让同步调用发生在持有 GPUI `App` 或 `Window` 借用的回调中。[drag-rs API](https://github.com/crabnebula-dev/drag-rs) · [Windows 实现](https://raw.githubusercontent.com/crabnebula-dev/drag-rs/main/crates/drag/src/platform_impl/windows/mod.rs) · [DoDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-dodragdrop)

## 实现边界

- 在 Windows 层用 `DoDragDrop` 提供 `IDataObject` 和 `IDropSource`，调用线程先经 `OleInitialize` 进入 STA。`DoDragDrop` 运行系统拖拽循环，负责询问目标和接收放下或取消结果。调用前应结束对 GPUI 应用状态的借用，实际验证系统循环期间的窗口消息行为。用 `DROPEFFECT_COPY` 表示下载，设备文件继续保留。[DoDragDrop](https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-dodragdrop) · [OleInitialize](https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-oleinitialize)
- 虚拟文件的第一版可以复用现有拉取服务，把单个文件下载到唯一的临时位置，再用 `SHCreateStreamOnFileEx` 返回文件流。这样可由系统实现文件流的读、定位等操作。代价是目标要等待临时文件准备完成，并且下载期间需要临时磁盘空间。把传输放到后台可以隔离 ADB 工作。对于同步读取的目标，回调仍需等待数据，避免在拖拽悬停阶段就发起耗时拉取。[系统文件流](https://learn.microsoft.com/en-us/windows/desktop/api/shlwapi/nf-shlwapi-shcreatestreamonfileex) · [IStream](https://learn.microsoft.com/en-us/windows/win32/api/objidl/nn-objidl-istream) · [Shell 的拖拽进度格式](https://learn.microsoft.com/en-us/windows/win32/shell/clipboard#cfstr_indragloop)
- `IDataObjectAsyncCapability` 由源和目标协商。有异步提取时，`DoDragDrop` 可以在目标读取完成前返回，应在 `EndOperation` 及数据对象、流的生命周期内管理临时文件。遇到同步目标时还要考虑等待期间的窗口响应。交给目标与复制完成应对应各自的可观测结果，ADB 拉取成功只说明文件已到临时位置。[Shell 异步提取](https://learn.microsoft.com/en-us/windows/win32/shell/datascenarios#dragging-and-dropping-shell-objects-asynchronously)

如果目标是「文件行直接拖出，放手后下载」，优先用单个普通文件验证虚拟文件协议。可以先用本地文件隔离 GPUI 与 OLE 的对接问题，再接入真实 ADB 拉取。目录拖出要处理子项枚举及相对路径，多项拖出要处理流索引和部分失败。首轮实机验证以资源管理器文件夹和桌面为目标，检查正常落盘、Esc 取消、拖回窗口、慢文件和设备断开。验证 ADB 报告的同时，应检查目标文件内容。

以上以 Windows 原生版和资源管理器或桌面为范围。第三方目标是否接受取决于它支持的交换格式。浏览器预览若要模拟操作，需要走浏览器的拖拽接口。本次查阅源码、Windows API 和示例，FkaTool 的 GPUI 接入和 Explorer 在当前 Windows 环境的行为尚待实机验证。

## 可行性评估（结论：可做，本轮暂缓）

文件和文件夹都能拖出，但走不通 GPUI 现成的 `external_drag_payload` 通道，需要应用层直接接 Windows OLE；两者可行的机制不同。

补充核查（锁定版本 gpui-pre 0.3.12 / gpui-pre-windows 0.3.12）：

- Windows 后端只处理拖入：`OleInitialize` 在 `platform.rs`，`RegisterDragDrop` 在 `window.rs`；`can_start_external_drag` / `start_external_drag` 仍是 trait 默认 `false`，Windows 侧未重写。
- `ExternalDragPayload` 只有 `Files(FileDragPaths)`，元素是真实磁盘路径 `(PathBuf, bool)`，表达不了设备上未下载的内容；即使给依赖打补丁也不支持虚拟文件。
- 手势触发点已具备：按下时 `SetCapture`、松开时 `ReleaseCapture`，指针移出窗口后仍能收到 `WM_MOUSEMOVE`；GPUI 自己也是在「左键按下且移出视口」时尝试提升（`promote_external_drag_to_platform`），只是被默认 `false` 拦掉。应用层可用 `window.on_mouse_event` 做同样的判定。
- `gpui::Window` 实现 `HasWindowHandle`（raw-window-handle 0.6），Windows 后端已用 `windows` 0.62，自写 OLE 不会引入重复版本编译。
- 拖回自身窗口时，GPUI 的 drop target 只读 `CF_HDROP`，虚拟文件拿不到路径，原型阶段可接受但要避免误判为拖入。
- 拉取可直接复用：`PullSource` / `pull_files` / `TransferReporter` / `TransferCancel`，以及文件页的进度 toast 与取消。

| 路线 | 文件 | 文件夹 | 关键限制 |
| --- | --- | --- | --- |
| 本地临时文件 + `CF_HDROP`（复用 `pull_files`） | 可行，风险最低 | 天然可行，Explorer 递归复制 | 数据必须在鼠标仍按住时就绪，大文件「拖出去再下载」不成立，只能预缓存或拖动时预拉取等待 |
| 虚拟文件 `FILEDESCRIPTORW` + `FILECONTENTS`（`IStream`） | 唯一支持「放手后按需下载」 | 虚拟目录语义未文档化，Explorer 行为不可靠 | 需自写 `IDataObject` / `IDropSource`，处理 `lindex`、`Preferred DropEffect`、取消、断连与临时文件生命周期 |

`drag`（drag-rs）2.1.1 的 raw-window-handle 0.6 与现有依赖匹配，但它只能传本地真实路径，只算本地方案的现成实现。

主要风险：

1. 不能在 GPUI 回调里直接调用 `DoDragDrop`。它同步进入 OLE 模态循环，而 Windows 后端在 wndproc 里直接回调 GPUI 输入处理，会重入已借出的 `App` / `Window`。建议先 `ReleaseCapture`，再把 `DoDragDrop` 放到事件派发之外或独立 STA 线程，拖回自身窗口与慢文件需实机验证。
2. 目录只能走本地方案（预拉取 + `CF_HDROP`），虚拟目录没有稳定契约。
3. Windows 无 headless 渲染器，拖拽只能用真实窗口、以资源管理器或桌面为目标验证，拖拽循环期间的重绘与响应只能实测。
4. ADB 拉取成功只代表文件到临时位置，不等于 Explorer 已落盘，两类结果要分开统计。

若后续重启，顺序建议：单文件本地方案打通手势、捕获、OLE 对接与拖回；再做单文件虚拟流；目录只做预拉取；最后补多选、取消、断连与异步提取。

本轮不实现：问题集中在 OLE 与 GPUI 消息循环的重入、目录协议和大量实机状态，收益与成本暂不匹配。重新启动时以本节的核查结论和风险清单为起点。
