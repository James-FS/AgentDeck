# P2-1 Codex Skills 样板独立复核

日期：2026-12-19　结论：**退回**

## 结论摘要

首启发现、空快照、失败回滚、v1 快照升级、SQLite 持久化、硬链接身份、命令错误传播、生成绑定及隔离原生链路均有独立通过证据。但仍有两个扩展阻断：

1. **既有快照不会检查外部变化。** 实测启动和进入 Skills 页面不会重复扫描；磁盘新 Skill 只有点击“重建索引”后才可见。设计 §3.1 要求后续先读索引再检查变化，§7 规定手动刷新检查变化、显式重建才全扫。当前只有全量重建入口，且 `decisions.md` 未见按 D49 批准此范围缩减，因此不能把这一边界直接判为符合设计。
2. **Windows 长路径的配置状态仍会误报。** 353 字符 Skill 路径的配置项使用不带 `\\?\` 前缀的正常绝对路径，扫描所得路径带该前缀，虽然二者指向同一 NTFS 文件且 `enabled=false`，页面/SQLite 仍记录 `Unconfigured`。使用带前缀的同一长路径则得到 `Disabled`。大小写及 `/` 分隔符变化的短路径通过。

因此不建议解锁 Sol 的客户端扩展。请将这两项交回 Astra：补齐设计所要求的变化检查，或由产品负责人依 D49 正式批准范围变更；并修复长路径比较、添加正反断言后复测。

本结论只针对 Codex Skills 核心样板，不是三客户端或整个 P2 的验收结论。F46 插件归属、项目范围、其余资源类型/来源和其他客户端仍未覆盖。

## 基线与隔离

- 目标根目录：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`；分支：`cindy/proud-ritchie`；HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。初始 status 中已有的文档、P1 证据及 `src/`、`src-tauri/` 状态均保留；首轮报告与清单只读，未改 Settings、P1 测试、进度/验收/决策/设计或实现。
- 独立输出位于 `work/review-p2-prototype-recheck-20261219-reviewer-2/`：Cargo target、TEMP/TMP、CODEX_HOME、npm cache、构建输出、合成数据、SQLite、WebView2 profile 和日志均置于该目录。未读取真实 Codex 配置，未操作桌面前台或系统级键盘；所有原生窗口由 debug 配置隐藏。
- 纠正并披露一次审查环境设置失误：首次 `cargo test` 的环境脚本从 `src-tauri/` 当前目录解析 target，产物暂落在 `src-tauri/work/...`，并因 `cl.exe D8050` exit 101。已将该次产物移动保存在本轮 review 目录的 `cargo-target-initial-setup/`，修正 review 内 `env.ps1` 使用 `$PSScriptRoot`，随后在指定唯一目录内重跑通过。后续 Cargo/TEMP/TMP/CODEX_HOME 均使用正确路径。Vitest 生成的 cache 结果也保存在 review 目录 `vitest-cache/results.json`。
- 所有下述样本均为本轮新建的合成 Codex 目录，所有输出在 review 子目录；真实扫描未声称客户端已经加载 Skill。

## 十二项清单结果

### P2-R1 实例发现与扫描边界 — **失败**

- **实现**：`src/app/App.vue:24-30` 在非 Skills 首屏调用 `listAgents`；Skills 页在 `src/features/resources/Skills.vue:67-78,88` 也调用该命令。`src-tauri/src/commands/mod.rs:91-97` 委托 `resources::initialize`；`src-tauri/src/resources/mod.rs:234-253` 用事务检查 `skill_snapshot`，仅无标记时发现并扫描，有标记时只读 `agents`。显式重建走 `commands/mod.rs:96-98` 的全量 `scan`。
- **通过的子场景**：隔离原生首次启动时 SQLite 不存在，已有合成 Skill 被登记；空目录会建立空快照；空快照重开后不会因后加文件自行扫描；失败重建保留既有快照；v1 数据升级后先读取旧实例/偏好，显式重建时将偏好迁到文件 ID。`cargo test --locked` 13/13 通过。隐藏应用探针 `node native-snapshot-reopen.mjs` exit 0，日志 `native-snapshot-reopen-fixed2.log`，DB/样本在 `samples/snapshot-zwycCE/`：首次应用启动发现 `first-skill`；进入 Skills 页面及重开应用均未发现后来新增的文件；显式重建后才可见；损坏配置的错误上下文未泄密且失败没有覆盖快照。
- **未单独驱动的子场景**：真实应用默认先进入 Overview；本轮没有把 Skills 设为首次空 DB 的初始路由后再启动。该路由的静态调用路径是 `Skills.vue:67-72,88` → `list_agents` → 同一 `initialize`，但不把它记为单独动态复现。
- **失败依据**：这证明当前代码对既有快照的行为稳定，但也证明它不检查后续变化。设计 `design.md:87` 要求后续读索引并检查变化，`design.md:226` 明确手动刷新检查变化、显式重建才全扫，F15（`design.md:43`）要求自动发现。当前页面只有“重建索引”，`initialize` 不检查默认目录、实例或 Skills 的变化。开发验收说明记载了该边界，但没有找到依 D49 通过的范围批准记录（`design.md:319`）。这不是可直接判通过的实现细节。
- **判定**：首启发现、空结果、回滚、迁移和避免无意重复全扫均通过；已有快照变化检查不符合现有正式设计且无批准的范围变更，故本项整体失败。

