# 目标架构与组件映射（`08` 冻结稿）

> 依据：`01`–`04` research、`06` 原型、`07` [spec-parity.md](spec-parity.md)、现有 `src/` 代码。
> 口径：严格 parity；v2 IA 为 4 个一级页（设备 / 启动 / APK / 仓库），无首页、无三级页；视觉自研，依赖策略固定为 `gpui-kit = "=0.9.1"` + `default-features = false`（仅 GPUI + `gpui-base`）。
> 本文件是 `09` 拆施工工单的架构依据；`09` 验收仍只认 [spec-parity.md](spec-parity.md)。

---

## 0. 结论摘要

1. **只保留 4 个页面实体**（设备 / 启动 / APK / 仓库），启动时创建、常驻，切换页面只改 shell 的 `Page` 枚举；页面内 Tab 与主从关系全部是页内状态，**没有路由栈**。
2. **不建全局 Message 总线**：删除 `message.rs` 与 `ViewModel` trait；交互直接走 `cx.listener` 方法，异步结果用 `WeakEntity::update` 回到发起页面。
3. **新增 `ui/` 作为自研设计系统层**（base 原语 + 自绘视觉 + token），现有 `widget/` 在迁移完成后删除；不新增 `domain/`，`platform.rs` / `db.rs` / `util/` 就是服务层。
4. **弹窗 / toast 全部挂 Root 层**，页面不得再自绘遮罩；`overlay_sheet` 的页面内 `stack!` 模型废弃。
5. **表格自绘 + base `VirtualList`**：粘性表头自绘，进程 / 属性 / 权限表用虚拟列表；不引入 `gpui-component` 的 DataTable。
6. **颜色 / 尺寸 token 化**：`colors.rs` 由 `gpui_base::Theme` + `AppTokens` 取代；`dimens.rs` 由主题 token + 精简的 `ui/metrics.rs` 取代；`strings.rs` 保留并扩充为文案单一来源。
7. **所有阻塞命令只进 `cx.background_spawn`**；轮询任务存页面字段，离开页面 / Tab 或换设备时显式停止；每区域一个 generation 丢弃过期结果。

---

## 1. 目标模块结构

### 1.1 目录树

```text
src/
├── main.rs                     # application() / init(cx) / theme / open_window / 关窗退出
├── lib.rs                      # 模块声明（删除 message）
├── app.rs                      # AppShell entity：Page 枚举、工具状态、Arc<Db>、rail/标题栏/状态栏
├── platform.rs                 # 原样保留（同步阻塞命令）
├── db.rs                       # 原样保留（Arc<Db> + Mutex<Connection>）
├── util/
│   └── sort.rs                 # 原样保留
├── resource/
│   ├── mod.rs
│   ├── strings.rs              # 保留；补 v2 文案（工具可用性、设备在线数等）
│   ├── icons.rs                # Icon 枚举 → 资产路径（16px 单色 SVG）
│   ├── image.rs                # 保留（build.rs 生成的字节常量）
│   └── assets.rs               # 新增：impl AssetSource，把路径映射到 image 常量
├── ui/                         # 新增：自研设计系统（无业务）
│   ├── mod.rs
│   ├── theme.rs                # gpui_base::Theme token 落地 + AppTokens（base 没有的语义色）
│   ├── metrics.rs              # 结构尺寸常量（标题栏 34 / rail 64 / 行高 28 ...）
│   ├── state.rs                # LoadState<T>
│   ├── button.rs               # primary / secondary / ghost / danger / icon
│   ├── input.rs                # SearchInput（base Input 封装）
│   ├── table.rs                # 表头、行、虚拟表容器、排序表头
│   ├── panel.rs                # 面板头 / 空态 / 加载态 / 错误态
│   ├── progress.rs             # 使用率条、指标条、CPU 双色堆叠条
│   ├── dialog.rs               # base Dialog / AlertDialog 封装（Root 层）
│   ├── toast.rs                # base Toast 封装
│   ├── rail.rs                 # 64px 图标栏
│   ├── title_bar.rs            # 34px 自绘标题栏（WindowControlArea）
│   ├── status_bar.rs           # 24px 状态栏
│   └── list_row.rs             # 启动器 / 仓库列表行
└── pages/
    ├── mod.rs                  # 页面实体导出
    ├── device/
    │   ├── mod.rs              # DevicePage entity、DeviceTab、生命周期、状态字段
    │   ├── overview.rs         # 概览（设备信息 / 签名 / 快捷操作）
    │   ├── props.rs            # 属性 / 权限
    │   ├── disk.rs             # 磁盘
    │   ├── perf.rs             # 性能（轮询 / 进程表）
    │   └── dialogs.rs          # WiFi ADB
    ├── startup.rs              # 启动器列表 + 添加/编辑/删除
    ├── apk.rs                  # APK 签名
    └── repo/
        ├── mod.rs              # RepoPage entity、列表、主从选择
        ├── detail.rs           # Manifest 解析 + 项目表 + 扫描进度
        ├── git_status.rs       # 右栏内联 git status
        └── dialogs.rs          # 添加/编辑/删除仓库
```

