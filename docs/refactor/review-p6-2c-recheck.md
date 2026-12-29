# P6-2c：P6-2b 修复增量复核报告

日期：2026-12-26\
审查人：独立审查（reviewer）\
基准工作树：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`（分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`）\
复核对象：P6-2b（architecture 报告 `e24dgjmz5mmdavdnhtwz697k`）\
结论：**PASS WITH NOTES（通过，可放行 P6-3）**
- **M1、M2、M3、M4 已闭合**；**m1、m2、m3、m4、m6、m7 已闭合**；**m9 部分闭合**（仍有少量非阻断事件缺口，见 §3）。
- 未发现新的 Blocker / Major 回归；无实现代码被本轮审查修改。
- `src-tauri/target` 全程不存在；仅写入本报告及 `work/p6-2c-review-20261226/` 下独立检查输出。

## 1. 独立验证与证据

| 检查 | 结果 |
| --- | --- |
| 工作树/分支/HEAD 核对 | 符合任务卡；既有未提交/未跟踪改动未清理、未提交/切换 |
| `src-tauri/target` | `Test-Path` = **False**；复核结束仍不存在 |
| `src/generated/bindings.ts` SHA-256 | 独立 `Get-FileHash` = **`CCC96255DC3A0BF51879CE02A2F553CD2E12ED5F452876FAFD8788A80113C12D`**；与 `work/p6-2b-arch-20261226/bindings.sha256` 一致 |
| P6-2b `results.txt` / 日志审阅 | 103 passed / 0 failed（`work/p6-2b-arch-20261226/test.log:495`）；fmt、clippy `-D warnings`、export、build 均为 0；build/clippy 仅有 MSVC PDB 缺失的 `LNK4099` 链接警告（非失败） |
| 独立 `cargo fmt --check`（隔离环境） | exit 0；日志 `work/p6-2c-review-20261226/fmt.log` |
| 独立 `cargo metadata --offline --locked --format-version 1 --no-deps` | exit 0；无联网；输出 `work/p6-2c-review-20261226/metadata.json` |
| 复用 P6-2b 已编译测试二进制运行 `desktop:: --test-threads=1`（`TMP/TEMP` 指向 `work/p6-2c-review-20261226/tmp`，未写 `src-tauri/target`） | **exit 0；8 passed / 0 failed**：`directory_event`、`pause_resume`、`startup::mock_startup`、`summary::managed_search_and_targets`、`summary::search_and_shared_summary`、`tray::menu_mapping`、`tray_startup`、`watch::library_only_refresh`（日志 `desktop-tests-rerun.log`） |
| 全量 103 测试 / clippy / build | **审阅 P6-2b 日志**，本轮未重新全量编译 4.5 GiB target；不把日志当作本轮 fresh build 结果 |
| 本轮独立写入 | `docs/refactor/review-p6-2c-recheck.md`、`work/p6-2c-review-20261226/`（检查日志、metadata、tmp、空 target）；未改 `src/`、`src-tauri/`、`bindings.ts`、`design.md` 或 Lead 文档 |

## 2. 逐项闭合核查

### M1 — `globalSearch` 覆盖 `library_items`（已闭合）

- `src-tauri/src/desktop/summary.rs:106-112` 将 `library_items` 并入统一 UNION 查询（`SELECT id,kind,name,relative_path,id,0,2 FROM library_items`），与 `entries`（`skills` + `local_entries`）及 `agents` 共用校验/排序/limit 路径。
- 参数校验保持：trim 后非空、原始查询 `query.len() <= 256` **字节**、limit 默认 20 且 1–100（`summary.rs:97-99`）；MCP 模板同样存放在 `library_items(kind='Mcp')`，随之可搜。
- `search` 的结果排序与最终 `truncate(limit)` 一致，项目命中追加后按 `(title,id)` 统一排序；`limit` 语义覆盖最终返回集合。
- 测试 `managed_search_and_targets`（`summary.rs:316-362`）：
  - 插入 Plugin/Mcp/Skill 三个 `library_items` 与 Client `Ä-0`，查询 `ä-`（Unicode 大小写折叠）能命中 library 项；若移除 library 分支或退回旧 SQLite `lower()`，测试会失败。
  - 验证 limit=2 与 limit=100、128 个 `ä`（256 字节）通过、129 个（258 字节）拒绝。
  - 验证 `SearchHit` 序列化 JSON（`target_kind:"LibraryItem"`、`target_route:"plugins"`、`target_id` 为 library id）与四条命中 route 顺序。
