# P2-1 Codex Skills 样板第四轮独立复核

日期：2026-12-19\
结论：**通过（仅 P2-1 Codex Skills 核心样板）**

## 结论摘要

第四轮修复闭合了第三轮 R1 的同元数据内容变化缺陷。独立 Rust 测试和隐藏原生 E2E 均验证：SKILL.md 与 config.toml 的物理文件 ID、大小及 mtime 完全不变而字节摘要变化时，启动检查/手动刷新会更新解析内容；资源 ID、Binding ID 和偏好保持稳定。E2E 重启进程后又确认 SQLite 与 Vue 详情展示更新后的描述、摘要版本及 Disabled 状态。摘要不变时解析结果复用且不发生 SQLite 写入；显式重建会重新解析。

本轮 Rust tests 18/18、Clippy、构建、隔离绑定导出、Vitest 27/27、前端构建及隐藏 WebView2 → Tauri IPC → SQLite E2E 均独立通过。建议解锁 Sol 后续客户端扩展，范围仅限 Codex Skills 样板门槛已通过；这不代表 F46 插件归属、项目范围、其他资源类型、三客户端或整个 P2 已验收。R3、R5 的无样本能力仍如实记为未运行/未覆盖。

## 基线与隔离

- 唯一目标：D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie。审查前后 git 根、分支和 HEAD 分别为该路径、cindy/proud-ritchie、ac7c4e06488a0f30efcd01a88adc2e34f8838e13。
- 初始既有状态为 .gitignore 已修改、既有文档/证据及 src/、src-tauri/ 未跟踪。审查未更改实现或此前报告/证据；结束时仅本报告是新增仓库文档。未提交、合并或推送。
- 本轮产物全部在 work/review-p2-prototype-round4-20261219-reviewer-4/：独立 Cargo target、TEMP/TMP、CODEX_HOME、npm cache、Vitest/Vite cache、前端构建、绑定副本、SQLite、合成 Codex 样本、隐藏 WebView2 profile、脚本和日志。临时 R: 仅映射该目录，验证结束后已解除。未读取真实 Codex 配置，未操作桌面前台或系统级键盘。
- 原生测试通过 AGENTDECK_TEST_ROOT 指向审查目录下合成数据，隐藏 WebView2 窗口使用独立 profile。E2E 是直接 Playwright API 脚本，没有使用 Playwright 默认输出目录。Astra 的 src-tauri/target/p2-repair-3-20261219-astra-1/ 只作只读对照；结论基于本轮独立结果。
- 日志及样本根：work/review-p2-prototype-round4-20261219-reviewer-4/。原生样本与数据库在其 cargo-target/native-fXXFuZ/；随机目录名由测试运行时生成。关键日志：cargo-test.log、native-e2e-recheck.log、binding-export-recheck.log、vitest.log、frontend-build.log。

## 十二项清单判定

### P2-R1 实例发现与扫描边界 — 通过