删除清单（迁移收尾时）：`message.rs`、`widget/*`（7 个）、`pages/home_page.rs`、`pages/prop_page.rs`、`pages/disk_page.rs`、`pages/runtime_page.rs`、`pages/git_detail_page.rs`、`pages/repo_detail_page.rs`、`resource/colors.rs`、`resource/dimens.rs`。

### 1.2 分层与依赖方向

```text
main
 └─ app（AppShell：路由 + 全局状态）
      ├─ pages（4 个页面 entity：页面状态 + 异步任务）
      │    ├─ ui（设计系统组件：无业务、无异步）
      │    │    └─ resource（token / 文案 / 图标）
      │    └─ platform / db / util（服务层，同步阻塞，原样复用）
      └─ ui（标题栏 / rail / 状态栏 / toast）
```

- **不新增 `domain/`**：`platform.rs`（adb / keytool / apksigner / git / df / top / pm）与 `db.rs`（launcher / repo / settings）已经是业务边界；再包一层只会增加转发代码。
- **`ui/` 与 `pages/` 单向依赖**：`ui/` 不得引用任何页面类型；页面可以组合任意 `ui/` 组件。
- **页面之间不互相引用**：需要共享的只有 `Arc<Db>` 与工具状态，由 `AppShell` 持有并 clone 下去。

### 1.3 模块图

```text
┌──────────────────────────────── main.rs ────────────────────────────────┐
│ application().with_assets(Assets).run → init(cx) → ui::theme::init(cx)   │
│ open_window → Root（托管 dialog / toast overlay）                         │
└───────────────────────────────────┬─────────────────────────────────────┘
                                    │ cx.new
┌───────────────────────────────────▼─────────────────────────────────────┐
│ AppShell (Entity, Render)                                                │
│  page: Page{Device|Startup|Apk|Repo}                                     │
│  tools: LoadState<ToolReport>        db: Arc<Db>                         │
│  device_page: Entity<DevicePage>     startup_page: Entity<StartupPage>   │
│  apk_page: Entity<ApkPage>           repo_page: Entity<RepoPage>         │
│  render = title_bar + rail + 当前页 + status_bar                         │
└──────┬──────────────────┬──────────────────┬──────────────────┬──────────┘
       │                  │                  │                  │
┌──────▼──────┐   ┌───────▼──────┐   ┌───────▼──────┐   ┌───────▼────────┐
│ DevicePage  │   │ StartupPage  │   │ ApkPage      │   │ RepoPage       │
│ 4 Tab       │   │ 列表 + 弹窗   │   │ 签名面板      │   │ 列表 ⇄ 详情     │
│ 轮询 / 签名  │   │              │   │              │   │ 详情右栏 git    │
└──────┬──────┘   └───────┬──────┘   └───────┬──────┘   └───────┬────────┘
       └──────────────────┴──────────────────┴──────────────────┘
                                    │
                      platform.rs（adb/git/...）+ db.rs（Arc<Db>）
```

---

## 2. 状态归属

### 2.1 实体与状态表

| 实体 | 持有状态 | 说明 |
|---|---|---|
| `AppShell` | `page`、`tools: LoadState<ToolReport>`、`db: Arc<Db>`、4 个页面 `Entity`、窗口焦点句柄 | 只做路由与全局壳；不含页面业务 |
| `DevicePage` | 设备列表 `LoadState<Vec<DeviceInfo>>`、`selected_serial: Option<String>`、`tab: DeviceTab`、概览（设备信息 / 签名）、属性 / 权限、磁盘（数据 + 排序）、性能（数据 + 轮询任务 + 间隔 + 搜索 + 排序 + 包集合 + 结束进程确认）、WiFi 弹窗状态 | 4 个 Tab 同属一个 entity，serial 不用跨页传递 |
| `StartupPage` | 启动器 `LoadState<Vec<Launcher>>`、`edit_mode`、弹窗状态（添加 / 编辑 / 删除确认） | |
| `ApkPage` | `apk_path: Option<PathBuf>`、签名 `LoadState<Signature>` | |
| `RepoPage` | 仓库列表 `LoadState<Vec<Repo>>`、`edit_mode`、`selected_repo: Option<RepoRef>`、详情（Manifest / 项目 / 扫描进度）、`selected_project`、git status（数据 / symlink 开关）、弹窗状态 | 列表与详情同属一个 entity，主从切换只改字段 |