- 协同修补：SQL 不再使用 SQLite 仅 ASCII 的 `lower()`，改为 Rust `to_lowercase()` 比较，M7 已同时覆盖。
- 残余测试说明：未单独用 `relative_path` 关键字搜索 library 项，未对真实 `mcp_template::save` 生成的模板行做端到端查询（均为同表同列语义）；不影响静态闭合结论。

### M2 — `target_kind` / `AttentionReason` / 稳定路由 / abnormal 去重（已闭合）

- `TargetKind`（`summary.rs:10-18`）与 `AttentionReason`（`summary.rs:20-30`）均为稳定 Serde/Specta 枚举；`SearchHit.target_kind`（`:32-40`）和 `Attention.{reason,target_kind}`（`:42-47`）已加入绑定。
  - `TargetKind`: `SkillResource | EntryBinding | Client | Project | LibraryItem | Distribution | System`。
  - `AttentionReason`: `Missing | Invalid | SourceMissing | BrokenLink | TargetDrift | InvalidReference | WatcherError | RefreshError`，无自由中文文本。
- `INDEX` entries 带 `binding` 标记（`skills` 0 / `local_entries` 1，`summary.rs:73-80`）；搜索映射（`:120-140`）：
  - `local_entries` → `EntryBinding` 且 `target_id=binding id`；`skills` → `SkillResource` 且 `target_id=skill/resource id`；Client → `Client` 且 `id`；Project → `Project` 且 project id；library → `LibraryItem` 且 library id。
- 关注项映射（`:213-266`）：
  - 条目异常按 resource 聚合，`reason` 稳定为 `Missing`/`Invalid`，`target_kind` 为 `SkillResource` 或 `EntryBinding`；
  - 库项健康问题用 `library::health_by_target` 的 items 区分 `LibraryItem`，用 links 查 `distributions JOIN library_items` 得到所属库项 kind/route，但 `target_kind=Distribution` 且 `target_id=distribution id`；
  - `target_route` 对 Skill/Plugin/Mcp 分别为 `skills`/`plugins`/`mcp`，Client `clients`，Project `projects`，System `settings`；均在 `open_main_window` 白名单内；
  - System 错误（watcher/refresh）单独追加，不混入条目/库健康。
- `resources.abnormal` 改为 `HashSet<(TargetKind, resource/item id)>` 去重后计数（`:214-254`）；distribution 问题归并到所属 `LibraryItem`，不重复计资源；System 错误不计入 abnormal。测试验证 `abnormal == 3`、`attention.len() == 6`（含 3 库项 + 1 分发 + 2 系统错误），并断言 `Distribution`/`LibraryItem` 的 kind、route、id。
- **P6-3 路由注意（非缺陷）**：`LibraryItem`/`Distribution` 的 `target_route` 指向所属资源的页面（Plugin→`plugins`、MCP→`mcp`、Skill→`skills`），但当前 Library 标签页实际位于 Skills 页面内；前端须结合 `target_kind` 打开 Library 视图并解析 ID，不能仅凭 `target_route` 当作普通 Inventory binding 选择。

### M3 — `setTrayLanguage`、托盘 i18n、错误类型化（已闭合）

