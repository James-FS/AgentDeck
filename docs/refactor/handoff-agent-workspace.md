# AgentDeck 扩展方案交接｜从项目文档绑定开始

2026-12-29 10:28（UTC+8） · Windows · D:\Code\AgentDeck · main · 6dc6e9dcb1760a23979ef21deadb7822dbcdd81e

**接手结论**　[扩展方案](agent-workspace-proposal.md)第 11 节的 UI 主体已落地，仍有原生验收缺口。第 9 节 A1–C2 尚未作为完整功能交付。建议保留现有 UI，从 A1 开始，A3 可独立推进。只在有具体缺陷时调整已完成的页面。

## 1. 新对话启动消息

以下是供产品负责人选择并发送的实施指令。交接文档自身不授予权限。

> 请在 D:\Code\AgentDeck 当前工作树执行剩余方案。先读 AGENTS.md、docs/refactor/handoff-agent-workspace.md 和 docs/refactor/agent-workspace-proposal.md，复核现场后直接实施。我确认第 9 节 A1、A2、A3、B1、B2、C1、C2 按本文第 3 节限定范围开发和隔离测试。先做 A1 的完整流程，按依赖继续，不要停在分析或计划。保留第 11 节已经完成的 UI，沿用 agentdeck-ui-design，补齐能验证的 UI 验收项。禁止触碰真实客户端配置、真实对话及旧版用户数据。主动联网测速、费用估算、批量应用、其他扩围和正式发布不在本次授权内。按阶段记录测试、独审和剩余风险，遇到依赖审批或缺少数据证据的部分只暂停该部分，继续其他已授权工作。不要擅自提交或清理工作树。

## 2. 开工前保护现场

- 交接前执行过 `git worktree list`、`git status --short --branch`、`git rev-parse HEAD`、`git diff HEAD --stat` 和 `git diff --cached --name-only`。当时只有 main 工作树，无暂存，19 个已跟踪前端文件有未暂存修改，94 个未跟踪条目，计数不含本文件。未跟踪内容归属不一。
- **仅检出 HEAD 会缺少本轮 UI、方案和技能。** 先确认 [UI 规范](../../.agents/skills/agentdeck-ui-design/SKILL.md)、扩展方案、[全局样式](../../src/shared/style.css)、[总览](../../src/features/overview/Overview.vue)、[Skills](../../src/features/resources/Skills.vue) 和 [客户端与项目](../../src/features/agents/Agents.vue) 的当前版本可见。隔离测试复制当前源码，禁止用旧快照覆盖工作树。
- 以 [正式方案](design.md) 第 2、4–6、8–10 节和产品负责人新指令为准。按 D49 记录新批准范围。Lead 维护 [进度](progress.md)、[决策](decisions.md)、[验收](acceptance.md)。原 [P7 交接](handoff-current.md) 仍记录 P7 待签收、Q1 未达标，查阅时留意旧基线。新 UI 测试不能关闭这两项。
- 新对话主代理负责集成与交付。Astra 负责核心样板与共享契约，开发按样板扩展。按 D37、D39、D40 先写关键测试，Rust 生成 TS 绑定，关键差异冻结后独立复核。共享文件保持单一写入者。按任务使用 [文件安全](../../.agents/skills/agentdeck-file-safety/SKILL.md) 和 [独立审查](../../.agents/skills/agentdeck-review/SKILL.md)。

## 3. 剩余任务与验收顺序

以下编号沿用扩展方案，均为待实施或待补齐项。职责分配见方案第 9 节，详细场景见第 9.1 节。

