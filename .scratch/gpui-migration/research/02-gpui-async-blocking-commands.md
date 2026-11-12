# 02 · gpui 异步模型与阻塞命令执行（研究结论）

> 关联工单：[02-gpui-async-blocking-commands.md](../issues/02-gpui-async-blocking-commands.md)
> 调研对象：gpui-kit 0.9.x（`gpui-kit` re-export 的 `gpui-pre` 快照，文档对应 0.3.12 / zed@d2a4fb6）
> 结论仅覆盖 Windows 桌面路径，与项目现有约束一致。

## 0. 版本与依据

| 事实 | 来源 |
|---|---|
| gpui-kit 以 `gpui-kit = "0.9.0"` 引入，`gpui-pre` 是版本锁定的 GPUI 快照，不是另一套框架 | <https://gpui-kit.com/docs/#quick-example>、<https://gpui-kit.com/docs/installation#why-the-dependency-is-named-gpui-pre> |
| 文档 API 页对应 `gpui-pre 0.3.12`（个别页链接 0.3.11，落地时以 Cargo.lock 为准） | <https://docs.rs/gpui-pre/0.3.12/gpui/> |
| `scheduler` crate 依赖 `async-task 4.7`、`flume 0.12`、`futures 0.3`、`parking_lot`，**不依赖 tokio** | <https://docs.rs/crate/gpui-pre-scheduler/0.3.12/source/Cargo.toml> |
| 官方对 async 的规范性说明集中在 Task 一页 | <https://gpui-kit.com/docs/task> |

> 未确认：`gpui-kit` 最新发布版与文档快照是否完全同版本。落地第一天应以 `cargo tree -i gpui-pre` / `Cargo.lock` 打印的实际版本复核本文用到的签名（`cx.spawn`、`background_spawn`、`BackgroundExecutor::timer`）。

---

## 1. 结论摘要

1. **gpui 自带执行器，与 tokio 无关**。前台执行器（`ForegroundExecutor`）在 UI 线程轮询 `cx.spawn` 的 future；后台执行器（`BackgroundExecutor`）用 `async-task` + `flume`（smol 家族）在 worker 池上跑 `Send` future。**不需要**为 GPUI 启动 tokio；反过来，tokio 的 future 也不会被 GPUI 执行器驱动（Tokio 任务只有在 runtime 运行时才会执行）。本项目全部是阻塞 `std::process::Command`，**迁移后可以完全去掉 tokio**（现有用途只有 iced 的 `tokio` feature、`tokio::sync::Semaphore`、`spawn_blocking`，都可以用本文模式替代）。
2. **阻塞命令只放 `cx.background_spawn`**，返回值必须是 `Send + 'static` 的自有数据；结果通过 `this.update(cx, |this, cx| ...)` 回到 UI 线程改 entity。**任何 `&mut Context` / `&mut Window` 都不能跨 `await`**（编译器也拿不到：`cx.spawn` 的 future 必须 `'static`）。
3. **定时刷新 = 自持一个 `Task<()>` 的 `loop` + `executor.timer(interval).await`**，`Task` 存在页面 entity 字段里；页面销毁或换页时字段被 drop，任务即取消。等价于 iced 的 `Subscription` + `time::every`，但生命周期由 entity 所有权表达，不再需要 `subscription()`。
4. **竞态用「request id / generation + 丢弃过期结果」解决**，取消靠 drop `Task`。注意 gpui 的取消是**协作式**的：drop 只能阻止后续 poll，**不能中断已经进入 `Command::output()` 的阻塞调用**，那个子进程会跑完，只是结果被丢弃。
5. **rusqlite 保持现状最省事**：`Connection: Send` 但 `!Sync`（源码 `unsafe impl Send for Connection`，内部含 `RefCell`），所以 `Mutex<Connection>` 使 `Db: Send + Sync`，`Arc<Db>` 可以直接 clone 进 `background_spawn`。前提：**所有 DB 调用都是同步函数、返回 owned 数据，`MutexGuard` 绝不跨 `await`**。桌面单用户场景不需要连接池，也不需要独立 DB 线程。
6. **长任务用「分批 + 每批一次 update」回传进度**：`rows.chunks(BRANCH_FETCH_CONCURRENCY)`，每批内并发 `background_spawn`，await 后在 UI 线程合并并更新进度。不引入 channel、不引入新依赖，天然有背压，批次之间可取消。

