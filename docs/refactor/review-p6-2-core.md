# P6-2：P6-1 桌面核心、托盘/浮窗、自启动、监听与生命周期独立审查

日期：2026-12-26\
审查人：独立审查（reviewer）\
结论：**PASS WITH NOTES（通过，附非阻断发现与验证限制）**
- 未发现 **Blocker**，不阻断 P6-3 前端集成开始。
- 发现 4 项 **Major**（F52 托管库搜索覆盖、搜索/关注项目标身份契约、托盘/原生错误文案 i18n 缺口、仅托管库文件监听不刷新索引）；应在 P6-5 Lead 验收前闭合或由产品负责人明确裁定范围。详见 §3。
- 报告文件：本报告与 `docs/refactor/review-p6-checklist.md`（原 P6-0 清单/占位/离线依赖核查）。

## 1. 范围、基准与保护状态

- 唯一工作树：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支 / HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 审查文件：`src-tauri/Cargo.toml`、`src-tauri/Cargo.lock`、`src-tauri/tauri.conf.json`、`src-tauri/src/commands/mod.rs`、`src-tauri/src/desktop/{mod,startup,summary,tray,watch}.rs`、`src-tauri/src/library/mod.rs`（`root` 可见性）、`src-tauri/src/resources/inventory.rs`（`Project.id`/`Project.name` 可见性）、`src/generated/bindings.ts`。
- 基准工作区保留：未提交/未跟踪既有内容未删除、未还原、未提交、未切换分支；未操作真实注册表/用户数据/回收站/桌面前台进程；未修改 `src/`、`src-tauri/**`、生成绑定、正式设计或 Lead 文档。新增文件仅本报告、清单报告及 `work/p6-2-review-20261226/` 下独立证据。
- `src-tauri/target` 在审查全程保持**不存在**；未在该路径写入或清理。

## 2. 逐项代码审查

### 2.1 IPC 契约与生成绑定

- **绑定哈希**：独立计算 `src/generated/bindings.ts` = `6D39DA0A5F1C99CA2ACCE742A41CE984B7A857232EA1568DD156856C4D3B8C9C`，与 `work/p6-1-arch-20261225/bindings.sha256` 一致。
- **命令清单**：`commands::bindings()` 注册 `get_desktop_state`、`set_collection_paused`、`set_autostart`、`get_overview_summary`、`get_tray_summary`、`global_search`、`refresh_all`、`request_exit`、`open_main_window`，与 `bindings.ts:10-18` 名称、参数顺序、可空/错误包装类型一致。event 注册 `resources-changed`、`scan-progress`、`usage-updated`、`quota-updated`、`desktop-action`、`desktop-state-changed`，与 `bindings.ts:78-83` 一致；payload 字段为 snake_case（`task_id/stage/progress/done/error`、`range_start/range_end`、`instance_id/snapshot_at/status`、`target_route/target_id` 等）与 Rust struct 字段一致。
- **入参校验**：
  - `global_search`：先 `trim`，拒空白、`query.len() > 256` 字节、`limit` 不在 `1..=100`；`None` 默认 20；SQL 使用 `?1/?2` 参数，`INDEX` 为常量，无用户字符串拼接注入（`summary.rs:69-102`、`commands/mod.rs:727-735`）。通过静态检查。
  - `open_main_window`：`route` 仅允许 `overview|skills|plugins|mcp|clients|projects|analytics|sessions|history|settings`（`commands/mod.rs:744-766`），与 `src/app/router.ts` 路由名一致；经白名单后才拼入 `index.html#/{route}`（`tray.rs:30-32`），无 hash/路径注入。
  - `set_collection_paused`/`set_autostart`/`refresh_all`/`global_search` 返回 `Result<_, DesktopError>`，错误未被静默转成成功值；`request_exit` 为无返回值命令，符合绑定 `void`。
