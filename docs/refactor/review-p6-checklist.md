# P6 桌面整合验收清单、前端占位排查与离线依赖核查（合并原 P6-0）

日期：2026-12-26\
任务：P6-2（原 P6-0 清单核查与占位排查并入）\
工作树：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`\
分支 / HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`\
依据：`docs/refactor/design.md`（§2、§3.1、§5.2、§7、§8.2、§9 D1/D35/D37/D39/D41）、`docs/refactor/handoff-current.md`、`work/p6-1-arch-20261225/results.txt`\
范围：只读核查，未修改实现、正式设计或 Lead 文档；`src-tauri/target` 保持不存在。本文件仅为清单与 P6-3/P6-4 前准备，不替代 `review-p6-2-core.md` 的独立代码审查结论。

## 1. P6 验收项映射（design.md）

状态口径：**静态已具备** = 代码已存在并经静态审阅；**部分** = 仅后端或仅前端，或存在已记录缺口；**未开始** = 仍等待 P6-3/P6-4/P7；**未验证** = 无对应原生/真实环境证据。

| 编号 / 验收行为 | 方案依据 | 归属 | 当前状态与证据 |
| --- | --- | --- | --- |
| F32 托盘用量与额度摘要与主窗口同源同口径 | §2 F32 | P6-1 后端 / P6-3 前端 / P6-4 原生验证 | **后端静态已具备**：`getTraySummary` 与 `getOverviewSummary` 共用 `desktop::overview`→`summary::summary`（`src-tauri/src/commands/mod.rs:719-731`、`src-tauri/src/desktop/mod.rs:181-189`）。`today: Option<UsageGroup>`、`quotas[].state.snapshot: Option<Snapshot>` 可空，未知额度不伪造为 0；近七日 `trend` 仅含有记录日期。浮窗 UI 与真实原生验证未开始/未验证。 |
| F49 托盘左键打开用量额度浮窗，右键打开系统菜单 | §2 F49、§3.1 | P6-1 后端 / P6-3 前端 / P6-4 原生验证 | **后端静态已具备，未动态验证**：`tray.rs` 创建 5 项菜单（打开/刷新/暂停采集/设置/退出）、左键双击开合 `popover`、右键菜单默认行为由 `show_menu_on_left_click(false)` 承担（`tray.rs:9-24,115-172`）。`popover` 窗口已创建但前端尚未识别该标签渲染轻量视图；真实托盘点击/焦点销毁未验证。 |
| F50 开机自启动默认关闭，开启后静默进入托盘 | §2 F50、§3.1 | P6-1 后端 / P6-3 设置 UI / P6-4 原生验证 / P7 安装 | **后端静态已具备，未动态验证**：`startup.rs` 以 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `AgentDeck` 值精确匹配 `"<exe>" --silent`（`startup.rs:15-51,56-80`）；隔离模式（debug 且 `AGENTDECK_TEST_ROOT`）及非 Windows 不创建真实后端，`set` 返回 `Unsupported`；`--silent` 且托盘可用时不创建主窗，托盘失败回退主窗（`mod.rs:298-302,317-341`）。默认不会写入注册表。真实注册表写入、重启静默启动、安装版行为未验证；设置页开关未实现。 |
| F52 Ctrl+K 搜索资源、客户端及项目，选择结果可定位 | §2 F52、§3.1 | P6-1 后端 / P6-3 前端 / P6-4 原生验证 | **后端部分实现，前端未开始**：`global_search(query, limit)` 校验非空 ≤256 字节、limit 默认 20 且 1–100，参数化查询 `skills`、`local_entries`、`agents`、`registered_projects`（`commands/mod.rs:727-735`、`summary.rs:69-102`）。已发现缺口：未搜索 `library_items`（未分发/未投影到 native 入口的托管源会漏）、命中目标 ID 对 Skills 多子视图不唯一、`SearchHit` 无来源/子视图字段；详见 `review-p6-2-core.md` Major M1/M2。全局 `Ctrl+K`、结果定位、事件与原生 E2E 未开始。 |
| §3.1 总览显示真实额度及时间、今日 Token、主要趋势图与资源摘要；异常才显示关注项，点击可定位 | §3.1 第 2 条、§2 F29/F33 | P6-1 后端 / P6-3 前端 / P6-4 验证 | **后端部分具备，前端仍为演示占位**：`get_overview_summary` 已输出 `quotas`（含 `state`/`status`）、`today`、`trend`、`resources`、`attention`。`Overview.vue:4,9-24` 仍直接使用 `overviewDemo`，未展示额度更新时间/状态空值、资源计数、关注项定位。首页无真实数据验证。 |
| §3.1 设置涵盖通用、外观、资源目录与偏好、后台采集及额度授权、清理与重建、数据包、版本与更新 | §3.1 第 4 条、§3.1 第 5 条 | P6-3 前端（部分 P6-1 新命令）/ P7 延后项 | **未实现**：`Settings.vue:20-27` 仅有主题、语言两组单选。P6-1 已提供 `getDesktopState`/`setCollectionPaused`/`setAutostart`；清理/重建、额度授权已有既有 UI/命令可整合；数据包、版本与更新在 P7 才能启用，须在设置页如实标明未启用而非伪造成功。 |
| §3.1 Agent 管理（客户端、项目管理） | §3.1 第 2 条、§2 F15/F16/F19 | P6-3 前端 | **未实现**：`Agents.vue:1-10` 对 `clients`/`projects` 均只显示 `ui.t.pending`。后端已有 `list_agents`、`register_agent`、`list_projects`、`register_project` 等（命令绑定已生成），尚未接前端。 |
| §3.1 托盘右键菜单提供打开、刷新、暂停采集、设置、退出 | §3.1 第 5 条、F49 | P6-1 后端 / P6-3 文案与状态 / P6-4 验证 | **后端静态已具备**：`action` 映射 open/refresh/pause/settings/exit（`tray.rs:83-114`）；pause 后重设菜单文案。菜单与错误提示目前硬编码中文，语言切换缺口见 Major M3；真实点击/刷新/退出未验证。 |
| §3.1 最小化保留窗口；关闭前处理未保存内容，取消关闭不丢草稿；正常关闭释放主窗口，仅 Rust 任务和托盘常驻 | §3.1 第 5 条、D35 | P6-1 生命周期 / P6-3 草稿与窗口事件 / P6-4 E2E | **后端静态部分具备，前端未实现**：`RunEvent::ExitRequested` 在托盘可用且非 `--cycle` 时 `prevent_exit`，主窗口关闭后释放 WebView 并常驻托盘；`tauri.conf.json:18-36` 给 main 开放 `event:listen/unlisten`、`window:allow-close/destroy`，足以支持前端 `onCloseRequested` 阻止/确认后 `destroy`。但 `App.vue` 及 `Skills.vue`/`McpEditor.vue`/`Library.vue` 尚未注册关闭保护或汇总未保存草稿；`--cycle` 及真实关窗释放未做动态验证。 |
| §3.1 重新打开恢复页面、筛选和有效选择 | §3.1 第 5 条 | P6-3 前端 / P6-4 验证 | **部分具备**：`router.ts:17,27-29` 持久化 `ui.page`；`Skills.vue:37,240` 持久化 `codex.selected`；`SplitView.vue` 持久化列表宽度。但 `Inventory.vue` 的视图/关键词/来源/作用域/项目/选中、`Usage.vue` 时间/维度/筛选、`History.vue` 目标/状态，以及各页关闭后的有效选择尚未持久化/校验；跨窗口重开恢复仅做过 P1 旧页面，P6 新页面未验证。 |
| §3.1 主动退出停止后台任务；窗口重建主动读取当前状态 | §3.1、§5.2 | P6-1 后端 / P6-3 前端 | **后端部分具备**：`Exit` 时停 watcher 线程（`mod.rs:365`）；`desktop-state-changed`/`resources-changed`/`usage-updated`/`quota-updated`/`scan-progress` 已定义。前端仅监听 `resourcesChanged` 计数（`App.vue:31`），其余事件未订阅；窗口重建主动拉取尚未实现。 |
| §3.1 后台发现、扫描逐步显示进度与结果 | §3.1 第 1 条 | P6-1 后端 / P6-3 前端 | **后端事件已具备**：`scan-progress` 在 `desktop::refresh` 发出 resources/usage/done 阶段。前端无订阅/进度 UI。 |
| F1/F3/F14–F22/F28–F33/F39/F46 等 P2–P5 能力在桌面整合中保持可用 | §8.2 P6 通过条件、D39/D41 | P6-3 回归 / P7 全量 | 本轮不重跑 P0–P5；P6-3 改造 `App.vue`/路由/页面时须保留既有 Skills/Plugins/MCP/Usage/History 真实功能与测试，不把演示数据重新混入正式流程。 |
| 正式流程零占位数据 | §3.1、§8.2 P6 | P6-3 + P6-4 | **未满足（P6-3 待办）**：占位位置见 §2；当前 `App.vue` 页脚在非 plugins/mcp/skills 路由仍显示 `ui.t.demo`，Overview/Agents/Settings 仍是演示或未接入状态。 |
| P6 性能与常驻开销（托盘唤起 ≤1 s、已索引搜索 ≤100 ms、本地变化至界面 ≤2 s 等） | §7、Q1–Q3 | P6-4 测量 / P7 同条件复测 | **未测/未验证**：`p6-1` 只做单元/构建验证，没有托盘唤起、真实搜索延迟、监听至 UI 刷新计时。 |
| 真实 GitHub Actions CI | D42、P7 | Lead/推送授权 | **未运行**（无推送授权），不因 P6 单阶段改变。 |
| P7 最终验收：F37 更新签名、F38 数据包、F53 安装/免安装、真实签名拒绝与成功路径、Windows 性能复测、治理后清理旧工程 | §8.2 P7 | P7 | **未开始/延后**；P6-3 设置页只能标明未启用，不得提前声称。 |

