# P3-2 MCP 静态校验与安全保存独立审查

日期：2026-12-24\
结论：**通过**（本任务冻结的 9 项后端与绑定交付）

## 安全与契约核查

- F48 校验只解析 Codex TOML、Claude JSON、Harness YAML；错误结构只包含字段、类别、server 序号及行号。校验不执行命令、不连接 URL、不展开变量。HTTP/SSE URL 只做 scheme/host 语法校验。输入 command、URL、环境变量、header 与 token 不进入错误字段。
- MCP 写入仅通过已索引 MCP binding 定位，owner/plugin 路径和 Catalog 不可写，目标路径在实际写入管线前复核 symlink/junction。Raw 整份写入必须通过配置校验并包含原 server；表单编辑只在可以精确定位既有字段且完整解析结果匹配时做局部替换，无法定位返回错误。无关字段及变量字面引用保留。
- 保存走公共安全写入流程：版本/token 预检、备份与校验、写入前复核、临时文件同步、ReplaceFileW、安全复读验证、操作审计及索引刷新；备份失败与外部冲突会阻止覆盖。敏感版本在审计及 IPC 错误中使用 HMAC opaque token。
- HMAC key 使用 Windows CNG 系统 RNG 生成 32 字节，文件 ACL 收紧并验证；发现已有 v1 历史但 key 缺失时拒绝重建。RFC 4231 case 1 向量通过。测试验证 token 不等于配置 SHA-256/哨兵摘要，错误令牌拒绝 force restore，正确 token 可恢复且产生恢复前备份；旧 SHA-256 历史仍走兼容比较路径。
- 纯读 `preview_restore` 经 `backup::location` 定位，不创建密钥、不修改 ACL/文件/DB；敏感配置 `current_version` 为 null。Claude/Harness `set_binding_enabled` 返回 `UnsupportedOperation`。
- P3-1 六个命令的绑定/IPC 参数仍在，bindings 已列入冻结并哈希匹配。

## 独立验证

目标工作树为 `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。冻结清单 9 项 SHA-256 验证前后均一致，绑定哈希为 `A5F21F7EC32883DDE65C18A8027A87EED9A0F2F200CB08AF593B43498A2E8C7C`；未见前端业务页变更；`src-tauri/target` 不存在。

使用 `work/p3-1-astra-repair-1/target`（`CARGO_PROFILE_DEV_DEBUG=0`、`CARGO_INCREMENTAL=0`）：

| 命令 | 结果 |
| --- | --- |
| `cargo fmt --check` | 退出码 0 |
| `cargo test --offline --locked` | 退出码 0；72 passed |
| `cargo clippy --offline --locked --all-targets -- -D warnings` | 退出码 0 |

对三项测试哨兵 `PRIVATE_SAMPLE_X`、`SECOND_SECRET_Y`、`NEVER_RUN` 及其 SHA-256 扫描本轮日志，命中均为 0。日志/temp 位于 `work/review-p3-2-luna-20261224-1/`。未运行绑定导出；未修改被审文件、绑定或前端业务页。
