# P2-6 F18 Plugin/MCP UI 独立审查

日期：2026-12-24\
结论：**通过**

## 范围与静态审查

按任务卡仅审查 R19 UI、单测、原生 E2E 和能力矩阵更新。工作树为 `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`；`src-tauri/target` 不存在。保留了原有状态。

静态检查未发现明确的 R19 逻辑缺陷：Plugin 比较资格限定于 `plugins`/`Plugin`/Plugin entry；MCP 资格限定于 `mcp`/Mcp entry。候选按分页读取并按同名过滤，比较传 `resource_id`、详情操作使用 `binding_id`；Catalog 不满足比较资格。版本摘要相同但后端返回变化时，比较组件按 `changes` 是否为空显示 Differences，并有公开投影与 MCP 脱敏说明。能力矩阵明确插件 Skills 比较尚未接线，并把本 UI 标记为待独立复核。

## 独立验证结果

| 检查 | 结果 |
| --- | --- |
| 冻结清单 6 项 SHA-256 | 验证前全部匹配；审查未改这些文件 |
| `git status --short --branch` / 基准 | 符合目标分支与 HEAD；`src-tauri/target` 不存在 |
| `node --check tests/e2e/inventory-native.mjs` | 退出码 0 |
| `npm.cmd exec -- vue-tsc --noEmit`（`src/`） | 退出码 0 |
| 定向 Vitest：`npm.cmd test -- --config <work>/vitest.config.mts --configLoader runner tests/unit/inventory.spec.ts tests/unit/skills.spec.ts tests/unit/translations.spec.ts` | 退出码 0；3 个文件、22 项测试通过 |
| `cargo build --offline --locked`（隔离 `CARGO_TARGET_DIR=<work>/cargo-target`，MSVC 用户工具链） | 退出码 0；仅有缺少 MSVC PDB 的链接警告 |
| 单次隐藏原生 WebView2 E2E：`node tests/e2e/inventory-native.mjs --compare-plugin-mcp` | 退出码 0；插件私有文件变化/相同摘要、同内容控制、Changed 清理、Catalog 排除及 MCP Stdio/Http 脱敏比较通过 |
| E2E 输出与独立产物核对 | E2E 报告源 SHA-256/size/mtimeNs 不变、外部 HTTP 请求 0、私有值及其哈希命中 0。IPC、SQLite、stdout/stderr、page errors、WebView console 产物位于 `work/review-p2-6-f18-plugin-mcp-ui-luna-20261224-1/cargo-target/native-inventory-riUVR4/` |
| 冻结清单与目录安全 | 验证后 6 项哈希全部匹配；`src-tauri/target` 仍不存在 |

日志目录：`work/review-p2-6-f18-plugin-mcp-ui-luna-20261224-1/`。保留此前日志，并将本轮输出另存为 `vitest-rerun.log`、`cargo-build-rerun.log`、`native-e2e-rerun.log`。本轮未修改 `src-tauri/**`、被审实现、测试或能力矩阵。

## 未覆盖限制

本轮覆盖隔离 Windows/MSVC debug build 与一次隐藏 WebView2 compare-plugin-mcp 流程；未覆盖 Release、其他平台及完整视觉矩阵。E2E 内合成哨兵随机生成并在全部持久化/控制台产物检查原文及 SHA-256 零命中，源清单一致、外部请求为零。结合单测和静态契约核查，R19 UI 本轮通过；该结论不外推为整个 F18 或 P2 阶段通过。