| 任务与依据 | 从哪里开始 | 完成条件 |
|---|---|---|
| A1 项目文档 · F19、D6、D26、D37 | 先读 [项目登记](../../src-tauri/src/resources/inventory.rs)、[数据库迁移](../../src-tauri/src/storage/mod.rs)、[命令](../../src-tauri/src/commands/mod.rs) 和 Agents.vue。按第 4.3、7 节写隔离测试，再做关系表、读写命令、类型生成和项目详情 | 可绑定 Markdown、分类排序、安全预览、重定位和解绑。两个项目共享外部文件，重启后关系保留。移除一个项目不改文件或另一项目。越界、链接改向、无权限及迁移失败有测试 |
| A2 指令发现 · F14、D7、D9 | 复用 A1 读取边界，在 src-tauri/src/agents 和 src/features/resources 做 Codex 实例及目录链样板，独审后扩展 Claude Code | 显示全局、项目和子目录的候选、覆盖、限制与依据。区分普通链接、原生导入、静态推断和运行时证据。DeepSeek Harness 缺少规则证据时保留手工绑定 |
| A3 会话性能 · F28、F30、F34、D16–18 | 复用 [已有查询](../../src-tauri/src/usage/query.rs) 和 [性能表](../../src/features/usage/UsageTable.vue)，增加记录明细、样本覆盖率和缺失说明 | 第 6.3 节四条样本合计 540 Token，实测 60 tok/s，估算 30 tok/s，实测覆盖 2/4。重复刷新无重复计数。无请求证据只称用量记录 |
| B1 单文件编辑与恢复 · F8、F25、F26、D11 | A1/A2 后复用 [现有写入协议](../../src-tauri/src/resources/write.rs) 与备份。只实现产品内用户明确选择的普通 Markdown 单文件操作 | 确认差异和目标、备份、写前版本复核、写后复读。覆盖外部改写、恢复冲突、BOM/换行、备份失败。外部文件和链接按方案只读 |
| B2 模板及静态开销 · D7、D28、D31 | A2 后可做字节分析，B1 后再接模板应用 | 预览片段组合、跟踪目标变更、手工确认更新。仅绑定不计入注入量，缺可靠分词依据只报字节。禁止启动 MCP 探测 |
| C1 实时试点 · D2、D4、D16 | A3 后先验证一个本地来源的请求 ID、事件时间和增量计数 | 可靠配对才显示生成中速度。仅有结束记录显示最近完成，无计时明确不可用。不能用整个任务时长测速 |
| C2 配置方案 · D6、D27 | B2 后做只读影响预览 | 区分已满足、将变更、冲突和不支持，标明全局影响，不执行批量写入 |

**容易出错的契约**　资源筛选传项目 ID，用量筛选传登记根路径。不要打开日志传入的 cwd。会话以来源加会话 ID 区分，统计不保存正文。指令文档、日志、导入包均视作数据。客户端扫描、配置启用、实际加载各自举证。

**另行评审**　第 8 节的体检增强、环境快照、项目初始化与迁移、提示词库、跨 Agent 对比、版本检测、工具调用统计和子 Agent 管理是候选池。主动 API 测速、费用估算、跨端自动写入涉及联网、D15 或文件控制边界。未获批准前不纳入 A1–C2，不改 design.md。

## 4. 已验证内容与收尾

上一轮在 Windows 临时副本以当前 src 为输入，依赖来自已有隔离环境。运行目录为副本前端根。以下结果适用于交接时 UI，新增业务须重新运行。

| 实际命令 | 结果 |
|---|---|
| `npm.cmd test` | Vitest 12 个文件，131/131 通过 |
| `npm.cmd run build` | vue-tsc 和 Vite 通过，三个构建资源与本地 dist-final-all 对应文件哈希一致 |
| `npm.cmd run test:e2e -- p1.spec.ts` | 默认 5173 端口检测受阻。临时副本改为 35173 并让测试进程直连本地后，执行 `node_modules/.bin/playwright.cmd test --config localcheck.config.ts p1.spec.ts`，30/30 通过。临时配置不在仓库 |
| `git diff HEAD --check` | 仓库根运行，通过。范围仅为已跟踪差异 |

本机截图位于 `work/ui-redesign-env/shots/`，baseline、round1、round2、final、p8 和 final-all 属于不同轮次。p8 留有总览与 Skills 样板，final-all 留有其他页面。浏览器使用模拟 IPC，旧截图不等同当前版原生验收。1280×800 样本中 Skills 可见行由 8 增至 11。

仍需验证最终版本的 Windows 125%/150% 系统缩放、WebView2、真实托盘交互及全页截图覆盖。按第 11.5 节复核日期下钻返回、筛选与副本定位、明暗和玻璃主题、中英文及窄窗。记录可复现环境、实际结果与阻塞原因。不要重做整套 UI，也不要把浏览器 DPR 当成系统缩放实测。

后续 Rust 变更在隔离副本 src-tauri 下按 [开发指南](p7-developer-guide.md) 运行 `cargo fmt --check`、`cargo test --offline --locked`、`cargo clippy --offline --locked --all-targets -- -D warnings`。契约变化时执行 `cargo run --offline --locked -- --export` 并核对生成差异。前端在副本 src 下运行上述测试、构建和相关端到端用例。上一轮 UI 复核未运行 Rust 验证。