`RepoRef { id: i64, name: String, path: String }`、`ProjectRef { path: String, name: String }` 为 owned 值，异步任务直接 clone，不持有实体引用。

### 2.2 生命周期（已确认：常驻 + 显式前后台）

- 4 个页面实体在 `AppShell::new` 中一次创建，**永不销毁**；切换页面只改 `AppShell.page`。
- `AppShell` 是唯一调用页面生命周期的地方：

```rust
trait PageLifecycle {
    fn on_activate(&mut self, window: &mut Window, cx: &mut Context<Self>);
    fn on_deactivate(&mut self, cx: &mut Context<Self>);
}
```

  - `on_activate`：触发 parity 要求的首屏加载（设备列表 / 启动器列表 / 仓库列表），恢复性能轮询（若上次停在性能 Tab 且已选设备）。
  - `on_deactivate`：停止性能轮询、把任务字段置 `None`；不要求清空数据（返回时保留现场）。
- **约束**：因为实体常驻，`Task` 字段的 drop 不再自动发生；轮询必须在 `on_deactivate`、Tab 切换、设备切换三处显式停止。`09` 验收要检查这三处。

### 2.3 设备上下文

- 设备上下文 = `DevicePage.selected_serial`。概览 / 属性 / 磁盘 / 性能都是同一实体的子视图，**直接读字段，不需要订阅或事件**。
- 选中规则按 parity G3：仅在线设备可选中，offline / unauthorized 行禁用。
- 状态栏不展示 serial（G7）；工具检测归 `AppShell`，与设备无关。
- 若未来出现独立页面需要 serial，再引入 `EventEmitter<DeviceChanged>`；本期不预建。

### 2.4 状态表示

统一用 `ui::state::LoadState<T>`，替换现有 `loading + error_message + status_message + Option<T>` 的散装组合：

```rust
pub enum LoadState<T> {
    Idle,                 // 尚未请求
    Loading,              // 请求中（原型骨架态）
    Ready(T),             // 成功；集合为空时由页面渲染空态
    Error(String),        // 失败；文案含失败命令，供 P7/K4/R9 展示
}
```

- 每个可加载区域一个 `LoadState` 字段，不共享。
- 一次性操作结果（保存成功、kill 成功）不进 `LoadState`，走 toast。
- 弹窗内的表单错误（IP 为空、不是仓库目录）是弹窗局部 `Option<String>`，与区域加载态无关。

---

## 3. 路由与 action