### 1.1 P6 通过条件逐项对照（`design.md` §8.2）

| 通过条件关键短语 | 对应证据/缺口 | 当前判断 |
| --- | --- | --- |
| 总览、托盘和主窗口同源 | `getOverviewSummary`/`getTraySummary`→同一 `summary::summary`（`commands/mod.rs:719-731`）；前端尚未接 | 后端静态同源，UI/原生未验证 |
| 验证设置 | `Settings.vue:20-27` 仅主题/语言；其余设置缺失 | 未满足 |
| 验证搜索 | 后端 `global_search` 有基础实现且有缺口；前端无 Ctrl+K/结果定位 | 部分/未满足 |
| 验证自启动、暂停、恢复和退出 | 后端适配器与命令/事件存在；前端无 UI，真实 OS 行为、托盘点击均未验证 | 部分/未验证 |
| 正式流程无占位数据 | Overview/Agents/Settings/App 页脚等见 §2 | 未满足 |

## 2. 前端占位、缺失设置与未接线事件排查（为 P6-3 提供清单）

### 2.1 演示/占位数据位置（精确到文件与行）

| 文件:行 | 当前内容 | P6-3 处置 |
| --- | --- | --- |
| `src/features/overview/Overview.vue:4,9-24` | 导入 `demo`/`overviewDemo`；头部显示 `ui.t.demo · ui.t.demoOnly`；额度、今日 Token、7 日柱状图、资源摘要全部来自 `overviewDemo`/`demo` | 移除 demo 导入与演示标记；调用 `commands.getOverviewSummary()`（加载/错误/空值状态）；渲染 `quotas[].state.snapshot` 可空与更新时间 `fetched_at_ms`、`today` 可空、`trend`、`resources`、`attention` 可点击定位 |
| `src/features/agents/Agents.vue:1-10` | `clients`/`projects` 均显示 `<p>{{ ui.t.pending }}</p>` | 实现客户端（发现实例、手动登记、多实例/能力/额度摘要）与项目（登记、列表、筛选、进入项目资源/用量）页面；不得以模拟成功替代真实命令 |
| `src/features/settings/Settings.vue:17-27` | 仅 `theme`、`language` 两个 `RadioGroupRoot`；保留主题方向键处理 | 按 §3.1 补全：通用、外观、资源目录与偏好、后台采集（`getDesktopState`/`setCollectionPaused`）、开机自启动（`getDesktopState`/`setAutostart`，隔离模式 `autostart_supported=false` 须禁控并说明）、额度授权（与用量页共享状态/命令）、清理与重建、数据包与版本/更新（P7 未启用如实标注），以及文案 i18n |
| `src/features/resources/Resources.vue:5,16-23,30` | 非 Tauri 时 `skills` 路由回退到 `demo.skills` 并显示 `ui.t.demoOnly`；`page==='plugins'|'mcp'` 才渲染 `Inventory` | 保留 P1 浏览器回归可单独在测试环境处理；正式桌面流程不得进入演示分支或显示演示标记，清理正式页脚标识 |
| `src/features/resources/demo.ts:1-61` | 合成 Skills/Plugins/MCP 列表与 `overviewDemo` | Present 仅保留为测试/浏览器演示专用或移除；不得被正式页面/构建流程引用为数据来源 |
| `src/app/App.vue:31,51` | 只监听 `events.resourcesChanged` 并自增 `changes`；页脚条件非 plugins/mcp/skills 时显示 `ui.t.demo`；无 `desktop-state-changed`/`desktop-action`/`scan-progress`/`usage-updated`/`quota-updated` 监听 | 接入所有前后端事件；`resources-changed` 按 `source` 刷新相关页；`desktop-state-changed` 重新 `getDesktopState` 与 overview/tray summary；`scan-progress` 展示/结束进度；`usage-updated`/`quota-updated` 刷新用量/额度；移除页脚 demo 逻辑；窗口重建时主动拉取状态而非依赖错过事件 |
| `src/app/translations.ts:165,370`（及设置/总览相关缺失键） | `demo`、`demoOnly`、`pending` 仍存在；无桌面状态/自启动/暂停采集/浮窗/托盘/搜索/关注项等新 i18n 键 | 清理正式流程文案或隔离为测试用途；补齐 zh/en 同结构键（P6 新命令/事件/设置项/桌面错误），并保证现有 `translations.spec.ts` 回归 |
| `src/features/resources/Inventory.vue`（状态定义区参见 `:20-45` 及筛选控件 `:276-305`） | 无 localStorage/URL 状态；筛选、项目、选中、详情均为内存态 | P6-3 支持从全局搜索/`desktop-action` 打开指定 binding/project/route；关闭重开恢复有效筛选/选择；无法恢复旧选择时回退首个有效项并清理无效选择 |
| `src/features/usage/Usage.vue`（筛选控件 `:245-260` 等） | 无 `ui` 状态持久化、无 `usage-updated`/`quota-updated` 事件监听 | P6-3 接入事件刷新并保留筛选/范围/选择恢复；注意清理范围后不重导旧记录的 UI 语义 |
| `src/app/router.ts:12` | `skills` 在非 Tauri 时映射 `Resources`，桌面为 `Skills`；`plugins/mcp` 映射 `Resources`（内部 `Inventory`） | P6-3 路由/`openMainWindow` 白名单一致（overview/skills/plugins/mcp/clients/projects/analytics/sessions/history/settings）；不要破坏桌面 Skills 与插件/MCP Inventory 路由 |

