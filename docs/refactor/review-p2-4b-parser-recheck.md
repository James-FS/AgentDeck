# P2-4b Codex Plugin manifest R1 第二轮独立复审

日期：2026-12-20\
目标工作树：D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie\
分支 / HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`

## 结论

**通过：本轮唯一退回项 R1 已修复，建议关闭 Codex Plugin manifest 的 R1 阻断。** 我独立检查了冻结实现，并用隔离合成输入覆盖两种格式的有效和无效边界；被拒输入均返回 `InvalidConfig`，有效输入产生 Plugin。独立 Rust tests、all-target Clippy、debug build、格式检查和生成绑定一致性均通过。

此结论仅覆盖 P2-4b 的 Codex Plugin manifest R1，不代表三个客户端 parser、P2-4b 全切片或整个 P2 通过。

## 实现与格式核对

在 `src-tauri/src/agents/codex/plugins.rs`：`PORTABLE_SCHEMA` 固定为 Agent Plugins 1.0.0 的 schema URL（第 11 行）；`manifest_version` 将存在的版本反序列化为字符串（第 22–24 行）；`installed_plugin` 只在根 `plugin.json` 不存在时选择 `.codex-plugin/plugin.json`（第 63–69 行）。根清单一旦存在，解析或格式校验失败不会回退到兼容清单。portable 格式要求 schema 精确匹配；version 可以省略，若提供则必须是非空字符串并与 cache 版本段匹配。兼容格式要求 version 存在、非空且与 cache 版本段相同。名称仍需匹配 cache 包名。JSON 反序列化失败、缺字段和不支持格式最终返回 `IndexError::InvalidConfig`。

这与 OpenAI 当前插件文档描述一致：portable Agent Plugins 在根 `plugin.json` 声明 schema；`.codex-plugin/plugin.json` 是 Codex 兼容格式；字段表列出 portable schema 必需、Codex 格式省略，以及 Codex version 必需而 portable version 可选。官方手工示例给出的 schema 是 1.0.0 URL。文档于 2026-12-20 查阅，页面未提供可固定的文档版本或提交号： [Package your plugin](https://developers.openai.com/plugins/build/plugins)、[Upload and submit your plugin — manifest fields](https://developers.openai.com/plugins/deploy/submission)。本复审只核对退回要求涉及的格式字段，不把实现描述为完整 JSON Schema validator。

| 检查 | 判定 | 独立证据 |
| --- | --- | --- |
| portable 缺失、null、非字符串、错误或不支持 `$schema` | **通过** | reviewer-only probe 每种输入均得到 `InvalidConfig`；文件存在时有效兼容清单不会掩盖无效 portable 清单。 |
| portable 版本可省略；若声明错误版本/空白版本则拒绝 | **通过** | 正确 schema 且省略 version、正确 schema 且匹配 version 均接受；错误/空白 version 拒绝。 |
| Codex compatibility version 缺失、null、数字、空串、空白、与 cache 不同 | **通过** | reviewer-only probe 覆盖六种无效形态，均得到 `InvalidConfig`；非空且匹配 `1.0.0` 的版本接受。 |
| 两种有效格式 | **通过** | `.codex-plugin/plugin.json` 有匹配 version，以及根 portable `plugin.json` 有精确 schema（version 省略或匹配）均被接受。 |
| prior R1 退回复现 | **通过** | 退回报告中的两个反例现在均被拒：缺 `$schema` 的根清单与缺 version 的兼容清单不再登记为 Plugin。 |

## 独立验证

所有 checkout、Cargo target、Cargo registry 副本、`TEMP/TMP`、配置隔离目录和日志均放在：

`work/review-p2-4b-parser-recheck-20261220-reviewer-14/`

使用 Rust/Cargo 1.100.1、MSVC 14.44.35207、Windows SDK 10.0.26100.0，环境按 `docs/refactor/toolchain.md` §6 配置（`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`）。未读取或启动真实客户端、插件或 MCP server。输出中有静态 CRT 缺失 PDB 的 LNK4099 提示，不影响以下退出码。

| 命令（工作目录 `checkout/src-tauri`） | 结果 | 证据 |
| --- | --- | --- |
| `cargo test --locked` | **exit 0，43/43**（原有 42 项 + 隔离 reviewer probe） | `logs/rust-tests.log` |
| `cargo clippy --locked --all-targets -- -D warnings` | **exit 0** | `logs/clippy.log` |
| `cargo build --locked` | **exit 0** | `logs/debug-build.log` |
| `cargo run --locked -- --export`（连续两次） | **两次 exit 0** | `logs/binding-export-first.log`、`logs/binding-export-repeat.log` |
| 绑定 SHA-256 与目标工作树 `src/generated/bindings.ts` 比较 | **一致**：`E08FA217A076D524AC291C7B6EFCB698D19E259ABB67E8EF5EE3B2FEC953A0FD` | `logs/bindings-hash-first.txt`、`logs/bindings-hash-repeat.txt`、`logs/bindings-hash-compare.txt` |
| `cargo test --locked reviewer_manifest_boundary_matrix -- --nocapture` | **exit 0，1/1** | `logs/reviewer-probe-targeted.log` |
| 最终 `cargo fmt --check` | **exit 0** | `logs/fmt-check-final.log` |

`reviewer_manifest_boundary_matrix` 在独立 checkout 的测试副本中新增，只覆盖上述 R1 边界，不改目标工作树实现。开始时对新增 probe 运行的第一次 `cargo fmt --check` 因 probe 尚未格式化而 exit 1（`logs/fmt.log`）；随后在隔离副本执行 `cargo fmt`（exit 0，`logs/reviewer-cargo-fmt.log`），并以最终 `cargo fmt --check` exit 0 复核。目标工作树的实现、既有测试和旧审查报告未修改。

## 范围限制

未重跑前序无关的前端验证；本任务修复范围仅为 Codex Plugin manifest。未验证真实 Codex 安装缓存、客户端运行、Plugin 执行、真实配置、UI/IPC/E2E、Claude/Harness、Release 或 Unix 行为。应保留这些边界，不能把 R1 复核结果外推为 P2-4b 或整个 P2 验收。
