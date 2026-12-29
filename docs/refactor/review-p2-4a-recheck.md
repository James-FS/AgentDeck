# P2-4a shared inventory contract 修复独立复审

日期：2026-12-20。复审输入：Astra report `inpma0gjahtdyxu45xagu1a9`；前轮退回依据：[review-p2-4a-contract.md](review-p2-4a-contract.md)。目标 worktree `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。

## 结论

**上一轮两项退回问题已修复并独立复现通过。** MCP Resource ID 与 Binding 维度现已分开；旧 Skills snapshot 与 `local_entries` 的相同投影只显示一条，且另一合法 target 的 Binding 保留。MCP 重放、敏感值不入 IPC/DB、配置值改变不导致记录写入、v2→v3 迁移回滚/旧数据保留、生成绑定一致性及本轮构建测试均通过。

**P2-4a 核心修复：通过；P2-4b 有两项明确的范围门槛。** 其一，生产代码没有 ProjectProof 签发入口；在显式登记/真实 client record 适配完成前，项目范围扫描与 Project Binding 不能接入或宣称已覆盖。其二，`McpKey::entries` 全局限定 ASCII 字母数字、点、下划线和连字符，但 Codex 当前官方参考只定义 `<server-name>` 配置键，未发布通用字符集；Claude Code 与 DeepSeek Harness 又各有不同的名称约束。该通用限制没有逐客户端证据，当前标为 **未确认的兼容性限制**：4b 的 MCP 适配器在使用前须提供该客户端的格式依据/测试，或把原始 map key 保留为不透明标识并在客户端 parser 边界应用适用约束。它不推翻已通过的身份、重放与脱敏修复，但不能据此声称完整覆盖各客户端合法键。

本复审没有修改实现或既有文件。唯一仓库写入为本报告。构建副本、reviewer probes、缓存、数据库、临时目录和日志均位于 `work/review-p2-4a-recheck-20261220-reviewer-11/`。只用了隔离合成数据；未读取真实客户端配置、启动客户端/MCP、操作桌面或发送系统键盘。

## 修复项与独立证据

| 检查 | 判定 | 证据和边界 |
| --- | --- | --- |
| MCP Resource 与 Binding identity | **通过** | [`inventory.rs`](../../src-tauri/src/resources/inventory.rs#L244) 的 MCP Resource ID 由 kind、文件系统物理 ID 和 `McpKey` 构成，不含 instance、scope 或 target；Binding ID 在 L256–261 单独包含 instance、scope、Resource ID、target。现有 `local_contract` 覆盖同定义跨 instance/project 为同 Resource ID、不同 Binding，以及不同 key 分开；本轮全 Rust tests 和 targeted probes 均通过。物理文件身份来自打开文件句柄的文件 ID（[`agents/mod.rs`](../../src-tauri/src/agents/mod.rs#L70)）。 |
| Skill 双投影 | **通过** | [`INVENTORY`](../../src-tauri/src/resources/inventory.rs#L388) 对旧 snapshot 只在找不到相同 resource、agent、Skill kind、User scope、target 的 local entry 时才投影 legacy binding（L399–403）。现有 `owned_skill_shadows_only_matching_snapshot_binding` 覆盖 list 单行、Resource ID 不变、detail 的 owner/components 双向关系与删除 local 后恢复旧 Binding。本轮额外 reviewer probe 用真实隔离硬链接和合成另一 target 验证：同物理资源/实例/用户范围但 target 不同的 contract Binding 仍显示；两条 Binding 可分别打开详情。该 probe 未证明任一 client parser 会发现该 target。没有依靠 caller 避免写 Skill。 |
| MCP key 来源及反序列化重放 | **通过（以 adapter 为信任边界）** | [`McpKey`](../../src-tauri/src/resources/inventory.rs#L68) 私有保存签发标记，`entries` 只从传入 server map 的对象成员签发；Entry 构造及 `replace` 都拒绝 serde 重放后失去标记的 key（L234、L331）。新 probe 独立复现 `Entry::new` 与 `replace` 均拒绝重放。该类型不能证明调用者传入的 Map 确实来自某份顶层客户端配置；这是内部 adapter 的来源契约。未发现把 Entry 任意写入的 IPC 命令。 |
| MCP proof、owner 关系 | **通过** | 普通 Configuration 来源与 Plugin 的 Manifest/InstallRecord proof 分开；Plugin component 还需 `owned_by` 及同 instance/scope 的 Plugin owner，`replace` 要求父项存在。Catalog 继续要求 Marketplace proof 且与 Plugin kind 分离。没有将来源路径本身当作 owner 证明。 |
| MCP secret 隔离与版本 | **通过** | MCP Entry 的 `version` 为 `None`（[`inventory.rs`](../../src-tauri/src/resources/inventory.rs#L283)）。合成 JSON 含 command、URL、header、env 哨兵；改写这些值后，Entry JSON 和 SQLite 行数据相同、`total_changes()` 不变，数据库文件不含哨兵。读取路径仍使用 `read_skill_file` 在内存读取/摘要完整文件，但摘要不进入 MCP Resource ID、IPC 或 SQLite；本轮未执行命令、展开变量或连接 URL。 |
| ProjectProof 生产边界 | **通过安全拒绝；生产项目支持阻断** | `fixture_project` 仅在 `cfg(test)`（[`inventory.rs`](../../src-tauri/src/resources/inventory.rs#L139)），`Project.verified` 私有且 serde skip，生产 `Entry::new`/`replace` 拒绝未验证 scope（L192、L328）。生产代码无基于任意路径、`.git` 或可重放 enum 签发 Project 的入口。因此任意 path/`.git`/重放均不能生成可写生产 Project scope；这是正确的 fail-closed 边界，**不是项目发现已完成**。P2-4b 必须从明确登记或真实 client record 建立受信签发入口，未完成前只允许非 Project 的 adapter rows。 |
| MCP key 字符集 | **未确认，适配器覆盖限制** | [`McpKey::entries`](../../src-tauri/src/resources/inventory.rs#L75) 限制为 `[A-Za-z0-9._-]`；独立合成 probe 确认空格和非 ASCII key 被拒绝，点号被接受。Codex 官方 [MCP 配置参考](https://developers.openai.com/codex/mcp/)描述 `[mcp_servers.<server-name>]`，其[配置参考](https://developers.openai.com/codex/config-reference/)未列出 `<id>` 字符集；截至访问日未找到官方依据证明共享类型可以拒绝其它 map key。Claude Code 的[MCP JSON 配置说明](https://code.claude.com/docs/en/mcp)称非字母数字、连字符、下划线的键应重命名；DeepSeek Harness [client README](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/mcp/mcp-client/README.md)给 `serverName` 约束 `[A-Za-z0-9_-]{1,32}`。这些是滚动文档，按 2026-12-20 访问，DeepSeek 链接指向滚动 master。它们说明约束需要落在各客户端语义边界，不足以证明当前全局字符集可覆盖所有来源。 |
| v2→v3 SQLite 保留/回滚、zero-write | **通过** | schema 仍为 v3，无本轮迁移变化。全量 Rust 测试含 `v2_upgrade_preserves_skill_binding_and_preferences`，保留 Skill Binding/favorite/authored。Reviewer probe 对真实 v2 表与记录构造 index-name 冲突，使实际 `storage::open` 在已创建新表后迁移失败，随后确认 `user_version=2`、新表回滚、旧 Binding/preferences 保留。重复 `replace`、secret 变更重放均无多余写入。 |
| TypeScript bindings | **通过** | 隔离运行 Rust `--export` 后生成结果 SHA-256 为 `59944895FCF262D658D637307DB2390B92405ED549AC8E0436F53606AEC77D9D`，与目标 `src/generated/bindings.ts` 相同；导出只写隔离 checkout。生成的 `McpKey` 为 `string`，无手工编辑。 |

## 独立运行环境与命令

先核对根目录、分支、HEAD 和 status；开始时报告路径不存在。保留基线中已有 `.gitignore` 修改和既有未跟踪资料。把 `src-tauri` 与 `src` 复制到本轮隔离 `checkout`，不复用/清理 reviewer-10 或 Astra 输出。使用 `docs/refactor/toolchain.md` §6 的 MSVC 用户工具链：cargo/rustc 1.100.1、Node 24.22.3、npm 12.2.3、MSVC 14.44.35207、Windows SDK 10.0.26100.0、`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`。`CARGO_HOME`、`CARGO_TARGET_DIR`、TEMP/TMP、CODEX_HOME、CLAUDE_CONFIG_DIR、DSH_HOME、npm cache、前端输出及测试文件均在新 review 目录。

| 命令（cwd 为隔离 `checkout/src-tauri`，除 npm 外） | 退出码 / 结果 | 日志 |
| --- | --- | --- |
| `cargo fmt`（仅格式化隔离副本中的 reviewer probe） | 0 | `cargo-fmt-format-review-probes.log` |
| `cargo fmt --check` | 0 | `cargo-fmt-check.log` |
| `cargo test --locked reviewer_ -- --nocapture` | 0，3/3 reviewer probes 通过 | `reviewer-probes.log` |
| `cargo test --locked` | 0，33 passed（原有 30 + 3 reviewer probes） | `cargo-test-locked.log` |
| `cargo clippy --locked --all-targets -- -D warnings` | 0 | `cargo-clippy-locked.log` |
| `cargo build --locked` | 0，debug | `cargo-build-locked.log` |
| `cargo run --locked -- --export` | 0，隔离生成 | `cargo-bindings-export.log` |
| `npm.cmd ci --cache <review-dir>/npm-cache`（cwd 为隔离 `checkout/src`） | 0 | `npm-ci.log` |
| `npm.cmd test` | 0，5 files / 29 tests | `vitest.log` |
| `npm.cmd run build -- --outDir <review-dir>/vite-dist` | 0 | `frontend-build.log` |

退出码汇总见 `results.tsv`；隔离 binding hash 见 `bindings-hash.txt`；工具链与隔离路径见 `environment.txt`；开始状态记录见 `status-before-report.txt`。链接静态库有 LNK4099 缺少 PDB 的 rust-lld 警告，不影响上述退出码。Reviewer probes 初始两次尝试 exit 101，原因分别是 reviewer probe 自身的 partial-move 编译错误，以及 probe fixture 放在自动扫描目录/未创建合成 agent；改正后 targeted 与全量测试均通过。这些不是目标实现缺陷；失败迭代及被最终重跑覆盖的日志路径记在 `probe-iteration-notes.txt`。

## 阻断、允许下一步与未覆盖

- P2-4b **不得**用任意扫描路径、`.git` 或反序列化的 ProjectProof 创建 Project scope。实现可信注册记录/client record 的签发入口并有合成边界测试后，才可接入 Project rows；否则能力矩阵明确标记项目范围未覆盖。
- 4b MCP adapter 使用 `McpKey` 前，需逐客户端固定 key 格式证据/测试。当前可继续非 Project 的 Skills、Plugin、Catalog 和已证实格式的 MCP parser 工作；未被证实的 MCP key 不能默默丢弃后宣称扫描成功。
- 本轮未跑 Codex/Claude/Harness 实际 parser、真实 project discovery、客户端二进制、MCP server、Vue inventory UI、原生 IPC/E2E、release 构建、Unix 动态验证。未外推为 P2-4b、完整 P2 或客户端端到端通过。
