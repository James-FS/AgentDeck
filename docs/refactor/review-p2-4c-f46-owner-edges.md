# P2-4c F46 核心样板独立复核

## 结论

**通过（限定 F46 本地 Plugin component / owner-edge 样板）。** 未发现核心实现缺陷。Codex、Claude Code 的组件只由已发现 Plugin manifest 中的本地路径声明引入；Harness 只沿已登记 profile 的 bundle package manifest 到明确 patch row 建立 MCP owner。无声明或无 owner 证据的条目保留为未归属。对声明移除、同物理 Skill 多 Plugin 绑定、跨 Agent 事务失败回滚、重复扫描零写和重开一致性作了独立验证。

该结论不包含 UI/IPC、完整 P2、Commands/Hooks 或未接入的动态来源验收；Lead 可按计划另派 Sol 做 UI。

## 基线与隔离

- 起始 worktree：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`；branch `cindy/proud-ritchie`；HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。状态含既有 `.gitignore` 修改和未跟踪成果；保留原状。报告开始时不存在，reviewer 输出目录经再次确认不存在后创建。
- Astra 交付报告 `a1rvez0e4bawb9twziaoqac5` 与证据 `work/p2-4c-20261222-astra-recovery-1/` 只读核对。其 `results.txt` 记录的命令均 exit 0，`finaltest.log` 为 44/44。独立重算交付 `frozen.csv` 中 7 个 SHA-256，当前文件全部匹配；核对清单在本轮 `logs/frozen-hash-check.json`。
- 本轮 Cargo target、TEMP/TMP、命令日志和 reviewer-only copied probe 均放在 `work/review-p2-4c-20261222-luna-1/`。Cargo 使用本机缓存并以 `--offline --locked` 执行；未运行真实客户端、插件、MCP server 或 UI。未运行 `cargo clean`。
- 环境：Windows/MSVC 用户工具链，Rust/Cargo 1.100.1；`CC=cl.exe`；`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`；`CARGO_TARGET_DIR=work/review-p2-4c-20261222-luna-1/cargo-target`，TEMP/TMP 指向该目录下 `temp/`。环境记录：`work/review-p2-4c-20261222-luna-1/logs/environment.txt`。

## 复核依据和实现结果

依据 `AGENTS.md`、`docs/refactor/design.md` F46 与 §3/§5/§6/§7、`docs/refactor/p2-4-research.md` 中 F46 的直接证据约束，以及 Astra 交付报告。关键实现位于：

- `src-tauri/src/agents/mod.rs:140-194`：先按客户端发现 Plugin，再只对 `plugin_manifest()` 存在的 Plugin 运行 component scan。Catalog 和无 manifest 的普通 MCP 不会作为 owner 扫描。
- `src-tauri/src/agents/components.rs:47-180`：Codex/Claude 仅遍历 manifest 声明的 `skills` 及本地 MCP JSON 路径；路径必须是 package-relative 且不得越出 package root。Skill 通过客户端 parser 后关联 owner；MCP 只保留配置 map key 和可识别 transport，不保存 command、env、URL、header 等敏感值。Harness 分支只从 bundle manifest 的 `dsh.bundle.patch` 进入 `harness::mcp::read_patch(..., Some(owner))`，不从 Skills provider 或目录名推断 owner。
- 客户端边界：Codex Plugin 来源来自本地 Plugin manifest 所在 installed cache package；Claude 来源需 `installed_plugins.json` 安装记录及对应 manifest；Harness 来源需 `profiles/<name>/package.json` bundle 列表、package manifest 和本地 patch row。测试中的未声明路径、marketplace 内容、其他 profile/home patch 均不成为该 Plugin 的 components。
- `src-tauri/src/resources/inventory.rs:302-378,467-478`：`owned_by` 要求 Plugin 类型、同 instance/scope，并给每个 Plugin/组件关系独立 Binding ID；`replace` 校验 owner Binding 在同批次且 scope 匹配，完整批次替换清除失效行；详情从 Binding ID 双向解析 owner/components。

没有发现从目录、Plugin 名称、marketplace、cache 或一般 provider 猜测 owner 的实现路径。无 owner 的 standalone MCP 详情保持 `owner = None`；插件 manifest 不声明的 Skill/MCP 不会挂到该 Plugin。

## 独立验证

| 状态 | 独立命令/探针 | 结果和证据 |
|---|---|---|
| **通过** | `cargo fmt --all -- --check`（`src-tauri/`） | exit 0；`logs/fmt-check.log` |
| **通过** | `cargo check --offline --locked` | exit 0；`logs/check.log` |
| **通过** | `cargo test --offline --locked -- --nocapture` | exit 0，44 passed；`logs/test.log` |
| **通过** | `cargo clippy --offline --locked --all-targets -- -D warnings` | exit 0；`logs/clippy.log` |
| **通过** | `cargo build --offline --locked` | exit 0；`logs/build.log` |
| **通过** | 只在 reviewer 输出目录中的 `probe-project/` 复制工程上运行 `cargo test --offline --locked reviewer_probe_harness_component_storage_matches_installed_profile -- --nocapture` | exit 0；`logs/reviewer-storage-probe-rerun.log`。补充断言确认 Harness profile 内 bundle MCP component 与其 Plugin 均为 `Storage::Native`。探针未改 worktree 实现或测试文件。 |
| **通过** | copied probe 中增强 `f46_declared_components_survive_refresh_and_reopen`：捕获被移除声明的原 Binding ID，刷新后断言 Plugin component 列表为空且每个旧 ID 均 `NotFound`；另先更新 Codex Plugin manifest，再让后续 Claude manifest 重复字段解析失败并断言数据库图回滚到基线。 | exit 0；`logs/reviewer-f46-rollback-probe-2.log`。这补足原测试在移除声明后主要按总行数检查、解析失败发生在先前 Agent 已写入当前 transaction 后的精确性。 |

命令结果与精确绝对日志路径另见 `logs/command-results.json`。MSVC/rust-lld 输出含第三方 CRT PDB 不存在的 LNK4099 调试符号提示；各命令仍以 exit 0 完成。

Reviewer-only probe 的早期编写尝试也保留于日志目录：第一次 Storage 断言误用需要 `Debug` 的 `assert_eq!`，exit 101，改为布尔断言后通过；跨 Agent rollback probe 先有 `E0425`（reviewer probe 未声明 baseline 值），随后第一次完整尝试把 fixture 修改放在既有 mtime 不变断言之前，也 exit 101；修正 reviewer probe 后通过。这些是 probe 构造错误，不是产品失败。完整测试仍直接在冻结的目标 worktree 源码上通过。

主要语义证据来自交付 `resources::inventory::tests::f46_declared_components_survive_refresh_and_reopen`，本轮独立全量执行通过。该样本覆盖 4 个已安装 Plugin、6 个 owner edges、未归属 MCP、未声明路径、同一 hard-linked Skill 在多个 Plugin 下具有独立 Binding、重复刷新零 DB 写、重开图相等、重复字段/越界声明失败、移除声明后 inventory 数量下降，以及源样本 SHA-256/size/mtime 前后不变。独立 reviewer-only probes 又逐个确认旧 Binding 已清除，并让同一 transaction 中先处理的 Codex 改动在后续 Claude 解析错误后完整回滚。

## 未覆盖范围

- 内联 MCP definition：本样板只将 manifest 明确指向的本地 JSON 文件纳入 owner 图；inline MCP 的组件关联未覆盖。
- 默认目录推断及无直接 manifest/install/profile 证据的 owner 形态未覆盖。
- Harness provider Skills、Commands、Hooks、remote/runtime 或同步内容未覆盖；没有 owner 证据时不推断。声明路径缺少可读文件时当前扫描无 edge；单独呈现缺失组件的诊断行为未验证。
- 原生 IPC/UI、Unix 平台、真实安装版本与实际客户端加载行为未覆盖。
- 交付样本的源清单按已登记 fixture paths 对比哈希、size、mtime；不检查扫描过程中新增的目录项。实现路径为只读解析，本轮没有发现写入源目录的调用。

## 范围结论

F46 本地核心 owner-edge 样板的实现与必要验证通过，足以支持 Lead 后续安排 UI 工作；本报告不验收该 UI 或 P2-4/P2 整体。