- **同源同口径**：`get_overview_summary` 与 `get_tray_summary` 都直接调用 `desktop::overview`（`commands/mod.rs:719-731`），`overview` 使用同一 SQLite 快照事务与 `summary::summary`；不存在托盘另算一套数据。
- **可空与“未知不为 0”**：`OverviewSummary.today: Option<UsageGroup>` 只在今日确有记录时非空（`trend_for(midnight)?.pop()`，`summary.rs:131-153`；`usage::groups` 按有记录日期分组）；`QuotaSummary.state.snapshot: Option<Snapshot>`，`QuotaWindow.used_ratio: Option<f64>`，无快照时 `status="Unavailable"`、`snapshot=null`，不伪造 0。独立测试覆盖 `today` 有值、无快照时 `snapshot.is_none()`、`status=="Unavailable"`。
- **敏感信息**：`DesktopState` 只含路径/状态枚举/时间戳；`OverviewSummary` 只含 quota 来源/窗口比例/时间、usage 聚合与资源计数；`SearchHit` 只含名称/路径/ID。未发现凭据、原始认证配置或对话内容进入新 IPC 返回值。`app_data_dir` 暴露本机应用数据路径，属于本机界面配置信息，未见敏感凭据。

### 2.2 权限、能力与隔离

- `tauri.conf.json:16-38`：
  - `main-events` 仅 open 给 `main`：`core:event:allow-listen`、`allow-unlisten`、`core:window:allow-close`、`allow-destroy`。已足够事件订阅、`onCloseRequested`/确认后销毁主窗；未授予无关的任意窗口/文件系统权限。
  - `popover-events` 仅 open 给 `popover`：event listen/unlisten、`window:allow-close`。popover 没有 `allow-destroy`；Rust 失焦销毁浮窗，前端若需要自毁只能用已授权的 `close`（P6-3 注意）。
  - 未配置危险远程 IPC 域；未发现新增文件系统通配权限。
- **自启动隔离**：`isolated()` 仅在 `cfg!(debug_assertions)` 且 `AGENTDECK_TEST_ROOT` 存在时为真（`mod.rs:116-118`）；`startup::Autostart::system(isolated)` 在隔离模式/非 Windows 下将 backend 设为 `None`（`startup.rs:15-22`），`supported()` 为 false，`set()` 返回 `Unsupported`，不会触碰真实 `HKCU\...\Run`。debug/E2E 隔离时同时设置 `AGENTDECK_TEST_ROOT` 才会启用此保护；P6-3/P6-4 的动态验证必须继续满足该前提。
- **数据目录隔离**：调试构建 `commands::data_dir` 在 `AGENTDECK_TEST_ROOT` 下使用测试目录；`collection.paused` 路径为 `<data_dir>/collection.paused`。审查未运行真实应用，未写入真实数据目录/注册表。

### 2.3 状态持久化、暂停与自启动

- **暂停状态**：不升 SQLite v8，使用数据目录零字节标记 `collection.paused`；启动 `setup` 以 `try_exists()` 恢复，暂停时 `fs::write(path, [])`、恢复时 `remove_file`，并把 IO 错误映射为 `DesktopError::Settings`（`mod.rs:149-175,314-329`）。存在性标记的崩溃语义可接受：写入空文件无撕裂内容风险；未做临时文件+rename 的必要性低；未 fsync 目录，掉电边界未验证。**Minor m1/m2 见 §3.2**（外部删标记后恢复报错；tray 文案更新失败时的错误顺序）。
- **暂停语义**：`watch::run` 在暂停时清空待处理 batch、释放 watcher；`desktop::refresh` 的自动调用在入口及 usage 阶段前检查 `paused`（`mod.rs:259-284`），不强行中断已在执行的 resources/usage 调用；恢复后 `inactive` 触发一次 resources+usage 刷新（`watch.rs:179-185,209-232`）。手工 `refresh_all` 不受 `automatic && paused` 限制，仍可手动刷新；与“暂停阻止后续自动调度、不强拆在途事务”一致。
- **自启动**：`Autostart::system` 用 `current_exe` 生成 `"<exe>" --silent`；`enabled()` 以注册表值与完整命令精确比较；`set()` 写入/删除 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `AgentDeck` 值（`startup.rs:29-80`）。默认不写入注册表，只有 `set_autostart(true)` 才写；`--silent` 时由 `show_main` 决定是否创建主窗（`mod.rs:298-302,322-341`）。真实注册表读写/开机静默重启未验证，见 §4。
- **`--cycle` 与退出**：`ExitRequested { code: None }` 在 `--cycle` 首次阻止退出并延迟 10 s 重新打开主窗；第二次不阻止。非 `--cycle` 且 tray 安装成功（`tray.is_ok()`）时阻止退出，使关窗后进程常驻托盘；托盘失败或非 `--cycle` 无 tray 时正常退出。`RunEvent::Exit` 调 `worker.stop()`（`mod.rs:346-367`）。`request_exit` 和托盘“退出”调用 `app.exit(0)` 触发退出路径。窗口销毁释放 WebView、`--silent` 无窗口启动、`--cycle` 真实重建属于未验证项。
- **当前进程时间戳**：`last_scan_at` 仅在 `resource_event` 中更新、`last_usage_refresh_at` 仅在 `collect` 成功后更新；均不持久化，重开为 null。已作为 P6-1 已知限制标注“时间戳为本次进程”；P6-3 展示时须标为本次运行，见 §3.2 m5。

