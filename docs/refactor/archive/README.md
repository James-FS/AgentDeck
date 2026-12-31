# 历史记录索引

[回到当前重构导航](../README.md)。这里按阶段索引评审与复测，原文件、标题、截图和证据路径不搬移，以保留提交、Issue 和外部引用。每份报告只说明当时的版本及覆盖范围；包括退回、受阻和未运行，不代表阶段已签收。查签收以[验收记录](../acceptance.md)为准。

## 评审与复测

| 阶段 / 专题 | 原始记录 |
| --- | --- |
| P0 · 技术验证 | [静态复核](../review-p0.md) · [清单](../review-p0-checklist.md) · [实测](../review-p0-measured.md) |
| P1 · 视觉框架 | [复核报告](../review-p1.md) · [清单](../review-p1-checklist.md) · [截图](../review-p1-evidence/) |
| P2 · Codex 样板 | [初审](../review-p2-prototype.md) · [清单](../review-p2-prototype-checklist.md) · [复核](../review-p2-prototype-recheck.md) · [第三轮](../review-p2-prototype-round3.md) · [第四轮](../review-p2-prototype-round4.md) |
| P2 · 客户端发现和登记 | [共享契约](../review-p2-client-contract.md) · [适配器](../review-p2-client-adapters.md) · [适配器复测](../review-p2-client-adapters-recheck.md) · [扫描接线](../review-p2-multiclient-wiring.md) · [登记界面](../review-p2-client-registration-ui.md) |
| P2 · 库存契约与解析 | [共享库存](../review-p2-4a-contract.md) · [契约复核](../review-p2-4a-recheck.md) · [项目来源证明](../review-p2-4a-proof-recheck.md) · [解析器](../review-p2-4b-parser-slice.md) · [解析复测](../review-p2-4b-parser-recheck.md) · [后端接线](../review-p2-4b-backend-wiring.md) |
| P2 · 库存与插件界面 | [库存页](../review-p2-4b-inventory-ui.md) · [库存页复测](../review-p2-4b-inventory-ui-recheck.md) · [原生验证](../review-p2-4b-inventory-native.md) · [插件归属](../review-p2-4c-f46-owner-edges.md) · [插件界面](../review-p2-4c-f46-ui.md) · [库存缺口](../review-p2-f20-f21-f22.md) |
| P2 · 项目 Skills 与比较 | [Codex](../review-p2-5-codex-f19.md) · [Claude / Harness](../review-p2-5-claude-harness.md) · [比较核心](../review-p2-6-f18.md) · [Skills 界面](../review-p2-6-f18-ui.md) · [项目界面](../review-p2-6-f18-project-ui.md) · [插件 Skills](../review-p2-6-f18-plugin-skills-ui.md) |
| P2 · Plugin / MCP 比较 | [比较核心](../review-p2-6-f18-plugin-mcp.md) · [核心复测](../review-p2-6-f18-plugin-mcp-recheck.md) · [界面](../review-p2-6-f18-plugin-mcp-ui.md) |
| P3 · 安全修改与恢复 | [写入与恢复](../review-p3-1-core.md) · [第一次复测](../review-p3-1-core-recheck.md) · [第二次复测](../review-p3-1-core-r2.md) · [MCP 保存](../review-p3-2-mcp.md) · [历史与编辑](../review-p3-3a-ui.md) · [最终复核](../review-p3-3b-final.md) |
| P4 · 托管与分发 | [托管库核心](../review-p4-1-library.md) · [复测](../review-p4-1-library-recheck.md) · [分发核心](../review-p4-2-core.md) · [托管库界面](../review-p4-3a-ui.md) · [后续界面](../review-p4-3b-ui.md) |
| P5 · 用量分析 | [用量与额度](../review-p5-1-usage.md) · [采集解析](../review-p5-2-parsers.md) · [分析界面](../review-p5-3-ui.md) |
| P6 · 桌面整合 | [清单](../review-p6-checklist.md) · [生命周期](../review-p6-2-core.md) · [复测](../review-p6-2c-recheck.md) · [集成界面](../review-p6-3-ui.md) |
| P7 · 发行与性能 | [数据包与更新](../review-p7-1-core.md) · [打包](../review-p7-2-packaging.md) · [设置与打包校验](../review-p7-3-ui.md) · [性能与架构](../review-p7-performance-architecture.md) · [性能修复复测](../review-p7-10-recheck.md) |

## 交接快照与早期方案

- 项目工作空间从[初始交接](../handoff-agent-workspace.md)到[实机试用记录](../handoff-agent-workspace-live.md)；未决问题按当前版本重新核对，不从快照恢复旧安装。
- [早期总交接](../handoff-current.md)及[Cindy 四人提示词](../../cindy-refactor.md)用于追溯当时的环境与分工。现在如何接单、协作见[根指引](../../../AGENTS.md)。
- [A07–A16 等整合方案](../../ai/plans/README.md)记录早期目录与分支清点；[通用扩展提案](../extension-center-proposal.md)是设计背景，不是生产联网、第三方安装或发行的授权。