### 2.2 草稿/窗口/事件接线缺口

- **未保存草稿关闭保护（P6-3 必需）**：当前 `App.vue` 未调用 `getCurrentWindow().onCloseRequested`；页面内草稿/待确认状态分散：
  - `src/features/resources/Skills.vue:53-64`：`pendingToggle`、`pendingNative`、`editing`、`draft`、`confirmSave`、`writeError` 等；
  - `src/features/resources/McpEditor.vue:18,95,102`：`pending` 编辑草稿/确认；
  - `src/features/resources/Library.vue:41,141-170`：`pending` 二次确认（转换/删除等）；
  - 其他页面（导入/清理/恢复确认）目前为局部状态。
  - 建议在 App 层建立 dirty 汇总（或明确每页暴露 `beforeClose` 守卫），取消关闭时不调用 `destroy()` 以保留组件状态；确认关闭后调用窗口 `destroy()`（main 能力已允许），让 Rust `ExitRequested` 保持托盘常驻并释放 WebView。
- **浮窗视图**：`src-tauri/src/desktop/tray.rs:25-47` 已创建 label=`popover` 的窗口；`src/app/*` 尚无 `getCurrentWindow().label === 'popover'` 分支。P6-3 必须渲染轻量用量/额度视图并从 `getTraySummary()` 取数，且与 main 共用主题/语言/i18n；关闭/失焦由 Rust 的 `Focused(false)` 销毁处理（需 P6-4 验证，见核心审查 Notes）。
- **DesktopAction 路由**：`tray.rs:68-70` 向已存在 main 发送 `desktop-action { route }`，新建主窗用 `index.html#/{route}`；当前前端未监听 `desktopAction`，P6-3 必须在 root/App 常驻监听并导航到对应页/选择项；若事件在监听前错过，需保留目标路由或主动拉取状态（尤其主窗刚重建时）。
- **事件负载契约**（来自 `src/generated/bindings.ts:78-83`，字段为序列化后的 snake_case）：
  - `resources-changed`：`{ source: string }`
  - `scan-progress`：`{ task_id: number; stage: string; progress: number; done: boolean; error: DesktopError | null }`
  - `usage-updated`：`{ source: string; range_start: number | null; range_end: number | null }`（无新增时为 `"all"` + null range）
  - `quota-updated`：`{ instance_id: string; snapshot_at: number | null; status: string }`
  - `desktop-action`：`{ route: string }`
  - `desktop-state-changed`：`{}`（无负载，务必重新拉状态）