### 2.4 托盘、窗口与生命周期

- `tray::install` 创建 32x32 内存 RGBA 图标、5 项菜单和事件处理器，返回 pause `MenuItem` 供后续 `set_text` 更新（`tray.rs:115-172`）；菜单项顺序/文案映射有单测。
- 左键 `TrayIconEvent::Click` → `toggle`：若 `popover` 已存在则销毁，否则 `build(popover=true)` 创建 `label="popover"`、380x480、无边框、置顶、跳过任务栏、居中窗口；失焦 `Focused(false)` 时销毁（`tray.rs:25-58,76-82,145-170`）。右键菜单由 `.show_menu_on_left_click(false)` 交由 tray 菜单处理，菜单事件映射 open/refresh/pause/settings/exit；pause 读取当前状态并调用 `pause(app,!paused)`，refresh 异步调用 `refresh(true,true,"tray",false)`，settings 路由为 `settings`，exit 调 `app.exit(0)`。
- `open`：主窗存在时（非隔离）show/unminimize/set_focus；若带 route 发 `DesktopAction { route }` 给已存在主窗；主窗不存在时以 `build` 新建（route 写入初始 URL hash）。`open_main_window` 的白名单防止任意 hash 注入。`--cycle` 和托盘 `open/refresh` 在后台线程/阻塞线程调用窗口创建/刷新，未在 P6-1 做真实 WebView2 交互验证（见 §4）。
- **P6-3 注意**：当前 `popover` 窗口会加载完整 Vue 应用，尚无按 window label 渲染轻量浮窗的分支；`App.vue` 也无 `onCloseRequested`/草稿守卫。Rust 仅提供窗口与生命周期能力，不能视为前端功能已完成。

### 2.5 真实文件监听（`watch.rs`）

- **来源计算**：`sources()` 从 SQLite 读取 agents 的 `root` 与 `root/usage::directory(client)`（Codex/Harness 为 `sessions`，Claude 为 `projects`），读取注册项目根，读取 `library::root(db)`；仅当 library 根存在时加入监听 root，并排序去重（`watch.rs:78-102`）。未新增对未登记目录的全盘扫描；这是只读监听，不写客户端文件。
- **分类与防抖**：`Batch::add` 按路径前缀先判断日志（usage）、再 library、否则 resources；350 ms 空闲超时后 flush；resources/usage 触发 `refresh(app, b.resources, b.usage, source, true)`，仅 library 触发 `ResourcesChanged{source:"library"}`（`watch.rs:104-130,209-232`）。**Major M4**：仅 library 时没有调用 refresh/更新索引，见 §3.1。
- **暂停/恢复**：Configure 在暂停时释放 watcher、清空 sources 与 batch，恢复时重建 watcher 并触发一次完整 resources+usage 刷新；`Signal::Paths` 在暂停时忽略；是否符合“暂停阻止后续自动调度”见 §2.3。
- **日志目录递归覆盖**：watcher 对每个 agent root 使用 `RecursiveMode::Recursive`，日志目录是 root 下的 `sessions`/`projects`，因此递归覆盖日志；`Batch::add` 以 `s.starts_with(root)` 识别。单测只覆盖普通文件写入与简单 logs 分类，没有覆盖真实嵌套日志/多 agent 共享根。
- **错误与释放**：`notify` 错误映射为中文前缀的稳定 IO 类提示；单个 root watch 失败记录到 `activity.error` 并仅保留成功 active roots；`Signal::Error` 记录并 `changed`。`Worker::stop` 发送 Stop 并 join，测试验证停止期间文件改动不再触发控制消息、停止后 `configure` 通道关闭（`watch.rs:238-278`）。未验证 watcher 线程退出时 Windows 回调竞态以外的长时间压力/资源释放；`stop()` 重复调用会因 `take().unwrap()` panic（内部生命周期正常只调用一次）。
- **未覆盖**：目录删除/重命名、路径大小写差异、UNC/长路径、共享根重复注册、`Configure` 期间并发事件、watcher 回调在 shutdown 时到达的实际竞态（仅有注释/静态判断）；这些列为验证限制。