### 3.1 Page 枚举（已确认：自建，四项）

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Device, Startup, Apk, Repo }
```

- rail 点击 → `switch_page(Page, window, cx)`：旧页 `on_deactivate` → 改 `page` → 新页 `on_activate` → `cx.notify()`。
- 默认页：`Device`（无首页）。
- 无 NavStack、无返回栈、无深链接参数。

### 3.2 页内导航

| 场景 | 表达 | 返回 |
|---|---|---|
| 设备 4 Tab | `DeviceTab { Overview, Props, Disk, Perf }` 字段 | 点 Tab 切换；离开性能 Tab 停轮询 |
| 仓库列表 → 详情 | `selected_repo: Option<RepoRef>`；`None` 为列表 | 面包屑首段 / 返回箭头 → `None` |
| 详情 → 项目 git status | `selected_project: Option<ProjectRef>` | 点另一行替换；不产生页面层级 |
| WiFi / 启动器 / 仓库弹窗 | `dialog: Option<DialogState>` 或直接 `window.open_dialog` | 取消 / ✕ / 遮罩（按 M4） |

所有「返回」都是一次字段赋值，不存在栈。

### 3.3 Action 与快捷键

- **不建全局 `Message` 枚举，也不建 Action 总线**。按钮与 rail 直接 `cx.listener` 调用方法；页面方法内部 `cx.notify()`。
- `actions!` 只在需要键盘快捷键时引入；本期 parity 无快捷键要求，故不引入。base 组件自带的文本编辑 / 菜单 Action 不受影响。
- 输入框、Tab、列表的键盘行为由 base 组件提供；自绘表格的行选中暂不承诺键盘导航（见 §10 已知缺口）。

---

## 4. 异步模型

### 4.1 一次性阻塞命令（替代 `Task::perform`）

```rust
fn load_devices(&mut self, cx: &mut Context<Self>) {
    self.devices_gen = self.devices_gen.wrapping_add(1);
    let gen = self.devices_gen;
    self.devices = LoadState::Loading;
    cx.notify();

    self._load_task = Some(cx.spawn(async move |this, cx| {
        let result = cx
            .background_spawn(async { platform::list_adb_devices().map_err(|e| e.to_string()) })
            .await;
        _ = this.update(cx, |this, cx| {
            if this.devices_gen != gen { return; }     // 过期结果丢弃
            this.devices = match result {
                Ok(list) => LoadState::Ready(list),
                Err(e) => LoadState::Error(e),
            };
            cx.notify();
        });
    }));
}
```

规则：
- 入参在 spawn 前 clone 成 owned（`String` / `PathBuf` / `Arc<Db>`）。
- 阻塞调用只在 `background_spawn` 内；前台 `cx.spawn` 里不出现 `Command::output()`、DB 查询、文件遍历。
- 需要窗口的操作（弹窗、焦点）用 `cx.spawn_in` + `this.update_in`。

### 4.2 轮询（性能 Tab）

- `DevicePage.perf` 持 `_poll_task: Option<Task<()>>` 与 `poll_gen: u64`。
- 启动条件：`tab == Perf && selected_serial.is_some()`。
- 停止条件：切出 Perf、切页 `on_deactivate`、换设备、设备掉线。
- 循环用 `cx.background_executor().clone()` + `executor.timer(interval).await`；单循环串行，天然避免 `top` 堆积。
- 刷新间隔按 [spec-parity.md](spec-parity.md) R3：1 / 2 / 5 秒（现有 iced 的 0.5 / 1 / 3 不迁移）；设置写回 `db.set_setting("runtime_refresh_interval", ...)`。
- 进程排序持久化键沿用 `runtime_proc_sort`（`列:方向`）。

### 4.3 长任务（Manifest / 分支扫描）

- Manifest 解析：一次 `background_spawn` 返回 `Vec<RepoProject>`。
- 分支扫描：`rows.chunks(BRANCH_FETCH_CONCURRENCY)`（复用 `platform.rs` 现有常量 4），批内多个 `background_spawn` 并发，按序 `await` 收集；每批一次 `this.update` 回写进度与当前项目，并检查 `repo_gen`。
- 取消发生在批间；切仓库 / 离开详情时 `_scan_task = None` + generation 递增。

### 4.4 DB

- `db.rs` 零改动：`Arc<Db>` 由 `AppShell` 持有，页面 clone 进后台闭包。
- 启动时的少量同步读（设置项、启动器/仓库首屏）可留在主线程；耗时不确定的查询一律 `background_spawn`。
- 约束：DB 方法只返回 owned 数据，`MutexGuard` 不跨 `await`。

### 4.5 任务失效矩阵

| 区域 | 触发 | 结果落点 | 失效机制 |
|---|---|---|---|
| 工具检测 | 启动后首帧 / G6 弹窗刷新 | `AppShell.tools` | `tools_gen` |
| 设备列表 | `DevicePage.on_activate` / G4 刷新 | `DevicePage.devices` | `devices_gen` |
| 设备信息 | 选中设备 / 概览刷新 | `DevicePage.overview.info` | `info_gen` + serial |
| 系统签名 | D3 按钮 | `DevicePage.overview.signature` | `sig_gen` + serial |
| 属性 / 权限 | Tab 首次进入 / P7·P8 刷新 | `DevicePage.props.*` | `props_gen` + serial |
| 磁盘 | Tab 进入 / K4 刷新 | `DevicePage.disk` | `disk_gen` + serial |
| 性能轮询 | Perf Tab + serial | `DevicePage.perf.info` | `_poll_task` + `poll_gen` + serial |
| 包列表 | Perf Tab 进入 | `DevicePage.perf.packages` | `pkg_gen` + serial |
| 结束进程 | R7 确认弹窗 | toast | 无需 generation（一次性） |
| 启动器 CRUD | 页面激活 / 保存 / 删除 | `StartupPage` | `list_gen` |
| APK 签名 | 选择文件后 | `ApkPage.signature` | `apk_gen` + 路径 |
| 仓库 CRUD | 页面激活 / 保存 / 删除 | `RepoPage.repos` | `repo_list_gen` |
| Manifest | 进入详情 / E5 刷新 | `RepoPage.detail` | `manifest_gen` + repo id |
| 分支扫描 | Manifest 成功后 | `RepoPage.detail.projects` | `_scan_task` + `manifest_gen` + repo id |
| git status | 选中项目 / T4 刷新 / T3 symlink | `RepoPage.git` | `git_gen` + project path |

---

## 5. 错误与反馈

### 5.1 三通道判定

| 通道 | 判定 | 表现 |
|---|---|---|
| **区域态**（inline） | 失败属于某个可重试的数据区域，且该区域有固定位置 | 面板 / 表格内占位：错误图标 + 失败命令文案 + 重试按钮（D5 / P7 / P8 / K4 / R9 / A3 / E4 / T2） |
| **Toast** | 一次性动作的结果，没有固定容器可承载 | 右下角（设计规范 §4），成功/失败语义色，5s 自动消失；成功也提示（保存、删除、复制、kill） |
| **弹窗内联** | 用户正在表单里操作，错误需要紧贴字段 | 弹窗内 `Option<String>`，如 IP 为空、目录不是仓库、连接失败 |

规则：
- **不使用页面顶部常驻 banner**（v2 已删除仓库页 git banner，见 W7）。
- 一个失败只走一条通道，不重复提示。
- 区域态错误必须带重试入口；toast 不提供重试。

### 5.2 场景映射

| 场景 | 通道 |
|---|---|
| `adb devices` 失败 / 无在线设备 | 设备列区域态（D5） |
| getprop / pm list permissions / df / top 失败 | 对应 Tab 区域态 + 重试（P7 / P8 / K4 / R9） |
| 系统签名拉取失败 | 概览签名面板区域态（D2 / D3） |
| APK 签名读取失败 | 签名面板区域态 + 重试（A3） |
| Manifest 缺失 / 解析失败 | 详情区域态（E4） |
| git status 失败 | 右栏区域态（T2） |
| HOME / BACK / 打开设置 / 开发者选项 | 失败 toast；成功静默（与现有行为一致） |
| 结束进程成功 / 失败 | toast（R7） |
| WiFi 连接中 / 失败 | 弹窗内联（M2）；成功后关弹窗 + toast「已连接」 |
| 启动器 / 仓库保存、删除 | 成功 / 失败 toast |
| 复制 SHA1 / SHA256 / 路径 | 成功 toast「已复制」；失败 toast |
| 工具检测结果 | G6 弹窗内逐项 ✓/✗，不用 toast |

### 5.3 现有字段迁移

| 现有 | 迁移 |
|---|---|
| `status_message: Option<String>` | 拆为对应区域 `LoadState`；一次性结果改 toast |
| `error_message: Option<String>` | 区域 `LoadState::Error`；表单错误留在弹窗状态 |
| `kill_result: Option<Result<..>>` | toast |
| `loading: bool` | `LoadState::Loading` |
| `wifi_error` / `wifi_connecting` | 保留为 WiFi 弹窗局部状态（合理） |

---

## 6. 资源策略

| 资源 | 处理 |
|---|---|
| `strings.rs` | **保留并扩充**为唯一文案源。新增：`工具可用性`、`N 台设备在线`、`概览 / 属性 / 磁盘 / 性能`、`结束进程`、`Working tree clean` 等；删除 Home 专属文案。禁止在页面里写中文字面量。 |
| `colors.rs` | **删除**。能映射的写入 `gpui_base::Theme.tokens.colors`；base 没有的语义色进 `ui::theme::AppTokens`（Global）。 |
| `dimens.rs` | **删除**。字号 / 间距 / 圆角优先用 `Theme` 的 Typography / Spacing / Radius token；结构尺寸与控件高度进 `ui/metrics.rs`（见 §6.2）。 |
| `image.rs` + `build.rs` | **保留**。build.rs 继续生成字节常量；`resource/assets.rs` 实现 `AssetSource`，按路径返回字节，供 `svg().path("icons/refresh.svg")` 使用。 |
| 图标风格 | 16px 单色线性 SVG（rail 18px），`text_color` 着色；`resource/icons.rs` 提供 `Icon` 枚举 → 路径，页面不写字符串路径。 |
| 字体 | 主字体 `Microsoft YaHei UI`（回退 Segoe UI），等宽 `Cascadia Mono`；走系统字体，不打包字体文件。字号阶梯按设计规范（10 / 11 / 12 / 13 / 19）。 |
| 主题模式 | 只实现深色（parity 不含主题切换）；浅色映射表留在设计规范，不落地。 |

### 6.1 `Theme` token 映射（`gpui_base::Theme`）

| token 组 | 落地值（深色） |
|---|---|
| `ColorTokens` | `background #0d0f11`、`foreground #e8eaed`、`surface #101316`、`surface_foreground #cfd5da`、`primary #f2a93b`、`primary_foreground #0d0f11`、`secondary #191e23`、`muted #14181c`、`muted_foreground #8b949e`、`accent #191e23`、`destructive #ff9a90`、`border #1d2227`、`input #0b0e10`、`ring #f2a93b`、`selection #191e23` |
| `RadiusTokens` | `none 0`、`sm 3`（tag）、`md 4`（按钮 / 输入 / 面板）、`lg 6`（rail 项）、`xl 8`、`full 9999`；进度条用 2px 局部值 |
| `SpacingTokens` | `xxs 4 / xs 6 / sm 8 / md 10 / lg 12 / xl 14 / xxl 18` |
| `TypographyTokens` | `xs 10·14`、`sm 11·16`、`md 12·18`、`lg 13·20`、`xl 19·26`、`mono_md 11·16`；中文 family 走 Theme 的字体设置 |
| `ShadowTokens` | `lg` 用于弹窗（`0 16 48 rgba(0,0,0,.55)` 的近似）；其余保留默认 |