- 依据：F1/F15/F16；§3.1、§4、§5.1、§6、§7；D26/D37/D39/D47/D49。实现位于 src-tauri/src/agents/codex/mod.rs:83-101,174-205、src-tauri/src/resources/mod.rs:245-277,284-365，UI 入口位于 src/app/App.vue:24-34 与 src/features/resources/Skills.vue:67-96。
- Skills 文件以打开后的文件句柄取得物理身份，以读取到的原始字节计算 SHA-256；身份用于稳定资源 ID，摘要只决定是否复用 Markdown 解析结果。config.toml 先对原始 UTF-8 内容求摘要，只有摘要不同才解析 TOML；反序列化结果仅取 [[skills.config]] 的 path 和 enabled。缓存不含原始配置文本。
- resources/tests.rs 中 equal_size_restored_mtime_detects_skill_and_config_edits 对 Skill 与配置文件均断言等长改写、恢复 mtime 后内容仍被更新；描述、SHA-256 版本、Binding ID、Disabled/Enabled 状态与收藏/自制偏好都有具体断言。unchanged_digests_reuse_skill_and_config_parses_until_rebuild 人为制造 DB 缓存值与磁盘内容不同，验证不变摘要下保留缓存值、刷新零写入，而显式 rebuild 重读后恢复磁盘解析值。refresh_reuses_unchanged_metadata_and_reconciles_only_changes 覆盖普通新增/修改/移除、无变化零写入及无效配置失败后旧快照保留。
- 独立 E2E 再现第三轮探针。SKILL.md 前后 dev=2852179880、ino=1407374884392169、size=55、mtimeNs=1700000000000000000 不变；SHA-256 从 260c1c… → 765260…（手动刷新）→ ec667a…（下一进程启动）。config.toml 前后 dev=2852179880、ino=1125899907675086、size=401、mtimeNs 同样不变；摘要 ea0e00… → 1af835… → ea0e00…。SQLite 探针确认摘要与当前文件相符，缓存控制字段仅为 path、enabled，正文和伪凭据哨兵均缺席。手动刷新与进程重启后，UI/SQLite 描述分别为 updated manually、updated on start；版本匹配对应 SHA-256；同一长路径资源 ID、Binding ID 436ae6…、favorite/authored 均保留，配置状态按内容变为 Enabled、Disabled。
- 冷启动空库发现、空快照后重开自动发现、v1 快照读取/升级、普通增删改、既有快照刷新、失败回滚均由本轮 Rust 测试复跑；原生 E2E 也覆盖首次发现及进程重开。代码区分 Refresh 与 Rebuild，没有周期定时器调用全量 rebuild。Refresh 为检测同元数据内容变更会读取并哈希扫描范围内文件；缓存避免重复解析及不变 DB 写入，rebuild 才清空索引解析缓存。没有做性能基准，不对大规模目录耗时作结论。
- 启动页和 Skills 页面使用增量 Refresh 命令；Skills 页面先读列表/详情，再刷新。E2E 验证真实命令链路结果，但没有加入调用次数计数器，不把页面进入时的增量检查等同为显式全量 Rebuild。

### P2-R2 只读扫描与解析完整性 — 通过（合成样本）

- 依据：F1/F14；§2、§5.1、§6、§7；D2/D28/D31/D39。解析实现位于 agents/codex/mod.rs:58-76，只读 SKILL.md 并解析名称/描述。
- snapshot_identity_and_preferences 覆盖 BOM、CRLF、多行 YAML、有效/损坏 front matter、配置禁用和伪凭据哨兵，并逐字节比较 Skill/config 文件。read_denied_is_not_an_empty_scan 验证拒绝读取返回错误而不是成功空结果。原生脚本在扫描窗口前后对合成目录逐项比较路径、内容 SHA-256、大小和 mtime；各窗口断言一致。没有执行 Skills、动态配置或外部服务。

### P2-R3 三类资源与来源证据 — 未运行 / 未覆盖

- 依据：F3/F14/F20/F21/F46；§2、§5.1、§5.2、§8.2。当前样本是 Codex Skills，不包含插件清单、MCP、其他资源类型或客户端。
- F46 插件归属、Plugins/MCP 来源、Claude Code/DeepSeek Harness 与三类资源能力不能据此判通过；这不是本次 Codex Skills 样板的动态验证范围。

### P2-R4 资源身份、聚合与共享关联 — 通过（Windows 隔离样本）

- 依据：F17/F18；§5.1、§5.2；D6/D10/D22/D47。实现位于 agents/codex/mod.rs:133-219,225-286；持久化聚合位于 resources/mod.rs:326-360。
- hard_links_share_identity_but_copies_do_not、shared_directory_preserves_both_bindings、discovery_paging_and_independent_versions 覆盖 NTFS 硬链接、独立副本、多实例共享 Binding 与 51 条分页。junction 用例断言两个实例的关联都保留。
- 隐藏原生 E2E 对 353 字符真实隔离路径覆盖大小写/斜杠组合与 \\?\ 配置路径；enabled=false 始终是 Disabled，Binding 未丢失。它还覆盖硬链接共享 Resource ID、两个不同实例 Binding、独立同名同内容副本 ID 分离、内容摘要改变时资源/Binding ID 和偏好稳定。测试对受检扫描窗口源文件清单逐项相等。
- 未构造 UNC 网络共享，也未强制触发 Windows CompareStringOrdinal 的 OS 错误分支；不将未测路径外推为已验证。

### P2-R5 用户范围、项目范围与来源归属 — 未运行 / 项目范围未覆盖

- 依据：F19；§5.1、§5.2；D6/D23。样板 Binding 为用户范围；本轮无两个隔离项目根目录样本，未验证项目归属及项目筛选。

