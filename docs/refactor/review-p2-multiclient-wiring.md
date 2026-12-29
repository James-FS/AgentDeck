# P2-3c 多客户端 Skills 扫描与 SQLite 接线独立审查

日期：2026-12-20\
结论：**通过（限本报告覆盖的共享接线与更新后的原生 E2E）**

本轮未发现阻断 P2-3c 接线的缺陷。三个客户端的发现和扫描分派、共享物理资源及完整 Binding、摘要选择顺序、Codex parser 缓存隔离、旧快照重解析和 SQLite 更新路径均通过静态检查与独立复测。更新后的隐藏 WebView2 → Tauri IPC → SQLite E2E 通过。

此结论不代表项目来源、Plugins/MCP、完整 Vue 多客户端手工登记表单、真实客户端程序、Unix 动态行为、Release 构建或整个 P2 已通过。

## 基线与范围

- 仓库根：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始与结束时均保留既有状态：`.gitignore` 修改，以及既有未跟踪的 `.claude/`、`.github/`、`docs/`、`src/`、`src-tauri/`。本报告是唯一新增的仓库文件；没有修改实现、测试、能力矩阵、验收材料或旧报告。
- 审查对象：Astra 交付报告 `ujep257rtsd1ttlm4ctiz6x6` 所述的 `src-tauri/src/agents/mod.rs`、`agents/codex/mod.rs`、`resources/mod.rs`、`resources/tests.rs`；Sol 本轮的 `src/tests/e2e/codex-native.mjs` 与 `docs/refactor/p2-client-capability-matrix.md`。
- 依据：`AGENTS.md`、设计文档相关 F/D 要求、P2-3a 独立契约报告、P2-3b 适配器审查及复测报告。未重复运行 P2-3b 纯本地适配器测试。

## 逐项结论

| 检查项 | 判定 | 证据与结果 |
|---|---|---|
| 三客户端默认根、环境根与发现分派 | **通过** | `resources/mod.rs:253-301` 按 Codex、Claude Code、DeepSeek Harness 分别选取 `CODEX_HOME`、`CLAUDE_CONFIG_DIR`、`DSH_HOME` 或 `.codex`、`.claude`、`.dsh`；`agents/mod.rs:14-23` 对 `Client` 做穷尽分派。`resources/tests.rs:813` 起的根选择测试覆盖三种客户端。原生 E2E 确认隔离测试根内三个默认实例均被发现。环境变量根由 Rust 根选择测试验证；原生 E2E 通过 `AGENTDECK_TEST_ROOT` 注入隔离 home，没有声称动态验证真实进程的用户环境变量覆盖。 |
| 显式同根登记、身份和 Binding 保留 | **通过** | `agents/mod.rs:14-23` 按明确的 Client 登记。E2E 经生成命令在同一个合成目录依次登记三种客户端；断言三个 Manual Agent 的 root 相同、ID 互异，单个物理文件只有一个资源且有三条不同 Binding。重启后读取的资源快照与 Binding 与重启前一致；只读 SQLite 查询核对 `agents` 和 `bindings`。缺失 Client 与未知 wire 值均被 IPC 拒绝，既有默认实例没有因此增加。 |
| 扫描分派与跨 parser 共享资源 | **通过** | `agents/mod.rs:31-50` 对三类 parser 分别调用各自扫描器；只有 Codex 收到 Codex 缓存，Claude/Harness 使用空缓存。E2E 覆盖三种默认 Skills 加同根共享文件，断言四个物理资源、共享文件三条关联以及各自来源/状态；两份独立 Codex 文件仍按不同物理身份分开。 |
| Summary 优先级稳定且与输入顺序无关 | **通过** | `resources/mod.rs:393-419` 固定 Codex → Claude Code → DeepSeek Harness 顺序，同类按 Agent ID，单个 Agent 的入口按 target 路径排序。只在首次遇到资源 ID 时写入 Summary，但每次都 upsert Binding。`resources/tests.rs:750-810` 用不同 Agent 顺序、不同先前 parser（含未标记旧记录）和重开快照验证选出的 Summary 稳定；有 Codex 时选 Codex，无 Codex 时选 Claude，并保留全部三条 Binding。 |
| 旧 JSON 缺 parser 来源时的处理 | **通过** | `resources/mod.rs:378-392` 只从 `data->>'parser'='Codex'` 读取 Codex 缓存。没有 parser 标记或标记为未知/其他客户端的旧记录不会被当作 Codex 解析结果复用；刷新会重读并按稳定优先级写入新的私有来源标记。公共 Summary/Binding 结构与数据库 schema 未扩展。对应顺序及旧未标记行测试见 `resources/tests.rs:750-810`。 |
| Codex 缓存身份及内容校验 | **通过** | `resources/mod.rs:190-203,378-392` 将缓存封装为私有 `CodexCache` 并按 parser 标记筛选；`agents/mod.rs:63-67` 仅在物理 ID 与 SHA-256 版本匹配时取摘要；`agents/codex/mod.rs:104-194` 的扫描调用维持该边界。Claude/Harness 不会命中 Codex 缓存。全量 Rust 测试及 E2E 的同 ID/大小/mtime、仅摘要变化刷新与重启场景通过。 |
| 刷新、重开、无变化写入和事务 | **通过** | `resources/mod.rs:349-365` 的 rebuild/refresh 使用事务；refresh 使用 immediate transaction。`resources/mod.rs:396-470` 对稳定顺序逐项解析、upsert 数据及清理失效 Binding/资源。Rust 全量测试包含摘要不变时 `total_changes` 不变、变化时增量更新、读拒绝失败和回滚用例；E2E 覆盖手动刷新、重启、稳定 ID/偏好、事务失败后的旧状态及重建路径。 |
| 原生 E2E 路径、断言与隔离 | **通过** | `codex-native.mjs:9-62` 在唯一 `CARGO_TARGET_DIR` 内建合成根、源清单和隔离 WebView profile，以 `windowsHide:true` 启动本地 Tauri 程序；Playwright 通过 WebView2 CDP 控制该隐藏实例，页面使用生成绑定调用实际 IPC。脚本停止程序后以只读模式打开 SQLite，并在新进程中对照快照。没有操作桌面前台或系统键盘。源清单包含合成输入的路径、mtime、大小和 SHA-256；扫描前后及多客户端场景清单相等。 |
| 必需/未知 Client、错误边界及 Codex 回归 | **通过** | E2E 断言缺失和未知 Client 不登记；隔离的损坏 `config.toml` 返回 `InvalidConfig` 且上下文不包含合成 sentinel；无效资源返回 `NotFound`。既有 Codex Disabled 状态、硬链接关联、两实例/独立副本、偏好持久化、手动刷新、启动重扫和长路径用例均通过。错误日志示例见 `logs/native-e2e.log`，输出中没有配置正文或 sentinel。 |
| Capability matrix 描述准确性 | **通过** | `docs/refactor/p2-client-capability-matrix.md` 将三适配器描述为已接入共享发现、登记、扫描和 SQLite，并记录 Summary 优先级、Codex 专属缓存及旧无来源记录重解析。矩阵同时明确 Claude/Harness 配置状态仍为 Unknown、未读取合并配置/权限，不把适配器模块行为说成真实客户端加载，也注明项目、插件、MCP 等未覆盖；P2-3c 独立复核标为待完成，没有将本报告前的开发自测冒充审查结论。 |

