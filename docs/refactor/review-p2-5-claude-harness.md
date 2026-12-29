# P2-5 F19 Claude/Harness 项目 Skills 增量独立复审

## 结论

**通过，结论仅限本轮 Claude Code / DeepSeek Harness 项目 Skills slice。** 两个 parser 只从 `inventory::projects()` 提供的已登记根扫描；Claude 读取直属 `.claude/skills/<name>/SKILL.md`，Harness 读取直属 `.dsh/skills` 和 `.agents/skills` 中已证实的目录格式与顶层 Markdown 格式。没有父目录搜索或 nested project 遍历。资源以物理文件身份共享，项目/客户端关联仍由 Binding 表示。相关 Rust 测试、UI 类型检查、E2E 脚本检查、build 和一次隐藏原生 E2E 均通过。

可以继续扩展官方资料已证实、且实现不需推断的项目 Skills 路径；不得据此解锁未有本地权威来源的 runtime、remote、synced、managed 或 custom roots。结论不表示完整 P2 通过。

## 基线与冻结检查

- 目标 worktree：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始时 `.gitignore` 有既有修改，且存在未跟踪的 P1/P2 交付。均予保留。开始及结束时 `src-tauri/target` 都不存在。
- Sol 的 `work/p2-5-sol-20261222-1/frozen.csv` 列出 9 项文件；本轮开始和结束复算的 SHA-256 全部相同，明细在 `work/review-p2-5-claude-harness-luna-20261222-1/frozen-hash-check.json`。没有修改实现、测试、能力矩阵或既有报告。

## 审查结果

| 项目 | 判定 | 证据 |
|---|---|---|
| 登记根边界 | **通过** | `write_snapshot` 在同一写事务中从 `inventory::projects(tx)` 取登记根并传给 `agents::local_inventory`。Claude/Harness 项目扫描只迭代该列表，不读取 Agent CWD 来发现项目。`registered_skill_paths` 只检查给定根下固定相对目录的直属项；父、兄弟、nested、未登记项目均不会因路径内容被推断或递归发现。根或 `SKILL.md` 发生 canonical redirect 时返回错误，不跟随到别处读取。 |
| Claude 根与解析 | **通过** | `claude::project_skills` 只请求 `.claude/skills`，`flat=false` 仅接受 `<name>/SKILL.md`。它调用 Claude 自己的 parser，并以目录名作为可选 front matter 的 fallback。没有接入用户层、plugin、managed 或 session-discovered roots。 |
| Harness 根与解析 | **通过** | `harness::project_skills` 分别请求 `.dsh/skills` 和 `.agents/skills`，`flat=true` 接受直属 `<name>/SKILL.md` 与 `<name>.md`，不递归。使用 Harness 自己的 parser；没有扫描 runtime/remote/provider registry 或其它目录。文件格式依据 `p2-4-research.md` 与本轮 capability matrix 记录的 Harness filesystem Skill 格式。 |
| Scope、Resource 与 Binding | **通过** | 两个 parser 都构造 `Entry::project_skill`，产物为 `Origin::Project`、已登记 Project scope、SkillDirectory proof、Native storage；配置优先级不完整时状态为 Unknown。Resource ID 使用物理文件身份；Binding 另外包含 instance、Project scope、resource 和 target。定向测试以硬链接构造 User/Project 同一物理 Skill，断言 Resource ID 相同、Binding 不同；也检查 Codex/Harness 对同一物理 `.agents/skills` Skill 独立解析出不同状态。 |
| 刷新、回滚与重开 | **通过** | 定向 Rust 用例先验证登记前无 Project 条目、登记后 Project scope 只返回对应条目；关闭/重开数据库和刷新后快照保持一致。通过可识别路径错误触发刷新失败后，旧快照不变；修复 fixture 后刷新才加入新条目。E2E 进一步比较首次 IPC、关闭后的 SQLite、重启后的 IPC 与重启后的 SQLite。 |
| Skills 项目入口 | **通过** | `Skills.vue` 保留旧 Skills snapshot 与插件 Skills 入口，新增 Project skills 入口。`Inventory` 通过 Project origin 和用户选择的 `ScopeFilter::Project(project.id)` 调用生成的库存命令，不在 UI 推断文件或归属。原生 E2E 显式登记一个合成 root，选择该 root ID 后看到 Claude 1 条、Harness 2 条，并逐条检查 scope/detail 路径；未登记 root 中的两种 client Skill 不进入结果。 |
| 源文件与隔离 | **通过，限合成 E2E 证据** | 原生测试在隔离 home/profile/SQLite 中运行。前后 28 个源文件的 SHA-256、size、mtime 清单相等。E2E 的 SQLite、IPC 和日志只由合成样本产生；本 slice 没有连接或执行 MCP、插件、Skill 内容。 |

## 独立命令、退出码与证据

新输出仅在 `work/review-p2-5-claude-harness-luna-20261222-1/`。Windows 环境使用 MSVC 用户工具链 14.44.35207、Windows SDK 10.0.26100.0、`CC=cl.exe` 和 `RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`。Cargo target、`TEMP/TMP`、npm cache、E2E fixture、WebView2 profile 与 SQLite 均放在该目录或其子目录；Node 为 `v24.22.3`。

| 命令 | 退出码 | 独立日志 / 证据 |
|---|---:|---|
| 在 `src-tauri/` 执行 `rustfmt --edition 2024 --config skip_children=true --check src/agents/mod.rs src/agents/claude/mod.rs src/agents/harness/mod.rs src/resources/inventory/tests.rs` | 0 | `rustfmt.log` |
| 在 `src-tauri/` 执行 `cargo test --offline --locked claude_harness_project_skills -- --nocapture` | 0 | `cargo-test.log`；1 passed、46 filtered out |
| 在 `src-tauri/` 执行 `cargo build --offline --locked` | 0 | `cargo-build.log`；构建物位于 reviewer `cargo-target/` |
| 在 `src/` 执行 `npm.cmd exec -- vue-tsc --noEmit` | 0 | `vue-tsc.log` |
| 在 `src/` 执行 `node --check tests/e2e/inventory-native.mjs` | 0 | `node-check.log` |
| 在 `src/` 执行 `node tests/e2e/inventory-native.mjs --project-skills`（单次） | 0 | `native-project-skills.log`；合成证据 `cargo-target/native-inventory-H0aJk5/` |

原生 E2E 汇总：IPC 3 项 Project Skill、SQLite 3 项、登记项目 1 个；关闭/重启快照断言通过。前后源清单各 28 项且完全一致。构建日志包含 MSVC/rust-lld 缺少工具链 PDB 的 LNK4099 诊断，命令仍正常链接并退出 0。

## 未覆盖范围

- 没有重跑全量 Rust、Clippy、全前端测试/生产 build、其它 P2 测试或视觉矩阵。
- 未访问真实客户端目录或真实安装版本，未测试 Unix、Release、运行时 provider、remote/synced/managed/custom roots、ClientRecord 项目证明、项目 trust/优先级或完整自动发现语义。
- 定向测试只使用临时合成样本；测试证明实现契约，不证明客户端实际加载或扫描行为。