---

## 2. 推荐模式

### 2.1 执行模型一页图

```
主线程 / UI thread                                后台 worker 池（数量平台相关，不保证线程数）
┌──────────────────────────────────────┐        ┌──────────────────────────────────────┐
│ 用户事件 → cx.spawn(async |this, cx|)│        │                                      │
│   ↓ poll                             │        │                                      │
│ cx.background_spawn(阻塞命令).await ─┼───────▶│  worker poll：Command::output() 阻塞  │
│   ↓ Pending（UI 继续响应输入/渲染）  │        │  （同一 future 可能换 worker poll）   │
│   ↓ 结果就绪，唤醒前台 Task          │◀───────┤  返回 owned Send 数据                │
│ this.update(cx, |this, cx| …)        │        │                                      │
│ cx.notify() → 下一帧重绘             │        └──────────────────────────────────────┘
└──────────────────────────────────────┘
```

关键签名（已核对文档）：

```rust
// gpui::Context<T>
pub fn spawn<AsyncFn, R>(&self, f: AsyncFn) -> Task<R>
where T: 'static,
      AsyncFn: AsyncFnOnce(WeakEntity<T>, &mut AsyncApp) -> R + 'static,
      R: 'static;                       // 前台 future 不必 Send，但必须 'static

// gpui::Context<T>
pub fn spawn_in<AsyncFn, R>(&self, window: &Window, f: AsyncFn) -> Task<R>;
//   回调收到 (WeakEntity<T>, &mut AsyncWindowContext)，需要窗口时用这个

// gpui::AppContext（App / Context / AsyncApp / AsyncWindowContext 都实现）
fn background_spawn<R>(&self, future: impl Future<Output = R> + Send + 'static)
    -> Task<R> where R: Send + 'static;

// gpui::BackgroundExecutor
pub fn spawn<R>(&self, future: impl Future<Output = R> + Send + 'static) -> Task<R>;
pub fn timer(&self, duration: Duration) -> Task<()>;
```

来源：<https://docs.rs/gpui-pre/0.3.12/gpui/struct.Context.html>、<https://docs.rs/gpui-pre/0.3.12/gpui/trait.AppContext.html>、<https://docs.rs/gpui-pre/0.3.12/gpui/struct.BackgroundExecutor.html>