### P2-R6 SQLite 身份、事务与重读一致性 — 通过（当前样板 schema）

- 依据：§4、§5.1、§5.2、§6、§8.2；D26/D39。SQLite 更新位于 resources/mod.rs:284-365，Refresh/Rebuild 均在事务中提交；条件 upsert 避免无变化写入。
- failed_binding_write_rolls_back_both_digests 在临时 DB 注入 Binding 更新失败，断言错误类别为 Database、旧 Skill 内容/版本/Disabled Binding/偏好不变，agents.controls.version 仍为失败前摘要。无效配置和拒绝读取也不覆盖旧快照。E2E 在手动刷新、进程重启后直接只读 SQLite，核对内容、版本、Binding、状态及偏好。
- 测试库、触发器和配置均在本轮临时目录。这里只重验当前样板 schema，不声称覆盖 P0 的所有历史迁移版本。

### P2-R7 Tauri 命令契约与错误传播 — 通过（所测错误类别）

- 依据：§4、§5.2、§8.2；D37/D39。错误类型及安全上下文在 resources/mod.rs:8-59、命令适配在 commands/mod.rs:50-131，前端用生成绑定和中英文类别呈现。
- 隐藏 WebView2 真实 IPC 对损坏 config.toml 返回 InvalidConfig 和 Codex #<12位摘要> / config.toml；UI 呈现本地化错误类别与该上下文。不存在 Skill 返回 NotFound 与摘要 ID。失败 IPC 响应/错误上下文不含配置正文、伪凭据或绝对根路径；SQLite 私有缓存仅存摘要与 path/enabled 字段，不存原始 TOML。Rust 拒绝读取及数据库失败用例确认失败显式返回且旧数据保留。
- 证据限于上述错误类别；没有穷举所有操作系统与 SQLite 错误上下文。

### P2-R8 Rust 生成绑定 — 通过

- 依据：§4、§5.2、§7、§8.2；D19/D37/D39。Rust 契约生成 TypeScript，前端绑定位于 src/generated/bindings.ts。
- 在 work/.../binding-copy/ 的隔离副本中执行 cargo run --locked --manifest-path <review>/binding-copy/src-tauri/Cargo.toml -- --export，最终复核 exit 0。正式绑定、生成副本 SHA-256 均为 CC946D3FD1517FFC9420181AC8C344978C01F7AFEE61F1C83A6C087CF007F8CB；正式文件未被生成器写入。前端构建包含 vue-tsc --noEmit 并通过。

### P2-R9 Vue 列表与详情的真实数据路径 — 通过（Codex Skills 样板）

- 依据：F3/F18；§3.1、§4、§5.2；D10/D37。Tauri 路由进入 Skills.vue，组件通过生成绑定调用 list/detail/refresh/rebuild/偏好命令。
- 隐藏原生 E2E 经真实 Vue、Tauri IPC、SQLite 验证列表、搜索、分页/副本选择、详情、禁用状态、偏好保存与重读、错误状态及更新后的描述/版本。不是 mock invoke 或演示行作为集成证据。

### P2-R10 演示样本与真实发现数据 — 通过（样板范围）

- 依据：F14/F15；§2、§7、§8.2；D2/D39。E2E 合成客户端目录由本轮脚本创建，发现结果来自真实 Rust 命令和隔离 SQLite。页面标记只读扫描快照 / 未验证实际加载。未宣称 Skill 已由客户端加载；浏览器演示页不作为原生发现证据。

### P2-R11 测试有效性、样本完整性与隔离 — 通过（执行范围）

- 依据：§7、§8.2、AGENTS.md、D39/D40/D41 及 P0 隔离要求。Rust 用例断言摘要、描述、资源/Binding ID、状态、偏好、源文件内容、错误类型、旧快照和 SQLite total_changes()；E2E 比较扫描窗口前后样本清单。Vitest 为 27/27。没有放宽断言、改写正式 fixture 或复用既有 P1/P2 输出。
- E2E 的 pageerror handler 只记录浏览器未处理异常；其本身不代表无页面异常断言。本轮通过具体列表/详情/IPC/SQLite、源文件清单断言和进程 exit 0 验证目标功能，不将监听器当作额外错误覆盖证明。
- 本轮所有写入样本仅为 cargo-target/native-fXXFuZ/ 等审查临时目录；源文件检查窗口清单 SHA-256/长度/mtime 均一致。初次 Cargo tree 命令因未加载本轮工具 PATH 未执行；一次绑定导出尝试因相对 manifest path 错误 exit 101，修正为绝对隔离副本路径后导出 exit 0、哈希一致。这些是命令启动路径问题，不是实现失败；最终成功命令及日志均单独记录。

