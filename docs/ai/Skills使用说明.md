# AgentDeck Skills 使用说明

**简单任务直接处理。** 查刷新按钮调用哪个函数、改一处文案或间距、修复原因明确的局部问题，通常无需项目 Skill。定位路径和关键取舍见[开发流程](AI开发流程.md)。验证按[实际影响](../development/测试与验收.md)选择。

按[任务入口](../../AGENTS.md#按任务读取技能)选择最相关的一项。出现独立风险时再补读，例如审查恢复逻辑需核对文件安全，修改恢复按钮文案则无需读取写入规程。

| 技能 | 请求示例 | 使用边界 |
| --- | --- | --- |
| [agentdeck-ui-design](../../.agents/skills/agentdeck-ui-design/SKILL.md) | 优化用量筛选和窄窗布局。 | 只查相关页面或控件，正式验收另查原生验证。 |
| [agentdeck-file-safety](../../.agents/skills/agentdeck-file-safety/SKILL.md) | 检查解除分发会不会误删源目录。 | 只读检查不写入，验证用隔离样本。 |
| [diagnosing-bugs](../../.agents/skills/diagnosing-bugs/SKILL.md) | 判断重复刷新来自重复事件还是重复订阅。 | 已有证据充分时不重复实验。 |
| [agentdeck-review](../../.agents/skills/agentdeck-review/SKILL.md) | 独立复核窗口重建后的监听释放。 | 日常自检按影响选测，不能代替规定的独审。 |
| [handoff](../../.agents/skills/handoff/SKILL.md) | 给下一个会话交接当前进度。 | 交接复用已有证据，不扩大授权。 |
| [agentdeck-multi](../../.agents/skills/agentdeck-multi/SKILL.md) | 用 `$agentdeck-multi` 分别只读检查前后端刷新逻辑。 | 仅当用户明确要求本次多 Agent 执行时启用。 |

## 使用边界

默认单 Agent。审查、交接和讨论分工不会启动子 Agent。工作树各自维护技能和规则，未自动发现时可指定当前树的 `.agents/skills/<名称>/SKILL.md`。

[返回文档中心](../README.md)
