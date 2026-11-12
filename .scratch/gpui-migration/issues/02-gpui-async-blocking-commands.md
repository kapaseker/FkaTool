# 02 · gpui 异步模型与阻塞命令执行

Type: research
Status: resolved
Blocked by: —

## Question

现有 [platform.rs](file:///e:/Workspace/Code/Rust/FkaTool/src/platform.rs) 全部是同步阻塞的 `std::process::Command`（adb / keytool / apksigner / git / df / top / pm），既有 iced 版用 `Task::perform` 包一层。迁移到 gpui 后需要回答：

1. gpui 的异步/并发模型是什么：是否自带 executor，用什么 future/channel 库，能否与 tokio 共存；`BackgroundExecutor` / `spawn` / `cx.spawn` 的正确用法。
2. 如何把阻塞命令放到后台执行，并把结果安全地回传到 UI entity（不持有跨线程的 `&mut`）。
3. 定时刷新怎么做：运行时页需要 1s 级轮询，替代 iced 的 `Subscription` + `time::every`。
4. 并发与竞态：用户快速切页 / 连续刷新时，如何丢弃过期结果（避免旧数据覆盖新数据），如何取消任务。
5. rusqlite：`Db` 目前是 `Arc<Db>` 共享连接。gpui 下连接应该怎么放（后台单线程持有 / 每次新建 / 连接池），跨线程使用是否安全。
6. 长耗时任务（解析 manifest、逐个扫描分支）如何分批把进度回传。

产出：推荐模式 + 明确的反例（会卡 UI 的写法）+ 代码骨架，写入 `.scratch/gpui-migration/research/02-gpui-async-blocking-commands.md`，并附来源链接。

## Answer

完整调查见 [research/02-gpui-async-blocking-commands.md](../research/02-gpui-async-blocking-commands.md)。

- gpui 自带执行器（async-task + flume），不依赖 tokio；`cx.background_spawn` 要求 `Send + 'static`。
- 阻塞命令只进 `background_spawn`，结果用 `this.update(cx, ...)` 回 UI；`&mut Context` / `&mut Window` 不可跨 `await`。
- 定时刷新：自持 `Task<()>` 字段 + `executor.timer(interval).await` 循环，drop 即取消，替代 iced 的 Subscription。
- 竞态：用 request id / generation 丢弃过期结果；`Command::output()` 无法中断，取消是协作式的。
- rusqlite：保持 `Arc<Db>` + `Mutex<Connection>`，clone 进后台即可，不需要连接池。
- 长任务：`chunks(4)` 分批 + 批内并发 + 批间回传进度；tokio 可完全移除。