- **权限边界（`tauri.conf.json:16-38`）**：
  - `main-events`（window `main`）：event listen/unlisten、window close/destroy；**足够**用于事件订阅、`onCloseRequested` 中 `destroy`。
  - `popover-events`（window `popover`）：event listen/unlisten、window close；未授予 `allow-destroy`，若前端需要直接销毁浮窗需改用 `close` 或补权限；浮窗失焦销毁由 Rust 完成。
  - 若 P6-3 前端新增 `window.show/minimize/setFocus/startDragging` 等调用，需先核对能力白名单；不得直接放宽到无关权限。所有应用命令仍通过既有 `commands` 绑定调用，不在前端直接读写配置/日志。
- **已存在但尚未使用的 P6-1 命令**（供 P6-3 接线，勿重复定义）：`getDesktopState`、`setCollectionPaused`、`setAutostart`、`getOverviewSummary`、`getTraySummary`、`globalSearch`、`refreshAll`、`requestExit`、`openMainWindow`（`src/generated/bindings.ts:10-18`）。
- **搜索/关注项契约注意**（详见 `review-p6-2-core.md` Major M1/M2）：`globalSearch` 的 `SearchHit` 仅含 `id/kind/title/subtitle/target_route/target_id`；`kind="Skill"` 可能对应旧 Skills 快照、Plugin/Project/User inventory；`target_id` 在旧 `skills` 是资源 ID、在 `local_entries` 是 binding ID；`globalSearch` 当前不包含仅存在于 `library_items` 的托管源。`overview.attention` 的 `reason` 是字符串（条目状态 `Missing`/`Invalid` 与库健康 `SourceMissing`/`BrokenLink`/`TargetDrift`/`InvalidReference` 混合），健康问题 `target_route` 目前统一为 `skills`，`target_id` 可能是库 item ID 或 distribution ID。P6-3 需先调用对应只读查询解析真实目标，不要直接把 `target_id` 当作 Inventory binding ID 或 library item ID 通用。