- `tray.rs:10-57`：`Language::{Zh,En}`、默认 `Zh`、`parse("zh"|"en")` 其余返回 `DesktopError::InvalidLanguage`；5 个菜单 id 固定为 `open/refresh/pause/settings/exit`，中英文文案与暂停/恢复态对应。单元测试覆盖两种语言、暂停/恢复文案与非法语言（`tray.rs:199-220`）。
- `tray::install` 返回 `Vec<MenuItem>`，`relabel(items, language, paused)` 更新全部菜单项；`Desktop.tray` 保存 `Result<Items, DesktopError>`（`desktop/mod.rs:107-112,373-387`）。
- `commands::set_tray_language` 已注册并出现在 `bindings.ts:16`（`setTrayLanguage(language: string): Promise<Result<null, DesktopError>>`）。
- `DesktopState.tray_reason`、`watcher_error`、`refresh_error` 均改为 `DesktopError | null`（`mod.rs:76-113,133-144`；`bindings.ts:264-285`）；`DesktopError` 新增 `InvalidLanguage/TraySetup/TrayMenu/WatchPathMissing/WatchIo/WatchNotify` 并与绑定枚举一致（`bindings.ts:252`）。
- `pause()` 在状态变更后按当前记忆语言重刷全部菜单；`relabel` 失败仅 stderr 记录，不再让已生效的暂停返回失败（`mod.rs:173-188`，m2 一并闭合）；`set_language` 失败返回 `TrayMenu` 并保持原语言，成功才更新 `Activity.language`（`:190-200`）。
- **P6-3 注意**：默认仍为 `zh`；语言偏好在前端 `localStorage`，前端必须在首次挂载及语言切换时调用 `setTrayLanguage`（并处理托盘未就绪时的 `TraySetup/TrayMenu` 错误）；否则界面切到 English 后托盘仍显示中文。

### M4 — 仅托管库变化的有界只读复核（已闭合，按本轮约定口径）

- `watch::Batch::source()` 对 library-only 返回 `"library"`（`watch.rs:119-125`）；`run` 在防抖 flush 时对非暂停批次调用 `refresh`（`:217-224`）。
- `desktop::refresh` 的 `source == "library"` 分支（`mod.rs:319-331`）：
  - 发 `ScanProgress` `stage:"library", progress:0`；
  - 以 `SQLITE_OPEN_READ_ONLY` 打开 `skills.db`；
  - `review_library`（`:270-286`）在只读事务中只调用 `library::health`（不写盘），检查 paused 后更新 `last_scan_at=now()` 并返回 `ResourcesChanged{source:"library"}` 事件；事件发送失败只记录日志。
  - 成功后自动刷新分支写 `refresh_error=None` 并 `changed(app)` 发 `desktop-state-changed`。
- 无循环：`review_library` 无写操作（测试以 `PRAGMA query_only=ON` 强制验证）；`library_created` 仅 `rewatch` + 发 `library` 事件，不触发 refresh；应用自身写库后 watcher 的 library 事件只会再进入只读 health 复核。
- 测试 `watch::library_only_refresh`（`watch.rs:269-296`）验证 library-only 分类、只读执行成功、`scan` 更新、事件 source、缺表时返回 `DesktopError::Library`。
- **范围说明**：该复核是 `library::health` 只读校验，不会重写 `library_items` 的 `version/identity` 等元数据；若外部直接改写托管库文件内容且要求自动重算库项版本，这属于后续扩展，不在本次“有界只读复核”口径内。成功路径的 `refresh` 端到端事件/无循环仅静态核对 + 单测覆盖，未做真实 watcher 集成测试。

### m1、m2、m3、m4、m6、m7、m9 状态

| 编号 | 状态 | 证据与结论 |
| --- | --- | --- |
| m1 | **已闭合** | `Activity::pause` 恢复时忽略 `remove_file` 的 `NotFound`（`mod.rs:158-170`）；`pause_resume` 测试新增“外部删除 marker 后恢复成功且 `paused=false`”（`:426-438`）。 |
| m2 | **已闭合** | `pause` 先完成状态/菜单更新再 `rewatch/changed`；`relabel` 失败仅日志，不再出现“状态已变但命令报 Window 错误”（`mod.rs:173-188`）。 |
| m3 | **已闭合** | `progress` 闭包改为记录发送错误、不返回 `Result`；`refresh` 最终以 `progress("done", ...); result` 保留原始 `Scan/Usage/Event` 结果（`mod.rs:305-350`）。 |
| m4 | **已闭合（字段/状态拆分）** | `DesktopState` 分离 `watcher_error` 与 `refresh_error`（均 `DesktopError | null`），`overview` 传入二元组，`summary` 分别生成 `WatcherError`/`RefreshError` System 关注项（`mod.rs:133-144,206-215`；`summary.rs:255-266`）；不再向前端传中文自由错误文本。注：托盘 `open/refresh` 的后台 `spawn_blocking` 失败仍只 stderr，`refresh` 自身失败会进入 `refresh_error`，`open` 失败无状态字段（残余 Minor，见 §3）。 |
| m6 | **已闭合** | `resources.abnormal` 按 `(TargetKind, resource/item)` 去重，distribution 归并到所属库项，System 错误不计入；测试覆盖 3 个库项 + 分发 + 2 系统错误（`summary.rs:213-266,341-354`）。 |
| m7 | **已闭合** | 搜索统一用 Rust `to_lowercase()`（entries/agents/library_items/项目 root 与 name）；项目匹配显式判断 `root` 或 `name`（`summary.rs:102-103,145-146`）；`ä` 命中 `Ä-` 的测试覆盖 Unicode 折叠。 |
| m9 | **部分闭合** | 已为 `register_library_root`、`import_resource`、`create_library_skill`、`distribute_resource`、`remove_distribution`、`delete_library_item`、`convert_native_to_managed`、`repair_distribution`、`import_native_resource`、`batch_import_native`、`batch_distribute`、`import_github_candidate`、`apply_library_update`、`save_mcp_template`、`distribute_mcp_template` 补上 `library_created`（`commands/mod.rs:368-620`）。**仍漏**：`trash_native_resource`（`:437-443`）与 `batch_set_binding_enabled`（`:477-483`）没有 `library_created`/`resource_event`；`register_project`（`:236-242`）只有 `rewatch` 无事件。详见 §3。 |