### 2.6 事件契约一致性

- Rust 事件结构与 `bindings.ts` 逐字段一致；`DesktopStateChanged {}` → `{}`；`ScanProgress.error: Option<DesktopError>`、`UsageUpdated.range_*: Option<i64>`、`QuotaUpdated.snapshot_at: Option<i64>` 序列化为可空。
- 发出时机：
  - `resources-changed`：`resource_event`（refresh_skills/rebuild/register_agent 及 automatic/manual refresh 的 resources 分支）与 `library_created`；`source` 分别为 manual/rebuild/registration/filesystem/library/tray?（tray refresh 的 source 传入 `"tray"` 但实际 resources 成功时 `resource_event` 会以 `"tray"` 发出；`library_created` 固定 library）。
  - `scan-progress`：`desktop::refresh` 的 resources 0、usage 0/50、done 100；事件带递增 `task_id`，done 带 `error` 结果。注意 `refresh_skills`/`rebuild_skills`/`register_agent` 不走 `desktop::refresh`，不发出 `scan-progress`；若 P6-3 需要统一进度条需知悉或由 UI 仅对 `refreshAll`/后台刷新订阅。
  - `usage-updated`：`collect` 成功后按新增记录的 source_key 发范围，`inserted == 0` 发 `"all"` + null；失败时不发（错误由调用命令/refresh_error 传播）。
  - `quota-updated`：仅 `refresh_quota` 发出，`snapshot_at` 为快照 fetched 时间或 null，失败时 `status` 为错误枚举 Debug 字符串；`set_quota_authorization` 不发。
  - `desktop-action`：主窗已存在且 `open` 带 route 时发出；新建主窗不发事件而用初始 hash。
  - `desktop-state-changed`：`startup`、`pause`、watcher Configure、watcher Error、refresh 开始/结束错误状态等发出；启动时可能在 WebView 订阅前错过，前端必须主动拉状态。
- **错误/事件不足（Minor）**：`watcher_error` 同时承载 watcher 与 `refresh_error`（`mod.rs:133,287-290`），原始字符串未本地化；library/distribution 自有写命令中只有部分接 `library_created`/event（如 `distribute_resource` 等未发事件，见 `commands/mod.rs` 中 `.inspect(|_| desktop::library_created(...))` 仅出现在 import/create/convert/import_native/github/save_template），P6-3 不得依赖事件已覆盖所有命令结果。

### 2.7 汇总与搜索（`summary.rs`）

**已确认正确点：**
- `INDEX` 对 `local_entries` 的 `kind IN ('Skill','Plugin','Mcp')` 过滤并排除 `resource IN (SELECT id FROM skills)`，避免旧 Skills 快照与新 inventory 重复；`definition` JSON 路径与 `Definition` 枚举一致。`status` 取值 `Normal/Invalid/Missing` 与 `FileStatus` 一致。
- `resource` 去重查询与 `attention` 的 `Missing/Invalid` 条目逻辑可工作；健康问题通过 `library::health(db)` 汇入；`watch_error` 作为 `settings` 路由的关注项追加；`resources.abnormal` 在追加 watch_error 之前赋值为 `attention.len()`（因此不包含系统 watch 错误，但会包含多关注项，见 m6）。
- `quota` 汇总按 `agents LEFT JOIN quota_snapshots`（每实例每账户一行，`account_id` 空串转 null），`quota::get` 的 `authorized`/`snapshot` 可空语义保留；`quota_status` 区分 Expired/Available/Unavailable，未把 `used_ratio=None` 显示为 0。
- `today`/`trend` 使用 SQLite `localtime` 与 usage 的 `utc_offset_minutes` 计算本地日界，`trend` 为最近 7 个自然日（含今日）中实际有记录的桶，`today` 为空时不返回伪零值；测试验证了有记录场景与 `serde_json` 稳定性。
- 上述正确性经 `desktop::summary::search_and_shared_summary` 单测（P6-1 日志通过；本轮独立运行该编译产物包含在 6 个 desktop 测试中通过）。

**需修复/对齐的缺口见 §3.1 M1/M2 与 §3.2 m6-m8。**

### 2.8 测试覆盖与可捕获性评估

