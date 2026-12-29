# P6-3 前端集成独立审查报告

日期：2026-12-26\
审查：独立 reviewer（新会话 worker）\
工作树：`D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie`（分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`）\
审查范围：P6-3 的 `src/` 文件改动（交接 §5.2 清单实际列 26 项，任务描述记 25 个；已逐一读取并记录 26 项 SHA-256；开发者自测材料 `work/p6-3-dev-20261226/`），并纳入 P6-4B 报告 `x7ak9rdykczm6isk781zuyhp`（`work/p6-4-native-20261226/`）发现的 P6-4B-01 与原生验证受限项。\
结论：**PASS WITH NOTES（通过，附明确限制）**

- P6-3 前端集成按冻结契约（`review-p6-2c-recheck.md` §4）**未发现 Blocker 或 Major**；核心行为与开发者自测声明一致。
- P6-4B-01（Linked 分发不可被 `globalSearch` 命中并显示在 Ctrl+K）**不判为 P6-3 前端缺陷，建议定为 Minor/合同覆盖说明，归属后端搜索契约/验收预期**；不阻断 P6-3。详见 §3。
- 发现 2 项 **Minor** 行为观察（P6-3-F1、P6-3-F2）与 2 项 **Note/合同说明**（P6-3-N1、P6-4B-01），均非阻断；前轮 P6-2c 残余均已如实保留，未被误记为已解决。详见 §4、§5。
- 本轮只读审查：未修改任何被审 `src/`、`src-tauri/`、`bindings.ts` 或 `design.md`；只新增本报告及 `work/p6-4-review-20261226/` 下的隔离复跑输出。

## 1. 范围与冻结基线核对

| 项目 | 实测 / 证据 |
| --- | --- |
| 分支 / HEAD | `cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13` |
| 审查开始时 `git status --short` | **70 条**（1 条 `M .gitignore` + 69 条未跟踪），与交接及开发者声明一致；全部保留 |
| `src-tauri/target` | **不存在**（`frozen-check.txt`；建库/构建/测试均未写入） |
| `src/generated/bindings.ts` SHA-256 | `CCC96255DC3A0BF51879CE02A2F553CD2E12ED5F452876FAFD8788A80113C12D`（与冻结值一致） |
| 5173 端口 | 审查结束 `LISTENING` 监听数为 0 |
| 历史证据目录 | `work/p6-3-dev-20261226/`（127 文件）、`work/p6-4-native-20261226/`（1625 文件）未改动；新输出仅在 `work/p6-4-review-20261226/` |
| 被审源码清单 | 25 个 `src/` 文件的 SHA-256 已记录于 `work/p6-4-review-20261226/src-sha256.txt`，供后续复核冻结状态 |

## 2. 独立复跑与证据真实性

复用既有结果，增量独立复跑前端检查，全部输出写入 `work/p6-4-review-20261226/`。命令在 `src/` 下执行：

| 命令 | 结果 | 证据 |
| --- | --- | --- |
| `npx vue-tsc --noEmit` | **exit 0**（无输出错误） | `vue-tsc.log` / `vue-tsc.exit.txt` |
| `npx vitest run` | **exit 0；11 测试文件，96/96 通过** | `vitest.log` / `vitest.exit.txt` |
| `npx vite build --outDir ../work/p6-4-review-20261226/dist` | **exit 0** | `vite-build.log` / `vite-build.exit.txt` |
| `npx playwright test p1.spec.ts --output ../work/p6-4-review-20261226/playwright` | **exit 0；29/29 通过** | `playwright.log` / `playwright.exit.txt` |

对开发者证据的真实性核查：

- `work/p6-3-dev-20261226/` 的 `vue-tsc.exit.txt=0`、`vitest.exit.txt=0`（96/96）、`vite-build.exit.txt=0`、`playwright-rerun.exit.txt=0`（29/29）与审查独立复跑一致。
- `playwright.exit.txt=1` 确为早期失败日志：`playwright.log` 显示 13:25 首次运行因 `demo.ts` 未闭合数组导致 Vite 预转换失败；后续 `playwright-rerun.log` 15:36 为 29/29。日志内容与文件存在性相符，未发现隐藏失败或伪造通过。
- 未重跑 P0–P5、Rust 103 测试、Clippy、原生 E2E 或视觉矩阵；本轮 P6-3 无 Rust/绑定改动，故复用已冻结后端结论，不把开发者自测或 P6-4B 结果写成审查亲自运行的原生结果。

## 3. P6-4B-01 判定（`globalSearch` 无 Distribution 命中）

**证据**：`work/p6-4-native-20261226/run-U4v6zt/distribution.jsonl`（Linked 分发 ID）、`search.jsonl`（搜索 `p6-synthetic-library` 仅返回 `target_kind:"LibraryItem"`，无 `Distribution`）、`distribution-search-ui.jsonl`（对话框仅 `Managed resource · …`）；`src-tauri/src/desktop/summary.rs:106-112` 的 `globalSearch` UNION 仅覆盖 `entries`、`agents`、`library_items`，项目分支在 `:145-158` 追加，未查询 `distributions`。

**判定：Minor / 合同覆盖说明（非 P6-3 缺陷，不是 Blocker/Major）；归属后端搜索契约，而非前端。**

理由：

1. 正式设计 F52 只要求“Ctrl + K 搜索资源、客户端及项目，选择结果可定位”。已冻结的 P6-2c 契约（`review-p6-2c-recheck.md` §4）明确列举搜索覆盖为旧 `skills`、`local_entries`、`agents`、`registered_projects`、`library_items`（含 MCP 模板），**未包含 `distributions`**。`summary.rs` 实现与该冻结契约一致。
2. 分发是资源与实例的关联，不是独立“资源/客户端/项目”；其所属托管资源（`LibraryItem`）已可被搜索，Ctrl+K 命中“Managed resource”后可进入托管库并按 ID 解析、自动调用健康检查（`Skills.vue` → `Library.vue` 的 `loadTarget`），因此 F52 的资源搜索与定位路径成立。
3. `TargetKind::Distribution` 在冻结契约中仍真实使用：`Attention`（如 `BrokenLink`/`TargetDrift` 健康问题）会返回 `Distribution`；P6-3 的 `src/app/targets.ts:22-32` 已按 `target_kind=Distribution` 解析所属 `library_item_id`、跳转 `skills?library=…&distribution=…` 并显示健康结果；`desktop.spec.ts` 有独立断言，`Library.vue` 的缺失校验和健康展示也覆盖该分支。前端并非死代码或错误路由。
4. P6-4B 脚本 `native.mjs` 在搜索托管资源名称后断言命中必须包含 `target_kind==='Distribution'`，这是超出冻结契约的新增期望，不能据此判定 P6-3 前端失败。若产品确实希望“按分发 ID/入口路径直接搜索分发”，需后端修改 `summary.rs` 增加 `distributions JOIN library_items` 的搜索分支、明确目标 ID/路由语义并更新契约/测试，应作为后续范围决定（归属后端/Lead），不建议在 P6-3 审查中直接按 Blocker 处理。

## 4. 逐项审查结果

| 审查重点 | 结论 | 代码与动态证据 |
| --- | --- | --- |
| 1. 正式桌面路径零占位数据 | **通过** | `Overview.vue` 不引用 `overviewDemo`/`demo.ts`；`Agents.vue` 只显示 `listAgents`/`listProjects` 返回数据，无 pending 假行；`router.ts:13` 仅在非 Tauri 浏览器将 `skills` 懒加载到 `BrowserSkills.vue`，`demo.ts` 只被 `BrowserSkills.vue` 导入。P1 浏览器 E2E 中 skills 的 12 条演示仅存在于浏览器分支且带 `demoOnly` 标记。 |
| 2. 总览与浮窗同源同口径、可空不伪造 0、本次运行标注、关注项枚举翻译定位 | **通过** | `useSummary.ts` 统一 `summaryTokens`，Popover/Overview 共用 `QuotaSummary`；Overview 的 `today/trend` 空值分别显示“暂无记录/未知”，不渲染 0；Popover 同口径；`Settings.vue:105-106` 明示“本次运行”，null 显示“暂无记录”；Overview 关注项使用 `reason`/`target_kind` 稳定枚举映射并经 `locateTarget` 定位（含 System→settings）。开发者原生 E2E 已记录主 WebView2 上 `getOverviewSummary`/`getTraySummary` 深度相等。 |
| 3. 设置页必选项完整 | **通过（附 Minor）** | `Settings.vue` 含通用/外观、资源目录与偏好链接、后台采集暂停/恢复、自启动（Unsupported/不支持时禁用并提示）、共享 `QuotaControls` 授权、清理/刷新/重建、退出；数据包/更新显示“将在 P7 启用”。存在 `P6-3-F1` 失败后自启动勾选视觉状态问题与 `P6-3-F2` 托盘语言错误仅设置页显示问题（见 §5）。 |
| 4. 首挂载与语言切换 `setTrayLanguage` 及错误处理 | **通过（附 Note）** | `App.vue:56-64` 以串行队列在 setup/语言变化时调用 `setTrayLanguage(locale)`；成功清空错误，错误写入 `desktop.languageError`，Settings `:88-89` 显示 `errors[...]`。`desktop.spec.ts:139-165` 验证 en/zh 调用。`P6-3-F2` 为首挂载错误仅在 Settings 可见的可见性弱点，不是未处理。 |
| 5. 六个桌面事件订阅、挂载主动拉取、重建恢复 | **通过** | `App.vue:72-80` 订阅 `resources-changed`、`usage-updated`、`quota-updated`、`scan-progress`、`desktop-state-changed`、`desktop-action`（main；popover 按契约不订阅 `desktop-action`），挂载后 `readState` + `summary++` + 启动拉取 agents（skills 路由由 Skills 自行拉取）；`desktop.spec.ts:221-261` 验证全部事件与 `desktop-state-changed` 重读、`scan-progress` stage、`desktop-action` 路由；局部持久化覆盖 Inventory/Usage/History/Skills/Library 的选择与筛选，P6-4B 原生重开验证了 MCP 页面与选择恢复。 |
| 6. 主窗草稿保护 / 浮窗仅 close | **通过** | `App.vue:82-91` 主窗 `onCloseRequested` 阻止默认、`confirmClose` 保护草稿，确认后 `destroy()`，取消不销毁；`Popover.vue` 的关闭调用 `getCurrentWindow().close()`；`desktop.spec.ts:167-189、221-261、265-286` 验证 popover 不调用 destroy、取消不丢失 MCP 草稿、确认后 destroy；P6-4B 真实 WebView2 验证了取消保留、确认销毁及重建恢复。 |
| 7. Ctrl+K 键盘可用性与按 `target_kind` 定位 | **通过** | `GlobalSearch.vue` 有 dialog/combobox/listbox/aria-activedescendant，Arrow/Enter/Escape 与鼠标选择可用，输入请求按版本取消；`targets.ts` 对 `LibraryItem`/`Distribution` 进入 Skills 托管库并按 `listLibrary` 校验、`Distribution` 映射 `library_item_id` 并带 distribution 查询、`EntryBinding` 用 `getInventoryEntry` 解析 scope、`SkillResource` 用 `getResource` 校验、`Client`/`Project` 分别校验、`System` 走白名单路由；`desktop.spec.ts:191-219、289-314` 覆盖；`Library.vue` `loadTarget` 在目标存在时自动 `checkHealth()` 显示健康结果。P6-4B 资源/客户端/项目/托管库项/EntryBinding 实测通过。 |
| 8. m9 三命令调用后主动刷新相关视图 | **通过（限定当前视图）** | `Skills.vue:110-119` `trash_native_resource` 成功后 `await load(filter.offset)` 并更新 `desktop.summary`；`Library.vue:246-264` `batch_set_binding_enabled` 成功后 `await loadNative()` 并更新 `state.summary`；`Inventory.vue:263-282` 与 `Agents.vue:60-74` `register_project` 成功后重拉项目/当前列表并更新 `summary`。这不等于补上后端事件：其他已挂载视图仍不会自动同步（与原 P6-2c m9 残余披露一致）。 |
| 9. 证据真实性 | **通过** | 见 §2 独立复跑与日志核对；`playwright.exit.txt=1` 的早期失败已定位为 `demo.ts` 语法错误，后续 rerun 与独立复跑均 29/29。 |
| 10. P6-2c 残余正确披露 | **通过** | 见 §5 残余表；代码/交接未把剩余项写成已解决。 |

## 5. 发现（编号、严重级别、位置、影响、建议）

### P6-3-F1（Minor，不阻断）：自启动写入失败后复选框可能保持勾选，与实际 `state.autostart_enabled=false` 不一致

- 位置：`src/features/settings/Settings.vue:54-61`（`change('startup')` 失败仅写入 `error` 字符串，不重拉状态）、`:114-115`（`:checked="state?.autostart_enabled === true"` 与 `@change` 组合）。
- 触发：真实自启动适配器返回错误（如 `StartupWrite` / `Unsupported`）时，用户点击复选框；`state` 仍为 `false`，但原生 checkbox 的 DOM 勾选状态已被用户点击改为 true。Vue 运行时会因为新旧 `checked` 绑定值同为 `false` 而跳过写回（除非元素重建），导致界面显示已勾选但后端/状态仍关闭，只有下一次 `readState`/事件或手动切换才纠正。
- 预期：错误时复选框保持未勾选，并显示 `t.errors[error]`；或使用 `v-model`/显式重置 DOM 状态。
- 影响：设置页状态误导，非数据写入错误（后端仍拒绝），不阻断 P6-3；建议 developer 在 P6-4 修复时顺带处理（例如失败后 `await desktop.readState()` 且用 `:key` 或受控 checkbox 同步）。
- 验证性质：静态代码审查 + Vue 运行时 `patchProps` 的 `next !== prev` 跳过逻辑；未在原生环境构造失败适配器动态复现，列为 Minor。

### P6-3-F2（Minor/Note，不阻断）：首次挂载 `setTrayLanguage` 失败仅在设置页可见

- 位置：`src/app/App.vue:56-64` 设置 `desktop.languageError`；`src/features/settings/Settings.vue:88-89` 仅在 Settings 渲染该错误。
- 触发：应用以英文偏好首次启动且托盘创建/菜单重标失败（`TraySetup`/`TrayMenu`）时，当前页面（如总览）没有提示；用户打开设置页才看到错误，且除非再次切换语言/重启，不会自动重试。
- 影响：不违反“调用并处理错误”（错误保存在 store 且未吞掉），但首屏可见性与恢复体验较弱；不阻断 P6-3。建议可将 `languageError` 同时放到全局页脚/总览状态区，或在下次托盘就绪/重试时清错。

### P6-3-N1（Note）：`desktop.pending`/`desktop.demo` 等旧演示/占位翻译键仍保留

- 位置：`src/app/translations.ts:276、592`（`pending`/`demo` 等键）。
- 正式桌面路径已不读取这些键，也不再有占位数据；仅 `BrowserSkills` 使用演示数据与 `demoOnly` 标识。属于清理项，不影响功能；符合 P6-3 重点 1，不阻断。

### P6-4B-01（Minor/Note，后端契约覆盖缺口，不是 P6-3 前端缺陷）

- 结论与证据见 §3；严重级别建议 Minor，归属后端 `src-tauri/src/desktop/summary.rs` 搜索覆盖与契约范围决定，不归属 P6-3 前端。
- 若产品批准扩展可搜索分发，由后端增加 `distributions JOIN library_items` 并同步冻结契约与原生 E2E 期望；若维持冻结契约，应调整 P6-4B 测试断言（不应要求 `globalSearch` 返回 `Distribution`），并在 P6-5 记录“分发不直接出现在 Ctrl+K 结果，按所属托管资源检索”。

## 6. P6-2c 残余披露核对

| P6-2c 残余 | 本轮核查 | 结论 |
| --- | --- | --- |
| m5（进程内时间戳、重启 null） | `Settings.vue:105-106` 明确标“本次运行”，null 显示“暂无记录”；handoff §6 继续披露 | 未被误记为已修复 |
| m8（日界固定 `86400000`、DST 未处理） | 未改后端；`Usage.vue` 以 UTC 参数查询；handoff §6 披露 | 保留 |
| m9 部分（三命令无事件） | P6-3 仅在当前视图主动刷新（§4 第 8 项）；后端仍无 `library_created`/`resource_event`，其他视图不会自动同步；handoff §6 明确“其他视图不会自动同步” | 部分缓解，未误记闭合 |
| mixed library+resources 批次跳过只读库复核 | 后端未改；P6-3 未声称解决 | 保留 |
| `review_library` 不重写 `library_items.version/identity` | 后端未改；交接/审查材料保留 | 保留 |
| 搜索性能（≤100 ms）未测 | P6-3 未做性能声明；P6-4B 仅有 debug+Vite 启动观测 1930 ms（不作 P7 指标）；handoff §6 保留 | 未测，保留 |
| m10（popover isolated/失焦销毁） | P6-4B 浮窗页面尚未到达（托盘左键回调受环境阻塞）；P6-3 前端 `Popover.vue` 仅 `close` 静态/单测 | 仍待 P6-4/P7 原生验证 |
| m11（部分 root watch 失败重试策略） | 后端未改；handoff §6 保留 | 保留 |

## 7. 未验证 / 受阻事项（明确范围）

- **P6-4B 原生 WebView2 浮窗页面**：`work/p6-4-native-20261226/results.txt` 记录 16 项中 14 通过、1 产品功能失败（P6-4B-01）、1 环境受阻。浮窗托盘左键打开未到达，原因证据为 `Shell_NotifyIconGetRect` 返回 `E_FAIL`、`tray-icon 0.27.0` 左键回调提前返回，不能归因于 P6-3 前端；popover 真实渲染/焦点/close/m10 失焦销毁仍未原生验证。P6-3 的 `App.vue` popover 分支、`Popover.vue` 与 `desktop.spec.ts` 覆盖仅证明前端调用 `close` 而非 `destroy`、订阅/拉取逻辑静态正确。
- **真实系统托盘菜单可视化点击/点击左键**：未由本审查执行；P6-4B 仅通过向本进程 `tray_icon_app` 窗口定向发送 `WM_COMMAND` 验证回调，不证明真实托盘点击路径。
- **真实 HKCU 注册表自启动/重启 `--silent`**：未触碰真实用户注册表或真实登录重启；P6-4B 使用隔离 mock 适配器，并记录隔离模式下 `Unsupported`。
- **真实客户端数据、Release/非 Windows、完整视觉矩阵、P7 项**：不在本轮范围；`design.md` F32/F49/F50/F52 的真实 Release 与非功能指标留待 P6-5/P7。
- **本轮未重跑原生 E2E/后端测试/绑定导出**：仅复用已有 P6-2b/P6-2c 结论与 P6-4B 报告证据；P6-3 25 文件均为 `src/` 前端与前端测试变更，`bindings.ts` 哈希未变。

## 8. 本轮写入清单

- 新增本报告：`docs/refactor/review-p6-3-ui.md`
- 新增隔离证据：`work/p6-4-review-20261226/`（`frozen-check.txt`、`src-sha256.txt`、`vue-tsc.*`、`vitest.*`、`vite-build.*`、`playwright.*`、`dist/`）
- 未修改 `src/`、`src-tauri/`、`src/generated/bindings.ts`、`docs/refactor/design.md`、Lead 维护文档或已有历史证据目录；`work/` 在 `.gitignore` 中。审查报告新增后仓库未跟踪条目为 71 条（原 70 条 + 本报告），实现差异保持冻结。

## P6-4 修复增量复核（2026-12-26，追加）

复核对象：developer 对 P6-3-F1/F2 的修复（报告材料 `work/p6-4-fix-20261226/`）。\
增量结论：**PASS（F1/F2 均已闭合，无新增回归）**；原报告整体仍维持 **PASS WITH NOTES**（保留 P6-4B-01 合同说明与未验证限制）。

### 1. 实际改动与冻结基线

- 以首次审查保存的 25/26 文件哈希清单 `work/p6-4-review-20261226/src-sha256.txt` 对比：**仅 3 个文件发生预期变化**，其余全部一致：
  - `src/app/App.vue`：`55302330…` → `9663D2CD02D312DB54B70C07FF2C7A9D15EB2BF04EC3A6A207D8ED3A412FF470`
  - `src/features/settings/Settings.vue`：`50CC0132…` → `E6640EB6991CD76D9786E77F12780AA74883C1B8588E161574CCCE93485C2B7C`
  - `src/tests/unit/desktop.spec.ts`：`1D12D721…` → `9D030627DAD426B3AD11B1685F1BEC48A21A2D7FD651146B1D2C1F16EDBE56C4`
- 上述 before/after 哈希与 developer `work/p6-4-fix-20261226/changed-sources.txt` 逐项一致；当前哈希核对见 `work/p6-4-recheck-20261226/changed-verification.txt`。
- 冻结基线（`work/p6-4-recheck-20261226/frozen-check.txt`）：分支 `cindy/proud-ritchie`、HEAD `ac7c4e06…`、`git status --short` 仍 **71 条**（1 modified + 70 untracked）、`bindings.ts` SHA-256 仍为 `CCC96255DC3A0BF51879CE02A2F553CD2E12ED5F452876FAFD8788A80113C12D`、`src-tauri/target` 不存在、5173 监听 0。
- 本轮未修改任何 `src/`、`src-tauri/`、`bindings.ts`、`design.md` 或历史证据；新增输出仅在 `work/p6-4-recheck-20261226/` 与本报告追加章节。

### 2. P6-3-F1（自启动复选框失败状态）复核

- 代码核对：`Settings.vue:114-115` 已改为 `@click.prevent="change('startup')"`，保留 `:checked="state?.autostart_enabled === true"` 与 `:disabled` 绑定；原生点击不再先行改变 DOM 勾选状态，必须等 `setAutostart` 成功并由 `readState()` 返回后端状态后才翻转。`change()` 中 `result.status === 'error'` 设置 `error` 后仍执行 `await desktop.readState()`，失败提示与状态保持一致。
- 测试核对：`desktop.spec.ts` 新增 `restores the autostart checkbox when writing startup settings fails`（模拟 checkbox 点击、`set_autostart` 抛出 `StartupWrite`，断言请求已发出、state 仍 false、alert 包含 “Could not change start-on-sign-in settings”、checkbox 仍 false）；原成功路径测试也改为真实 `element.click()`，验证由后端状态更新。
- developer 的修复前复现证据 `work/p6-4-fix-20261226/regression-before.log` 显示该回归与 F2 回归共 2 项失败（`expected true to be false` 正对应本轮修复前 checkbox 视觉状态），修复后 `regression-after.log` 10/10。\
  **验证归属**：修复前失败日志为 developer 提供；本轮受只读冻结约束未回退源码重跑修复前版本，已独立静态核对源码差异、哈希与修复后测试结果。
- 发现：**P6-3-F1 已闭合**，无新增 Blocker/Major/Minor。

### 3. P6-3-F2（首挂载托盘语言错误可见性）复核

- 代码核对：`App.vue` 主窗页脚新增 `<span v-if="desktop.languageError" role="alert">{{ ui.t.desktop.errors[desktop.languageError] }}</span>`（`App.vue:140`）；原 Settings 内单独语言错误行已移除，错误仅一处呈现，首屏/任意主窗页面可见。语言 `watch` 保持 en/zh 串行调用，`setTrayLanguage` 失败写入 `desktop.languageError`，下一次成功同步写回 `undefined` 清错。
- 测试核对：`desktop.spec.ts` 新增 `shows a startup tray language error on the overview and clears it on the next successful sync`（首次 en 抛 `TrayMenu`，断言主窗 footer alert 显示 “Could not update the tray menu”；切到 Settings 选择简体中文成功后断言 `store.languageError` 清空且 footer alert 消失）。
- 残余说明（非阻断 Note）：错误提示已全局可见且成功时清错，但若首次托盘就绪/语言同步失败后用户不再切换语言、也没有新的成功同步，不会自动重试；与原报告提示一致，属后续可选增强。
- 发现：**P6-3-F2 已闭合（可见性与清错）**；自动重试仍为残余 Note。

### 4. 独立增量复跑与结果

在 `src/` 执行，新输出仅写入 `work/p6-4-recheck-20261226/`（未覆盖旧证据）：

| 命令 | 独立结果 | 日志 |
| --- | --- | --- |
| `npx vue-tsc --noEmit` | exit 0 | `vue-tsc.log`、`vue-tsc.exit.txt` |
| `npx vitest run` | exit 0；11 文件 **98/98** | `vitest.log`、`vitest.exit.txt` |
| `npx vite build --outDir ../work/p6-4-recheck-20261226/dist` | exit 0 | `vite-build.log`、`vite-build.exit.txt` |
| `npx playwright test p1.spec.ts --output ../work/p6-4-recheck-20261226/playwright` | exit 0；**29/29** | `playwright.log`、`playwright.exit.txt` |

与 developer 声明核对：`work/p6-4-fix-20261226/` 中 `vue-tsc.exit.txt=0`、`vitest.exit.txt=0`（98/98）、`vite-build.exit.txt=0`、`playwright.exit.txt=0`（29/29）、`regression-after.exit.txt=0`（10/10）与本轮独立复跑一致；修复前日志 2 项失败、8 项因定向筛选跳过（`desktop.spec.ts` 定向运行），失败断言与 F1/F2 修复目标对应。

### 5. 回归风险评估与范围限制

- P6-3 其余重点（零占位、总览/浮窗同源同口径、六事件、草稿保护、Ctrl+K 定位、m9 主动刷新、P6-2c 残余披露）未因本次 3 文件修复改变；对应测试与 E2E 独立复跑仍全部通过。
- 未原生验证项仍保留：真实托盘左键/浮窗页面（P6-4B 环境受阻）、真实 HKCU 自启动/登录重启、真实客户端、Release/非 Windows/视觉矩阵、P6 性能指标；本轮未重跑 Rust/原生 E2E/绑定导出（无 `src-tauri/` 或绑定改动）。
- P6-4B-01 仍维持原判（Minor/合同覆盖说明，归属后端搜索契约，不是 P6-3 前端缺陷）。

### 6. 增量写入清单

- 追加本报告章节；新增 `work/p6-4-recheck-20261226/`（`frozen-check.txt`、`changed-verification.txt`、`commands.txt`、`vue-tsc.*`、`vitest.*`、`vite-build.*`、`playwright.*`、`dist/`）。
- 未修改 developer 的 `work/p6-4-fix-20261226/`、旧审查证据或任何实现源码；当前 `git status --short` 仍为 71 条。