## 3. 新发现/残余（均非阻断 P6-3）

### Minor / Note

1. **m9 残余写命令事件缺口（Minor）**
   - `commands/mod.rs:437-443` `trash_native_resource` 调用 `library::mutate` 后无 `library_created` 或 `resource_event`；客户端文件被移入回收站/资源消失时，若 watcher 暂停或该路径未被 watcher 命中，其他视图不会收到事件。
   - `commands/mod.rs:477-483` `batch_set_binding_enabled` 执行批量启停后无事件；同样依赖 watcher 补事件。
   - `commands/mod.rs:236-242` `register_project` 仅 `rewatch` 不发项目/资源事件（项目列表变化不会通知其他窗口）。
   - 最小修复：在成功分支调用 `desktop::library_created(&app)` 或 `desktop::resource_event(&app, "..." )`；`register_project` 发相应资源事件。P6-3 调用这些命令后应主动刷新相关视图，不要假设其他视图自动同步。

2. **混合 library+resources 批次会跳过 library 复核（Note/Minor）**\
   `watch.rs:119-125` 只要 `resources=true` 就返回 `"filesystem"`；`desktop/mod.rs:320` 仅在 `source=="library"` 时执行只读库复核。若同一 350 ms 批次同时包含托管库与 agent 文件变化，库健康不会在该批刷新；`resources::refresh` 与 `resource_event` 仍执行。若需覆盖该并发边界，可让 `refresh` 单独携带 `library` 标记，或在 flush 时先按需执行 `review_library`；不阻断当前 P6-3。

3. **路由/前端契约注意（Note）**\
   `LibraryItem`/`Distribution` 的 `target_route` 为所属库项 kind 的页面（plugins/mcp/skills），而当前 Library 标签页在 Skills 页面内。P6-3 必须按 `target_kind` 进入 Library 视图并按 ID 解析，不能把 `target_route` 直接当作 Library 页面定位。所有值均在 `open_main_window` 白名单内。

4. **`review_library` 只读复核不更新库项版本元数据（范围说明）**\
   本次只验证 `library::health`（source/link/ref 状态）并更新 `last_scan_at` 发事件；不重写 `library_items.version/identity`。若产品要求外部修改托管库正文后自动刷新库项版本摘要，需要另行扩展（会涉及写盘与一致性策略），当前实现符合本轮“有界只读复核、不写盘”约定。

5. **`setTrayLanguage` 调用责任与默认值（Note）**\
   后端默认 `zh`，不持久化语言；P6-3 必须在首挂载和语言切换时调用 `setTrayLanguage("zh"|"en")`，并处理 `TraySetup/TrayMenu/InvalidLanguage` 错误；否则前端切英文而托盘保持中文。

6. **`search` 性能未测（Note）**\
   新实现先读取全部 entries/agents/library_items 后在 Rust 做 Unicode 折叠与过滤，再对项目循环；功能正确，但大索引下未做 ≤100 ms 性能测量，留待 P6-4/P7 性能复测。