### P2-R2 只读扫描与解析完整性 — **通过（当前样本范围）**

- **实现**：`src-tauri/src/agents/codex/mod.rs:53-99,100-195` 只读 TOML 与 `SKILL.md`，解析 front matter、计算摘要并把损坏/缺失文件表示为 `Invalid`/`Missing`；没有执行 Skill 内容、命令或服务的入口。
- **验证**：`cargo test --locked` exit 0，13/13；`snapshot_identity_and_preferences` 覆盖 BOM、CRLF、多行描述、有效/损坏/缺失 front matter、伪凭据哨兵及源文件字节不变。隐藏原生 E2E `node tests/e2e/codex-native.mjs` exit 0，`native-e2e.log`；脚本扫描前后清单比较通过，隔离样本在 `cargo-target/native-FCgUZt/`。配置损坏通过错误返回，不伪装为空结果。
- **限制**：样本是合成内容，不证明其他客户端的真实格式兼容。

### P2-R3 三类资源与来源证据 — **未运行 / 未覆盖**

- 当前数据模型只有 `ResourceKind::Skill`、`Scope::User` 及 `User/Custom/Builtin` 来源（`resources/mod.rs:74-118`）。无插件清单、插件组件或 MCP 样本；F46 所需 Skills/MCP 回溯插件归属没有依据，按未覆盖处理。未把该能力外推为通过。

### P2-R4 资源身份、聚合与共享关联 — **失败**

