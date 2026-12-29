# P3-3b 最终独立审查：MCP UI、HMAC 恢复与原生 E2E

日期：2026-12-24\
结论：**通过**（本任务冻结交付）

## 验证结果

- 两份冻结清单共 16 项在验证前后逐项 SHA-256 匹配；`src/generated/bindings.ts` 为 `A5F21F7EC32883DDE65C18A8027A87EED9A0F2F200CB08AF593B43498A2E8C7C`。工作树分支/HEAD 符合任务卡，`src-tauri/target` 不存在。
- `cargo fmt --check`、`cargo test --offline --locked`（74 passed）、`cargo clippy --offline --locked --all-targets -- -D warnings`、`cargo build --offline --locked` 均退出码 0。
- 定向 Vitest（history、mcp-editor、inventory、skills、translations）退出码 0：5 文件、45 测试通过。`vue-tsc --noEmit`、隔离 `vite build --outDir <work>/dist`、`node --check tests/e2e/p3-native.mjs` 均退出码 0。
- 一次完整隐藏原生 E2E 退出码 0，验证 Codex Skill 启停字节保留、文本保存/偏好/备份、Markdown 历史外部冲突确认恢复、MCP 静态错误无写入、安全字段保存保留其他 server 与变量引用、HMAC 令牌恢复及 SQLite 6 条操作/6 份备份。E2E 报告 pageerror=0、外部 HTTP 请求=0。

## 安全复核

- R1 将 Agent controls 版本、非 Markdown 写入历史版本及敏感冲突路径改用 `v1:` HMAC；Manifest 比较版本同样使用 HMAC。仅缓存记录而密钥缺失时拒绝重建。Markdown 继续使用内容 SHA-256；MCP 预览 `current_version` 为 null。E2E SQLite journal 版本字段均为 HMAC opaque 值。
- `History.vue` 对 null 版本先调用 `configConcurrencyToken(operationId)`，成功后以令牌调用恢复；取令牌错误会中止并显示错误，外部变化仍需显式确认。`McpEditor.vue`/`Inventory.vue` 对非插件 MCP 开放静态校验、Raw 与字段编辑；插件提供 MCP 只读。草稿冲突与切换清理、P2 比较/偏好/F46 入口均保留。
- 独立字节扫描覆盖 12 个日志、IPC、SQLite、console 与 E2E 记录产物；三项动态哨兵原文及其 SHA-256、四种原/新 config.toml 全文 SHA-256 命中为 0。原始配置与历史原始字节按设计存在隔离 fixture 的 `backups/` 中（用于恢复测试，不是日志或 SQLite）；E2E 对应用数据、IPC、日志与 WebView 输出另做检查，数据库零命中。SQLite `skills.db` 扫描零命中。

E2E 初次以缺少 `AGENTDECK_P3_EVIDENCE` 环境变量启动，退出码 1；按脚本要求补齐隔离证据目录后只进行一次正式原生流程，退出码 0。正式证据位于 `work/review-p3-3b-final-luna-20261224-1/native-evidence/native-p3-95hlJB/`。所有构建产物、缓存和日志留在指定 work 路径或复用的隔离 Cargo target；未运行 bindings 导出，未修改被审文件或 Lead 文档。