7. **前轮未要求修复项保持原披露，不属于 P6-2b 回归**
   - m5：`last_scan_at`/`last_usage_refresh_at` 仍为进程内时间、重启 null；P6-3 继续标注“本次运行”。
   - m8：日界仍按当前 offset + 固定 `86400000`；夏令时地区边界未改。
   - m10：popover `isolated`/失焦销毁风险仍待 P6-4 原生验证。
   - m11：部分 root `watch` 失败后的同配置重试策略未改。
   - 真实托盘点击、真实注册表写入/重启 `--silent`、WebView2 释放/重建、`--cycle`、Release/非 Windows、前端事件 E2E、P6 性能仍未验证。

## 4. 放行 P6-3 的最终冻结契约（供 `developer` 对齐）

- **新增命令**：`setTrayLanguage(language: string): Result<null, DesktopError>`；`language` 仅 `"zh"` / `"en"`。新增 `DesktopError` 变体：`InvalidLanguage`、`TraySetup`、`TrayMenu`、`WatchPathMissing`、`WatchIo`、`WatchNotify`。
- **`DesktopState` 字段**：新增 `refresh_error: DesktopError | null`；`tray_reason`、`watcher_error` 均为 `DesktopError | null`（不再是任意字符串）；其余命令/字段保持前版。收到 `desktop-state-changed` 后重新 `getDesktopState()`。
- **搜索**：`globalSearch(query, limit)` 校验非空且 UTF-8 字节长度 ≤256，`limit` 1–100（null 默认 20）；结果覆盖旧 `skills`、`local_entries`、`agents`、`registered_projects`、`library_items`（含 Mcp 模板库项）；Unicode 大小写匹配。
- **`SearchHit`**：`{ id, kind, title, subtitle, target_kind, target_route, target_id }`；`target_kind ∈ {SkillResource, EntryBinding, Client, Project, LibraryItem, Distribution, System}`；`target_route` 均在 `openMainWindow` 白名单（`overview/skills/plugins/mcp/clients/projects/analytics/sessions/history/settings`）。前端按 `target_kind` 解析：`SkillResource`→Skills 旧快照资源 ID；`EntryBinding`→Inventory binding ID；`LibraryItem`/`Distribution`→Library 视图并按 ID 查 `listLibrary`/`checkHealth`；`Client`→clients 页；`Project`→projects 页。
- **`Attention`**：`{ reason: AttentionReason, target_kind, target_route, target_id: string|null }`；`AttentionReason ∈ {Missing, Invalid, SourceMissing, BrokenLink, TargetDrift, InvalidReference, WatcherError, RefreshError}`；`WatcherError`/`RefreshError` 为 `System` + `settings` + null id；`resources.abnormal` 是去重后的异常库项/资源数，不含系统错误。
- **事件负载不变**：`resources-changed{source}`、`scan-progress{task_id,stage,progress,done,error}`、`usage-updated{source,range_start,range_end}`、`quota-updated{instance_id,snapshot_at,status}`、`desktop-action{route}`、`desktop-state-changed{}`；`ScanProgress` 新增 `stage:"library"` 的进度事件，`error` 仍为 `DesktopError|null`。
- **托盘/能力边界**：`popover` 窗口能力仅 `event listen/unlisten + window close`（无 destroy）；main 窗口具备 `event listen/unlisten + window close/destroy`，支持 `onCloseRequested`/草稿确认后销毁主窗；调用 `setTrayLanguage` 处理托盘失败返回的错误；真实托盘/注册表/原生窗口生命周期仍由 P6-4 验证，不能以 P6-2c 静态/单测替代。

## 5. 验证限制

- 独立验证限于 `bindings.ts` 哈希、隔离 `cargo fmt --check`、`cargo metadata --offline --locked`、复用 P6-2b 测试二进制的 8 个 `desktop::*` 单测；未 fresh 构建/重跑 103 全套、clippy、export、Release build。
- 未执行任何真实桌面前台/键盘、真实注册表、真实用户数据或 WebView2 交互；P6-3 前端/原生 P6-4 E2E 仍待执行。
- 本轮结论仅针对 P6-2b 对 P6-2 审查发现的增量修复，不放宽此前 P6 阶段整体未验证限制，也不替代 P6-3/P6-4/P7 验收。