### 6.2 `AppTokens`（base 没有的语义色）

`ui/theme.rs` 内定义 `AppTokens`（`Global`），启动时初始化：

- 壳层：`titlebar_bg #0a0c0e`、`rail_bg #0a0c0e`、`statusbar_bg #0a0c0e`、`device_column_bg #0f1215`、`inspector_bg #0c0f11`、`table_head_bg #0e1114`、`panel_border #1f252b`、`row_divider #171c21`、`progress_track #1d242a`、`input_border #232a31`、`control_border #2a323a`。
- 文字：`text #e8eaed`、`text_secondary #cfd5da`、`text_weak #8b949e`、`text_faint #6d7681`、`text_dim #5b646d`、`text_placeholder #4f5a63`。
- 状态四色（前景 / 底）：成功 `#5fe0b0 / #12312a`、信息 `#4c9ff0 / #12283d`、警告 `#f5c451 / #2b2310`、错误 `#ff9a90 / #3a1e1c`。
- git 状态色：沿用现有 7 色语义，改为设计规范色板内的对应值。

`ui/metrics.rs` 只放**结构尺寸**（不进 token 的部分）：

```text
TITLE_BAR_H 34 / RAIL_W 64 / RAIL_ITEM_H 46 / STATUS_BAR_H 24
PAGE_HEADER_H 76 / PANEL_HEADER_H 38 / DEVICE_COL_W 232
TABLE_HEADER_H 28 / ROW_H 28 / LIST_ROW_H 30 / SIG_ROW_H 36
CONTROL_H 30 / CONTROL_SM_H 24 / INPUT_H 30 / FILTER_H 26 / ICON_BTN 26
CONTENT_PAD_X 18 / PANEL_PAD 12-14
```

