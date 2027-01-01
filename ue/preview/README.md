# FkaTool GPUI 浏览器预览

浏览器直接构建 `src/` 中的正式 GPUI 页面、交互和样式。预览入口提供内存演示数据，底部 Dock 可以切换数据状态、恢复窗口。Windows 正式版继续使用 SQLite、ADB、Git 和原生文件选择器。

修改页面时直接编辑共用 GPUI 实现，并按 [设计规范](design-spec.md) 评审页面布局和状态。演示响应在 [`src/`](src/) 的预览后端，Dock 和窗口模拟在 [`web/index.html`](web/index.html)。注意 `src/demo_device.rs` 同时被主 crate 经 `src/lib.rs` 的 `#[path]` 引用编译，其中的样本数据（设备列表、WiFi 历史 IP 等）是主 crate 离屏用例的断言基线，改样本必须同步核对相关测试。

## 启动

在 Windows x64 上使用项目现有的 Rust/MSVC 开发环境和 Node.js。从仓库根目录运行：

```powershell
node ue/preview/serve.mjs
```

打开 [本地预览](http://127.0.0.1:18332/)。首次启动会准备 WASM 目标，使用已安装且版本匹配的 `wasm-bindgen`，或下载并校验锁定版 Windows 程序。Cargo 会按 `ue/preview/Cargo.lock` 构建预览，产物在 `target/preview/`。首次构建需要网络和一些时间。

UI 字体 MiSans（Regular + Semibold）与原生一致，全部由共用代码内嵌注册，预览不依赖任何本机字体文件；授权协议随附在 [`assets/fonts/`](../../assets/fonts/)。

保存 `src/` 或 `ue/preview/src/` 中的改动后会重建 WASM。成功则自动刷新浏览器，并重置内存演示数据。失败时保留上一版，构建输出见运行命令的终端。

## 浏览器驱动演示状态

页面是单 canvas 渲染，DOM 快照看不到内部元素；Dock 按钮本质是 wasm 导出的状态切换函数的封装，自动化验证（如浏览器子代理）应直接在控制台调用这些 hook，跳过在画布上的试错点击：

```js
const { revision } = await (await fetch('/__preview')).json();
const preview = await import(`/pkg/${revision}/fkatool_preview.js`);
// ready() 为 true 表示应用已初始化，未就绪先等待
while (!preview.ready()) await new Promise(r => setTimeout(r, 500));
preview.set_device_scenario('wifi', 'normal'); // 直达：打开 WiFi 弹窗（含 12 条历史 IP）
```

在 Dock 的「数据状态演示 → Toast」中点击按钮可在当前页面追加提示，连续触发可查看堆叠效果。也可调用 `preview.show_toast(scenario)`，短提示可选 `success` / `error` / `info`，任务结果可选 `done` / `failed` / `cancelled`。任务成功后倒计时关闭，失败和取消结果保留至点击 ×。

设备页常用 hook（完整签名与语义见 [`src/browser.rs`](src/browser.rs)）：

- `set_device_scenario(scope, state)`：直达演示态，多数 scope 自动切到设备页对应 Tab，无需先选设备。
  - `scope`：`device` / `signature` / `wifi` / `overview` / `props` / `disk` / `files` / `runtime` / `apps` / `runtime-detail` / `unplug`
  - `state`：通用 `normal` / `loading` / `empty` / `error`；特例——`device` 的 `normal` 会自动补选首台在线设备（原型初始启动同样自动补选，打开即进正常页面），`unselected` 驻留「请先选择设备」空态且后续刷新不补选、`wifi` 非 `normal` 会顺带触发一次连接、`unplug` 取 `on` / `off`、`runtime-detail` 另有 `gone` / `sparse`、`overview` 支持 `wifi-disconnected` / `partial-error`（仅 getprop 组失败）、`props` 支持 `nomatch`、`files` 支持 `transfer-error` / `drag-in`、`apps` 支持 `names-loading`
- `set_device_tab(tab)`：切设备页 Tab，取值 `overview` / `props` / `disk` / `files` / `perf` / `apps`。

其余页面（启动 / APK / 仓库 / 设置）的演示态 hook：`set_startup_populated` / `set_apk` / `set_populated` / `set_manifest` / `set_git` / `set_update_scenario`（`idle` / `checking` / `uptodate` / `downloading` / `ready` / `installing` / `failed`，自动切到设置页）。

端口已占用时，可以在同一 PowerShell 会话设置 `$env:FKA_PREVIEW_PORT` 后重试。服务仅监听本机回环地址。按 `Ctrl+C` 停止。
