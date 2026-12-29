# P2-4a ProjectProof / MCP key 后续改动独立复审

日期：2026-12-20。交付来源：Astra report `zow98077r1oizdw47oonwp42`。前轮依据：[review-p2-4a-contract.md](review-p2-4a-contract.md) 与 [review-p2-4a-recheck.md](review-p2-4a-recheck.md)。目标 worktree `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。

## 结论与解锁建议

**P2-4a shared contract 后续改动：通过独立复核。建议解锁 Sol 开始 P2-4b 客户端 parser 实现。** 显式项目登记现在有数据库持久化的可信签发路径；反序列化和自动扫描本身不能签发有效 Project；只有已登记的规范根可通过 `replace`。MCP key 保留配置对象成员原名，identity 不依赖 map value；secret 哨兵改写不会改变 IPC/DB。v4 migration、Binding 关联、命令生成绑定也通过本轮隔离验证。

**`cargo clippy --all-targets -D warnings` 仍失败，不能报告为全绿。** 我在新隔离 checkout 独立复现 exit 101，唯一错误是 `src/agents/claude/plugins.rs` 的 `clippy::items_after_test_module`：`mod tests` 在 L106，`catalog` 在 L159。`cargo clippy --bins -D warnings` exit 0。Astra 的前一份与当前自测日志 `src-tauri/target/p24b-proof-astra1/finalclippy.log`、`src-tauri/target/p24b-proof-astra2/clippy.log` 也有相同位置和诊断。这是 Claude 插件模块的现存测试代码布局问题，不在 Astra 本轮列出的 contract 改动范围；因此不阻断 Sol 开始 parser 工作，但应由 Claude 模块负责人单独修复，且在 P2-4b 集成验收前仍需有全 targets Clippy 通过证据。没有修改该文件或抑制 lint。

本报告只覆盖交付所列 shared contract、SQLite、IPC 类型和生成链路；不外推至 client parser、Project ClientRecord、Harness Cordis、Vue 项目登记界面、原生 IPC/E2E 或整个 P2。目标仓库唯一新写入为本报告。隔离 checkout、Cargo/npm cache、TEMP/TMP、target、probe 和日志都在 `work/review-p2-4a-issuer-20261220-reviewer-12/`；没有读取真实客户端配置、启动客户端/MCP、操作桌面或系统键盘。

## 复审项目

| 检查 | 判定 | 独立证据 |
| --- | --- | --- |
| ProjectProof 的生产签发路径 | **通过（仅 Registered）** | [`Project::registered`](../../src-tauri/src/resources/inventory.rs#L135) 是私有构造器，只产生 `ProjectProof::Registered`。生产入口 `register_project` 要求绝对存在目录、canonicalize 后写入 `registered_projects`（L157–165）；`projects()` 只从表中重建有效 Project（L169–173）。IPC command 注册表同时列出 `register_project`/`list_projects`，命令函数只把用户传来的 root 交给显式登记入口（[`commands/mod.rs`](../../src-tauri/src/commands/mod.rs#L164)）。`resources::discover()` 没有调用登记接口；只查根目录中存在 `.git` 不会创建登记记录。当前没有 ClientRecord issuer；`ProjectProof::ClientRecord` 仍只是未签发 variant，实际 client-record 识别不在本轮支持范围。 |
| 反序列化或伪造 Project | **通过** | `Project.verified` 为私有字段并 `#[serde(skip)]`（[`inventory.rs`](../../src-tauri/src/resources/inventory.rs#L36)）；serde round-trip 不保留验证标记，Entry 构造拒绝；`replace` 再校验验证标记和登记表 root（L194、L343–351）。本轮 reviewer probe 先从已登记 Project 序列化/反序列化并确认无效，再为有 `.git` 的未登记目录构造合成 Entry，确认 `replace` 返回错误且无数据库变化。生产适配器不能从扫描候选直接构造有效 scope。 |
| 根规范化、显式注册与 Binding | **通过** | 登记前检查 absolute/dir、`canonicalize()` 并将规范路径存为主键（`inventory.rs` L157–165）；重复 root 与 `root/.` 经过规范化后返回同 ID，`total_changes()` 不增加。reviewer probe 还用 Windows 大小写变体确认它映射回同登记 ID、没有第二次写入。`.git` 存在但未明确登记时 `projects()` 仍为空；register/list 重开后只返回那条登记记录。Project 与 User scope 指向同一物理 Skill 时 Resource ID 相同、Binding ID 不同；按 Project ID 查询只返回对应 Project binding，且重开数据库后 root/Project ID 保持稳定。 |
| `replace` 登记根检查 | **通过** | 未登记但 synthetic issuer 标记有效的 root 进入 `Entry::new` 后，`replace` 因 `registered_projects` 无对应规范 root 而拒绝；显式登记后同一 root 的 row 才能写入。该验证发生在批次插入前，失败事务回滚且 `total_changes()` 不变。`replace` 不从任意文件路径或 `.git` 目录建立项目身份。 |
| SQLite v4 migration、保留与失败回滚 | **通过** | [`storage::open`](../../src-tauri/src/storage/mod.rs#L1) 在原有 migration transaction 中从 v0–v3 附加创建 `registered_projects(root TEXT PRIMARY KEY NOT NULL)` 并升到 v4；现有 v2 test 保留 legacy Skill Binding 与 favorite/authored，v3 reopen test 保留 preference 并确认需显式登记，v2→v4 冲突 probe 确认整个升级回滚、旧 schema/version/数据保留。新 Rust 全套 38/38 通过，覆盖以上 tests。未做真实生产数据库迁移。 |
| MCP map key 与敏感 value | **通过** | [`McpKey::entries`](../../src-tauri/src/resources/inventory.rs#L71) 对 map 成员名直接 `name.clone()`，保留 Unicode、空格和标点；它不会把 value 纳入 key/Resource ID/Binding。`Entry::new` 的 MCP ID 只包含 kind、物理文件 ID 和 key；Binding 再表达 instance/scope/target（L263–275）。审查 probe 用相同原名、不同 command/URL/header/env sentinel 构造 entries，JSON key 原样保留，Entry JSON/SQLite 行与 `total_changes()` 不变，DB/IPC 不含哨兵。`entries()` 对 value 做的仅是 object 形状检查并把引用交给 parser；它不把值用作定位键。MCP `version=None` 继续避免整文件 digest 传播。客户端自己的名字限制留给对应 parser。 |
| IPC 与 TypeScript 生成绑定 | **通过（生成链路）** | [`commands/mod.rs`](../../src-tauri/src/commands/mod.rs#L38) 注册两个命令；Rust 导出产生 `registerProject(root)` 与 `listProjects()`，`Project` 含 `id/root/name/proof`，不暴露 `verified`。隔离连续两次执行 `cargo run --locked -- --export`，两次 SHA-256 相同，并与目标 `src/generated/bindings.ts` 相同：`E08FA217A076D524AC291C7B6EFCB698D19E259ABB67E8EF5EE3B2FEC953A0FD`。没有执行隐藏 WebView2/Tauri 原生 IPC。 |

## 独立命令、退出码与证据

开始时核对仓库根/分支/HEAD/status，保留原有 `.gitignore` 修改与未跟踪资料；`review-p2-4a-proof-recheck.md` 当时不存在。将 `src-tauri` 与 `src` 复制到新 checkout，排除原 target、work、node_modules 与 dist。环境采用 `docs/refactor/toolchain.md` §6：rustc/cargo 1.100.1、Node 24.22.3、npm 12.2.3、MSVC 14.44.35207、Windows SDK 10.0.26100.0、`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`。`CARGO_HOME`、`CARGO_TARGET_DIR`、TEMP/TMP、CODEX_HOME、CLAUDE_CONFIG_DIR、DSH_HOME、npm cache 和 build 输出都指向本轮 review 目录。

| 命令（Rust 在隔离 `checkout/src-tauri`，npm 在隔离 `checkout/src`） | 退出码 / 结果 | 日志 |
| --- | --- | --- |
| `cargo fmt`（只格式化隔离 reviewer probes） | 0 | `cargo-fmt.log` |
| `cargo fmt --check` | 0 | `cargo-fmt-check.log`；补充最终检查 `fmt-check-case.log` 也为 0 |
| `cargo test --locked reviewer_ -- --nocapture` | 0，2 probes 通过 | `reviewer-targeted.log`；两个 probe 的最终单独复跑为 `project-probe-case.log`、`mcp-probe-case.log`，均 exit 0 |
| `cargo test --locked` | 0，38 passed | `cargo-test-locked.log`；补充最终复跑 `cargo-test-final.log` 也是 38/38 |
| `cargo build --locked` | 0，debug build | `cargo-build-locked.log` |
| `cargo clippy --locked --bins -- -D warnings` | 0 | `cargo-clippy-bins.log` |
| `cargo clippy --locked --all-targets -- -D warnings` | **101，失败：Claude plugins 的 `items_after_test_module`** | `cargo-clippy-all-targets.log` |
| `cargo run --locked -- --export` ×2 | 两次 0，生成 hash 与重复 hash 一致 | `bindings-export-first.log`、`bindings-export-repeat.log`、`bindings-hash.txt` |
| `npm.cmd ci --cache <review-dir>/npm-cache` | 0 | `npm-ci.log` |
| `npm.cmd run build -- --outDir <review-dir>/vite-dist` | 0 | `frontend-build.log` |

退出码与绝对证据路径在 `results.tsv` 和 `case-final-results.tsv`；工具版本/隔离路径在 `environment.txt`，开始 git 状态在 `status-before-report.txt`。Rust 静态库输出有 LNK4099 缺少 PDB 警告，不影响成功命令退出码。Reviewer probe 初稿曾因自身对不支持 `Clone` 的 `Entry` 调用 `.clone()` 而编译失败；修正 probe 后 targeted、全量 Rust tests 均通过。初稿日志及退出码保存在 `*-initial-compile-error.log`、`initial-attempt-results.tsv`，不与最终 clippy 结论混淆。

## 下一步边界

- 解锁 Sol 开展 P2-4b parser 工作，可使用显式登记的 Project root；ClientRecord 形式尚无 issuer，Harness Cordis project record 也未接线。能力和报告不得把这部分写成已支持。
- P2-4b 必须从客户端真实静态记录建立 Project Binding；不得以 `.git`、遍历发现的目录或 serde Project 值自动登记。
- Claude plugins 全 targets Clippy 失败单独交由其模块负责人处理；不因它隐藏或改写本轮 101。建议在 P2-4b 集成验收前重跑 `cargo clippy --locked --all-targets -- -D warnings` 并要求 exit 0。
- 本轮未运行 client-specific parser、Harness Cordis 解析、Vue project UI、真实配置扫描、隐藏原生 IPC/E2E、release 或 Unix 验证；不代表整个 P2 通过。
