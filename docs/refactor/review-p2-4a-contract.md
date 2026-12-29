# P2-4a shared inventory contract 与 SQLite v3 独立审查

日期：2026-12-20。依据 Astra 交付报告 `k5tlrm6u6883lh666dwecj4c`、[P2-4 官方格式调研](p2-4-research.md)、design.md §3/§5/§7/§8.2 与已批准 R18。目标 worktree `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。

## 结论

**结论：退回 shared contract，修正后再接入 P2-4b parser。** SQLite v2→v3 迁移、旧 Skills/Binding/preference 保留、生成绑定和本次独立构建/测试均通过。但当前 contract 有两个违反资源/关系边界的问题：MCP Resource ID 混入 instance 与 scope；新 Skill inventory 与旧 Skill snapshot 被 `UNION ALL` 同时展示，而写入 API 未限制或去重。MCP 的 proof/key 语义和项目 proof 目前还依赖适配器的口头契约，未由共享类型完整约束。

本次只读核对目标文件；没有修改目标实现、旧测试、Lead 文档、矩阵、design 或旧报告。所有可运行构建副本、临时测试和输出仅在 `work/review-p2-4a-contract-20261220-reviewer-10/`。没有访问真实客户端配置、启动 MCP server、操作桌面或发送系统键盘输入。

## 具体发现

### 退回项

1. **MCP Resource ID 包含 Binding 维度，导致相同定义被拆成多个资源。** [inventory.rs](../../src-tauri/src/resources/inventory.rs#L196) 对 `Mcp` 和 `Catalog` 都以 `(kind, instance, scope_key, file.id, key)` 求 ID。instance 和 scope 本应由 Binding 表达；相同物理配置文件及 entry key 被两个实例或两个 Project scope 引用时，会生成不同 Resource ID，偏离 §5.1 “按 MCP definition 定位”和 D6 资源/使用关系分离。现有 `local_contract` 还断言同文件同 MCP key 换 Project scope 后 Resource ID 不同（`inventory/tests.rs` 的 `assert_ne!(a.resource_id, ...)`），把该差异固化为预期。请让定义身份基于源配置物理身份及稳定 entry key（必要时保留 parser/client 格式命名空间）；instance、scope 和实际目标留在 Binding ID/字段。

2. **Skill 有两个未去重的展示来源。** [inventory.rs](../../src-tauri/src/resources/inventory.rs#L148) 接受 `Definition::Skill`，[replace](../../src-tauri/src/resources/inventory.rs#L261) 可写入任意 kind；但同文件 `INVENTORY` 查询用 `UNION ALL` 同时读 `local_entries` 与旧 `skills/bindings` snapshot，见 [inventory.rs](../../src-tauri/src/resources/inventory.rs#L330)。同一个物理 Skill/实例/入口一旦同时进入两个表，会返回两行：Resource ID 相同、Binding ID 不同，列表重复，详情还可能选到来源不确定的行。本审查在隔离副本中新增 reviewer probe，直接复现 `Entry::new(Skill)` + 旧 snapshot 后两条相同 Resource 行；日志 `review-probes-round2-test.log`，2 个 probe 均通过。请明确 Skill 只由一个存储投影持有，或在共享查询/Binding identity 中合并；不能只靠“调用者不要同时传 Skill”而不在 contract 中限制。

3. **MCP Definition 未要求配置/manifest 类 proof，key 也只是普通 String。** [Entry::new](../../src-tauri/src/resources/inventory.rs#L148) 对 `Definition::Mcp` 无条件接受 `key`，没有要求 `Proof::Configuration` 或插件场景的 `Manifest/InstallRecord`。因此 `Origin::User + Proof::Marketplace + Definition::Mcp` 也能进入 contract，与 Catalog 的独立 kind 和静态来源证据相矛盾。key 的过滤只拒绝部分控制字符、`${}@?=&` 和 `://`；它不能保证适配器传入的是配置 entry locator，而非 URL、命令或低熵敏感值。当前合成 sentinel 未以明文进入 IPC/SQLite，是正面证据，但并不能替代此输入契约。请仅允许来源类型与资源类型匹配的 proof，并要求 adapter 只提交规范 entry key/transport；不把原始配置值作为 key、错误上下文或输出字段。

### 已验证通过

