# P2-3a 多客户端登记与适配共享契约独立审查

日期：2026-12-20\
结论：**通过（共享登记契约及 Codex 回归）**

## 结论

显式 Client 身份、手工实例持久化、跨客户端 ID 区分、未接入客户端显式失败、Codex 文件身份/摘要 helper 抽取、生成绑定及 Codex 原生回归均通过独立复核。建议 Lead 解锁 Sol 开始 P2-3b Claude Code / DeepSeek Harness 适配。

此结论只覆盖共享适配契约与 Codex 回归，不表示两个适配器已实现或 P2-3/P2 整体通过。Claude Code、DeepSeek Harness 的格式解析、配置状态和真实客户端样本仍须由 Sol 实现并另行验收。Unix 身份分支仅静态复核，未在本机动态运行。

## 基线、范围与隔离

- 目标目录 D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie；开始和结束的 git 根、分支、HEAD 为该路径、cindy/proud-ritchie、ac7c4e06488a0f30efcd01a88adc2e34f8838e13。
- 初始已有状态：.gitignore 已修改；既有 .claude/、.github/、docs/refactor 文档/证据、src/、src-tauri/ 未跟踪。审查只新增本报告；实现、Settings、其他审查材料、Lead 文档和 design 未修改。未清理、还原、提交、合并或推送。
- 独立输出全部在 work/review-p2-client-contract-20261219-reviewer-5/：Cargo target（R: 仅映射到该目录）、物理 TEMP/TMP、CODEX_HOME、npm cache、Vitest/Vite cache、构建产物、绑定副本、合成数据、隐藏 WebView2 profile 和日志。E2E 设置 AGENTDECK_TEST_ROOT 为每次新建的合成样本根目录；未读真实客户端配置、未操作桌面前台或系统键盘。使用 Playwright API 直接连接隐藏 WebView2，未使用默认 Playwright 输出。
- Astra 自测目录 src-tauri/target/p2-client-contract-20261219-astra-1/ 未作为本轮输出或测试 target。本轮原生证据来自 work/review-p2-client-contract-20261219-reviewer-5/native-e2e.log，样本根为其 cargo-target/native-hncgds/。

## 逐项判定

### 1. 显式 Client 登记与输入边界 — 通过

