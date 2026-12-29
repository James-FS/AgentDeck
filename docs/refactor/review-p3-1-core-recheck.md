# P3-1 R1 独立增量复审：恢复差异与敏感配置脱敏

日期：2026-12-24\
结论：**退回**（敏感配置预览仍泄漏 SHA-256 摘要）

## 阻断缺陷

`src-tauri/src/resources/write.rs:230-250` 的 `diff()` 对非 Markdown 行内容正确掩码，但仍将 `current_version = digest(now.as_bytes())` 原样写入 `Preview`，序列化后由 `preview_restore` 返回。任务卡要求敏感配置预览绝不泄露 SHA-256 摘要；配置可能低熵或存在已知候选值时，摘要可被离线猜测验证。当前测试 `preview_config_masks_secrets` 只检查 `removed`/`added` 的掩码，没有断言响应不含当前版本哈希。

复现：对 Codex `config.toml` 修改内容并调用 `preview_restore`；即使 `redacted=true` 且两侧行均被掩码，返回体仍含当前配置内容的 SHA-256。最小修复：敏感预览不返回明文版本摘要（或在 API 中用不可逆于配置内容的脱敏标记），保留内部 `external_change` 比较；增加针对 `current_version` 不得等于当前配置 SHA-256、不得序列化明文摘要的测试。

## 已验证通过

- 冻结清单 5 项 SHA-256 验证前后全部一致；生成绑定保持 `55537F28EBF7C23DF1DBFF6F9741922A150649845E11D1F46D60550F024DC85A`。`src-tauri/target` 不存在。使用 Astra 已有 target，不清理/删除目录。
- `cargo fmt --check` 退出码 0；`cargo test --offline --locked resources::write::tests::` 退出码 0（10 passed）；`cargo clippy --offline --locked --all-targets -- -D warnings` 退出码 0。
- Preview 复用 `compare::changes`，方向为 removed=当前磁盘内容、added=备份内容；Markdown 返回可读差异，非 Markdown 对任意行统一掩码，保留换行和 `[absent]`；无差异时 changes 为空，`external_change` 仍以当前版本与操作后版本比较。恢复仍通过 `ExternalConflict` 阻止未经确认覆盖。
- `backup::location()` 为只读路径定位，preview 未调用建目录或 ACL 修改；备份读取失败映射 Corrupted，当前资源 UTF-8 读取失败映射 InvalidConfig，不会 panic。
- 本轮日志对 `PRIVATE_SAMPLE_X`、`SECOND_SECRET_Y` 及两者 SHA-256 均零命中。

## 证据

日志与临时目录位于 `work/review-p3-1-r1-luna-20261224-1/`；Cargo target 复用 `work/p3-1-astra-repair-1/target`。本轮没有运行无检查 bindings 导出，也没有修改被审文件、绑定或 Lead 文档。