`Task` 的三条铁律（[Task 文档](https://gpui-kit.com/docs/task)）：

- **drop = 取消**，没有 `cancel()` 方法；`Task::detach()` 让任务独立跑完但拿不到返回值。
- 句柄必须**存字段 / 被 await / 显式 detach**。`cx.spawn(...);` 作为裸语句会在语句结束即被 drop，可能立刻取消。
- 前台任务 `await` 未就绪时只是 `Pending`，UI 线程可继续处理输入和渲染；但**前台 future 内部的一次同步阻塞会直接卡住 UI**。

> 以下骨架中的页面结构体、`apply_scan` 等为本工单的示意；`platform::` / `db::` 函数名取自现有源码（`list_adb_devices`、`fetch_runtime_info`、`fetch_single_project_branch`、`get_launchers` 等）。

### 2.2 骨架 A：一次性阻塞命令 + 安全回传（替代 `Task::perform`）

```rust
use gpui_kit::*;                       // Task / Context / Entity / AppContext 均由此引入
use crate::platform::{self, DeviceInfo};

struct DevicePage {
    devices: Vec<DeviceInfo>,
    loading: bool,
    error: Option<String>,
    request_id: u64,
    _load_task: Option<Task<()>>,      // 存在 entity 上 = 随页面销毁自动取消
}

impl DevicePage {
    fn load_devices(&mut self, cx: &mut Context<Self>) {
        self.request_id = self.request_id.wrapping_add(1);
        let request_id = self.request_id;
        self.loading = true;
        self.error = None;
        cx.notify();

        self._load_task = Some(cx.spawn(async move |this, cx| {
            // 阻塞命令只能在后台跑；闭包与返回值都是 Send + 'static
            let result: Result<Vec<DeviceInfo>, String> = cx
                .background_spawn(async move {
                    platform::list_adb_devices().map_err(|e| e.to_string())
                })
                .await;

            // 回到 UI 线程做一次同步状态修改；页面已销毁时 update 返回 Err
            _ = this.update(cx, |this, cx| {
                if this.request_id != request_id {
                    return;                     // 过期结果，丢弃
                }
                this.loading = false;
                match result {
                    Ok(list) => { this.devices = list; this.error = None; }
                    Err(err) => { this.error = Some(err); }
                }
                cx.notify();
            });
        }));
    }
}
```

要点：

- 入参在 spawn **之前** clone 成 owned（`String` / `PathBuf` / `Arc<Db>`），绝不让 `&self`、`&mut Context` 跨 `await`。
- `this: WeakEntity<Self>` 不延长页面寿命；页面销毁后 `update` 返回 `Err`（[WeakEntity::update](https://docs.rs/gpui-pre/0.3.12/gpui/struct.WeakEntity.html#method.update)）。
- 需要改焦点、弹窗、滚动等窗口相关操作时用 `cx.spawn_in(window, ...)` + `this.update_in(cx, |this, window, cx| ...)`。
- `cx.notify()` 只是标记本实体变更、安排下一帧，不会同步绘制。

### 2.3 骨架 B：1s 级轮询（替代 `Subscription` + `time::every`）

```rust
use std::time::Duration;

struct RuntimePage {
    interval: Duration,
    serial: String,                    // 仅在已选中设备时轮询
    snapshot: Option<platform::RuntimeInfo>,
    error: Option<String>,
    poll_generation: u64,
    _poll_task: Option<Task<()>>,      // 只保留一个；替换即取消旧循环
}

impl RuntimePage {
    fn start_polling(&mut self, cx: &mut Context<Self>) {
        self.stop_polling();

        let generation = self.poll_generation;
        let interval = self.interval;
        let serial = self.serial.clone();
        // 提前 clone，避免循环体内借用 cx（BackgroundExecutor: Clone，内部是 Arc）
        let executor = cx.background_executor().clone();

        self._poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                let serial = serial.clone();
                let result = cx
                    .background_spawn(async move {
                        platform::fetch_runtime_info(&serial)   // df / top，阻塞
                    })
                    .await;

                let alive = this
                    .update(cx, |this, cx| {
                        if this.poll_generation != generation {
                            return false;                     // 已被停止/重启
                        }
                        match result {
                            Ok(info) => { this.snapshot = Some(info); this.error = None; }
                            Err(err) => this.error = Some(err.to_string()),
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);                        // 页面已销毁
                if !alive {
                    break;
                }

                // 下一拍；外层 Task 被 drop 时，这个 timer 也随之取消
                executor.timer(interval).await;
            }
        }));
    }

    fn stop_polling(&mut self) {
        self.poll_generation = self.poll_generation.wrapping_add(1);
        self._poll_task = None;        // drop = 取消
    }
}
```

要点与注意：

- **单循环串行**天然避免「上一次 `top` 还没跑完又发下一次」的堆积；代价是实际周期 = 命令耗时 + `interval`。`BackgroundExecutor::timer` 文档明确「实际时长可能比请求的更长」，不要用它做精确计时。
- 只有该页可见时才 start；离开页面（entity 被 drop 或显式 `stop_polling`）即停止。若页面状态被放进根 entity 的 `Route` 字段而不是独立 entity，**换页不会 drop 任务**，必须在换页处显式 `stop_polling()`。
- 需要「立即刷新一次」时，不必重启循环：直接 `self.start_polling(cx)`（会先取消旧的再起新的），或用 generation 让旧结果作废。
- 如果刷新间隔可调，改 `interval` 后同样重启循环；循环内不要再读 `self`。

### 2.4 骨架 C：竞态与取消（request id / generation）

两条独立机制，缺一不可：

```rust
// 1) 生命周期取消：替换/清空实体上的 Task 字段
self._load_task = None;                       // 立刻停止后续 poll

// 2) 结果有效性：单调递增的请求号，在 UI 线程的 update 里比较
self.request_id = self.request_id.wrapping_add(1);
let request_id = self.request_id;
// … await …
_ = this.update(cx, |this, _| {
    if this.request_id != request_id { return; }   // 旧结果不覆盖新数据
    // apply
});
```

为什么两条都要：

- drop `Task` 只能阻止**下一次 poll**。已经进入 `Command::output()` 的调用不会被中断（[Task 文档：Cancellation is cooperative](https://gpui-kit.com/docs/task#start-work-from-an-owner)）。
- 若换页后旧页面 entity 已销毁，`update` 自身返回 `Err`，结果自然丢弃；但若页面状态复用在根 entity 上，请求号是唯一防线。
- 快速连续点「刷新」：直接 `self.request_id += 1` 再起新任务即可，旧任务即使跑完也因 id 不匹配被忽略；同时把旧 `Task` 置 `None` 省掉一次多余 poll。

### 2.5 骨架 D：长耗时任务分批回传进度（manifest / 分支扫描）

现有 iced 实现用 `tokio::sync::Semaphore(4)` + `spawn_blocking` + `Task::batch`。等价 gpui 写法：**按批切分、批内并发、批间 update**。

```rust
const BRANCH_FETCH_CONCURRENCY: usize = 4;   // 沿用 platform.rs 现有常量

fn scan_branches(&mut self, rows: Vec<(usize, std::path::PathBuf)>, cx: &mut Context<Self>) {
    let total = rows.len();
    let repo = self.repo_path.clone();
    self.scanning = true;
    self.scanned = 0;

    self._scan_task = Some(cx.spawn(async move |this, cx| {
        for chunk in rows.chunks(BRANCH_FETCH_CONCURRENCY) {
            let n = chunk.len();
            let chunk = chunk.to_vec();          // owned + Send

            // 批内并发启动：4 个 background_spawn 先全部提交，再按序 await 收集
            let mut tasks = Vec::with_capacity(n);
            for (idx, path) in chunk {
                let repo = repo.clone();
                let path = path.to_string_lossy().into_owned();
                tasks.push(cx.background_spawn(async move {
                    // 与现有 repo_detail_page.rs 的 spawn_blocking 内容一致，均为阻塞 git 调用
                    platform::disable_single_project_filemode_diff(&repo, &path);
                    let (local, remote) = platform::fetch_single_project_branch(&repo, &path);
                    let statuses = platform::fetch_single_project_status_summary(&repo, &path);
                    (idx, local, remote, statuses)
                }));
            }
            let mut batch = Vec::with_capacity(n);
            for task in tasks {
                batch.push(task.await);          // 并发执行，顺序收集
            }

            let alive = this
                .update(cx, |this, cx| {
                    for (idx, local, remote, statuses) in batch {
                        this.apply_scan(idx, local, remote, statuses);
                    }
                    this.scanned += n;
                    this.progress = this.scanned as f32 / total as f32;
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !alive {
                break;                            // 页面销毁：批间退出，不再发命令
            }
        }

        _ = this.update(cx, |this, cx| {
            this.scanning = false;
            cx.notify();
        });
    }));
}
```

设计取舍：

- **批大小 = 并发上限**，既保留 4 路并发，又给后台 worker 池留出余量。不要「一个分支一个 `background_spawn` 全量提交」：worker 数量与调度平台相关，GPUI 不会为每个 task 建线程。
- **进度粒度 = 一批**。分支数通常几十到几百，4 个一批足够；若必须逐个更新，把 `chunks(4)` 改成 `chunks(1)`（退化为串行）或引入 `smol::channel`（示例工程就是这么做，但需要显式新增 `smol` 依赖，本项目当前没有必要）。
- **可取消性**：取消发生在批与批之间，最多多跑完当前 4 个分支；不需要 `tokio::select!` 之类的机制。
- 每批只 `cx.notify()` 一次，避免高频刷新把渲染拖垮。
- manifest 解析这类纯 CPU 工作同样放 `background_spawn`，一次性返回 `Vec<RepoProject>` 即可，不必分批。

### 2.6 rusqlite 连接放哪

**结论：保持 `Arc<Db>` + `Mutex<Connection>`，零改动，只在后台任务里调用。**

依据：

- rusqlite 源码有 `unsafe impl Send for Connection {}`，且 `Connection` 内部含 `RefCell`，**没有 `Sync`**。因此 `Connection` 可被移动到别的线程，但同一时刻只能有一个线程通过 `&mut`/锁访问。
- `Mutex<Connection>: Sync`（因为 `Connection: Send`），所以 `Db: Send + Sync`，`Arc<Db>` 满足 `background_spawn` 的 `Send + 'static` 约束。
- rusqlite 默认打开标志为 `READ_WRITE | CREATE | URI | NO_MUTEX`，并在文档中说明「Rusqlite enforces thread-safety at compile time」——即它把串行化责任交给 Rust 借用/锁，`Mutex` 正好满足；**不要**在没有锁的情况下让两个线程同时用同一个连接。

来源：<https://docs.rs/rusqlite/0.39.0/rusqlite/struct.OpenFlags.html>、<https://github.com/rusqlite/rusqlite/blob/master/src/lib.rs>（`unsafe impl Send for Connection`）

```rust
// db.rs 不需要改
let db: Arc<Db> = Arc::new(Db::new()?);

// 任意页面 / 任意后台任务
fn load_launchers(&mut self, db: Arc<Db>, cx: &mut Context<Self>) {
    self._db_task = Some(cx.spawn(async move |this, cx| {
        let launchers = cx
            .background_spawn(async move { db.get_launchers() })   // 同步 fn，返回 owned Vec<Launcher>
            .await;
        _ = this.update(cx, |this, cx| {
            match launchers {
                Ok(list) => { this.launchers = list; this.error = None; }
                Err(err) => this.error = Some(err.to_string()),
            }
            cx.notify();
        });
    }));
}
```

约束（写进代码规范）：

- DB 方法签名只能是 `fn foo(&self) -> Result<OwnedData>`，**不能返回引用或 `MutexGuard`**。
- 不要在 `background_spawn` 的 async 块里 `let guard = ...lock();` 然后 `.await` —— `std::sync::MutexGuard` 是 `!Send`，且会长时间占锁。
- 启动时的少量同步读（当前 `Db` 在 app 初始化里的用法）可以留在主线程；单次查询在亚毫秒级，不值得为它加 loading 态。若查询可能变大（如整表扫描），一律走 `background_spawn`。
- **不需要连接池**：单用户桌面应用、单连接 + 互斥已足够；连接池只在「多窗口并发大量查询且互相阻塞」时才有意义。**不需要独立 DB 线程**：`background_spawn` 已经是线程池。
- 多实例同时打开同一个 `data.db` 才可能遇到 `SQLITE_BUSY`；当前产品形态不涉及，若将来要支持，再加 `busy_timeout`/WAL（本期不做）。

### 2.7 tokio 怎么办

- GPUI 不使用 tokio，执行器是 Zed 的 `scheduler`（`async-task` + `flume`）。两者可以在同一进程共存（互不干扰），但**不会互相驱动**：Tokio 任务只有在 Tokio runtime 运行时才执行。
- 在本项目里，tokio 现有三处用途都可以直接删掉：
  - `iced` 的 `tokio` feature（迁移后无意义）；
  - `tokio::sync::Semaphore` → 用 `chunks(N)` 批处理（2.5）；
  - `tokio::task::spawn_blocking` → 用 `cx.background_spawn`。
- 如果将来确实需要异步 I/O（HTTP、WebSocket）：单独建一个 Tokio runtime，用 channel 把结果桥接到 GPUI（`std::sync::mpsc` + 前台 `Task` 轮询不合适，建议届时再评估 `smol::channel` 或 runtime 的 `block_on` 边界）。**本期无此需求，不引入。**

来源：<https://docs.rs/tokio/1/tokio/runtime/index.html>（"A Tokio runtime can only execute tasks if the runtime is running"）

### 2.8 iced → gpui 对照表

| iced 0.14 | gpui / gpui-kit |
|---|---|
| `Task::perform(async { blocking() }, Msg::Loaded)` | `cx.spawn(async \|this, cx\| { let r = cx.background_spawn(...).await; this.update(...) })` |
| `Task::batch(tasks)`（分支扫描） | `chunks(4)` + 批内多个 `background_spawn` + 顺序 `await` |
| `Task::none()` | `Task::ready(())` |
| `Message` 枚举 + `update()` 返回 Task | entity 字段 + `this.update` 闭包；无消息枚举 |
| `Subscription` + `iced::time::every` | 自持 `Task<()>` 的 `loop { …; executor.timer(d).await }` |
| `tokio::task::spawn_blocking` | `cx.background_spawn` |
| `tokio::sync::Semaphore` | 批大小即并发上限 |
| `Arc<Db>` 作为 `update(&mut self, msg, db: &Arc<Db>)` 参数 | root entity 持有 `Arc<Db>`，clone 进后台闭包 |
| `window::Task` / `Task::run` 流 | 前台 Task 循环 + 每批 `update`（或 `smol::channel`） |

---

## 3. 反例（会卡 UI / 会丢结果 / 会泄漏）

1. **在前台 `cx.spawn` 里直接跑阻塞命令**（最常见，等同把 `platform.rs` 原样搬过来）：
   ```rust
   cx.spawn(async move |this, cx| {
       let list = platform::list_adb_devices();   // ❌ 阻塞 UI 线程
       _ = this.update(cx, |this, cx| { this.devices = list; cx.notify(); });
   });
   ```
   文档原话：前台 future 里「an expensive synchronous function still blocks the UI until it returns」。
2. **在 `render` 里启动任务**：每次重绘都发一次命令，且裸调用会被立即 drop。
3. **`let _ = cx.spawn(...);` 作为语句**：句柄在语句末尾 drop，任务可能还没跑就取消。
4. **轮询用 `.detach()`**：`render`/回调里反复 detach 会同时堆叠多个循环，形成 adb 进程风暴，且无法停止。
5. **把强 `Entity<Self>` 存进自己的 Task**（例如 `let me = cx.entity(); cx.spawn(async move { me.update(...) })` 且字段在 `self` 上）：形成引用环，页面永不销毁，轮询永不停止（[Task 文档 retention cycle](https://gpui-kit.com/docs/task#keep-await-or-detach)）。用 `cx.spawn` 给的 `WeakEntity`。
6. **在 `this.update(cx, ...)` 闭包里执行阻塞命令**：闭包在 UI 线程同步执行，等于反例 1。
7. **跨 `await` 持锁**：`let guard = db.lock(); some().await;` —— `MutexGuard` 是 `!Send`（编译不过）且会阻塞其他线程；正确做法是同步闭包里查完、立即释放。
8. **每个项目/分支都 `background_spawn`，无并发上限**：worker 池被阻塞命令占满，其他后台任务（包括别的页面的）排队；文档明确不保证 worker 线程数。
9. **用 `std::thread::sleep` 做轮询间隔**：在前台任务里等价于冻结 UI；在后台任务里会长时间占死一个 worker。
10. **在 GPUI 任务里 `await` tokio 的 I/O/timer**：GPUI 执行器不驱动 Tokio runtime，没有运行中的 runtime 时会 panic（Tokio 文档：任务只有在 runtime 运行时才执行）。本项目无异步 I/O，不应出现。
11. **用 `Entity` 跨线程共享状态**：`Entity<T>` 句柄本身是 `Send + Sync`（自动 trait 由 `PhantomData<fn(T) -> T>` 决定），所以把它 move 进 `background_spawn` **能通过编译**，但所有读写都要 `&App`/`&mut App`，在后台线程根本拿不到。真正的跨线程数据只能是 owned 的 `Send` 值。
12. **`cx.background_spawn` 返回借用数据**（`&str`、`&[Row]`）：签名要求 `R: Send + 'static`，编译不过；必须返回 owned 结构。

---

## 4. 风险与未知

| 项 | 说明 / 待验证 |
|---|---|
| worker 池容量 | 文档只说「数量与调度依赖平台，不为每个 Task 建线程」。Windows 上实际 worker 数**未确认**；因此所有并发都必须显式限流（本项目取 4）。 |
| 阻塞调用不可中断 | drop `Task` 不能终止已进入 `Command::output()` 的子进程；旧结果会被请求号丢弃，但进程会跑完。若产品要求「切页立刻杀掉 adb」，需要保留 `std::process::Child` 并 `kill()`（`Child::kill` 需 `&mut self`，跨任务共享的方案与 gpui 结合**未验证**，本期建议接受「后台跑完丢弃」）。 |
| 定时精度 | `BackgroundExecutor::timer` 文档明确「可能比请求时长更晚」；1s 轮询的实际周期 = 命令耗时 + 间隔。UI 上不要展示「精确每秒」的承诺。 |
| gpui-kit 版本 | 文档链接混用 `gpui-pre 0.3.11/0.3.12`，且 `cx.background_spawn` 是 `AppContext` trait 方法；若 `use gpui_kit::*` 未带入 trait，需显式 `use gpui_kit::AppContext;`（**未逐字验证 re-export 列表**，编译期即可发现）。落地时以 `Cargo.lock` 的实际版本核对签名。 |
| `Task::cancel` | 文档方法列表中没有 `cancel`；取消语义就是 drop。若后续版本新增，以实际 API 为准。 |
| channel 方案 | 官方示例（stream-markdown）用 `smol::channel`，但该示例显式依赖 `smol`。本项目采用「分批 + update」即可，无需新增依赖；若将来需要逐条流式进度，再评估 `smol` / `flume`。 |
| DB 并发 | 当前单连接 + 互斥是所有访问串行化。若将来出现「后台长时间写事务」与「UI 即时读」并存，读会被锁阻塞（表现是页面 loading 变长，不会卡 UI）。届时再考虑第二连接（只读）或 WAL + `busy_timeout`。 |
| 页面状态归属 | 若第 08 工单决定把页面状态全部塞进根 entity（单一 `Route` 结构）而不是每页一个 `Entity`，则「换页自动取消任务」不再成立，必须在路由切换处显式 `stop_polling()` / `_task = None`。这是架构约束，需在 08 中确认。 |
| 测试 | gpui 有确定性测试调度器（`BackgroundExecutor::is_test`、`advance_clock`），可用于验证「过期结果被丢弃」；本项目是否引入测试框架不在本工单范围。 |

---

## 5. 参考来源

1. GPUI Kit · Task（本工单的主要依据，含可运行的 task_lab 示例）：<https://gpui-kit.com/docs/task>
2. GPUI Kit · Coding Guides（Task 生命周期与泄漏排查）：<https://gpui-kit.com/docs/coding-guides>
3. `gpui::Context`（`spawn` / `spawn_in` 签名）：<https://docs.rs/gpui-pre/0.3.12/gpui/struct.Context.html>
4. `gpui::AppContext`（`background_spawn` / `update_entity`）：<https://docs.rs/gpui-pre/0.3.12/gpui/trait.AppContext.html>
5. `gpui::BackgroundExecutor`（`spawn` / `timer` / `num_cpus`）：<https://docs.rs/gpui-pre/0.3.12/gpui/struct.BackgroundExecutor.html>
6. `gpui::AsyncApp`（`background_executor` / `update`）：<https://docs.rs/gpui-pre/0.3.12/gpui/struct.AsyncApp.html>
7. `gpui::WeakEntity`（`update` / `update_in` 返回 `Result`）：<https://docs.rs/gpui-pre/0.3.12/gpui/struct.WeakEntity.html>
8. `gpui::Entity` 自动 trait（`Send`/`Sync` 由 `PhantomData<fn(T) -> T>` 决定）：<https://docs.rs/gpui-pre/0.3.12/gpui/struct.Entity.html>
9. `gpui-pre-scheduler` 依赖（`async-task` / `flume`，无 tokio）：<https://docs.rs/crate/gpui-pre-scheduler/0.3.12/source/Cargo.toml>
10. GPUI 执行器源码（`spawn` / `timer` 实现）：<https://docs.rs/gpui-pre/0.3.12/src/gpui/executor.rs.html>
11. gpui-kit 官方流式示例（`cx.background_executor().spawn` + `smol::channel` + 请求号丢弃）：<https://github.com/longbridge/gpui-kit/blob/main/examples/stream-markdown/src/main.rs>
12. rusqlite `OpenFlags`（默认含 `NO_MUTEX`，编译期线程安全）：<https://docs.rs/rusqlite/0.39.0/rusqlite/struct.OpenFlags.html>
13. rusqlite 源码 `unsafe impl Send for Connection`：<https://github.com/rusqlite/rusqlite/blob/master/src/lib.rs>
14. Tokio runtime 文档（任务需 runtime 运行才被驱动）：<https://docs.rs/tokio/1/tokio/runtime/index.html>
