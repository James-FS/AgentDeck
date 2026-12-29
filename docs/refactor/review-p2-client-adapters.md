# P2-3b Claude Code / DeepSeek Harness 适配独立审查

日期：2026-12-20

## 结论

**总体：验证受阻。** 对 Claude 与 Harness 两个模块及能力矩阵完成静态独立审查，未发现需要退回这两个模块的实现缺陷；但本轮 Rust 测试、Clippy 和构建均在编译阶段被环境缺少 MSVC linker 阻断，不能据此签收模块验证。

Sol 报告中的“同一物理文件得到不同解析状态”**不阻断 P2-3b 模块本身验收**：Claude 和 Harness 都按各自格式重新解析，不复用共享摘要缓存，且测试显式覆盖这一差异。它**阻断后续共享扫描/SQLite 接线验收**，因为当前资源级摘要及 Codex 解析缓存没有解析器来源。此结论不等于客户端 IPC、SQLite、Vue 或整个 P2 已通过。

## 基线与隔离

- 目标根目录：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`；分支 `cindy/proud-ritchie`；HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。
- 开始时已有 `.gitignore` 修改及 `.claude/`、`.github/`、`docs/refactor/`、`src/`、`src-tauri/` 等未跟踪内容，均保留。审查报告与本轮输出目录在开始时均不存在。
- 仅新增本报告及本轮输出目录 `work/review-p2-client-adapters-20261220-reviewer-6/`。Cargo target、Cargo home/cache、TEMP/TMP、CODEX_HOME 和日志均设置在该目录。未读真实客户端文件、未运行客户端、未操作桌面前台或系统键盘。
- 本机为 Windows/MSVC Rust 工具链（cargo/rustc 1.100.1；环境记录见 `work/review-p2-client-adapters-20261220-reviewer-6/logs/environment.log`）。Windows SDK 存在，但本 PowerShell 进程找不到 `link.exe`，`vswhere` 未发现已注册的 Visual Studio C++ 工具实例；因此需要链接的验证不能完成。隔离 Cargo 缓存中下载的依赖也仅写入本轮目录。

## 分项审查

### 1. Claude Code 发现、解析与错误边界 — 静态通过

`src-tauri/src/agents/claude/mod.rs:17-43,55-127,130-163` 要求绝对根，按所选客户端根下的 `skills/` 扫描一层目录，跳过点号开头的目录；缺少 `skills/` 时默认/环境发现返回无实例，手工登记返回 `InvalidRoot`。每个子目录都保留为诊断条目，缺少 `SKILL.md` 时为 `Missing`。

解析行为与 Claude 当前 Skills 文档一致：YAML frontmatter 可选；省略名称时用目录名，省略描述时用正文首个非空行。BOM、CRLF 和多行 YAML 的合成用例在 `tests.rs:5,17-103`。畸形或未闭合头标为本地 `Invalid`，不冒充 Claude 的运行状态；矩阵已说明官方文档称不可解析的 frontmatter 仍可能加载正文。模块不读取权限或 settings，也不会将其推导为启停状态。

边界 IO 错误通过 `Result` 返回，并在 `scan` 增加客户端及实例摘要上下文（不含绝对根路径、配置全文或解析原文）。本轮未能动态执行测试，错误类别与样本完整性断言仍待运行。

### 2. DeepSeek Harness 发现、解析与错误边界 — 静态通过

`src-tauri/src/agents/harness/mod.rs:17-44,55-132,135-200` 扫描所选根的 `skills/`，仅处理直接子目录内的 `SKILL.md` 与根层 `.md` 文件，并跳过 `.system`。这符合 Harness 当前文件系统 provider 文档所述 bundle 与 top-level Markdown 格式；没有递归误收嵌套 `SKILL.md`。

解析要求 frontmatter、非空 `name` 与 `description`，名称只接受非空小写 ASCII 字母/数字连字符分段。两个调用标志接受布尔、0/1 及文档列出的大小写不敏感字符串；非法值使条目标为 `Invalid`，不会静默视作允许。合成样本在 `tests.rs:5,17-98,161-171` 覆盖 bundle、flat file、缺失项、坏名称及坏调用值。配置未读取，Binding 保持 `Unknown`。

扫描没有写文件，错误经 `Result` 传播并带客户端/实例摘要上下文。官方 Harness 文档来源为未固定版本的 `master`；交付矩阵明确未覆盖项目、`~/.agents/skills`、组合配置、远程主机及原生同名优先级，没有将模块能力描述为全格式兼容。

### 3. Client、Discovery、实例、资源身份及 Binding — 静态通过

两个模块使用固定的 `Client::ClaudeCode` / `Client::DeepSeekHarness`，由共享 `Client::instance_id(canonical_root)` 产生不同客户端前缀的实例 ID；模块不根据目录内容猜客户端。默认/环境发现标为 `Source::User`，手工根标为 `Source::Custom`，范围为 User。每个入口用实例 ID 与入口路径生成独立 Binding；状态恒为 `ConfigState::Unknown`，仅提供 `Inspect` 操作。

资源 ID、物理路径、版本摘要通过 P2-3a 的同一打开文件 helper 生成，Binding 保留各入口路径。测试结构覆盖硬链接共享 Resource ID、独立副本保持不同 ID、多个 Binding、等长且恢复 mtime 后摘要变化（Claude：`tests.rs:106-170`；Harness：`tests.rs:100-159`）。本轮这些断言未实际执行。符号链接行为不是本轮专项验证项，也没有把它列为已动态验证。

### 4. 跨解析器摘要/缓存反例 — 模块正确，接线阻断

`src-tauri/src/agents/harness/tests.rs:174-203` 构造同一纯正文文件：Claude 按可选 frontmatter 规则得到 `Normal`，Harness 因缺少必需头得到 `Invalid`，Resource ID 和内容摘要相同、Binding 不同。Harness 的相同用例使用来自 Claude 的缓存值，但 Harness 仍重新解析当前字节，返回 `Invalid`。两个新适配器的 `scan` 都将缓存参数命名为 `_cache`，没有把其他 parser 的摘要当作本客户端结果，符合 P2-3a 的缓存约束。

共享风险确实存在于尚未接线的公共层：`resources::SkillCache` 是按 Resource ID 索引的单份 `Summary`（`resources/mod.rs:173-184`）；`SkillFile::cached` 只核对 ID 与摘要，不知道 parser 来源（`agents/mod.rs:57-62`）；Codex 会消费这类缓存（`agents/codex/mod.rs:174-194`）。`write_snapshot` 从 SQLite 读这份缓存并传给每个 agent，同时通过 `seen` 只写入一次同 ID Summary，实际结果取决于扫描顺序（`resources/mod.rs:315-350,367-374`）。因此如果已存行来自 Claude，Codex 对相同字节可能错误复用 Claude 的 `Normal` 状态，而 Codex 格式解析应为 `Invalid`。

**最小接线门槛（无需扩展公开契约或 schema）：**

1. 接线前明确并测试单份 Resource Summary 的稳定选择规则，结果不得依赖 agent 输入顺序或旧快照来源。
2. Codex 不得把来源不明的共享 Resource Summary 当作自身 parser cache。没有可证明 parser 来源时应重新解析；若保留复用，来源隔离必须在私有内部缓存路径中完成。
3. 增加同物理文件多客户端的 SQLite 集成回归：变更 agent 顺序、旧快照来源及刷新/重开，断言摘要选择稳定、Codex 状态正确、所有 Binding 保留。

这不要求本轮改动模块或公共数据类型。上述检查通过前，不应签收共享多客户端接线。

### 5. 能力矩阵与范围 — 通过

`docs/refactor/p2-client-capability-matrix.md:3-18` 将两个适配器标成基于当前官方文档、安装版本未确认；区分手工/用户来源及 `Unknown` 状态，列出合成样本与未覆盖根、配置、插件、MCP、项目和真实客户端加载。文档也已明确记录跨 parser 摘要与缓存冲突。它没有声称两个适配器已接入 Tauri/SQLite/Vue，也没有把 Codex P2-1 样板外推为三客户端或整个 P2 通过。

核对依据：Claude [Skills](https://code.claude.com/docs/en/skills)、[Settings](https://code.claude.com/docs/en/settings)、[Environment variables](https://code.claude.com/docs/en/env-vars)；DeepSeek Harness [filesystem skill provider](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/skill/skill-filesystem/README.md) 与 [Skills subsystem](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/skills.md)，均按 2026-12-20 可访问的当前文档核对。

## 独立命令与结果

命令均从仓库根执行，Cargo 输出隔离在本轮目录；日志路径相对仓库根：

| 命令 | 退出码 / 判定 | 证据 |
|---|---|---|
| `cargo fmt --check --manifest-path src-tauri/Cargo.toml` | 0，通过 | `work/review-p2-client-adapters-20261220-reviewer-6/logs/cargo-fmt.log` |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml -- --nocapture` | 101，受阻；在编译 build script 时报告 `linker link.exe not found`，没有执行测试用例 | `.../logs/cargo-test.log` |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml agents::harness::tests::one_physical_file_can_have_different_client_parse_results -- --nocapture` | 101，受阻；同一 linker 环境错误，未运行反例测试 | `.../logs/cargo-test-cross-parser.log` |
| `cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings` | 101，受阻；编译 build script 时缺少 linker，未得到 Clippy 结论 | `.../logs/cargo-clippy.log` |
| `cargo build --locked --manifest-path src-tauri/Cargo.toml` | 101，受阻；编译 build script 时缺少 linker | `.../logs/cargo-build.log` |

UI、生成绑定及隐藏 WebView2/IPC/SQLite E2E 未运行：本轮文件范围没有 UI/命令改动，且两个 adapter 尚未接入；本报告不以此宣称端到端通过。由于 linker 阻断，合成样本扫描前后完整性、硬链接/独立副本动态结果及跨 parser 回归都**未运行**，不能用 Sol 的自测日志代替独立证据。

## 收尾

未修改被审实现、P2-3a、Lead 文档、其他审查报告或已有证据；未清理、覆盖、还原或提交工作树内容。需要可用的 MSVC C++ linker 后，独立重跑本节受阻命令。当前可确认的结论仅为：**适配器静态审查通过；独立动态验证受阻；共享摘要/缓存风险阻断后续接线验收。**