---

## 7. 自研 widget 清单与组件映射

### 7.1 `ui/` 组件职责

| 组件 | 职责 | 实现 |
|---|---|---|
| `button` | 主 / 次 / 幽灵 / 危险 / 图标按钮 | base `Button` 原语 + 自研样式函数；图标按钮 = base `Button` + 自绘 `svg` + base `Tooltip` |
| `input` | 搜索框（前缀图标 + 清除按钮） | base `Input` 原语（无皮肤）+ 外层容器描边；状态用 base 输入状态实体；`Change` 事件回调过滤 |
| `table` | 粘性表头 + 28px 行 + 排序表头 + 虚拟表体 | 自绘 header/row；表体用 base `VirtualList`（进程 / 属性 / 权限）；磁盘表行数少，普通 `v_flex` |
| `panel` | 面板头（38px）、内边距、空 / 加载 / 错误占位 | 自绘 `div` + `LoadState` 渲染器 |
| `progress` | 使用率条、指标条、CPU 双色堆叠条 | base `Progress` + 自绘堆叠层（base Progress 不能叠字） |
| `dialog` | 居中弹窗 / 确认框 / footer 按钮 | base `Dialog` / `AlertDialog`，挂 Root；页面只传内容与回调 |
| `toast` | 右下角成功 / 失败提示 | base `Toast` / `ToastManager`，挂 Root |
| `rail` | 64px 四项图标栏 | 自绘 `div` + 激活指示条 |
| `title_bar` | 34px 标题 + 窗口控制 | 自绘 + `WindowControlArea`（拖动 / 双击最大化 / 最小化 / 关闭） |
| `status_bar` | adb 状态点 + 版本 | 自绘 `div` + 点击开 G6 弹窗 |
| `list_row` | 启动器 / 仓库列表行（名称 + 路径 + 操作） | 自绘 `div`，hover / 选中用 `AppTokens` |

