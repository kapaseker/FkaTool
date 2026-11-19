# FkaTool GPUI 浏览器预览

浏览器直接构建 `src/` 中的正式 GPUI 页面、交互和样式。预览入口提供内存演示数据，底部 Dock 可以切换数据状态、恢复窗口。Windows 正式版继续使用 SQLite、ADB、Git 和原生文件选择器。

修改页面时直接编辑共用 GPUI 实现，并按 [设计规范](design-spec.md) 评审页面布局和状态。演示响应在 [`src/`](src/) 的预览后端，Dock 和窗口模拟在 [`web/index.html`](web/index.html)。

## 启动

在 Windows x64 上使用项目现有的 Rust/MSVC 开发环境和 Node.js。从仓库根目录运行：

```powershell
node ue/preview/serve.mjs
```

打开 [本地预览](http://127.0.0.1:18332/)。首次启动会准备 WASM 目标，使用已安装且版本匹配的 `wasm-bindgen`，或下载并校验锁定版 Windows 程序。Cargo 会按 `ue/preview/Cargo.lock` 构建预览，产物在 `target/preview/`。首次构建需要网络和一些时间。

预览读取本机字体目录的 Microsoft YaHei UI（`msyh.ttc`）和 Cascadia Mono（`CascadiaMono.ttf`）。前者可随 Windows 的简体中文字体安装。Plex Sans 随入口提供，许可证与字体放在一起。 [IBM Plex Sans](https://github.com/IBM/plex/tree/master/packages/plex-sans)

保存 `src/` 或 `ue/preview/src/` 中的改动后会重建 WASM。成功则自动刷新浏览器，并重置内存演示数据。失败时保留上一版，构建输出见运行命令的终端。

端口已占用时，可以在同一 PowerShell 会话设置 `$env:FKA_PREVIEW_PORT` 后重试。服务仅监听本机回环地址。按 `Ctrl+C` 停止。
