# P2-4b 客户端解析器切片独立复审

日期：2026-12-20\
目标工作树：D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie\
分支 / HEAD：cindy/proud-ritchie / ac7c4e06488a0f30efcd01a88adc2e34f8838e13

## 结论

**退回 Codex 已安装 Plugin manifest 校验；其余已复核范围通过。** 独立 Rust、Clippy、绑定导出和前端验证均通过，但 Codex 安装解析器会把格式必需字段缺失的文件登记为 Plugin。在这项修复和针对性测试完成前，不建议将 P2-4b parser slice 标为通过。

这不是 P2-4a ProjectProof/MCP key 边界回归。除下述 Codex manifest 问题外，我没有发现三客户端的来源分类、Project 关联、MCP 值隔离或 Unknown 状态存在伪造归属。此结论不代表 ClientRecord issuer、Harness Project、应用扫描、Vue/UI、IPC/E2E、Release、Unix 或整个 P2 已通过。

## 退回项

| 编号 | 判定 | 实现与证据 | 必需修复 |
| --- | --- | --- | --- |
| R1 Codex Plugin manifest 可接受不符合所声明格式的输入 | **失败** | src-tauri/src/agents/codex/plugins.rs 的 Manifest 仅反序列化 name 和可选 version；installed_plugin 在根 plugin.json 优先、.codex-plugin/plugin.json 兼容回退后，仅校验名称与“若存在则匹配”的版本。没有读取/验证根 portable manifest 的 $schema，也没有要求兼容 manifest 的 version。独立隔离 probe 分别用根 plugin.json（只有 name、version，缺 $schema）及兼容 .codex-plugin/plugin.json（只有 name，缺 version），两者均被解析为成功的 Plugin。见 work/review-p2-4b-parser-20261220-reviewer-13/reviewer-probes.log。 | 仅验证本适配器声称支持的格式边界：portable 根 manifest 要求支持的 $schema；Codex 兼容 manifest 要求 version 字符串。为缺失、错误或不支持的格式增加合成断言，期望稳定返回配置错误，而不是生成 Proof::Manifest 的 Plugin。无需扩展为完整 schema 验证。 |

