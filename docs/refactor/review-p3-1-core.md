# P3-1 核心独立审查：备份、安全写入、格式保留与历史恢复

日期：2026-12-24\
结论：**退回**（一项核心功能阻断；其余已运行验证通过）

## 阻断缺陷

**R20/F25 历史恢复预览没有提供差异内容，无法满足“外部变更时先展示差异并停止直接覆盖”的契约。** `src-tauri/src/resources/write.rs:221-235` 的 `Preview` 仅返回 `current_version`、`external_change` 和 `changed_lines`；调用方无法展示哪些行将被恢复覆盖，也无法区分外部修改和恢复版本中的敏感配置内容。`preview_restore`（`commands/mod.rs:250`）只转发该摘要。现有测试只断言预览成功或 `external_change` 布尔值，未断言差异可读。

复现：对配置执行一次保存，随后在外部编辑同一配置，再调用该保存历史的 `preview_restore`。实际响应只有版本摘要/变更行数和外部变化标记；预期是能查看恢复差异，且普通资源显示必要行内容、敏感配置按规则脱敏，并在有外部变化时阻止无确认覆盖。最小修复：让预览 API 返回可呈现的行差异，同时按资源类型脱敏敏感值；覆盖外部修改、敏感配置和无变化测试。恢复写入现有 `ExternalConflict` 检查正确拒绝直接覆盖，但这不能替代展示差异。

## 已验证通过

- 工作树：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。冻结清单十项哈希在验证前后全部一致；绑定文件 SHA-256 保持任务卡指定的 `5339ADA557C033F81A484073C5986935724FC24C5196971AD417C0AD0B5889BA`。未修改 Vue 页面或 docs 文件；`src-tauri/target` 不存在。
- 隔离 MSVC 工具链与 `CARGO_TARGET_DIR=work/review-p3-1-luna-20261224-1/cargo-target` 下：`cargo fmt --check` 退出码 0；`cargo test --offline --locked` 退出码 0（64 passed）；`cargo clippy --offline --locked --all-targets -- -D warnings` 退出码 0。
- 写入管线依次完成旧内容读取/验证、版本冲突检查、备份并校验备份、写入前复核、临时文件 sync、Windows `ReplaceFileW` 替换、复读验证、操作记录及索引刷新。写入前失败会清理临时文件与备份；替换后验证失败返回 `VerificationFailed`，包含备份 ID 和可读取时的当前版本。记录阶段失败返回 `IndexFailed`，不会伪装成功。
- 备份路径逐级拒绝 symlink/reparse point，备份目录及单个备份文件执行 ACL 收紧并回读验证；备份失败在目标文件写入前返回。按文件路径键仅保留最新十项。损坏/缺失备份状态可识别，恢复拒绝 `Missing`/`Corrupted`。相关隔离测试包含保留、篡改/缺失、备份失败和 junction 拒绝路径。
- `ReplaceFileW` 替换会改变普通文件 File ID；索引刷新前按稳定 binding target 关联旧资源，并迁移收藏/自制偏好到刷新后资源 ID。`write::tests` 验证保存后新详情仍有 `favorite`、`authored`，并可通过新 ID 读取。旧 ID 是否立即失效取决于刷新后旧资源记录是否仍由其他关联引用。
- Codex 启停拒绝缺失/非法配置属安全 Fail Fast；`toggle` 解析后用 span 仅替换目标布尔值或在末尾追加条目，并检查绝对路径、重复/歧义条目。写入保留注释、其他字段、BOM 与行尾格式。普通资源保存按扩展名验证 JSON/YAML/TOML，Markdown 保持文本；外部版本变化以 `Conflict` 拦截。测试覆盖格式、配置历史、冲突和恢复。
- 非 Codex binding 启停返回 `UnsupportedOperation`。没有执行 bindings 导出；冻结 SHA-256 复核表明生成绑定未变。
- 对本轮日志中测试哨兵 `PRIVATE_SAMPLE_X` 及其 SHA-256 `BBE8CB92D8AF4254D8385A9FCE04451C485232B7135674F86A580EC72968A35C` 扫描均为零命中。

## 限制与证据目录

所有构建与日志在 `work/review-p3-1-luna-20261224-1/`。本轮没有加入额外 runtime E2E；Windows ACL、ReplaceFileW 与格式路径由当前 Windows 定向单测及代码审计复核。`preview_restore` 暂不包含可显示 diff 的信息是退回原因；其余所列功能不因此判为失败。
