# P2-6 R19 Plugin/MCP core 修复独立复审

## 结论

**通过，范围限 R19 F18 compare core。** 上轮两项阻断已闭合：Plugin 比较现在覆盖经安装根验证后的所有普通文件（含未声明和二进制），MCP 比较现在返回字段级脱敏差异。身份校验、Catalog 拒绝、只读和秘密隔离边界保留。

插件文件或 MCP 私有值变化时，`changes` 可以非空而 `CopyVersion` 相同，因为私有差异未进入公开版本摘要。后续 UI 必须以 `changes` 呈现差异，不能仅依据版本摘要判断相等；本轮没有审查 UI。

## 基线与冻结哈希

- 工作树：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始状态含既有 `.gitignore` 修改和未跟踪成果；均保留。
- 修复 `frozen.csv` 的三项哈希在开始与验证后均匹配；证据为 `work/review-p2-6-f18-plugin-mcp-recheck-luna-20261223-1/frozen-hash-check.json`。
- `src-tauri/target` 全程不存在；Cargo target、临时文件和日志均在本轮唯一输出目录。

## R1：安装 Plugin 内容投影

**通过。** `src-tauri/src/resources/inventory/comparison/private.rs:15-55` 以已验证 package root 遍历目录树，遇到每个普通文件后将规范化相对路径映射到分块 SHA-256；`BTreeMap` 使投影路径稳定排序。该投影在内存中，摘要不会序列化。

`symlink_metadata` 检查符号链接及文件类型；Windows reparse attribute `0x400` fail-fast；规范路径越根返回 `InvalidRoot`；既非目录也非普通文件的类型返回 `InvalidConfig`。无法读取的文件/目录传回受限 `IndexError`，不包含路径正文。目录本身不构成内容，空目录变化不产生文件差异。

`Private::mark_changes` 对文件路径并集比较摘要：新增/删除输出路径及 `[absent]` 一侧标记，原地内容变化输出两侧 `[REDACTED]` 标记；二进制按原始字节分块处理，不转文本。测试 `native_compare_undeclared_package_files_and_escape` 验证未声明 hook 文件编辑、二进制新增、同内容对照及删除，且越界 junction/symlink 报 `InvalidRoot`。相同路径二进制内容的单独覆盖用例未提供；实现使用同一字节摘要比较分支，已有测试覆盖同路径文本编辑及二进制文件存在/缺失。

`inventory/comparison.rs:111-140` 先按 agent/安装记录/manifest/owner 重新扫描并验证选定 Resource ID、Binding、proof 和 origin；未通过安装记录的目录不会作为已安装 Plugin 比较对象。Catalog 仍由 `compare.rs:103-120` 按真实资源 kind 拒绝。所有 package 内容仅从验证后的真实安装根读取，不执行脚本。

## R2：MCP 脱敏差异

**通过。** `Private::Server(Map<String, Value>)` 是仅内存类型，未实现 `Serialize` 或 `Debug`。`private.rs:58-103` 先重算物理文件 ID + entry key locator，再按 Codex TOML、Claude JSON 或 Harness YAML row/serverName 取精确配置对象。`mark_changes` 比较内存值但只产出固定 allowlist 字段名、`other`、`[REDACTED:left/right]` 或 `[absent]`；env/header 按整个字段比较，不序列化键或嵌套值。命令、URL、token 等原值和原值摘要不进入结果、版本或错误。

`native_compare_same_transport_masks_each_changed_field` 验证同 transport 下 command、URL、env、headers、authorization、token、args 及未知字段变化均有非空脱敏变化；未知字段名本身不会输出。`native_compare_same_transport_toml_and_yaml` 覆盖 Codex TOML 与 Harness YAML。相同配置仍返回空 changes；两类测试均检查零 `db.total_changes()`。

`check_safe` 对四类 sentinel 的原文和 SHA-256 摘要检查比较成功/错误结果及 SQLite bytes；reviewer 对本轮日志逐项扫描四类原文及摘要，命中均为 0，证据 `sentinel-log-scan.json`。MCP 配置当前没有持久化值快照；`CopyVersion` 仍由公开安全投影生成，所以私有值变化可能使版本相同而 `changes` 非空，已在结论中明确。

## 既有行为与验证结果

- `compare.rs:103-120` 继续只接受真实 Resource ID；Catalog、缺失 ID、同 ID 和混合 kind 拒绝。分组 ID 不对应资源行，按 NotFound 处理。
- Skills 仍走原 `read_skill` 分支（`compare.rs:144-148`），物理 ID、源版本校验和行差异逻辑保持。旧 Skills 专项测试本轮未复跑，按增量要求仅做静态核对。
- 相关 Rust 文件的 frozen 哈希验证未改变；无 schema/生成绑定/UI 修改。

| 命令 | 结果 | 证据 |
| --- | --- | --- |
| `rustfmt --edition 2024 --config skip_children=true --check src/resources/compare.rs src/resources/inventory/comparison.rs src/resources/inventory/comparison/private.rs`（`src-tauri`） | exit 0 | `work/review-p2-6-f18-plugin-mcp-recheck-luna-20261223-1/rustfmt.log` |
| `cargo test --offline --locked native_compare_ -- --nocapture`（`src-tauri`） | exit 0，6 passed、50 filtered；测试自身完成 debug test build | `work/review-p2-6-f18-plugin-mcp-recheck-luna-20261223-1/native-compare-tests.log` |

Cargo 使用 Windows MSVC 用户工具链和隔离 `CARGO_TARGET_DIR=work/review-p2-6-f18-plugin-mcp-recheck-luna-20261223-1/cargo-target`、`TEMP/TMP=.../temp`。链接输出含 MSVC 静态库 PDB 缺失的 LNK4099 警告，exit code 仍为 0。完整命令、环境和退出码见 `commands.txt`、`environment.txt`、`results.json`。

## 未覆盖范围

没有运行全量 Rust、Clippy、前端、E2E、UI 或视觉矩阵；没有启动客户端/MCP server，也没有实际 Tauri IPC。Windows reparse/junction 有定向测试；特殊文件类型通过类型分支静态核对，未构造动态样本。二进制同路径内容编辑未单独动态断言。以上不改变本次 R1/R2 核心结论；后续 UI 必须保留“版本相同但私有差异非空”的语义。