### 7.2 组件映射表

| 现有 / 原型控件 | 目标实现 | base 原语 | 状态 | 缺口 / 备注 |
|---|---|---|---|---|
| `gray_button` | `ui::button`（secondary / ghost） | `Button` | — | 30 / 24px 高按 `metrics` |
| `icon_button` | `ui::button::icon` | `Button` + `Tooltip` | — | 26px 热区；库无 IconButton 类型 |
| `list_item` | `ui::list_row` | 自绘 `div` | — | 编辑模式的显隐由页面控制 |
| `overlay_sheet` | `ui::dialog` | `Dialog` / `AlertDialog` | 弹窗局部状态 | **必须挂 Root**，删除自绘遮罩 |
| `search_input` | `ui::input` | `Input` | base 输入状态实体 | 无 debounce；本地过滤不需要 |
| `sort_header` | `ui::table::sort_header` | 自绘 `Button` | 页面排序状态 | 箭头自绘；排序逻辑复用现有 |
| `title_bar` | `ui::title_bar` | 自绘 + `WindowControlArea` | — | 34px；Windows 拖拽 / 双击 |
| 新：rail | `ui::rail` | 自绘 | `Page` | 4 项，无 Sidebar |
| 新：status_bar | `ui::status_bar` | 自绘 + Tooltip | 工具状态 | 版本右置，不显示 serial |
| 新：table | `ui::table` | 自绘 + `VirtualList` | 数据 + 排序 | 无表格 a11y 语义（见 §10） |
| 新：badge / pill | 页面内自绘 `div` | — | — | L/R/W、在线 chip、保护级别 tag |
| 新：空 / 加载 / 错误 | `ui::panel::state` | 自绘 | `LoadState` | 统一图标 + 11px 文案 + 重试 |
| 新：进度 | `ui::progress` | `Progress` | — | 叠文字需自包一层 |
| 新：下拉（1/2/5s、保护级别） | `Select` | `Select` | 选中值 | base 外观需去皮肤，S0 验证 |
| 新：文件选择 | `rfd::FileDialog`（同步） | — | — | 放进 `background_spawn`，替换 `AsyncFileDialog` |
| 新：复制 | `ui::button::icon` + 剪贴板 | GPUI 剪贴板 | — | 成功 / 失败 toast |

**表格实现细节**：
- 表头 28px、行 28px、sticky；数字列等宽右对齐（`tabular-nums`）。
- 进程表：`VirtualList` + `item_sizes = vec![size(px(w), px(28)); n]`，只渲染可见行；过滤 / 排序在页面状态里完成后再交给列表。
- 属性 / 权限表：同样用 `VirtualList`（可能数百行）；磁盘表用普通 `v_flex`。
- 不引入 base `Table`（语义表无虚拟化，且与自绘列宽体系冲突）；a11y 缺口记录在 §10。

---

## 8. 复用边界

| 模块 | 处理 | 为 gpui 改动的最小接口 |
|---|---|---|
| `platform.rs` | **原样保留** | 无。所有函数已是同步 + owned 返回；`DeviceInfo` / `RepoProject` 等均为 `Clone + Send`。`fetch_project_branches` 若不再使用，留到 S11 清理。 |
| `db.rs` | **原样保留** | 无。`Arc<Db>` clone 进后台；`Mutex<Connection>` 不跨 `await`。 |
| `util/sort.rs` | **原样保留** | 无。`SortDirection` 直接用于页面排序状态与 `runtime_proc_sort` 键。 |
| `strings.rs` | 保留、扩充 | 删除 Home 专属文案；新增 v2 文案。 |
| `build.rs` / `image.rs` | 保留 | 新增 `resource/assets.rs` 实现 `AssetSource`；路径用 `icons/...` 统一前缀。 |
| `rfd` | 保留依赖 | `AsyncFileDialog` → 同步 `FileDialog`，在 `background_spawn` 内调用。 |
| `tokio` | **删除** | 轮询 / 并发改用 GPUI 执行器与 `chunks`。 |
| `iced` | 迁移完成后删除 | S11。 |
| `quick-xml` | 保留 | 无。 |

---

## 9. 依赖与启动骨架

### 9.1 `Cargo.toml` 变化

```toml
[dependencies]
anyhow = "1.0"
env_logger = "0.11"
log = "0.4"
gpui-kit = { version = "=0.9.1", default-features = false }
quick-xml = "0.37"
rfd = "0.17.2"
rusqlite = { version = "0.39.0", features = ["bundled"] }
# 删除：iced、tokio
```