### 2.3 现有回归测试与清理风险

- `src/tests/e2e/p1.spec.ts:6,10,113,123` 断言演示标记/演示文案；`src/tests/unit/translations.spec.ts` 依赖完整双语键结构。P6-3 清理 `demoOnly`/`pending` 或改 `Overview.vue`/`Agents.vue` 时须同步更新 P1 测试定位与基线，但不得删除真实行为断言或用模拟数据冒充 P6 证据。
- 现有 P3–P5 页面已有大量 Vitest/原生 E2E；P6-3 改造 `App.vue`、`translations.ts`、`Settings.vue`、`Overview.vue`、路由/状态持久化时必须保持既有 26+ 单测及既有原生脚本可运行（如使用隐藏原生 E2E，遵守 `AGENTDECK_TEST_ROOT` 隔离数据目录；任何新 Playwright 复跑使用 `work/review-*` 下新唯一输出目录，不能清理旧证据）。

## 3. 离线依赖与环境核对

| 检查 | 结果 |
| --- | --- |
| 唯一工作树/分支/HEAD | 已核对：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，`cindy/proud-ritchie`，`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`；未切换/提交/清理 |
| `src-tauri/target` 是否存在 | **否**（`Test-Path` = False；独立核查时仍不存在）。未写入该目录 |
| `src-tauri/Cargo.toml` 相关改动 | `tauri = { version = "=2.13.0", features = ["tray-icon"] }`（第 11 行）；`[target.'cfg(windows)'.dependencies] winreg = "=0.56.0"`（第 23-24 行）；无新增网络/远程依赖 |
| `Cargo.lock` 与 `work/p6-1-arch-20261225/original.lock` 差异 | 仅新增 `agentdeck-p0` 的 `"winreg"` 直接依赖行；`winreg 0.56.0`、`tray-icon 0.27.0`、`muda 0.22.3`、`tauri 2.13.0` 原已锁定存在，无新增包/版本变更 |
| 离线 Cargo 元数据解析 | 独立执行 `cargo metadata --offline --locked --format-version 1 --no-deps`，exit 0（输出 `work/p6-2-review-20261226/metadata.json`，无网络） |
| 独立 `cargo fmt --check` | exit 0（本次独立执行；未写 `src-tauri/target`） |
| 独立运行 P6-1 构建的 6 个 `desktop::*` 单测 | 复用 P6-1 已编译测试二进制 `work/p6-1-arch-20261225/target/debug/build/agentdeck-p0/31aa9e7803035ba5/out/agentdeck_p0-31aa9e7803035ba5.exe`，`desktop:: --test-threads=1`：**6 passed; 0 failed**，exit 0；日志 `work/p6-2-review-20261226/desktop-tests-rerun.log` |
| P6-1 101/101 全套、fmt/clippy/导出/build 日志 | **审阅 P6-1 日志**：`work/p6-1-arch-20261225/test.log:490` 为 `101 passed; 0 failed`；`results.txt` 全部 0；`build.log/clippy.log` 有 MSVC PDB 缺失的 `LNK4099` 链接警告（非失败，clippy 以 `-D warnings` exit 0，`linker_messages` 例外）。本轮未重新编译 4.4 GiB 全量 target，也未重跑全量 101/clippy/绑定导出；此为独立核验限制，不把日志当成新构建结果 |
| `bindings.ts` SHA-256 | 独立 `Get-FileHash -Algorithm SHA256`：`6D39DA0A5F1C99CA2ACCE742A41CE984B7A857232EA1568DD156856C4D3B8C9C`，与 P6-1 `bindings.sha256` 一致；P6-1 后未修改该文件 |
| 本轮独立产物 | 仅写入 `work/p6-2-review-20261226/`（`independent-checks.txt`、`metadata.json`、`desktop-tests-rerun.log`、`tmp/`、空的 `target/` 隔离目录）及本报告/`review-p6-2-core.md`；未触碰真实注册表、用户配置、回收站、前台进程或系统键盘 |

