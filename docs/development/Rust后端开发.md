# Rust 后端开发

A04 · [新版项目](../project/项目架构.md)采用 Tauri 2 单应用 crate。工具链查 `src-tauri/rust-toolchain.toml`，依赖与锁定版本查 Cargo.toml 和 Cargo.lock。以下 Rust 路径相对 `src-tauri/src/`。

## 按职责修改

| 要改的行为 | 代码入口 | 边界 |
| --- | --- | --- |
| 原生客户端兼容 | `agents/mod.rs` 分派到 `codex/`、`claude/`、`harness/` | 区分原生格式和明确支持的能力，缺证据时保留未知状态 |
| 资源发现与索引 | `resources/mod.rs`、`resources/inventory.rs` | 分开处理物理资源、客户端实例和具体绑定，共享项不能丢失关联 |
| 编辑与恢复 | `resources/write.rs`、`resources/mcp_write.rs`、`backup/mod.rs` | 以实际文件为冲突边界，确认修改范围 |
| 托管与分发 | `library/mod.rs`、`library/batch.rs`、`library/recycle.rs` | 区分源、托管副本、链接入口与回收结果 |
| 采集与查询 | `usage/collect.rs`、`usage/mod.rs`、`usage/query.rs` | 采集只读客户端，入库只保留统计元数据 |
| 生命周期 | `desktop/mod.rs`、`desktop/watch.rs`、`desktop/tray.rs` | 区分手动与后台触发，检查暂停、恢复和窗口重建 |
| 命令与存储 | `commands/mod.rs`、`storage/mod.rs` | 入口转换参数和错误，业务规则留在所属模块 |

## 两条修改路径

**增加客户端识别规则。** 从 agents 的分派函数找到实际适配器，读取已有合成样本。核对默认目录、手动登记、多实例和共享来源。某个客户端有自定义格式时，在该客户端边界处理。只改解析规则时，先复用其解析测试。若改变资源身份，再检查索引、关联、筛选与历史引用。

**修改文件写入行为。** 从命令追到 `resources::write::apply` 或 `library` 对应操作。核对目标归属、权限、版本、备份、替换前复核、写后复读、操作记录和索引刷新。共享配置保留其他字段、注释、BOM 和换行。解除链接前复核入口及实际目标。不得在回收失败后改为永久删除。

SQLite 回滚不能撤销已经完成的文件操作。磁盘已改变而记录或刷新失败时，应报告具体状态和恢复线索。对照[优化建议 R10](../ai/plans/工程优化建议.md)和[文件操作技能](../../.agents/skills/agentdeck-file-safety/SKILL.md)。

## 依赖和错误

- 当前路径、开库与刷新函数仍由 commands 共享。改动这些函数时同时核对 desktop 和 update 的调用点。独立拆分按 OPT-03 排期，局部修复不顺带改架构。
- 外部输入在入口验证。内部依赖已经明确的类型和契约。区分不支持、无记录、权限不足、冲突和提交后刷新失败。仅在能够恢复或补充诊断信息时捕获错误。
- 扫描、文件系统和 SQLite 调用可能同步执行。先核对事务和锁范围，再通过同条件测量决定是否调整调度。不要把 async 签名当成耗时已经隔离的证明。
- 命令或事件变更见 [IPC 通信规范](IPC通信规范.md)。变更表结构见[数据库与迁移](数据库与迁移.md)。按[测试与验收](测试与验收.md)选择受影响的模块，默认不重新打包。
