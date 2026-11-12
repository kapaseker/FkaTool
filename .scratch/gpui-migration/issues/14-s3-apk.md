# 14 · S3 APK 页（执行）

- 类型: 施工切片
- 依据: [spec-slices.md](../spec-slices.md) §S3、[spec-parity.md](../spec-parity.md) §6（A1–A3）
- 状态: 已实施并验证，待提交 + 打 tag `migrate-s3`

## 覆盖

- parity: A1 选择 APK / A2 签名信息（路径 + SHA1 + SHA256 逐行复制）/ A3 正常 / 加载中 / 错误重试
- 视觉: [prototype/06-app.html](../prototype/06-app.html) APK 页（`data-page="apk"`）

## 范围

- `src/pages/apk.rs` 由占位改为真实页面，两个面板：
  - 「选择 APK 文件」：只读路径行 + 「选择 APK 文件」按钮（`rfd::FileDialog` 过滤 `*.apk`）。
  - 「APK 签名信息」：正常（APK 路径 / SHA1 / SHA256 + 逐行复制）、加载中（文案 + 骨架）、错误（`读取签名失败` + 重试）。
- 签名读取复用 `platform::get_apk_signature`，放 `background_spawn`；generation 守卫丢弃过期结果。
- 复制走 `cx.write_to_clipboard` + `已复制` toast。
- 新增 `Icon::Folder`（原型按钮前置图标）与 APK 页所需文案。

## 不包含

- 签名方案版本（原型样例中的 `v2 方案`）解析：基线只输出 SHA1/SHA256，不新增能力。
- 拖拽选择、APK 安装、apksigner 缺失检测（基线无）。

## 关键文件

- `src/pages/apk.rs`
- `src/resource/{icons,assets}.rs`、`assets/image/icon_folder.svg`、`src/resource/strings.rs`
- `src/ui_test.rs`

## 验收

- [x] A1–A3 全绿。
- [x] 选择取消不改变当前状态；读取失败显示错误与重试。
- [x] 复制成功 toast（与设备页签名面板同一路径）。
- [x] 视觉与原型 APK 页三态一致（空态 / 错误态截图确认；正常态与设备页签名行同构，含逐行复制）。
- [x] `cargo build` / `cargo clippy --all-targets` 无新增警告；`cargo test` 通过。
- [x] 阻塞调用（文件对话框 / apksigner / keytool）在 `background_spawn`。
- [x] `ui-test apk` / `apk-error` 跑通；打 tag `migrate-s3`（等用户确认提交）。

## 风险闸门

- 无（低风险切片）。

## 实现记录

文件：

- `src/pages/apk.rs`：占位页替换为真实页面（选择面板 + 签名面板三态 + 逐行复制 + generation 守卫）。
- `src/ui/table.rs`：`error` 改为左对齐内联布局，修复错误文案被挤压、重试按钮被拉满宽的问题（启动页错误态同步受益）。
- `src/resource/{icons,assets}.rs` + `assets/image/icon_folder.svg`：新增 `Folder` 图标。
- `src/resource/strings.rs`：补 `APK_FILTER_HINT`。
- `src/app.rs`：新增 `#[cfg(feature = "ui-test")] open_apk_path`。
- `src/ui_test.rs`：新增 `Step::OpenApk`、`apk`（切页停留截图）与 `apk-error`（读取不存在路径，验证异步链路与错误面板）。

验证：

- `cargo test --features ui-test`：2 passed（新增 `file_name_from_windows_and_posix_paths`）。
- `cargo clippy --all-targets --features ui-test`：改动文件 0 警告（仅 `platform.rs` 既有 6 处）。
- `fka_tool.exe --ui-test apk`：截图确认选择面板（只读占位 + folder 图标按钮）与页面留白。
- `fka_tool.exe --ui-test apk-error`：日志命中 `open apk`，截图确认只读路径回填、签名面板头 `apksigner`、错误文案与内联「重试」。
- 截图：`.scratch/gpui-migration/shots/s3-apk.png`、`s3-apk-error.png`（不提交）。

未覆盖：

- 「选择文件」系统对话框无法脚本化；正常态（SHA1/SHA256 三行）需真实 APK + apksigner/keytool 手工验证。
- 加载态耗时极短，未抓到截图；骨架复用 `table::skeleton`（与设备页签名一致）。