P6-1 新增 6 个 `#[test]`（`desktop/mod.rs:300-383`、`startup.rs:84-135`、`summary.rs:186-220`、`tray.rs:174-183`、`watch.rs:238-278`）：

| 测试 | 实际覆盖 | 不能捕获的缺陷/缺口 |
| --- | --- | --- |
| `tray_startup` | 纯函数 `show_main(silent,tray_ready)` 真值表 | 未安装真实 tray、未验证 setup 是否实际走 fallback、tray 安装失败路径/菜单事件 |
| `mock_startup` | 内存 mock 的 read/write/错误/Unsupported、命令字符串含引号与 `--silent` | 真实 winreg 路径/权限/ACL、`Autostart::system(isolated)` 隔离门禁、注册表值类型/删除 NotFound 行为未触达 |
| `menu_mapping` | 5 项菜单 id 顺序与暂停文案切换 | 真实菜单构建/托盘图标/左键浮窗/右键菜单/刷新/退出事件，pause 后 `set_text` 与 action 分发 |
| `pause_resume` | `Activity::pause` 写/删临时 marker 与内存 flag | setup 从 marker 恢复、IO 失败映射、外部删 marker 后恢复失败（m1）、事件/托盘顺序（m2） |
| `search_and_shared_summary` | 大小写 ASCII 搜索、limit、空/超长/越界参数、今日用量/无快照 quota、计数、JSON 稳定 | 未覆盖 `trend` 无今日记录→today=null、Expired/Available/多账户 quota、项目/健康 attention 路由、watch_error、托管库搜索缺失（M1）、Unicode 大小写、256 字节多字节边界、limit=100 边界 |
| `directory_event` | 真实 notify 创建写入、普通 resources 分类、Stop 后通道关闭 | library/usage 分类在 run 中的分支、350 ms 防抖与自动 refresh、暂停时事件抑制、Configure 重建、functor 线程边界；未覆盖 M4 |

因此：测试能证明“基础单测/真实 notify 最小链路”存在，但不足以单独证明 P6 桌面整合行为；尤其 M1–M4 和真实 tray/window/autostart/生命周期只能靠补测/P6-4 原生验证。

## 3. 发现清单

### 3.1 Major（不阻断 P6-3 骨架开始，P6-5 验收前应闭合或由产品负责人裁定）

**M1. `globalSearch` 未覆盖仅存在于托管库的资源，F52 搜索范围不完整**
- 位置：`src-tauri/src/desktop/summary.rs:50-58`（`INDEX` 仅 `skills` + `local_entries`）、`:79-88`（SQL 只查 `entries` + `agents`，项目循环只查 `registered_projects`）。
- 问题：`library_items`（托管 Skills/Plugins/MCP/模板及尚未分发/未投影到客户端 native 入口的托管源）不在查询范围；`skills`/`local_entries` 未命中时 Ctrl+K 搜不到托管资源。独立检查确认 `library_items` 表的 `id/name/kind` 从未被 `summary.rs` 引用。
- 影响：F52“搜索资源、客户端及项目”在托管库路径有功能缺口；P6-3 接入现有 `globalSearch` 无法自行补齐。
- 最小修复：在 `summary.rs` 增加只读 `library_items` 搜索分支并定义可定位目标（如 `target_route:"skills"` 或新增 library route + kind/id 解析约定）；补充单测覆盖仅存在于 library 的项、序列化与 limit 合并。若产品确认“全局搜索不含未分发托管源”，需在范围/验收文档明确记录。

**M2. 搜索/关注项目标 ID 命名空间与路由不唯一，前端无法直接稳定定位**
- 位置：`summary.rs:11-24`（`SearchHit`/`Attention` 只有字符串字段）、`:49-57`（`skills.id=resource`；`local_entries.id=binding`）、`:80-84`（`min(id)` 随表不同）、`:155-168`（所有 `health` 问题 `target_route:"skills"`）。
- 问题：
  - `kind="Skill"` 的搜索命中可能来自旧 `skills` 表、Plugin 提供的 Skills、Project Skills 或 inventory 用户 Skills；`target_route` 一律 `"skills"`，`target_id` 在旧表是资源 ID、在 `local_entries` 是 binding ID，无字段区分。P6-3 需先探测 `getInventoryEntry`/`getResource` 才能决定打开哪个子视图与选择项。
  - 健康关注项（`SourceMissing/BrokenLink/TargetDrift/InvalidReference`）可能属于 Plugin/MCP 托管项或其 distribution，`target_route` 一律 `"skills"`；`target_id` 可能是 `library_items.id` 或 `distributions.id`；条目的异常关注项又是资源/绑定混合。`reason` 为字符串而非稳定枚举/本地化键。