| 项 | 结果与证据 |
| --- | --- |
| Rust/IPC resource type 与 Catalog 区分 | **通过（有限范围）**：`ResourceKind` 有 `Skill/Plugin/Mcp/Catalog`；Catalog 仅接受 `Proof::Marketplace`，与 Plugin kind 分开。`Entry/Query/InventoryPage/Detail` 由 Rust 定义，`commands` 提供 list/detail，无 IPC 任意写入 Entry 的命令。生成绑定列出各类型、Project scope 和查询字段。Plugin 是否已安装仍需适配器以认可的本地安装路径/InstallRecord 证明；不能把任意 manifest-only 文件展示为“已安装”。 |
| Project path 规范化与筛选 | **通过路径处理；proof authority 受限**：[LocalScope::project](../../src-tauri/src/resources/inventory.rs#L113) 要求绝对、现存目录并 canonicalize，Project ID 从 canonical root hash 得出；`Query` 以 Project ID 精确筛选，合成用例通过。当前构造器只存 `ProjectProof::{Registered,ClientRecord}` 声明，没有登记记录/client record 的引用或查验；现有测试用任意 temp dir 直接传 proof。因此契约只能表达“可信 adapter 声称有证据”，并未独立证明 R18。P2-4b 必须只从显式登记或真实 client record 构造该值并覆盖测试；不能从扫描到的任意目录/`.git` 自行升格 Project。 |
| Plugin owner edge | **通过（显式关系）**：[owned_by](../../src-tauri/src/resources/inventory.rs#L238) 要求 owner 为 Plugin、子项为 Skill/MCP、同 instance/scope，子项 proof 为 Manifest/InstallRecord；`replace` 要求 Plugin 来源的子项有 owner 且 owner 在同批次。详情能回查 owner 和 components。边界是 adapter 仍需确认 manifest/install record 确实声明该 component；仅目录邻近或 Cache 路径不能调用 `owned_by` 冒充证据。 |
| effective state / Catalog / F21 / authored | **通过**：`Effective::Incomplete` 或 Unknown scope 强制成为 `ConfigState::Unknown`；Catalog 一律 Unknown。默认 query 排除 Catalog、Builtin、CacheOnly，Disabled 无过滤仍可见；显式 kind/origin 可筛回。favorite/authored 按 `resource_id` 读写，且 authored 不从 origin 推导。 |
| Storage 与来源拆分、zero-write、owner 和 stale-entry 行为 | **通过（按调用者事务约定）**：`Origin`、`Proof` 与 `Storage::{Native,Cache}` 是独立字段；同一批次所有 rows 必须属于目标 agent，父项存在且同 scope；重复 replace 不改变 `total_changes()`。本审查在隔离副本 probe 额外确认：成功空批次删除该 instance 的 local entries；中途遇无 owner Plugin component 时丢弃事务会回滚先前插入。`replace` 本身不提交事务，因此调用者必须把错误向上返回或显式 rollback，不能捕获后 commit 部分批次。 |
| v2→v3 migration / 保留旧数据 | **通过**：[storage::open](../../src-tauri/src/storage/mod.rs#L1) 在 Immediate transaction 内附加创建 `local_entries` 及索引，不重写旧 `agents/skills/bindings/preferences`。原测试 `v2_upgrade_preserves_skill_binding_and_preferences` 通过。本审查还在隔离副本对真实 `storage::open` 注入 v3 index name 冲突，使迁移在表已建后失败；随后确认 user_version 仍为 2、旧 Skill/preference 数据仍在且新表回滚。reviewer-authored probe 在 `review-probes-round2-test.log` 通过。 |
| MCP 原始敏感值 | **通过明文不落库/IPC；保留派生摘要风险**：隔离 sentinel 覆盖 command/header/env/URL，断言返回 JSON、SQLite 字节都不含这些值，且源文件前后相同。Entry 只含 key/transport，不连接、不展开变量、不运行命令。注意 `Entry::new` 复用 `read_skill_file`，`version` 是整个配置文件字节 SHA-256，会随 secret 变化并返回 IPC；这不是明文泄漏，也没有解析 secret，但属于敏感配置的派生指纹，未验证产品是否需要对 MCP 隐藏/改用安全字段摘要。

### 尚未闭合但不扩大本轮实现范围

- F20 含 Managed 来源，但 `Origin` 目前没有 `Managed`；R18 排除 remote/synced/runtime，并未说明本地 managed 配置是否也排除。当前不要硬映射到 User/Builtin，矩阵应标为未覆盖，若 P2 要展示本地 Managed 来源需按 D49 决定后再扩展。
- `Definition::Plugin` 可凭 Manifest 或 InstallRecord 创建，但没有安装状态/安装记录 ID。Catalog 单独分 kind 是正确的；P2-4b 仍需只从明确安装目录/记录输出 Plugin，manifest 单独发现的普通包不能伪称客户端已安装。
- `Entry::new` 将 file status 固定为 Normal，并要求 path 当前可读；本轮没有验证 Invalid/Missing 配置能否作为条目展示。实际 parser 是否以稳定错误状态/scan error 报告坏配置，留给适配器审查。
- 仅验证 shared contract 和合成 SQLite 数据；未运行 Codex/Claude/Harness parser、真实项目 record、完整 inventory UI 或隐藏原生 IPC/E2E。不能据本报告认定 Plugins/MCP 端到端已通过。

## 独立复测命令与证据

为避免触碰已有 target/node_modules，先将 `src-tauri` 与 `src` 复制到隔离目录 `work/review-p2-4a-contract-20261220-reviewer-10/checkout/`；排除原工程 `src-tauri/target`、`src-tauri/work`、`src/node_modules`、`src/dist`、`src/test-results`。实际依赖缓存、target、TEMP/TMP、CODEX_HOME、CLAUDE_CONFIG_DIR、DSH_HOME、npm cache、Vite dist 和日志均在本轮唯一 work 目录。Windows MSVC 用户工具链 14.44.35207、rustc/cargo 1.100.1、Node 24.22.3、npm 12.2.3。MSVC include/lib、`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld` 按 `toolchain.md` §6 配置；合成环境目录指向同一隔离目录。没有读取真实客户端配置。

| 命令 | 退出码与结论 | 日志/证据 |
| --- | --- | --- |
| `cargo fmt --check` | 0，通过 | `cargo-fmt-check.log` |
| `cargo test --locked` | 0，29 passed | `cargo-test-locked.log` |
| `cargo clippy --locked --all-targets -- -D warnings` | 0，通过；MSVC 静态库 LNK4099 PDB 提示不改变 exit code | `cargo-clippy-locked.log` |
| `cargo build --locked` | 0，debug build 通过；相同 LNK4099 提示 | `cargo-build-locked.log` |
| `cargo run --locked -- --export`（隔离 checkout） | 0；只生成隔离副本 `src/generated/bindings.ts` | `cargo-bindings-export.log` |
| baseline 与隔离生成绑定 SHA-256 比较 | 0，相同：`285DA3B5C71E1C9BEC72613FEDB3FEFB1F18256CEA430C7DB51247E0FF4099D2` | `bindings-hash.txt` |
| `npm ci --cache <review-dir>/npm-cache` | 0 | `npm-ci.log` |
| `npm test` | 0，5 files / 29 tests passed | `vitest.log` |
| `npm run build -- --outDir <review-dir>/vite-dist` | 0，构建通过 | `frontend-build.log` |
| 隔离副本额外 `cargo test --locked reviewer_ -- --nocapture` | 0，2 个本审查 probe 通过：Skill 双投影、v2→v3 DDL 失败回滚 | `review-probes-round2-test.log`；格式/退出码 `review-probes-round2.tsv` |

测试探针仅添加在隔离 checkout，不改目标工作树。第一版 reviewer probe 曾因引用不可见的 fixture helper 编译失败（exit 101，保留 `review-probes-test-initial.log`）；修正隔离测试后 2/2 通过。额外 probe 的格式检查在只对隔离副本运行 `cargo fmt` 后通过。项目原有 29 个 Rust tests 与 29 个 Vitest tests均单独复跑成功。

## 阶段限制与退回要求

可以保留本轮已验证的 v2→v3 additive migration、数据保留、回滚、zero-write、偏好与生成绑定证据。接入 P2-4b 前，Astra 需先解决 MCP Resource ID 与 Binding 维度混合、Skill 双投影这两项；明确 MCP proof/key 限制及 ProjectProof 由何种登记/client record 产生。之后独立复测应保持隔离新目录，未覆盖的客户端 parser、实际项目来源、Vue inventory 页面及 native IPC 不应在本契约报告中提前宣布通过。