- 不开 `assets` feature：图标由本项目 `AssetSource` 提供，不走库内 Lucide 集。
- 仍需 `[profile.dev.package]` 对 `gpui-pre` / `gpui-base` 等开 `opt-level = 3`（见 research 01 §8.1）。

### 9.2 `main.rs` 形状

```rust
fn main() {
    env_logger::Builder::from_default_env()
        .filter_level(log::LevelFilter::Info)
        .init();

    let db = Arc::new(Db::new().unwrap());

    application()
        .with_assets(resource::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);          // base-only 初始化
            ui::theme::init(cx);         // Theme token + AppTokens

            let db = Arc::clone(&db);
            let (_window, _root) = open_window(window_options(), cx, move |window, cx| {
                cx.new(|cx| app::AppShell::new(db, window, cx))
            })
            .expect("failed to open window");

            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() { cx.quit(); }
            })
            .detach();
        });
}
```

- 窗口 1180×760、最小 960×640（与原型一致）；标题栏 `appears_transparent: true` + `TitlebarOptions`。
- 工具检测不在构造函数里同步跑：`AppShell.tools = LoadState::Idle`，首帧后 `background_spawn` 探测；G6 弹窗可手动刷新。
- 窗口图标走 EXE 资源（`winres` / `.rc`），归 `10` / S0，不在运行时 API 解决。

---

## 10. 已知缺口与 S0 待验证

| # | 项 | 处置 |
|---|---|---|
| 1 | base `Dialog` / `AlertDialog` 的打开方式（`window.open_dialog` 或 Root overlay API） | S0 编译期确认；全部封装在 `ui::dialog`，页面不直接依赖 |
| 2 | base `Toast` / `ToastManager` 的入队与位置 | S0 确认；封装在 `ui::toast` |
| 3 | base `Input` 状态实体类型与 `Change` 事件 | S0 确认；封装在 `ui::input` |
| 4 | base `Select` 去皮肤能力 | S0 确认；不可去皮肤则两处下拉（间隔 / 保护级别）改自绘 |
| 5 | base `VirtualList` API 与 5000 行 + 1s 刷新帧表现 | S1 性能闸门（与 `09` 的风险闸门一致） |
| 6 | 自绘表格无 `Table` 语义 / 键盘行导航 | 记录为已知缺口；S0 若 base `Table` 可组合虚拟化则替换，否则 S1 后评估补 `aria` |
| 7 | `TitleBar` / `WindowControlArea` 在 Windows 的拖拽、双击、DPI 表现 | S0 实机走查 100% / 125% / 150% |
| 8 | `AssetSource` + `svg().path()` + `text_color` 着色 | S0 用 1 个图标 spike |
| 9 | `Microsoft YaHei UI` / `Cascadia Mono` 的 DirectWrite family 名 | S0 启动即验证，回退 Segoe UI / Consolas |
| 10 | `Theme` 是 `#[non_exhaustive]`，只能 `Theme::default()` 后逐字段赋值 | `ui::theme::init` 内集中处理 |

---

## 11. 对 `09` 的架构约束

1. 垂直切片顺序：壳（`ui` 基座 + `AppShell` + rail / 标题栏 / 状态栏）→ Device 试点 → Startup → APK → Repo（含详情 / 内联 git status）→ 删除 iced 残留。
2. 每个切片只新增对应 `pages/*` 与必要的 `ui/*`；跨页共享逻辑先放 `ui/` 或服务层，不复制。
3. 页面实体常驻：新页面必须实现 `on_activate` / `on_deactivate`，轮询任务在后者停止。
4. 所有阻塞调用必须在 `background_spawn`；UI 线程禁止 `Command::output()`、长 DB 查询、目录遍历。
5. 弹窗 / toast 只通过 `ui::dialog` / `ui::toast`；页面不得自绘遮罩或定位浮层。
6. 新增文案一律进 `strings.rs`；新增颜色先查 `Theme` token，缺的进 `AppTokens`；尺寸先查 `Theme` token，结构尺寸进 `metrics.rs`。
7. 每张工单的验收对照 [spec-parity.md](spec-parity.md)，不按旧 App 页面数验收。

---

## 12. 冻结结论（2026-11-12 用户确认）

1. **页面生命周期**：4 个页面实体常驻，显式 `on_activate` / `on_deactivate`。
2. **路由容器**：自建 `enum Page` 四项，不引入 NavStack。
3. **表格路线**：自绘表头/行 + base `VirtualList`，不引入 component DataTable。

→ 本文件冻结，作为 `09` 拆工单的架构依据。后续变更走新工单，不在本文件就地修改。