## 4. 结论与 P6-3 前置注意

- **清单核查结论：P6-1 后端已落地可审查的骨架，P6 阶段整体尚未满足 §8.2 通过条件**（前端占位清理、设置/Agent 管理/浮窗/搜索/关闭保护/事件接线均未完成，真实托盘/自启动/WebView 释放/重启恢复未动态验证，性能未测）。
- **允许按流程开始 P6-3 前端集成**（详见 `review-p6-2-core.md` 的 `PASS WITH NOTES` 结论）；P6-3 应按 §2 的占位清单替换正式流程数据，并按 §2.2 的契约注意搜索/关注项目标解析、事件负载与能力边界。
- **P6-1 的非阻断缺口**（M1–M4 等）应在 P6-5 Lead 验收前闭合或由产品负责人明确裁定范围；其中 `globalSearch` 托管库覆盖、托盘/原生文案 i18n、仅托管库监听不刷新索引是最需要在 P6-3/P6-4 前与 architecture 对齐的三项。
- 未验证项保持如实披露：真实系统托盘点击、浮窗焦点生命周期、真实 HKCU Run 写入与 `--silent` 开机重启、`--cycle` 真实原生窗口重建、Release/非 Windows、前端事件 E2E、P6 性能。P7 的更新签名/数据包/安装包与旧工程清理均不在本清单通过范围内。
