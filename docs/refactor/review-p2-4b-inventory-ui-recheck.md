# P2-4b Plugins/MCP 库存 UI R1 修复独立复审

日期：2026-12-20\
目标工作树：D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie\
分支 / HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`\
复审基线：`docs/refactor/review-p2-4b-inventory-ui.md`

## 结论

**通过：上一轮唯一退回项已修复。** `Inventory.vue` 给 `loadProjects()` 使用独立递增 revision，并在处理成功或失败结果前拒绝旧请求响应。新单测以 deferred promise 先完成登记后的项目列表，再完成初始列表，断言新增项目仍可选。本轮额外 reviewer probes 覆盖旧成功响应晚于新错误，以及旧错误响应晚于新成功的次序，均确认较旧响应不能替换新列表或错误状态。

结论限项目列表竞态修复，不作为 Plugins/MCP 原生集成或整个 P2 验收。

## 代码和回归核对

`src/features/resources/Inventory.vue:36,108–114,130–142,150`：独立 `projectsRevision` 在每次读取前递增；`listProjects()` 返回后先比较 revision，再处理错误或覆盖 `projects`。页面打开和登记成功都会使用同一函数，因此较早请求无论成功或失败都不能覆盖较新的响应。

`src/tests/unit/inventory.spec.ts:148–181` 的新回归使用两个 deferred promise，确认登记后查询先返回时，新项目留在 scope 选项中；最后才 resolve 初始请求，检查已有和新登记项目仍显示。这一断言能捕获上一轮复现的覆盖缺陷。

## 独立 reviewer probes

在隔离 checkout 测试副本中追加了两个 reviewer-only probe，没有改动目标源码/测试：

- 初始 `listProjects()` 挂起；用户登记成功，后续 `listProjects()` 返回数据库错误；随后让旧初始成功结果晚到。断言后续错误仍显示，旧列表不会出现在 scope 选项。
- 初始 `listProjects()` 挂起；登记后列表成功并显示新增项目；随后让旧初始错误晚到。断言不出现旧错误，新增项目仍可选。

`npm.cmd test -- --config <reviewer>/checkout/src/vitest.config.ts --configLoader runner tests/unit/inventory.spec.ts -t "reviewer probe"` exit 0，2/2。日志：`logs/reviewer-race-probes-final.log`。

## 独立验证

本轮 checkout、npm cache、build 输出和日志位于新隔离目录：

`work/review-p2-4b-inventory-ui-recheck-20261220-reviewer-18/`

环境：Node `v24.22.3`、npm `11.19.1`。依赖与执行输出均限定在 reviewer 副本；未操作桌面或系统键盘，也未复用 Sol 证据目录。

| 命令 | 结果 | 日志/产物 |
| --- | --- | --- |
| `npm.cmd ci --cache <reviewer>/npm-cache` | exit 0 | `logs/npm-ci.log` |
| `npm.cmd test -- --config <reviewer>/checkout/src/vitest.config.ts --configLoader runner` | exit 0，6 files / 35 tests passed | `logs/vitest-full.log` |
| `npm.cmd run build -- --config <reviewer>/checkout/src/vite.config.ts --configLoader runner --outDir <reviewer>/vite-dist` | exit 0；包括 `vue-tsc --noEmit` 和 Vite production build | `logs/typecheck-build.log`、`vite-dist/` |
| 两个 reviewer deferred-response probes | exit 0，2/2 | `logs/reviewer-race-probes-final.log` |

Vite 提示隔离 `outDir` 在项目根外且不会被清空；构建完成成功，产物写入本轮独有的空目录。

## 局限

单测和 reviewer probes 使用 mock IPC，不能证明 Tauri IPC/SQLite 原生链路。未运行桌面 WebView、Playwright 或视觉矩阵；本轮只确认 UI 对异步 `listProjects()` 响应的竞态处理。实现和 Lead 文档未修改，上一轮报告及其证据完整保留。
