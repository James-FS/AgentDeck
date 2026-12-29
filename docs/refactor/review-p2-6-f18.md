# P2-6 F18 Skills compare 核心独立复审

## 结论

**通过，限 Skills compare 核心样板；不代表全 F18 已通过。** 对两个真实 Skill Resource ID 的读取、物理文件身份/当前 SHA-256 校验、行差异输出、稳定类型化错误和只读事务均与当前 Resource/Binding 契约一致。比较结果内容只由本次成功返回的 `Comparison` 暴露，代码没有写入索引或记录正文；定向测试也确认 SQLite 不含哨兵正文且总写入数不变。

Plugin、Catalog、MCP 在当前实现中明确返回 `UnsupportedKind`，未被冒充为已实现。F18 的非 Skill 类型应单独按真实可比较对象适配并独立验收，见“后续边界”。

## 基线与冻结检查

- worktree：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始时 `.gitignore` 有既有修改，且已有未跟踪交付；均保留。`src-tauri/target` 开始及结束时均不存在。
- Astra `work/p2-6-f18-astra-1/frozen.csv` 的四项 SHA-256 与当前实际文件均匹配。复核明细在 `work/review-p2-6-f18-luna-20261222-1/frozen-hash-check.json`。本轮没有修改实现或测试。

## 审查结果

| 项目 | 判定 | 证据 |
|---|---|---|
| 真实 ID 与物理副本 | **通过** | `compare_resources(left_id, right_id)` 接受两个字符串 ID；SQL 只按 ID 在 Skills snapshot 与 local inventory 查记录，不接收路径、聚合名或列表行号。实现对相同 ID 返回 `SameResource`，检查每侧 kind 为 Skill，再用实际 path 读取。读取出的物理 file ID 必须仍等于传入 Resource ID；同路径文件被替换时返回 `Replaced(side)`。 |
| 版本与外部变更 | **通过** | 每侧都返回 indexed/current version；当前字节 SHA-256 与索引版本不同时返回包含 side 与两个摘要的 `Changed`，不会把过期索引静默当作最新副本。资源刷新后按新版本重新比较。 |
| 差异行契约 | **通过** | `LineChange` 为 1 起始行号、removed/added 原文；用 `split_inclusive('\n')` 保留 LF、CRLF 与末尾换行差异。测试覆盖插入、删除、CRLF、无末行换行、空内容及多个变化区段。不同总行数时实现将公共前缀之后、公共后缀之前作为一个可重建替换段；这是 lossless span，不是最短编辑脚本。F18/§5.2 要求提供差异与真实副本，不要求最短 diff。 |
| 正文与只读性 | **通过，IPC 传输仅作静态/单测核对** | 成功结果类型包含差异 removed/added 文本；命令只转交 `compare` 的结果。比较在只读 SQLite transaction 中读取，未调用写入 API。用例前后比较 `total_changes()` 不变，且数据库原始文件没有 `BODY_SENTINEL`。代码中没有日志正文路径。当前未单独运行 WebView/Tauri IPC E2E，所以不宣称原生 IPC 运行时传输已另行验证。 |
| 错误契约 | **通过** | `SameResource`、`UnsupportedKind(side)`、`Source { side, kind }`、`Changed { side, indexed_version, current_version }`、`Replaced(side)`、`InvalidText(side)`、`TooManyLines` 和 `Index(kind)` 均为生成绑定可表达的 enum。测试覆盖 NotFound side、MCP 拒绝、文件变化、缺失、物理替换及 Invalid UTF-8 side。 |
| DB 零写入及源只读 | **通过** | `compare_resources_resolves_real_copies_and_detects_stale_files` 在比较前后核对 `total_changes()`、原文件字节与 mtime；还核对 DB 不含正文 sentinel。测试对比相同内容的独立副本返回空差异，对物理硬链接重用身份返回 `SameResource`。 |
| `TooManyLines` 边界 | **通过，依据明确** | 行号 IPC 类型是 `u32`，实现只在把 1 起始位置转换到 `u32` 时返回 `TooManyLines`，避免行号截断；没有额外任意行数或字节阈值。该 representational bound 与返回类型一致，不构成无依据的限流/防御层。超过 `u32` 行数的实际文件未动态构造，现实可达性未声称已验证。 |
| 本轮 F18 类型范围 | **通过，范围受限** | 代码对非 Skill kind 返回 `UnsupportedKind`。这避免拿 Plugin/Catalog/MCP 的配置或记录误当作普通可比 Markdown 副本；类型/绑定生成也明确包含该错误分支。 |

## 独立命令、退出码与证据

本轮输出只在 `work/review-p2-6-f18-luna-20261222-1/`。Windows MSVC 用户工具链 14.44.35207、Windows SDK 10.0.26100.0；`CARGO_TARGET_DIR` 与 `TEMP/TMP` 均为 reviewer 目录下路径。没有创建或使用 `src-tauri/target`。

| 命令（在 `src-tauri/`） | 退出码 | 日志 |
|---|---:|---|
| `rustfmt --edition 2024 --config skip_children=true --check src/resources/compare.rs src/resources/mod.rs src/commands/mod.rs` | 0 | `rustfmt.log` |
| `cargo test --locked --offline compare_resources_ -- --nocapture` | 0 | `compare-resources.log`；3 passed，包含 `compare_resources_handles_project_copies_and_invalid_utf8`。 |

Cargo linker 输出含缺少 MSVC PDB 的 LNK4099 诊断，但测试成功链接并退出 0。没有单独重跑 debug build 或 bindings export：定向 Rust test 已编译 command/资源模块，生成 TS 文件属于冻结清单且 wrapper 与 Rust `compare_resources(left_id,right_id)` 对应；本轮未对导出器进行动态重导出。

## 后续边界与证据要求

- **Skills：** 本轮可计为 F18 的核心样板通过。它证明 compare contract 适用于有真实文件身份、已索引版本和安全文本内容的 Skill 副本。
- **Plugin：** 需要另定实际比较对象（完整安装包、声明文件，或特定可编辑组件）。证据至少应把两个真实 installed Binding/Resource ID 映射到本地副本、验证当前来源版本/物理身份并显示删除/新增文件或文本差异；不能只比较 manifest 名称，也不能把聚合行 ID 当目标。
- **Catalog：** 未安装 catalog 项没有两份可比较的已安装物理资源。只有在产品明确把本地 catalog 文件条目纳入 F18 时，才需定义身份与来源版本；不应作为当前 Skills 样板的隐含覆盖项。
- **MCP：** 配置正文可能包含命令、URL、headers、环境和凭据。需先定义经过脱敏的比较视图，再提供 secret sentinel 测试，证明正文不会出现在 IPC、错误、持久化或日志中；在此之前拒绝比较是正确边界。

本报告不把 Plugin/Catalog/MCP 未支持记成全 F18 通过，也不要求在此 slice 扩展 schema、公开契约或比较范围。

## 未覆盖

- 没有运行全量 Rust、Clippy、前端、P2 或视觉矩阵；没有 debug app/WebView 原生 IPC E2E、Release 或真实客户端测试。
- 绑定 export 没有独立重跑；核对了 Rust 命令签名、生成 wrapper 与 Astra 冻结哈希。
- 多字节超长文件超过 `u32` 行号范围不可实际构造；错误边界仅由实现的类型转换静态确认。