- 影响：总览“点击可定位”和 F52“选择结果可定位”依赖前端猜测；错误点击会把 distribution/item 当 binding 查询导致失败或定位错页。
- 最小修复：为 `Attention`/`SearchHit` 明确目标类型（例如 `target_kind`/`target_type` 或可区分 `target_route`），统一目标 ID 语义（资源 ID vs binding ID vs library item/distribution ID）；提供前端可决定的稳定枚举。短期 P6-3 需实现解析回退并禁止直接把 `target_id` 交给 `get_inventory_entry`；建议后端在 P6-5 前补齐字段。

**M3. 托盘/原生状态文案硬编码中文，F51 语言切换与错误本地化未覆盖托盘**
- 位置：`src-tauri/src/desktop/tray.rs:9-23`（菜单 5 项及暂停/恢复文案硬编码中文）、`:137`（tooltip `"AgentDeck"`）、`src-tauri/src/desktop/mod.rs:318-320`（`"系统托盘初始化失败"`）、`:289`（`"Refresh: {error:?}"`）、`watch.rs:150,164`（中文前缀错误）。
- 问题：语言偏好只存在于前端 `src/app/preferences.ts` 的 `localStorage`，Rust 侧无读取/更新托盘标签的接口；切换到 English 后托盘右键菜单、暂停文案、托盘失败原因、watcher/refresh 错误字符串仍是中文，且无法本地化。
- 影响：F51（简体中文/英文可切换）在桌面托盘这一新增 UI 面不成立；错误提示不符合 §5.2“错误由前端本地化”。P6-3 仅改 Vue 无法修复原生菜单。
- 最小修复：增加由前端在语言变化时调用的只读/更新接口（或启动时传入语言），用稳定 key 生成菜单项/暂停文案并更新 `MenuItem::set_text`；`DesktopState.tray_reason`/`watcher_error` 改为稳定错误码/结构而不是中文自由文本；保留现有中文仅作为前端本地化资源。若 P6-3 暂不做托盘语言，应列为已知缺口而不能宣称 F51 全通过。

**M4. 仅托管库目录变化时只发事件、不刷新索引/扫描状态**
- 位置：`src-tauri/src/desktop/watch.rs:214-232`（`b.library && !b.resources` 仅 `ResourcesChanged{source:"library"}`；只有 `b.resources || b.usage` 才调用 `refresh`）；`mod.rs:191-199`（`library_created` 不更新 `last_scan_at`）。
- 问题：对托管库 root 的外部新增/编辑/删除被监听并分类为 `library`，但既不调用 `refresh` 也不更新库元数据/扫描时间；只有前端收到资源变化通知。`library::health(db)` 可现场反映 source/link 存在性，但 `library_items` 的 identifier/version 等索引状态不会因外部文件变化而刷新。
- 影响：§3.3“外部新增、编辑、删除只更新索引和关联状态”在托管库路径未形成闭环；可能造成总览/托管库列表/搜索/健康状态与磁盘不一致。若产品范围明确托管库外部编辑不在自动刷新范围，应书面将其列为限制并提示用户手动操作；否则需修。
- 最小修复：为 library-only batch 触发有界 refresh（或专门重读托管库元数据/health），并避免应用自身库写入引起循环（可在自有写命令期间抑制/合并）；补测试验证外部库文件变化后索引/时间戳/事件一致。

### 3.2 Minor

