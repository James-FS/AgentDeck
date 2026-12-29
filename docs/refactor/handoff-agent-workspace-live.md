# AgentDeck 交接｜工作空间扩展与实机试用

**2026-12-29 20:49（UTC+8）补充**　已在 `main@c33cf2a` 上实现一体化标题栏、侧栏采集详情和绿色叠片图标。用户要求在本机试用，已切换至[当前构建](../../work/shell-ui-20261229/preview/AgentDeck.exe)，并在总览验证真实数据和时间弹层。此条覆盖后面的旧版路径，勿并行启动。见[验收](acceptance.md#p7-ui-窗口与采集状态--2026-12-29)和[界面规范](../../.agents/skills/agentdeck-ui-design/SKILL.md)。本轮尚未提交，含新增的 `src/app/WindowActions.vue`。

**2026-12-29 20:09（UTC+8）补充**　第三批项目工作空间已完成，含空目录登记焦点和项目内同名 Claude Code 技能联接的扫描修复。用户确认登记本仓库后，已在[当前试用程序](../../work/project-ui-20261229/workspace/AgentDeck.exe)打开真实工作空间。下方旧版和本轮的 preview、live 路径都已被取代，不要并行运行。三批修改仍在 `main@03dc0e9` 的工作树中。见[项目验收](acceptance.md#p7-ui-项目工作空间--2026-12-29)、[45 组截图](../../work/project-ui-20261229/review.html)和[项目界面规范](../../.agents/skills/agentdeck-ui-design/SKILL.md#项目工作空间)。

**2026-12-29 19:33（UTC+8）补充**　已在第一批未提交成果上完成 [Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第二批 Skills、Plugins、MCP 和托管库。[第二批试用程序](../../work/resource-ui-20261229/preview/AgentDeck.exe) 已在第一批正常退出后启动，沿用本机数据并打开 Skills。以此条为准，后文试用程序均为历史版本，勿并行启动。继续前核对进程路径、分支与工作树，阅读[资源列表与详情规范](../../.agents/skills/agentdeck-ui-design/SKILL.md#资源列表与详情)、[40 组对照](../../work/resource-ui-20261229/review.html)及[复测记录](acceptance.md#p7-ui-资源工作区--2026-12-29)。两批修改均未提交。

**2026-12-29 18:51（UTC+8）补充**　`main@03dc0e9` 上完成 [Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第一批，见[验收](acceptance.md#p7-ui-用量与总览--2026-12-29)和[截图对照](../../work/usage-ui-20261229/review.html)。原试用版经应用内退出，已按用户授权启动[当前试用版](../../work/usage-ui-20261229/preview/AgentDeck.exe)，沿用同一本机数据目录。本轮未提交。继续前先核对当前进程路径和工作树，避免并行打开两个试用版。后续批次待反馈。

**2026-12-29 16:10（UTC+8）补充**　工作树已在下方基线上完成一轮全页 UI 优化，未切换正在运行的旧实例。继续前请读 [P7-UI 验收](acceptance.md#p7-ui-工作台改版--2026-12-29) 和 [界面技能](../../.agents/skills/agentdeck-ui-design/SKILL.md)。本机留有 [改版对照](../../work/desktop-ui-20261229/review.html) 和 [新版试用程序](../../work/desktop-ui-20261229/preview/AgentDeck.exe)。请先按路径区分版本。两个试用版共用正式数据目录，勿并行启动。

2026-12-29 13:20（UTC+8） · Windows x64 · `D:\Code\AgentDeck` · `main` · `6dc6e9dcb1760a23979ef21deadb7822dbcdd81e`

**接手状态**　A1–C2 已按批准范围实现。Claude Code 可选插件清单导致扫描中断的问题已修复。修复版已用本机数据启动，确认资源快照和用量记录入库，并停在总览。下一轮按用户在新对话提供的实测反馈继续优化。

## 新对话启动消息

> 请在 `D:\Code\AgentDeck` 接手续做。先读 `AGENTS.md` 和 `docs/refactor/handoff-agent-workspace-live.md`，核对当前分支、HEAD 与未提交源码，再按我这轮给出的实测反馈优化。保留现有 UI 和工作树成果。开发回归使用隔离目录与合成数据，实机测试按我本轮指示执行。修复根因并记录复验结果。

## 工作树与实机版本

- 起草前确认只有当前 `main` 工作树，42 个已跟踪改动，113 个未跟踪条目，暂存区为空。未跟踪内容含扩展源码、生成所需输入、技能与记录。接手时读当前工作树，用 `git worktree list`、`git status --short --branch`、`git rev-parse HEAD`、`git diff --cached --name-only` 复核现场。原 UI 修改和本轮功能交叉在同一些文件，保留两者。
- 用户当前试用的是 [修复后的 AgentDeck.exe](../../work/claude-optional-manifest-20261229/live/AgentDeck.exe)。它以 `dev.agentdeck.app` 和 `%LOCALAPPDATA%\AgentDeck-v2` 启动，已确认识别 3 个客户端并写入资源快照及用量索引。上次启动时已从总览验证页面打开。接手时按可执行文件路径确认正在运行的版本。 [实机修复验收](acceptance.md#claude-code-可选插件清单兼容修复--2026-12-29)
- `work/` 中的二进制、截图和测试日志是本机证据。复建实机版时复制当前源码和前端构建产物到隔离副本，再沿用正式标识和数据目录配置。需要切换版本时，从 AgentDeck 设置的「退出应用」正常退出旧实例，再启动新构建。 [发布配置样板](../../src-tauri/packaging.ps1) · [开发指南](p7-developer-guide.md)

## 已交付范围与复验入口

| 任务与依据 | 交付和关键位置 |
|---|---|
| A1 · F19、D6、D26、D37 | 项目工作空间支持 Markdown 多选绑定、分类排序、安全预览、重定位及解绑。数据库 v10 存关联，项目移除随之清理关联。 [文档后端](../../src-tauri/src/resources/documents.rs) · [项目页](../../src/features/agents/Agents.vue) |
| A2 · F14、D7、D9 | Codex 与 Claude Code 指令静态发现，按实例和目录解释候选、遮蔽、字节上限及引用。DeepSeek Harness 保留手工关联。 [适配入口](../../src-tauri/src/agents/instructions.rs) · [指令页](../../src/features/resources/InstructionsView.vue) |
| A3 · F28、F30、F34、D16–D18 | 会话性能明细、实测覆盖率和计时缺失说明。按来源与会话联合定位。 [查询](../../src-tauri/src/usage/query.rs) · [性能面板](../../src/features/usage/SessionPerformance.vue) |
| B1 · F8、F25、F26、D11 | 普通 Markdown 单文件差异确认、备份、保存及恢复。确认值绑定路径、身份和版本。外部文件和链接提供只读预览。 [写入协议](../../src-tauri/src/resources/write.rs) · [文档编辑器](../../src/features/agents/DocumentEditor.vue) |
| B2 · D7、D28、D31 | 片段组合、应用差异确认、模板和目标版本跟踪、静态字节开销分析。应用关联随 SQLite v11 保存。 [模板后端](../../src-tauri/src/resources/instruction_templates.rs) |
| C1 · D2、D4、D16 | 展示 Codex 最近完成的可测速记录，缺计时依据时显示最近用量与原因。 [最近用量面板](../../src/features/usage/RecentPerformance.vue) |
| C2 · D6、D27 | Skill、MCP 与文档模板的只读配置影响预览，按目标实例和项目展示状态及全局影响。 [配置方案](../../src/features/agents/AgentProfile.vue) |
| 实机兼容修复 · F1、F14、F28、D7、D9、D17 | Claude Code 安装记录必须先通过实例缓存边界校验。缺少可选清单时略过依赖清单的条目，继续库存和用量采集。已有清单的路径、权限、格式错误仍按原契约报告。 [插件适配](../../src-tauri/src/agents/claude/plugins.rs) · [隔离回归](../../src-tauri/src/resources/tests.rs) |

项目资源按登记 ID 筛选，用量按登记根路径精确匹配。日志的 `cwd` 作为统计数据。静态指令发现、配置状态和运行时加载各自举证。数据库用量索引只保存统计元数据。 [进度](progress.md#工作空间扩展-a1c2--2026-12-29) · [批准范围](decisions.md#agent-工作空间扩展--2026-12-29)

## 已验证与待验收

- **最新 Rust**　Windows 隔离副本 `work/claude-optional-manifest-20261229/src-tauri` 中，`cargo fmt --check`、`cargo test --offline --locked`（185/185）、`cargo clippy --offline --locked --all-targets -- -D warnings` 通过。实机版在该副本的 `live/src-tauri` 用 `cargo build --offline --locked --release --features custom-protocol` 构建。缺清单复现先失败，修复后同一用例完成资源扫描和用量索引。 [隔离证据](../../work/claude-optional-manifest-20261229/)
- **前端与复审**　扩展在 `work/agent-workspace-20261229/src` 的构建、Vitest 131/131 和 Edge Playwright 41/41 通过。Rust 生成 TS 绑定已核对。A1、Codex 样板及后续关键逻辑有隔离复审。截图覆盖中英文、明暗、玻璃、窄窗和 DPR 1.5。 [命令、截图与独审](acceptance.md#工作空间扩展-a1c2--2026-12-29)
- **原生交互待验**　WebView2 冒烟和 Windows 文件选择器取消已通过。实际选取 Markdown 后连走绑定、预览和解绑仍需原生复验，自动化未能定位文件名控件。Windows 125%/150% 系统缩放及完整托盘交互也仍待实测。优先用隔离合成目录完成这些复验。 [原生证据边界](acceptance.md#工作空间扩展-a1c2--2026-12-29)
- **后续证据与审批**　C1 的生成中速度需要可配对的请求标识、事件时间和 Token 增量。静态开销目前只计可解释字节。P7 仍待产品负责人签收，Q1 保留 **420 MiB** 完整进程树工作集门槛和此前未达标结论。 [扩展方案](agent-workspace-proposal.md) · [正式方案](design.md) · [Q1 交接](handoff-q1.md)

下一轮以用户的实测反馈决定优先级。先比对试用版与当前源码，用合成样本复现，再做最小修正并更新 [进度](progress.md)、[决策](decisions.md) 和 [验收](acceptance.md)。新增界面沿用 [AgentDeck UI 设计规范](../../.agents/skills/agentdeck-ui-design/SKILL.md)。主动联网测速、费用估算、跨端批量应用和发布仍需另行批准。真实配置、会话、凭据与原始日志保留在本机原处，交接只使用脱敏状态与证据。
