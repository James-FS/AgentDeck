# P2-6 F18 插件提供 Skills 比较 UI 独立审查

日期：2026-12-24\
结论：**通过**（本次插件提供 Skills 比较 UI 增量）

## 边界与静态审查

目标工作树为 `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。`src-tauri/target` 不存在；未修改被审文件或 `src-tauri/**`。

比较资格包含 Plugin 来源的 Skills 页面，同时保留 Project Skills、已安装 Plugin 和 MCP 的既有条件；Catalog 仍不允许比较。候选查找沿用当前 kind、origin、scope 和偏好筛选，并跨页精确匹配名称。比较调用使用 `resource_id`，详情跳转使用 `binding_id`；相同资源身份的副本不能互比。Skill 详情保留 F46 owner Plugin 按钮。关闭、切换和错误路径会清除旧差异。能力矩阵将插件提供 Skills 比较 UI 列为本轮待复核，不提前宣称通过。

## 独立验证

| 检查 | 结果 |
| --- | --- |
| 冻结清单 4 项 SHA-256 | 验证前后均匹配 |
| 定向 Vitest：`tests/unit/inventory.spec.ts` | 退出码 0；17 测试通过 |
| `npm.cmd exec -- vue-tsc --noEmit` | 退出码 0 |
| `node --check tests/e2e/inventory-native.mjs` | 退出码 0 |
| 隔离 `cargo build --offline --locked` | 退出码 0 |
| 单次隐藏原生 `--compare-plugin-skills` E2E | 退出码 0；三份插件 Skill 路径、实际行差异/准确 SHA-256、owner 链接、相同内容比较及 Changed 清理通过 |
| E2E 数据与安全检查 | 源 SHA-256/size/mtimeNs 不变；外部 HTTP 请求为 0；私有合成值及 SHA-256 零命中。IPC、SQLite、stdout/stderr、WebView console/page error 证据位于 `work/review-p2-6-f18-plugin-skills-ui-luna-20261224-1/cargo-target/native-inventory-mkHaxw/` |
| 目录边界 | `src-tauri/target` 不存在；`src-tauri/**` 没有已跟踪改动 |

日志保存在 `work/review-p2-6-f18-plugin-skills-ui-luna-20261224-1/`：`vitest.log`、`vue-tsc.log`、`node-check.log`、`cargo-build.log`、`native-e2e.log`。本轮仅覆盖隔离 Windows/MSVC debug 构建和指定单次原生流程；未覆盖 Release、其他平台及视觉矩阵。结论仅适用于插件提供 Skills 比较 UI 增量，不外推为整个 F18/P2 通过。