| 编号 | 位置 | 发现与建议 |
| --- | --- | --- |
| m1 | `desktop/mod.rs:149-158` | 内存 `paused=true` 时若 `collection.paused` 被外部删除，`pause(false)` 的 `remove_file` 返回 `NotFound`→`DesktopError::Settings`，状态仍为暂停，用户无法通过命令恢复。建议把删标记的 `NotFound` 视为幂等成功（或先核对磁盘状态再报错），并补此边界测试。 |
| m2 | `desktop/mod.rs:162-175` | `pause` 先写状态/发 `changed`/`rewatch`，之后才 `tray.set_text`；若 `set_text` 失败，命令返回 `Window` 错误但暂停已生效且事件已发出，状态与返回不一致。建议先更新 tray 文本或把文本更新失败作为非致命诊断，并明确成功后再发状态。 |
| m3 | `desktop/mod.rs:286-293` | `progress("done", 100, true, result.err())?` 在最终事件发送失败时用 `Event` 错误覆盖原始 `Scan`/`Usage` 错误；`progress("resources"/"usage")` 发送失败也会中断扫描。建议保存原始 result，最终 emit 失败时记录诊断而非覆盖扫描失败原因，且明确事件失败是否应阻止业务。 |
| m4 | `desktop/mod.rs:133,287-290`；`tray.rs:88-105,140-143` | `watcher_error` 同时承载 watcher 与 `refresh_error`，二者并存时只显示 watcher 错误；错误以未本地化字符串输出且丢失 `Failure` 细节（如权限/数据库/无效根仅成 `Scan`）。tray `open/refresh` 失败只 `eprintln!`，用户无可见反馈。建议拆分字段/使用带稳定类别和上下文的安全错误，并将 tray 操作失败反馈到状态/事件。 |
| m5 | `desktop/mod.rs:119-136,201-242` | `last_scan_at`/`last_usage_refresh_at` 是进程内存时间，重启变 null；名称容易被 UI 当作持久化“上次成功时间”。P6-3 须明确显示为“本次运行/本次会话”；若需跨进程时间，应持久化或在文档/契约中固定限制。 |
| m6 | `summary.rs:154-170` | `resources.abnormal = attention.len()` 是关注项数量，不是不同异常资源数：同一库项及其分发可各产生一条，`entries` 异常也可能多项；字段在 `ResourceCounts` 中语义模糊。建议按 distinct resource 计算或重命名并在前端按关注项数展示。 |
| m7 | `summary.rs:80,88` | SQLite `lower()` 仅 ASCII 大小写折叠，项目搜索用 Rust `to_lowercase()` 全 Unicode；非 ASCII 搜索大小写行为不一致。项目仅按 `root` 搜索（当前 `name` 是 root 文件名子串故通常覆盖，但依赖隐含关系）。建议统一折叠策略并直接包含 `name` 条件，补非 ASCII 测试。 |
| m8 | `summary.rs:131-153` | 本地日界用当前 offset 和固定 `86400000` 毫秒计算；在有夏令时切换的时区，`start of day`/7 日边界可能偏 1 小时。建议按 SQLite 本地日期边界或明确仅支持固定偏移；当前中文/固定偏移环境无实际影响。 |
| m9 | `commands/mod.rs:163-199,236-240,368-372,490-495` | 事件/重监听只覆盖部分写入命令：`distribute_resource`、`remove_distribution`、`delete_library_item`、`batch_distribute`、`apply_library_update`、`distribute_mcp_template` 等未显式发 `resources-changed`/`desktop-state-changed`；依赖文件 watcher 时暂停状态下无事件，其他窗口可能陈旧。P6-3 应在命令返回后主动刷新受影响视图，或在后端统一补齐事件契约。 |
| m10 | `desktop/tray.rs:49-58,25-47` | `popover` 在 `isolated()` 下以 `visible(false)`/`focused(false)` 创建，且 `on_window_event` 对所有 `Focused(false)` 立即 `destroy()`；隐藏 E2E 中是否会在创建后立即被销毁未验证；真实失焦销毁也未验证。P6-4 需专门测浮窗创建/打开/关闭/重复打开，必要时在隔离模式跳过焦点销毁。 |
| m11 | `desktop/watch.rs:155-165` | 仅部分 root `watch()` 失败时，`watcher` 仍为 `Some` 且 `current=desired`，后续相同 `Configure` 不会重试失败的 root（只在 watcher 为 None 时重试）。错误已上报，属可接受 fail-fast 还是应重试可明确；建议测试单 root 失败和后续恢复。 |

### 3.3 Blocker

- **无**。未发现数据泄露、越权文件写入、未隔离的真实注册表写入路径或会导致 P6-3 无法接入的阻断性契约错误。

## 4. 独立验证记录与未验证限制

### 4.1 本轮独立执行的命令/检查