### P2-R12 安全与异常状态回归 — 通过（有限样本）

- 依据：§4、§5.2、§6、§7；D2/D26/D28/D31；AGENTS.md。扫描源静态只读解析，不执行 Skill 或配置中的命令。
- 伪凭据哨兵未出现在 SQLite 或 IPC 错误；配置正文未入库，仅存 SHA-256 和 path/enabled 对。损坏配置、拒绝读取、注入事务失败均显式返回并保留原快照。无额外 fallback 或错误吞没。
- Cargo.lock 中没有 serde_yaml 或 unsafe-libyaml package；独立 cargo tree --locked -i yaml_serde、-i libyaml-rs、-i rusqlite 均 exit 0，链路为 yaml_serde 0.10.7 → libyaml-rs 0.3.0，rusqlite 0.37.0 可独立构建及测试。此结果仅确认依赖链可用，不扩大成“无 unsafe 代码/无其他解析器风险”；本轮未跑 audit/fuzz。

## 独立命令与退出码

所有日志均位于 work/review-p2-prototype-round4-20261219-reviewer-4/。

| 命令 | 结果 | 证据 |
|---|---|---|
| cargo fmt --check --manifest-path src-tauri/Cargo.toml | exit 0 | cargo-fmt.log |
| cargo test --locked --manifest-path src-tauri/Cargo.toml -- --nocapture | exit 0；18 passed | cargo-test.log |
| cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings | exit 0；无 Clippy 错误。仅有 MSVC 静态 CRT 缺 PDB 的链接提示 | cargo-clippy.log |
| cargo build --locked --manifest-path src-tauri/Cargo.toml | exit 0 | cargo-build.log |
| cargo tree --locked --manifest-path src-tauri/Cargo.toml -i yaml_serde | exit 0 | cargo-tree-yaml-serde.log |
| cargo tree --locked --manifest-path src-tauri/Cargo.toml -i libyaml-rs | exit 0 | cargo-tree-libyaml-rs.log |
| cargo tree --locked --manifest-path src-tauri/Cargo.toml -i rusqlite | exit 0 | cargo-tree-rusqlite.log |
| 隔离副本 cargo run --locked --manifest-path <review>/binding-copy/src-tauri/Cargo.toml -- --export | exit 0；正式与副本绑定 hash 相同 | binding-export-recheck.log |
| npm.cmd --prefix src test -- --config <review>/vitest.round4.config.ts | exit 0；27/27 | vitest.log |
| npm.cmd --prefix src run build -- --config <review>/vite.round4.config.ts --outDir <review>/ui-build | exit 0；含 vue-tsc；2210 modules | frontend-build.log |
| node <review>/codex-native-round4.mjs（隐藏 WebView2、直接 Playwright API） | exit 0；真实 Vue/Tauri/SQLite 与样本完整性断言通过 | native-e2e-recheck.log；样本、DB、WebView profile 在本轮 cargo-target/native-* 下 |

## 未覆盖事项与建议

- R3/F46 插件归属、MCP、Plugins、其他资源类型/来源；R5 项目范围；Claude Code、DeepSeek Harness 和整个 P2 能力矩阵均未覆盖。请在 Sol 后续任务和后续 P2 验收中逐项核实，不把本结论外推。
- 未动态测试 UNC 网络路径、CompareStringOrdinal OS 错误分支、非 NTFS 环境、大规模目录性能、解析器 fuzz/audit；也未重验 P0 全部历史迁移。
- 本轮未复跑 P1 Settings 语言单选测试，不重新归因既有 P1 失败。
- 建议 Lead 接受本轮 P2-1 Codex Skills 样板通过，解锁 Sol 后续客户端扩展；扩展期间仍需独立检查资源类型/来源、F46、用户与项目范围及共享关联，不能将本报告作为整个 P2 通过证据。
