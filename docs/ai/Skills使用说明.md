# AgentDeck Skills 使用说明

从[根指引的任务入口](../../AGENTS.md#按任务读取技能)选用技能，以下是对应的使用示例。项目技能存放在当前工作树的 `.agents/skills/<名称>/SKILL.md`。可在对话中点名技能并给出工作目录、目标和边界。若客户端没有自动发现技能，直接提供对应文件路径即可。

| 技能 | 适用情况 | 可直接使用的请求 |
| --- | --- | --- |
| [agentdeck-trace](../../.agents/skills/agentdeck-trace/SKILL.md) | 定位功能入口和调用方 | 用 agentdeck-trace 只读追踪手动刷新和重建分别调用哪些 Rust 函数。 |
| [agentdeck-ui-design](../../.agents/skills/agentdeck-ui-design/SKILL.md) | 桌面布局、交互与视觉核对 | 用 agentdeck-ui-design 对照用量分析前后截图，检查筛选范围和窄窗布局；只评审，不改界面。 |
| [agentdeck-review](../../.agents/skills/agentdeck-review/SKILL.md) | 独立审查与复测 | 用 agentdeck-review 对照指定基准审查窗口重建后的监听释放，单列未验证项。 |
| [agentdeck-file-safety](../../.agents/skills/agentdeck-file-safety/SKILL.md) | 导入、恢复、链接和写入 | 用 agentdeck-file-safety 审查解除链接时是否可能误删原目录，仅检查代码。 |
| [diagnosing-bugs](../../.agents/skills/diagnosing-bugs/SKILL.md) | 偶发故障、性能回退 | 用 diagnosing-bugs 分析重复刷新，区分重复事件和重复订阅。 |
| [grilling](../../.agents/skills/grilling/SKILL.md) | 关键规则未明确 | 用 grilling 推敲批量导入遇到同名资源时的处理方案，只讨论。 |
| [handoff](../../.agents/skills/handoff/SKILL.md) | 更换会话或负责人 | 用 handoff 整理脱敏交接，注明未跟踪文件、已验证范围和下一步。 |
| [agentdeck-multi](../../.agents/skills/agentdeck-multi/SKILL.md) | 用户明确要求多 Agent 执行 | 用 `$agentdeck-multi` 分别只读检查前端和后端的刷新逻辑，汇总差异。 |

## 使用边界

每个任务默认由单 Agent 执行。需要协作时，可直接说“这次请用多 Agent 协作”或调用 `$agentdeck-multi`。无需指定模型。授权仅对当前任务有效，审查、交接和讨论分工不会自动启动子 Agent。

先定位再决定是否需要诊断或审查。涉及真实文件写入时核对授权，测试使用合成样本。技能不扩大原任务权限。

审查和诊断共用[测试与验收](../development/测试与验收.md)的分级规则。只读审查指出已有证据和缺口，修复时优先复用原场景，独立复测按实际风险选择用例。

此清单对应主工作树。独立工作树维护自己的技能和规则。主目录新增技能不会自动同步到另一个会话。合并时逐项核对同名技能和正式设计引用，保留该分支已确认的约束。

[返回文档中心](../README.md)