- **通过的子场景**：`agents/codex/mod.rs:220-251` Windows 使用打开文件句柄查询 `FILE_ID_INFO`，Unix 使用 dev+ino。Rust `hard_links_share_identity_but_copies_do_not`、`shared_directory_preserves_both_bindings`、`discovery_paging_and_independent_versions` 通过；原生 E2E 以硬链接、独立同内容副本和两个实例验证两个真实 Resource ID、绑定数 `[1,2]`、共享绑定保留两个实例；junction、偏好重读/重扫和详情按真实 ID 定位均有测试。`native-e2e.log` exit 0。
- **短路径通过**：`agents/codex/mod.rs:198-217` 规范 `/` 为 `\`，用 Windows `CompareStringOrdinal(..., ignoreCase=1)` 比较；隐藏原生探针中大小写变化及正斜杠配置路径均将 `enabled=false` 识别为 Disabled。`native-long-prefix.mjs` exit 0，日志 `native-long-prefix.log`。
- **失败：扩展路径前缀**：隔离样本长 353 字符。`native-recheck.mjs` 在 `native-recheck.log` exit 1：TOML 保存同一物理文件的无前缀绝对路径，SQLite 返回的资源路径为 `\\?\...`，`enabled=false` 最终状态是 `Unconfigured`。配置路径改用 `\\?\` 前缀后，354 字符样本在 `native-long-prefix.log` exit 0 且状态为 `Disabled`。这将问题限定为长路径的前缀变化，而不是文件缺失或配置解析失败。
- **原因与影响**：`dunce::simplified` 对可安全简化的短路径去前缀，但对超过 MAX_PATH 的路径保留前缀；其后只是比较 UTF-16 字符串，无法把长路径的有/无 `\\?\` 前缀认作同一项。造成配置停用状态被误报，违反 §5.1 的状态区分要求。

### P2-R5 用户范围与项目范围 — **未运行 / 项目范围未覆盖**

- 本样板只声明 `Scope::User`（`resources/mod.rs:111-114`），未建 Project 或项目 Binding；没有两个项目及无归属样本。不会把用户范围结果描述为项目验收通过。

### P2-R6 SQLite 身份、事务与重读一致性 — **通过（当前模式）**

- **实现**：`src-tauri/src/storage/mod.rs:1-30` 开外键并事务迁移；`resources/mod.rs:234-301` 初始化和重建使用事务，失败回滚；bindings 外键引用资源及实例。v1→v2 `skill_snapshot` 标记用既有实例判定。
- **验证**：`cargo test --locked` exit 0，含 `v1_snapshot_is_read_before_explicit_reindex_and_preferences_follow_the_file`、损坏配置回滚、未知 schema 拒绝和空快照用例。原生 DB `samples/snapshot-zwycCE/skills.db` 在应用退出/重开后可读，偏好和实例保留。Rusqlite 锁定为 `=0.37.0`、`bundled`；独立 Windows 测试构建与原生 E2E 均成功。仅验当前样板 schema，不声称 P0 全部迁移已重新验收。

### P2-R7 Tauri 命令错误契约与传播 — **通过（有样本证据）**

- Rust 错误类型 `IndexError` / `Failure { kind, context }` 位于 `resources/mod.rs:8-59`；命令在 `commands/mod.rs:50-120` 补安全上下文。生成绑定声明 `Failure`（`src/generated/bindings.ts:100-103`），类别在 `src/app/translations.ts:2-3,16-17` 本地化，`App.vue:52` 和 `Skills.vue:114` 呈现上下文。
- 隐藏原生 IPC 对损坏配置实际返回 `{kind: InvalidConfig, context: "Codex #<短摘要> / config.toml"}`，UI 呈现本地化错误。伪凭据 sentinel 和测试根绝对路径均未出现在错误上下文；NotFound 使用 Skill ID 摘要。证据：`native-e2e.log`、`native-snapshot-reopen-fixed2.log`，均 exit 0。Rust 权限拒绝测试也保留稳定类别与安全文件标签。

### P2-R8 Rust 生成绑定 — **通过**

- Rust 为通信定义源，`src-tauri/check.ps1:11-14` 在生成前后比对哈希。将 `src-tauri/` 与 `src/` 复制到 `binding-copy/` 后，执行 `cargo run --locked -- --export` exit 0；复制品生成前后及原 `src/generated/bindings.ts` SHA-256 均为 `B8CA1DECE296FF85B137CA011D763FF2E3B00E44031B29D16E126DC92F80FC10`。日志 `binding-export.log`。原生成文件未被写入。

### P2-R9 Vue 列表与详情的真实数据路径 — **通过（Skills 样板）**

- `Skills.vue:39-65,67-89` 通过生成绑定查询真实 SQLite 快照、列表和详情；聚合组携带具体 ID，详情/收藏使用 `summary.id`。`native-e2e.log` exit 0 覆盖列表、详情、多实例绑定、独立副本切换、收藏持久化、搜索及 NotFound。真实 Vue→Tauri IPC→SQLite 路径已执行；`skills.spec.ts` 的 mock 只作为组件局部证据。

### P2-R10 演示样本与真实发现数据边界 — **通过（样板范围）**

- `router.ts:11-14` 仅浏览器 Skills 使用演示 `Resources.vue`；Tauri Skills 用 `Skills.vue`。`App.vue:51` 与 Skills 明示演示/快照边界。原生 E2E 由合成磁盘样本、真实生成命令和隔离 DB 得到结果，未拿 mock 行冒充扫描结果；界面注明实际加载未验证。

### P2-R11 测试有效性、样本完整性与隔离 — **通过（本轮执行范围）**

- `cargo test --locked` 13/13；关键断言检查状态、ID、Binding、源字节、哨兵及失败后的旧快照，而非仅 `is_ok` 或计数。Vitest 27/27；build 含 `vue-tsc --noEmit`。原生 E2E 扫描前后 manifest 相等。
- 本轮隔离根/DB/Profile 示例：`cargo-target/native-FCgUZt/`、`samples/snapshot-zwycCE/`；全部合成。Cargo target、临时目录、NPM cache、生成绑定副本、Vitest cache JSON 和日志保存在唯一 review 输出目录。默认 Playwright output 与 P1 证据未运行、未触碰。正式 `codex-native.mjs` 的 `pageerror` 监听只记录错误；补充的 `native-snapshot-reopen.mjs` 在最终 exit 0 运行中将页面错误作为失败断言。
- 早期辅助探针日志中有若干 exit 1 来自审查脚本复用样本、字段解包或本地化控件名假设；未作为实现失败证据，最终新建唯一样本脚本 `native-snapshot-reopen.mjs` exit 0 重测了首启、页面重开、应用重开和回滚。长路径未匹配是单独保留并复现的实现失败，见 R4。

### P2-R12 安全与异常状态回归 — **通过（有限样本）**

- 扫描仅读文件，解析结果进入快照，不执行 Markdown/YAML/TOML 内容。伪凭据 sentinel 未进入 SQLite 或错误上下文；损坏配置会返回 InvalidConfig 并回滚，不覆盖原快照。缺失/损坏/权限拒绝有明确状态或错误。证据分别在 `resources/tests.rs`、`native-e2e.log`、`native-snapshot-reopen-fixed2.log`。
- `Cargo.lock` 已没有 `serde_yaml` 或 `unsafe-libyaml`；`cargo tree --locked -i yaml_serde` 与 `-i libyaml-rs` 均 exit 0，锁定链为 `yaml_serde 0.10.7 → libyaml-rs 0.3.0`。实际测试和 Windows 原生编译确认依赖链可用。上游称 `yaml_serde` 为持续维护 fork，但 `libyaml-rs` 自述仍是 libyaml 的 C 到 unsafe Rust 翻译；这次依赖验证不等于没有 unsafe 代码或没有其他解析器风险。未运行独立 `cargo audit` 或 fuzzing。参考：[yaml_serde README](https://github.com/yaml/yaml-serde#readme)、[libyaml-rs README](https://github.com/yaml/libyaml-rs#readme)。

## 独立命令与结果

全部日志：`work/review-p2-prototype-recheck-20261219-reviewer-2/`。

| 命令 | 退出码与结果 | 原始证据 |
|---|---:|---|
| `cargo fmt --check` | 0 | `fmt.log` |
| `cargo test --locked`（正确隔离环境复跑） | 0；13 passed | `cargo-test-recheck.log` |
| `cargo clippy --locked --all-targets -- -D warnings` | 0；有 MSVC 静态 CRT LNK4099 PDB 警告 | `clippy.log` |
| `cargo build --locked` | 0 | `cargo-build.log` |
| 隔离副本 `cargo run --locked -- --export` | 0；绑定哈希一致 | `binding-export.log` |
| `cargo tree --locked -i yaml_serde` / `-i libyaml-rs` | 各 0 | `cargo-tree-yaml.log`、`cargo-tree-libyaml.log` |
| `npm.cmd test` | 0；27/27 | `vitest.log` |
| `npm.cmd run build -- --outDir <review>/ui-build` | 0；含 `vue-tsc --noEmit` | `frontend-build.log`，产物 `ui-build/` |
| `node tests/e2e/codex-native.mjs` | 0；隐藏原生 WebView2→Tauri→SQLite | `native-e2e.log` |
| `node native-snapshot-reopen.mjs` | 0；首启、页面/应用重开、不重复扫描、显式重建、错误回滚 | `native-snapshot-reopen-fixed2.log` |
| `node native-long-prefix.mjs` | 0；长路径带 `\\?\` 前缀时 Disabled | `native-long-prefix.log` |
| `node native-recheck.mjs` | **1；实际为 Unconfigured，预期 Disabled** | `native-recheck.log`，R4 失败证据 |

## 未覆盖、归因与后续门槛

- 本轮无验证受阻项。Unix、非 NTFS 文件系统、发布构建/性能、其他客户端、项目范围、插件/MCP 归属、三类资源及来源矩阵均未运行。F46 没有样本证据，保持未覆盖；P2-1 结论不外推为三客户端或整个 P2 通过。
- P1 语言 radio 的 ArrowRight 失败本轮未复跑。首轮审查在移除 P2 Skills 路由/页脚接入的隔离对照中同样复现 28/29，且无历史基线；仍作为独立 P1 问题，不归因于本轮 P2。
- **解锁 Sol 前必须完成**：① 对 §3.1 后续变化检查的实现补齐，或取得符合 D49 的正式范围批准并更新验收依据；② 修复正常长路径与扩展路径前缀比较，新增超过 260 字符的真实隔离文件测试，覆盖无前缀配置与扫描规范路径、大小写及分隔符，并确认 `enabled=false` 仍为 Disabled。修复后至少复跑相应 Rust tests、生成绑定/前端类型检查和隐藏原生 E2E。
