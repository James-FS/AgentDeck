# P2 F20 / F21 / F22（关联 F39）Inventory UI 独立审查

日期：2026-12-24\
结论：**通过**（本次 F20/F21/F22/F39 UI 增量）

## 边界与静态审查

目标工作树为 `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`；`src-tauri/target` 不存在。未修改业务实现、测试或 `src-tauri/**`。

静态核对确认：非 Catalog 视图显示 Favorite/Self-made 筛选与详情切换；列表和比较调用使用当前筛选值，Catalog 下禁用这两项；偏好调用以 resource ID 为键并在成功后更新本地展示，错误进入 actionError。筛选与来源彼此独立。Builtin/CacheOnly 在 origin 为 null 时不被纳入默认列表，仍可通过来源选项筛选；Disabled 状态未被过滤。

## 独立验证

| 检查 | 结果 |
| --- | --- |
| 冻结清单 4 项 SHA-256 | 验证前后均全部一致 |
| 定向 Vitest：inventory、translations | 退出码 0；2 文件、21 测试通过 |
| `npm.cmd exec -- vue-tsc --noEmit` | 退出码 0 |
| `node --check tests/e2e/inventory-native.mjs` | 退出码 0 |
| 隔离 `cargo build --offline --locked` | 退出码 0；MSVC PDB 缺失链接警告，不影响构建 |
| 单次隐藏原生 `node tests/e2e/inventory-native.mjs --preferences-and-origins` | 退出码 0；真实切换、独立筛选、刷新/重启、SQLite resource key/origin、Catalog 排除、Built-in 默认排除及显式筛选通过 |
| E2E 安全与一致性 | 源 SHA-256/size/mtimeNs 前后不变；外部 HTTP 请求为 0；私有合成值及 SHA-256 零命中。SQLite、IPC、stdout/stderr、WebView console 与 page error 产物见下方目录 |
| 目录边界 | `src-tauri/target` 不存在；`git status --short -- src-tauri` 仅显示已有未跟踪目录，没有被修改文件 |

全部本轮输出写入 `work/review-p2-f20-f21-f22-luna-20261224-1/`，原生日志和持久化证据位于 `cargo-target/native-inventory-LCQOzV/`。包括 `vitest.log`、`vue-tsc.log`、`node-check-rerun.log`、`cargo-build.log`、`native-e2e.log`。

本轮验证限定于隔离 Windows/MSVC debug 构建及单次指定原生流程，不包含 Release、其他平台、全量前端或视觉矩阵，也不重跑 R19 E2E。结论仅适用于本任务所列 UI 增量，不外推为整个 P2 通过。