| 命令/检查 | 结果 |
| --- | --- |
| 工作树/分支/HEAD 核对 | `cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`；保留既有未提交/未跟踪改动 |
| `Test-Path src-tauri/target` | `False`（不存在）；审查结束仍不存在 |
| `Get-FileHash src/generated/bindings.ts -Algorithm SHA256` | `6D39DA0A5F1C99CA2ACCE742A41CE984B7A857232EA1568DD156856C4D3B8C9C`（与 P6-1 记录一致） |
| 比较 `Cargo.lock` 与 `work/p6-1-arch-20261225/original.lock` | 仅 `agentdeck-p0` 依赖表新增 `"winreg"`；无包版本/新增 crate 变化；`winreg 0.56.0`/`tray-icon 0.27.0`/`muda 0.22.3`/`tauri 2.13.0` 已在原锁文件 |
| `cargo metadata --offline --locked --format-version 1 --no-deps`（MSVC 用户工具链环境，`CARGO_TARGET_DIR=work/p6-2-review-20261226/target`） | exit 0；输出 `work/p6-2-review-20261226/metadata.json`，未联网 |
| `cargo fmt --check`（同一隔离 env） | exit 0；未改源码 |
| 复用已编译 P6-1 测试二进制运行 `desktop:: --test-threads=1`（`TMP/TEMP=work/p6-2-review-20261226/tmp`） | exit 0；**6 passed; 0 failed**（`desktop::directory_event/pause_resume/startup::mock_startup/summary::search_and_shared_summary/tray::menu_mapping/tray_startup`） |
| 审阅 P6-1 验证日志（不是本轮重跑） | `work/p6-1-arch-20261225/test.log:490`：101 passed/0 failed；`results.txt`：fmt 0、test 0、clippy `-D warnings` 0、run export 0、build 0；`build.log/clippy.log` 有 MSVC PDB 缺失 `LNK4099` 警告（非失败，clippy `linker_messages` 例外）。本轮未重新编译全量 target |
| 报告/证据写入 | 仅 `docs/refactor/review-p6-checklist.md`、`docs/refactor/review-p6-2-core.md` 及 `work/p6-2-review-20261226/`；未写 `src-tauri/target`/业务源码/Lead 文档 |

### 4.2 未验证（明确不声称通过）

- 真实 Windows 系统托盘图标创建、左键点击浮窗、右键菜单各动作、失焦销毁、重复打开/关闭。
- 交互式 WebView2 窗口生命周期：关闭主窗释放 WebView2 进程、通过托盘重开恢复路由/筛选/选择、`--cycle` 首次关窗释放后重建、`--silent` 无主窗启动与托盘失败回退、`request_exit`/托盘退出停止后台任务。
- 真实 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 读写、重启后 `--silent` 进入托盘、注册表值异常/无权限路径；本轮未触碰真实注册表。
- 前端 P6-3 尚未实现的功能：总览真实数据、Agent 管理、设置各分区、浮窗视图、Ctrl+K、关闭草稿保护、事件驱动刷新、公开 UI E2E。
- 真实 Release / 非 Windows / 安装版与免安装包 / 真实 GitHub Actions / P6 性能指标（托盘唤起、搜索延迟、文件变化到 UI 延迟）；P7 项目（F37/F38/F53、签名验证、更新/数据包、旧工程清理）不在本轮。
- 完整 101 Rust 测试/Clippy/绑定导出/build 的 fresh 重跑：因不重做 4.4 GiB 全量构建，仅审阅 P6-1 日志并独立执行轻量检查+6 个 desktop 单测；该限制影响“新构建可复现性”的独立证明，不影响本轮静态审查结论。

### 4.3 P6-3 开工必须遵守的契约摘要

- 事件负载以 `src/generated/bindings.ts:78-83` 为准（`snake_case`）；`desktop-state-changed` 无 payload，收到后必须重新拉取 `getDesktopState` 与 summary；启动事件可能错过，mount 时主动拉取。
- `get_tray_summary` 与 `get_overview_summary` 同源，但浮窗必须通过 window label=`popover` 识别渲染；不要在主/浮窗各自计算用量。
- `SearchHit`/`Attention` 的 ID 语义不统一（M1/M2）；实现定位时先解析真实目标并处理找不到/已删除的失败状态，不得伪造成功或把 `target_id` 盲目当 binding ID。
- Tray/native 文案当前固定中文（M3）；P6-3 语言切换只影响 Vue，不能声称托盘已本地化；需与 architecture 协调补接口。
- 关闭保护使用 `onCloseRequested`；取消不得 `destroy`；确认后 `destroy` 主窗并依赖托盘常驻；浮窗 `close` 权限可用而 `destroy` 未授权。
- 不得把 `overviewDemo`、`ui.t.pending`、`demoOnly`/`demo` 页脚留在正式桌面流程；不得用模拟数据作为 P6 集成证据。
