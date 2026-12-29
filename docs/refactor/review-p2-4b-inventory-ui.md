# P2-4b Plugins/MCP 库存 UI 独立复审

日期：2026-12-20\
目标工作树：D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie\
分支 / HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`

## 结论

**退回一个狭窄的 UI 状态竞态；其余本轮审查项通过。** 用户显式登记项目成功后，界面会再次调用 `listProjects()`，但初次页面加载的并发 `listProjects()` 没有过期响应保护。若初次读取较晚返回，它会覆盖登记后的较新项目数组，刚登记项目从范围筛选器消失。隔离 reviewer probe 已复现。建议修复这项项目列表竞态并加回归断言后复核；不要求修改 Rust、命令、bindings 或增加原生 IPC E2E。

## 逐项审查

| 项目 | 判定 | 证据 |
| --- | --- | --- |
| 命令 wrapper 与查询种类 | **通过** | `Inventory.vue:63–80` 使用生成的 `commands.listInventory`。Plugins 页在 `Plugin` 与 `Catalog` 间独立查询，MCP 页固定查询 `Mcp`；查询带 trimmed keyword、origin、scope、offset，并显式关闭 favorite/authored 筛选。后端 `Query` 的 `origin: null` 默认排除 Builtin/CacheOnly、`kind: null` 默认排除 Catalog，因此“普通”默认项语义吻合。 |
| 搜索、来源、范围及分页 | **通过** | origin 选择值原样进入生成 query，scope 的项目值转换为 `{ Project: id }`；项目选项来自 `listProjects()`。分页使用后端 `next` offset 与本地前页栈。源筛选在原有单测中没有断言，本轮 reviewer probe 补充确认选择 `Builtin` 后发出 `origin: 'Builtin'`，默认查询为 `origin: null`。 |
| Binding 身份与详情 | **通过** | 列表 key、选中状态和详情命令均按 `binding_id`，`getInventoryEntry(bindingId)` 加载详情。`listRevision`/`detailRevision` 防止旧列表或旧详情响应覆盖新选择；现有 stale detail 测试覆盖旧详情晚到且新详情失败的情况。 |
| 项目边界与显式登记 | **失败：项目列表过期响应竞态** | `Inventory.vue:108–111` 的 `loadProjects` 每次直接覆盖 `projects.value`；`Inventory.vue:147` 启动初次异步读取，`registerProject` 成功后又在 `126–141` 调用 `loadProjects`。两次请求无顺序保护。隔离 probe 先挂起初次响应、显式提交登记并取得新项目，再释放旧响应；旧数组随后覆盖新数组，已成功登记的项目从范围下拉消失。未出现数据库变更或虚构项目；修复只需避免过期项目列表结果覆盖较新的读取，并在单测中固定此顺序。 |
| Unknown、错误、加载及空状态 | **通过** | Unknown state、source、scope 和 transport 都用中英文翻译显示。列表和详情有 loading/status 与错误/alert；空结果显示空状态，不会渲染演示条目。登记失败保留输入路径与错误；登记成功清空输入并重读项目。 |
| owner/components | **通过** | MCP owner、Plugin owner 和组件列表只读取 `getInventoryEntry` 返回的 `detail.owner`/`detail.components`；无后端关联时展示 Unknown 或“无已记录组件”，没有从列表或本地名称推断归属。 |
| 演示数据隔离与路由 | **通过** | `Resources.vue:16–30` 仅在 Plugins/MCP 分支渲染 `Inventory`，Skills/其他旧演示页仍走 demo。`App.vue:51` 不在 Plugins/MCP 页显示 demo footer；无 Tauri 时库存页仅显示桌面端提示且不生成条目。Overview 与 Skills 演示没有被本轮页面接入移除。 |
| 标签与中英文 | **通过** | 过滤输入有 `aria-label`，可提交表单字段有名称，列表按钮使用 `aria-pressed`；库存状态、错误、筛选和空状态均提供中英文文案。 |
| 单测断言强度 | **部分通过** | `inventory.spec.ts` 覆盖 Installed/Catalog 分离、binding 详情、后端分页、搜索、项目筛选与显式登记、登记失败保留路径、owner/components、Unknown、loading/error/empty、浏览器无伪数据及 stale detail。未原生集成验证；源筛选原有测试缺口由隔离 reviewer probe 补足。初始 `listProjects` 与登记后列表的乱序覆盖未被交付测试捕获，正是本次退回项。 |

## 独立验证

隔离副本、`node_modules`、npm cache、Vite build 输出和日志均位于：

`work/review-p2-4b-inventory-ui-20261220-reviewer-15/`

环境：Node `v24.22.3`、npm `11.19.1`。`npm ci` 在隔离副本 exit 0。Vitest 初次尝试指定不存在的 `vitest.config.mts`，因配置路径错误 exit 1（`logs/vitest.log`）；改用副本内实际配置 `vitest.config.ts` 后复跑 exit 0，6 files / 34 tests passed（`logs/vitest-verified.log`）。`npm.cmd run build -- --config <isolated>/checkout/src/vite.config.ts --configLoader runner --outDir <isolated>/vite-dist` exit 0，包含 `vue-tsc --noEmit` 与 Vite production build（`logs/typecheck-build.log`）。

隔离 reviewer probes 共 2 项且 exit 0（`logs/reviewer-probes.log`）：一个断言 origin query 参数；另一个刻意断言并复现“旧 listProjects 响应覆盖已登记项目列表”的失败行为。因此该 probe 的退出 0 表示竞态被稳定复现，不代表竞态通过。

未运行桌面前台、系统输入、Playwright 或原生 Tauri E2E；也未访问真实用户配置。这里的 Vitest 使用 mock IPC，不作为后端/SQLite 集成证据。实现和 Lead 文档未修改；原有证据未清理或覆盖。

## 复核边界

退回项只涉及 UI 中 `listProjects()` 响应竞态。Plugins/MCP 页面仍通过后端查询契约驱动，并未以 mock demo 数据代替真实页面逻辑；本轮没有验证 Astra 后端接线的原生端到端行为。其余明确 UI 契约和自动化验证通过，但不据此外推整个 P2-4b 或 P2 验收。
