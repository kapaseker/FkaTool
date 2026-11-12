# 17 · S6 收尾与全量回归（执行）

- 类型: 施工切片
- 依据: [spec-slices.md](../spec-slices.md) §S6
- 状态: 施工中

## 范围

- 删除旧实现：`src/message.rs`、`src/widget/*`、旧 `src/pages/*.rs`（apk_page / device_page / disk_page / git_detail_page / home_page / prop_page / repo_detail_page / repo_page / runtime_page / startup_page）、`resource/colors.rs`、`resource/dimens.rs`。
- `platform.rs` 清理无调用方函数：`adb_installed` / `keytool_installed` / `apksigner_installed` / `git_installed` / `is_git_repo` / `fetch_project_branches` 与私有 `tool_installed`。
- 全仓搜索 `iced` / `tokio` / `ViewModel` / `message::` / `widget::` 清零（Cargo.toml 已在 S0 移除依赖）。
- `cargo build` / `cargo clippy --all-targets` / `cargo fmt --check` / `cargo test`。
- ui-test 场景全量重跑（启动 / 设备 / APK / 仓库 / 详情）。
- `cargo build --release` 冒烟。

## 不包含

- parity 55 条的逐条人工复测记录（由各切片工单承担，本片只做回归冒烟）。
- 视觉基线像素比对（S0 结论：Windows 无 headless 渲染器，截图用真窗口人工目视）。
- 删除 dev-only fixture / ui-test 入口（保留，不进入发布路径）。

## 验收

- [x] `rg -i "iced|tokio|ViewModel" src Cargo.toml` 无结果（`Cargo.lock` 中 tokio 为 gpui-kit / rfd 传递依赖，非本项目直接依赖）。
- [x] 旧文件全部删除（21 个）：`message.rs`、`widget/*`、旧 `pages/*.rs` 10 个、`resource/colors.rs`、`resource/dimens.rs`。
- [x] `cargo build` 与 `cargo build --release`（2m17s）通过。
- [x] `cargo clippy --all-targets` 0 警告；`cargo fmt --check` 通过（已全仓 `cargo fmt`）。
- [x] `cargo test` 4 passed（含 S5 Manifest 行号单测）。
- [x] ui-test 9 个场景全部 exit 0：smoke / startup / startup-full / apk / apk-error / repo / repo-dialog / repo-detail / repo-detail-git。
- [x] 5 页走查：设备页截图 `shots/s6-device.png`；启动 / APK（`s3-apk*.png`）/ 仓库（`s4-*.png`）/ 详情（`s5-*.png`）此前切片截图均正常。

## 实现记录

- 删除 `src/message.rs`、`src/widget/`（8 个文件）、旧 `pages/` 10 个页面、`resource/colors.rs`、`resource/dimens.rs`；`lib.rs` / `pages/mod.rs` / `resource/mod.rs` 早已只声明 v2 模块，无需改动。
- `platform.rs` 删除无调用方函数：`adb_installed` / `keytool_installed` / `apksigner_installed` / `git_installed` / `is_git_repo` / `fetch_project_branches` / `tool_installed`。
- 顺手清掉 `platform.rs` 5 条既有 clippy 警告（collapsible if、identical blocks、`map_or`）。
- 全仓 `cargo fmt`（S6 验收项），此后无格式漂移。
- `src/resource/image.rs` 保留：`assets.rs` 的图标常量依赖 `OUT_DIR/generated_images.rs`。
- `src/ui_test.rs`、`.scratch` fixture 与截图保持 dev-only，不进入发布路径。