- **实现**：src-tauri/src/resources/mod.rs:77-103 定义闭合 Client enum 和 Registration；src-tauri/src/commands/mod.rs:111-123 的 register_agent(client: Client, root: String) 没有可省略的 client 参数。生成绑定 src/generated/bindings.ts:13,85 将 client 声明为必填 Client union：Codex | ClaudeCode | DeepSeekHarness。
- **旧调用点**：src/features/resources/Skills.vue:78-80 明确调用 registerAgent('Codex', root.value)；rg registerAgent( 核对的本地业务调用点均传入 client。
- **动态证据**：resources/tests.rs::registration_preserves_client_identity_on_ambiguous_roots 拒绝未知 enum 字符串。隔离原生 E2E 的 reviewer 副本还通过真实 Tauri invoke 验证 root-only 参数缺失 client 会拒绝，NotAClient 会拒绝。隔离目录仅有 skills/<name>/SKILL.md 时，对 ClaudeCode/DeepSeekHarness 的显式登记返回 UnsupportedClient；之后同一目录显式登记为 Codex 才被接受。两种拒绝均未写入 Agent 行或伪造空成功。

### 2. Client wire/DB 身份与发现行为 — 通过

- **实现**：Rust serde 默认 wire 值和生成绑定一致，测试逐项验证 Codex、ClaudeCode、DeepSeekHarness 序列化/反序列化。Client::instance_id 以 codex:、claude-code:、deepseek-harness: 加规范根组成 ID，见 resources/mod.rs:82-97；Codex 仍调用相同 Client::Codex.instance_id(canonical_root)，见 agents/codex/mod.rs:20-29。
- **动态证据**：Rust 测试用同一规范根断言三种 ID 互异，且手工 Codex Agent 关闭并重开 DB 后 client 与 ID 保持不变。真实 E2E 从默认发现只得到 Codex；手工 Codex 登记后重开进程仍读回 Codex，发现方式分别为 DefaultHome/Manual。默认扫描仍由 resources::discover 固定执行 Codex 根发现（resources/mod.rs:244-254），没有靠 Skills 目录猜测类型。
- **数据库**：Client 是 Agent 数据中的 enum 值；SQL schema 仍为 user_version 2，测试直接断言 2。此次没有新增表/列或 schema migration；身份隔离由稳定 ID 前缀表达。

### 3. 不支持、未知配置状态与能力标注 — 通过（未知状态为静态契约验证）

- **不支持路径**：agents/mod.rs:14-22,30-44 对 ClaudeCode、DeepSeekHarness 的 discover/scan 都返回 UnsupportedClient；没有空资源或替代 Codex 解析器 fallback。E2E 对两种合法 enum 值收到 UnsupportedClient，非法值和缺失值在 Tauri 边界拒绝。错误类别在 src/app/translations.ts:3,17 中英文均有本地化。
- **状态与能力边界**：ConfigState::Unknown 是独立 Rust/TS enum 值（resources/mod.rs:127-133、bindings.ts:87），与 Enabled、Disabled、Unconfigured 不相等；Skills.vue:15,23 分别显示“配置状态未知 / Configuration unknown”。AgentManagedSkillPermissions 是 Capability 中单独的成员，注释明确表示目录访问由 Agent 管理，与 Skill 配置独立（resources/mod.rs:114-120）；它不会被转换成 Binding 的 ConfigState。Codex 实际能力仍仅为 ReadUserSkills、ReadSkillControls。
- 当前两个未接入适配器必须报 UnsupportedClient，因此没有适配器会动态产出 Unknown；本轮确认 enum、TS union 和双语 UI 映射，但未声称运行时 Unknown 状态已由真实客户端覆盖。

### 4. Codex 文件身份/SHA-256 helper 与回归 — 通过（Windows 动态；Unix 静态）

- **实现等价性**：agents/mod.rs:47-78 把 Codex 原有步骤收拢为 read_skill_file：canonicalize → 确认常规文件 → 打开句柄 → 从同一句柄取物理 ID → 读取原始 bytes → SHA-256 → 返回规范路径。Codex 仍用物理 ID 作为 Resource ID，使用 ID+摘要命中解析缓存，并保留原入口路径生成 Binding，见 agents/codex/mod.rs:174-205。缓存命中条件没有放宽为仅按路径或 ID。
- **平台分支**：Windows FILE_ID_INFO、GetFileInformationByHandleEx 和错误返回见 agents/mod.rs:80-104；Unix MetadataExt::dev/ino 与文件句柄 metadata 见 :106-111。两支都从已打开文件取物理身份；Windows API 失败返回 last_os_error，Unix IO 错误沿 Result 传播。Unix 分支本机未编译/运行，记录为未运行。
- **Codex 动态回归**：Rust tests 19/19，包括硬链接共享身份/独立副本分离、摘要相同缓存命中、等长且恢复 mtime 的 SKILL.md/config.toml 改写、绑定及偏好保持、零 DB 写入和 rebuild 重读。原生 E2E 再测 353 字符路径、硬链接共享、多实例关联、独立副本和同 ID/大小/mtime 的摘要变化。日志中 SKILL.md 的 dev、ino、size=55、mtimeNs 保持一致，SHA-256 在手动刷新及下一进程启动各变化一次；UI 经真实命令/SQLite 路径读到新描述和版本。源样本各扫描窗口清单未变化。

### 5. Sol 可独立实现的 adapter contract — 通过（需后续由共享文件负责人接线）

- **接口**：Astra 交付报告为 Sol 列出模块内 discover(root, method) -> Result<Option<Agent>, IndexError> 与 scan(agent, cache) -> Result<Vec<(Summary, Binding)>, Failure>。当前 agents/mod.rs 的静态 match 仅支持 Codex，对其他 Client 显式错误；Claude/Harness 模块目前只有保留注释，没有假实现或动态注册框架。Sol 可在各自模块实现函数与本地样本测试。
- **契约足够性**：根目录由显式 Client 选定的 adapter 校验并 canonicalize；Agent 携带 client、稳定 id、root、discovery、capabilities；Resource/Binding 有共用身份与关联类型；失败应保持 Result 并加安全上下文。当前调用链和文件边界支持模块实现与共享分派分离，Lead 后续需另派 agents/mod.rs / resources/mod.rs 接线；不应由 Sol 越界修改共享文件。
- **约束/限制**：SkillFile::cached 使用共享 SkillCache，键为物理文件 ID，命中还要求 SHA-256 相同，但没有 parser/client namespace。交付契约要求只有当该适配器的 Summary 语义与缓存来源一致时才复用；否则 adapter 应按自己的格式解析，不调用该便捷命中。此约束清楚且无须为未出现的差异新增抽象，但 Sol 的格式样本必须验证其 parser 语义后再决定复用。
- SkillScan.controls 当前仅承载 Codex Controls；尚未支持的 adapters 不会拿它冒充自身配置。未来需要每客户端持久化控制状态时，应由共享文件负责人按真实格式样本扩展，而不是现在引入泛型动态框架。

### 6. Rust 唯一源、绑定生成、存储与真实 IPC — 通过

- Rust 命令参数、返回和 enum 是源定义；bindings.ts 标注为生成文件。对隔离复制的 src-tauri/ 执行真实导出，不触碰正式绑定文件。正式及副本 src/generated/bindings.ts 的 SHA-256 均为 FD4417F517833CBA7255FA0A780A0E25DADA2F9677009B9CCBDF3BA2823D17CD。
- Vue 的登记参数、未知错误翻译和状态标签均与生成类型相符；前端构建中的 vue-tsc 通过。Vitest 验证 Skills 页面调用生成 IPC、手工 Codex 登记及错误本地化。隐藏原生 E2E 实际覆盖必填 client、未知值拒绝、两个 UnsupportedClient、Codex 登记/重开、列表/详情和 SQLite 持久化路径，不以 mock 作为 IPC 证据。
- 未发现本次 SQL schema migration；Rust registration 测试确认 user_version=2。没有把 P2-1 旧验收日志代替本轮复跑。

## 独立命令、结果与证据

执行环境为 Windows/MSVC/rust-lld；Cargo target 和 TEMP/TMP 均在本轮目录，绑定导出使用隔离副本及独立 binding-target。所有日志位于 work/review-p2-client-contract-20261219-reviewer-5/。

| 命令 | 退出码 / 结果 | 日志 |
|---|---:|---|
| cargo fmt --check --manifest-path src-tauri/Cargo.toml | 0 | cargo-fmt.log |
| cargo test --locked --manifest-path src-tauri/Cargo.toml -- --nocapture | 0；19 passed | cargo-test.log |
| cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings | 0；Clippy 通过，含 MSVC 静态 CRT 缺 PDB 链接提示 | cargo-clippy.log |
| cargo build --locked --manifest-path src-tauri/Cargo.toml | 0 | cargo-build.log |
| 隔离副本 cargo run --locked --manifest-path <review>/binding-copy/src-tauri/Cargo.toml -- --export | 0；生成前后 hash 一致 | binding-export.log |
| npm.cmd --prefix src test -- --config <review>/vitest.client-contract.config.ts | 0；27/27 | vitest.log |
| npm.cmd --prefix src run build -- --config <review>/vite.client-contract.config.ts --outDir <review>/ui-build | 0；vue-tsc 通过、2210 modules | frontend-build.log |
| node <review>/codex-native-contract.mjs（直接 Playwright API，隐藏 WebView2 → Tauri → SQLite） | 0；登记/拒绝/重开/共享资源/摘要回归及样本清单断言通过 | native-e2e.log；样本和独立 WebView profile 位于 cargo-target/native-hncgds/ |
| node --check <review>/codex-native-contract.mjs | 0 | node-check.log |

本轮 E2E 副本仅在官方脚本基础上把 Vite root/cache 指向隔离目录，并增加真实 IPC 的非法 Client 值拒绝断言；其余样本、事务/摘要、UI 和源文件清单断言来自冻结实现对应测试脚本。

## 未运行项与解锁建议

- **未运行**：Unix/macOS 文件身份分支动态构建；Claude Code/DeepSeek Harness 真实格式和配置样本；运行时 ConfigState::Unknown（适配器尚未实现）。以上不阻断共享契约审查，但必须在 Sol 实现后补测。
- **剩余约束**：SkillCache 的摘要缓存仅在每个 adapter 的 Summary 语义一致时可复用；Sol 应依据真实样本决定。共享 match/持久化接线由 Lead 单独派工。
- 本轮所有指定契约项与 Codex 回归验证通过。建议 **P2-3a 通过，解锁 Sol 开始 P2-3b**；不将本结论外推为两个新 adapter 或整个 P2 通过。