## 独立复测

所有命令均在目标工作树执行，使用新的隔离目录：
`work/review-p2-multiclient-wiring-20261220-reviewer-8/`。

| 工作目录 | 命令 | 退出码 | 记录 |
|---|---|---:|---|
| `src-tauri/` | `cargo fmt --check` | 0 | `logs/cargo-fmt.log` |
| `src-tauri/` | `cargo test --locked -- --nocapture` | 0 | 27 passed，0 failed；`logs/cargo-test.log` |
| `src-tauri/` | `cargo clippy --locked --all-targets -- -D warnings` | 0 | `logs/cargo-clippy.log` |
| `src-tauri/` | `cargo build --locked` | 0 | `logs/cargo-build.log` |
| `src/` | `node --check tests/e2e/codex-native.mjs` | 0 | `logs/node-check.log` |
| `src/` | `node tests/e2e/codex-native.mjs` | 0 | `logs/native-e2e.log` |

复测进程使用 `docs/refactor/toolchain.md` §6 的 MSVC 用户工具链（MSVC 14.44.35207、Windows SDK 10.0.26100.0、`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`）。`link.exe` 与 `cl.exe` 均从用户工具链解析；TEMP/TMP 写入探针通过。`CARGO_HOME`、`CARGO_TARGET_DIR`、TEMP/TMP、`CODEX_HOME`、`CLAUDE_CONFIG_DIR`、`DSH_HOME`、npm cache 均指向本轮隔离目录。具体值见 `logs/environment.log`。Clippy/build 输出含 MSVC 链接器 PDB 相关警告，但命令成功，且 Clippy 的 `-D warnings` 检查通过。

原生 E2E 生成的只读核验材料位于 `cargo-target/native-AA65cZ/`，包括 `before.json`、`after.json`、多客户端前后清单、`multiclient/skills.db` 和多个隔离 WebView profile。日志最后记录：摘要变化但身份/长度/mtime 不变时，手动刷新和重启均更新内容；空快照与重启自动发现通过；三客户端默认发现、同根登记、SQLite 三 Binding 与重启比对通过；353 字符 Windows 路径、增删改、稳定 ID、偏好、回滚和源清单校验通过。数据库核对只读执行。

## 未覆盖范围

- 原生测试通过隔离 home 和 `AGENTDECK_TEST_ROOT` 检查默认根；环境变量根选择另外由 Rust 单测覆盖，未在 E2E 中以进程环境变量动态启动三个客户端根。
- 同根三客户端登记通过生成命令/真实 IPC 直接执行；完整 Vue 多客户端手工登记表单不在本轮范围内。
- 未运行 Claude Code 或 DeepSeek Harness 的真实客户端程序；不验证它们实际加载 Skills 的行为。
- 未审查项目来源、Plugins/MCP、Unix 动态运行、Release 构建或整个 P2。

这些是本轮范围限制，不影响所审查的共享接线与隔离原生 E2E 结论。
