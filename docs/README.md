# AgentDeck 文档中心

| 我要做什么 | 从这里开始 |
| --- | --- |
| 安装和运行桌面版 | [仓库 README](../README.md) · [Windows 用户指南](refactor/p7-user-guide.md) |
| 了解新版结构、从界面定位代码 | [A01 项目架构](project/项目架构.md) · [A02 功能地图与 72 条命令索引](project/功能地图.md) |
| 修改新版前后端 | [A03 Vue 前端开发](development/Vue前端开发.md) · [A04 Rust 后端开发](development/Rust后端开发.md) |
| 变更通信契约或存储 | [A05 IPC 通信规范](development/IPC通信规范.md) · [A06 数据库与迁移](development/数据库与迁移.md) |
| 准备新版整合 | [A07 最终项目目录迁移清单](ai/plans/最终项目目录迁移清单.md) · [A08 Git 文件管理与交付清单](ai/plans/Git文件管理与交付清单.md) |
| 评估代码简化与历史文件 | [A09 重复代码与过度防御](ai/plans/重复代码与过度防御专项分析.md) · [A10 P0 遗留文件与临时产物](ai/plans/P0遗留文件与临时产物清单.md) |
| 构建新版或排查故障 | [A11 新版 Windows 构建与发布](development/构建与发布.md) · [A12 开发问题知识库](knowledge/troubleshooting/README.md) |
| 预检分支与合并协作规则 | [A13 Git 分支整合与冲突预检](ai/plans/Git分支整合与冲突预检.md) · [A14 协作规则与技能合并方案](ai/plans/协作规则与技能合并方案.md) |
| 规划 Rust 拆分或复核功能 | [A15 Rust 后端模块拆分设计](ai/plans/Rust后端模块拆分设计.md) · [A16 功能完整性与需求差距复核](ai/plans/功能完整性与需求差距复核.md) |
| 让 AI 接手任务 | [工作区指引](../AGENTS.md) · [AI 开发流程](ai/AI开发流程.md) |
| 选择技能、交接或按需协作 | [Skills 使用说明](ai/Skills使用说明.md) · [多 Agent 协作规范](ai/多Agent协作规范.md) |
| 查看方案、判断优先级 | [AI 方案索引](ai/plans/README.md) · [工程优化建议](ai/plans/工程优化建议.md) |
| 改代码或审查异常处理 | [编码规范](development/编码规范.md) |
| 选择测试、判断何时回归 | [测试与验收](development/测试与验收.md) |

## 当前工作树

Windows 桌面版在本地 main。前端位于 src/，桌面后端位于 src-tauri/。 [当前交接](refactor/handoff-current.md) · [正式方案](refactor/design.md) · [验收记录](refactor/acceptance.md)

## 既有资料

- [旧版源码、历史说明与暂缓事项](refactor/legacy-retirement.md)
- [Cindy 四人重构提示词](cindy-refactor.md)仅供了解原有分工。实际任务以当前授权为准。