官方格式要求见 [OpenAI Codex 插件结构与 portable/兼容清单说明](https://developers.openai.com/plugins/build/plugins) 及 [OpenAI manifest 字段要求](https://developers.openai.com/plugins/deploy/submission)：portable Agent Plugins manifest 需要 $schema；Codex 兼容格式省略 $schema，但 Codex 要求 version。测试输入是隔离合成 JSON，没有读取或执行插件内容。

## 通过项与范围核对

| 项目 | 判定 | 独立证据 |
| --- | --- | --- |
| Skills 解析与只读性 | **通过** | Claude/Harness 合成 tests 覆盖 BOM、CRLF、多行 front matter、无/坏 front matter、缺失入口及状态。Claude 对 body-only 文件按本地规则解析，Harness 严格要求其字段；两者始终给 ConfigState::Unknown，只授予 Inspect。硬链接资源身份和 Binding 分开，内容摘要变化不会误用另一 parser 的摘要。测试前后对样本摘要、大小、mtime 作比较；代码只读取输入文件。 |
| Codex/Claude Project MCP 关联 | **通过** | codex/mcp.rs 只对传入的 inventory::projects() 根读 .codex/config.toml；claude/mcp.rs 只对登记根读 .mcp.json。各自 project_configuration_requires_registered_inventory_root 测试先确认未登记时没有条目，再显式登记并确认 Project Scope/Origin。.git 本身不会在 parser 中签发 Project。Harness project/Cordis records 未实现，矩阵将其留在未覆盖范围。 |
| Plugin 与 Catalog 身份、来源及 owner | **有条件通过** | Codex 要求显式传入位于原生 cache 中的 package，并用 manifest name/version 与路径核对；Claude 要求 v2 installed_plugins.json 的 user 安装记录指向 cache，并读取 .claude-plugin/plugin.json；Harness 只接受所选 profile 声明、其 node_modules 中匹配的 bundle manifest。catalog 只把本地索引条目作为 Catalog，不跟随 package path；Installed Plugin 与 Catalog 的 Definition/ID 分离。三者状态为 Unknown，owner_binding 为 null；未枚举包内组件或猜测 F46 owner edge，矩阵明确说明未覆盖。Codex R1 是此项唯一阻断。 |
| MCP key 与敏感值 | **通过** | Codex 从 TOML map member 保留 key（测试含 地图 server）；Claude 的 ASCII 字符限制符合其官方 MCP 文档：非字母/数字/连字符/下划线的键需先改名，见 [Claude Code MCP 配置](https://code.claude.com/docs/en/mcp)；Harness serverName 的 [A-Za-z0-9_-]{1,32} 与上游当前 master 类型约束一致，见 [DeepSeek Harness MCP client interface](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/mcp/mcp-client/src/index.ts)。独立 probes 验证 Claude 非法键及 Harness 33 字符名称被拒绝，输入未改变。三类 parser 只输出键/传输等必要身份信息，不输出 command、URL、env、header 或 secret；内置哨兵替换前后返回 JSON 和身份不变，Harness YAML tag 按数据读取、不求值。 |
| Unknown/Disabled | **通过** | MCP、Plugin、Catalog 的 Effective::Incomplete 输出 Unknown；不从局部 enabled、工具类型或 Skills 调用权限推断有效启停。Codex 的既有 Skills 控制解析仍明确处理受支持的 enabled=false，本轮没有改动其语义。Claude/Harness Skills 未配置有效层级时为 Unknown。 |
| malformed、unsupported、路径边界 | **部分通过** | parser 对损坏 JSON/TOML/YAML 映射通用 InvalidConfig；越界的相对 package/catalog 路径返回错误；未支持的远端 catalog source 被跳过而不伪装成已安装 Plugin；未知 transport 保留 Unknown。Claude key 与 Harness serverName 限制有官方依据。Codex Plugin manifest 所需字段未校验，见 R1。 |
| 样本完整性 | **通过（实现只读；断言覆盖不完全）** | Skills 与三种 MCP 合成 tests 校验扫描前后内容/mtime；Claude/Harness 与 Codex catalog tests 校验相关记录文件未改变。其余 manifest 读取点静态使用 fs::read，不包含写回。Codex 已安装 Plugin manifest 的 built-in test 未独立快照其内容/mtime；本轮 malformed-manifest probe 仅在隔离 fixture 中读取并验证错误的接受行为，没有对真实文件进行任何操作。 |
| 能力矩阵与适配边界 | **部分通过** | p2-client-capability-matrix.md §P2-4b 如实限定静态本地来源，并声明未接 UI/扫描、未读取真实配置、未测试实际客户端；Plugin 组件 owner、有效配置层级和 Harness project 也明确未覆盖。Codex 行的“匹配 portable/兼容 manifest”高于当前实际校验强度，应在 R1 修复前暂按“仅核对 name 与可选 version”理解。 |

当前实现没有签发 ClientRecord、Harness project proof，也不扫描客户端真实目录或启动客户端、插件、命令、MCP server。市场 remote entry 的跳过行为、未知传输的 Unknown 以及限定到已登记项目根与 R18 的本地静态边界一致。

## 独立复测

被测报告 sfaq7q7e3hpfqh88c22ppai6 中的 Sol 输出目录 src-tauri/target/p2-4b-20261220-sol-final-1/ 仅作只读对照。本轮 checkout、Cargo/npm cache、target、临时目录和日志均在新隔离目录：

D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie/work/review-p2-4b-parser-20261220-reviewer-13/

环境采用 MSVC 14.44.35207、Windows SDK 10.0.26100.0、CC=cl.exe、RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld。独立 checkout 的 CARGO_HOME、CARGO_TARGET_DIR、TEMP/TMP、USERPROFILE、Codex/Claude/Harness homes、npm cache 和 Vite 输出均位于该目录；未访问真实客户端配置。Cargo/rustc 为 1.100.1，Node 为 v24.22.3，本复核环境 npm 为 11.19.1（Sol 报告记为 12.2.3）。

| 独立命令（checkout 工作目录） | 结果 | 日志/证据 |
| --- | --- | --- |
| cargo fmt --check（src-tauri） | exit 0 | cargo-fmt-check.log |
| cargo test --locked -- --nocapture（src-tauri） | exit 0，41/41 | cargo-test-locked.log |
| cargo clippy --locked --all-targets -- -D warnings（src-tauri） | exit 0 | cargo-clippy-all-targets.log |
| cargo build --locked（src-tauri，debug） | exit 0 | cargo-build-locked.log |
| cargo run --locked -- --export ×2（src-tauri） | 两次 exit 0；生成、重复生成与目标 src/generated/bindings.ts SHA-256 均为 E08FA217A076D524AC291C7B6EFCB698D19E259ABB67E8EF5EE3B2FEC953A0FD | bindings-export-first.log、bindings-export-repeat.log、bindings-hash.txt |
| npm.cmd ci --cache <review-dir>/npm-cache（src） | exit 0 | npm-ci.log |
| npm.cmd test -- --config vitest.config.ts --configLoader runner（src） | exit 0，29/29 | vitest.log |
| npm.cmd run build -- --config vite.config.ts --configLoader runner --outDir <review-dir>/vite-dist（src） | exit 0；包含 vue-tsc --noEmit 与 Vite build | frontend-build.log |

因此此前 claude/plugins.rs 的 items_after_test_module 错误已在当前差异中消除：当前 catalog 定义位于 #[cfg(test)] mod tests 之前，且本轮独立 clippy --all-targets -D warnings 退出 0。Build/test 日志仍有静态 CRT 缺失 PDB 的 LNK4099 提示，不影响命令退出码。

另外，在隔离 checkout 中新增的 reviewer-only probe：

| 命令 | 结果 | 日志 |
| --- | --- | --- |
| cargo fmt | exit 0 | reviewer-probes-fmt.log |
| cargo test --locked reviewer_boundary_tests -- --nocapture | exit 0，3/3：Codex 两种缺字段 manifest 均被接受；Claude 非法键与 Harness 超长 serverName 被拒绝 | reviewer-probes.log |

probe 只改了隔离 checkout 的测试代码。独立原始测试、构建、绑定、Vitest、frontend build 与 clippy 均针对未插入 reviewer probes 的源副本运行。

## 未验证范围与复审要求

- 未运行或访问 Codex、Claude Code、DeepSeek Harness 客户端及其真实配置、插件、凭据、MCP server 或命令。
- 未验证应用扫描分派、SQLite、Vue/UI、真实 Tauri IPC/native E2E、插件组件/owner edge、ClientRecord 签发、Harness Project。
- 未运行 Release 或 Unix 验证；不能据此声称整个 P2-4 或 P2 已通过。
- 将 R1 修复并冻结后，需要独立复测 Codex 两种 manifest 形式的有效/缺字段/不支持 schema cases，再重跑至少 Rust tests、all-target Clippy 和绑定导出；其余本轮通过证据可作为复用基线。
