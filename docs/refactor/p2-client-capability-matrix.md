# P2 客户端 Skills 能力矩阵

日期：2026-12-20。任务 P2-3b/P2-3c，F1/F3/F14–F16/F18/F20–F22/F39、D47。Codex、Claude Code 与 DeepSeek Harness 的 Rust 适配器均已接入共享发现、手工登记、扫描和 SQLite 索引。P2-3c 后端交付依据为 Astra 报告 `ujep257rtsd1ttlm4ctiz6x6`，独立审查待完成。

| 客户端与依据 | 实例发现与原生格式 | 来源和范围 | 配置与实例关联 | 验证样本 |
| --- | --- | --- | --- | --- |
| Codex 0.159.2 | `CODEX_HOME`、`~/.codex`、显式手工登记；`skills/<name>/SKILL.md`、`skills/.system/<name>/SKILL.md`，YAML `name` 与 `description` | 用户、自定义、内置；用户范围 | 读取 `config.toml` 的 `[[skills.config]]`，按入口路径关联 `enabled`。多实例可分别关联 | `fixtures/native/codex-0.159.2/` 与既有合成测试。SQLite、IPC、刷新与偏好见 [P2-1 独立复核](review-p2-prototype-round4.md) 和 [P2-3a 独立复核](review-p2-client-contract.md) |
| Claude Code，官方在线文档 2026-12-20 所示行为，未确认安装版本 | 官方默认 `~/.claude`，另有 `CLAUDE_CONFIG_DIR`。模块接收已选定的默认、环境或显式手工根，要求存在 `skills/` 目录；扫描 `skills/<name>/SKILL.md`。YAML 元数据可选，名称取目录名、描述取正文首个非空行作为文档定义的默认行为 | 默认和环境根标记为用户，手工根标记为自定义；用户范围 | 每个规范根单独识别。已知 frontmatter 调用权限及 `skillOverrides` 设置语义，本轮未读配置或合并设置层级，绑定状态为 `Unknown` | 固定合成内容写入隔离目录，覆盖无 frontmatter、BOM/CRLF、多行 YAML、坏 YAML、缺失入口、硬链接、等长同 mtime 改写。见 `src-tauri/src/agents/claude/tests.rs` |
| DeepSeek Harness，官方仓库 `master` 文档 2026-12-20 所示行为，未确认发行版本 | 官方默认 `~/.dsh`，另有 `DSH_HOME` 和组合配置覆盖。模块接收已选定的默认、环境或显式手工根，要求存在 `skills/` 目录；扫描 `skills/<name>/SKILL.md` 和顶层 `skills/<name>.md`，跳过 `.system`。YAML 要求 kebab-case 名称和非空描述 | 默认和环境根标记为用户，手工根标记为自定义；用户范围 | 每个规范根单独识别。校验存在的调用权限字段格式，未读组合配置或计算生效权限，绑定状态为 `Unknown` | 固定合成内容写入隔离目录，覆盖目录和单文件格式、BOM/CRLF、多行 YAML、缺失字段、无效名称和权限值、跳过 `.system`、缺失入口、硬链接、等长同 mtime 改写。见 `src-tauri/src/agents/harness/tests.rs` |

- Claude Code 官方依据：[Skills](https://code.claude.com/docs/en/skills)、[Settings](https://code.claude.com/docs/en/settings)、[环境变量](https://code.claude.com/docs/en/env-vars)。本地索引用 `Invalid` 标记损坏或未闭合的 YAML 头。官方文档描述客户端遇到不可解析 YAML 仍可能加载正文，因此该状态只诊断文件。适配器跳过隐藏目录和顶层单文件，未覆盖旧式 `commands`、项目、企业、插件、内置及 MCP 提供的 Skills。
- DeepSeek Harness 官方依据：[Skills 子系统](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/skills.md)、[文件系统 provider](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/skill/skill-filesystem/README.md)。本地索引保留缺失和无效条目供检查。未覆盖 `~/.agents/skills`、项目、组合包、自定义 provider 根、远程主机及同名原生解析优先级。
- 两个模块均以文件物理身份共享 Resource ID，用实例与入口路径生成 Binding ID。独立副本即使字节相同也有独立 Resource ID。读取直接复用 P2-3a 的物理身份和 SHA-256，模块解析不采用只有文件 ID 和摘要的共享缓存。
- 合成文件以真实磁盘 IO 测试。扫描前后比较 SHA-256、大小和 mtime。Claude Code 和 DeepSeek Harness 客户端程序未运行，实际加载未验证。Plugins、MCP、项目范围及其他来源等待后续任务。

## 共享摘要与缓存

同一物理文件保留一个 Resource 和全部 Binding，展示摘要依次优先 Codex、Claude Code、DeepSeek Harness。同一客户端有多个入口时按实例 ID 和入口路径排序，取第一份。Codex 只复用 SQLite 中明确标记为 Codex 解析器、物理 ID 与内容 SHA-256 均匹配的摘要。其他来源和未标记的历史记录会重解析。Claude Code 与 DeepSeek Harness 各按自身格式重新解析。P2-3c 后端 Rust 测试覆盖三客户端默认与环境根、同根手工登记、SQLite 重开和摘要优先级。

## P2-3b 适配模块验证

Windows / MSVC / rust-lld。Cargo target、TEMP、TMP、CODEX_HOME 隔离在 `src-tauri/target/p2-sol-20261220-adapters-1/`。命令从 `src-tauri/` 执行。

| 命令 | 退出码与结果 | 日志 |
| --- | --- | --- |
| `cargo test --locked --no-run` | 0，隔离编译预热 | `warmup.log` |
| `cargo test --locked -- --nocapture` | 0，25/25，含 6 个适配用例 | `cargo-test-final.log` |
| `cargo fmt --check` | 0 | `cargo-fmt-final.log` |
| `cargo clippy --locked --all-targets -- -D warnings` | 0 | `cargo-clippy-final.log` |
| `cargo build --locked` | 0，调试构建 | `cargo-build.log` |

MSVC 静态库缺少 PDB 的既有链接提示未影响退出码。

## P2-3c 原生自测

`src/tests/e2e/codex-native.mjs` 在隐藏 WebView2 中通过真实 Tauri IPC 验证三个默认实例和同一根目录的三个显式登记。SQLite 只读查询确认六个实例与共享文件的三条独立关联，重启后 IPC 返回相同快照。既有 Codex 回归通过，九对源清单的 SHA-256、大小和 mtime 一致。原生自测使用调试隔离根，环境变量根选择由后端 Rust 测试覆盖。当前结果待独立审查。

隔离证据位于 `src-tauri/target/p2-3c-20261220-sol-e2e-1/`。从 `src-tauri/` 执行 `cargo build --locked`，从 `src/` 执行 `node --check tests/e2e/codex-native.mjs` 和 `node tests/e2e/codex-native.mjs`，三项均退出 0。日志为 `cargo-build.log`、`node-check.log`、`native-e2e.log`，合成样本、WebView2 profile、源清单和数据库位于 `cargo/native-R4V2jz/`。

## P2-4b 本地静态解析

格式、版本与边界依据为 [P2-4 格式调研](p2-4-research.md)、[R18](decisions.md) 和 [共享契约复审](review-p2-4a-proof-recheck.md)。下表记录适配模块能力。应用扫描和浏览入口尚未接线，实际客户端安装版本未验证。

| 客户端 | 已安装 Plugin 的证据 | 独立 Catalog | MCP 静态配置与范围 |
| --- | --- | --- | --- |
| Codex | 明确指定的原生版本缓存目录。portable `plugin.json` 要求 Agent Plugins 1.0.0 `$schema`；兼容 `.codex-plugin/plugin.json` 要求非空字符串 `version`。名称及清单中声明的版本必须匹配缓存路径。未遍历缓存或选择有效安装版本 | 明确指定个人 `.agents/plugins/marketplace.json`，只列相对 `source.path` 条目，目录及包内容不跟随 | 客户端根 `config.toml` 与已登记项目根 `.codex/config.toml` 的 `mcp_servers`。支持 stdio/HTTP 形状，键保留原名。未验证 managed/system 层或项目 trust |
| Claude Code | `plugins/installed_plugins.json` v2 的 user 记录加原生 cache 下 `.claude-plugin/plugin.json`；跳过 project/local/managed/synced 安装记录 | 由调用方指定的本地 `.claude-plugin/marketplace.json`，只列 `./` 相对包条目，不走 `known_marketplaces.json` 自动发现 | 明确指定用户 `.claude.json` 的顶层 `mcpServers`，及已登记项目的 `.mcp.json`。区分 stdio、HTTP、SSE；未读取嵌套项目记录、信任审批或有效合并设置 |
| DeepSeek Harness | 明确选定的 `profiles/<name>/package.json` 的 `dsh.profile.bundles` 与该 profile 的 `node_modules` 内匹配的包清单。只确认包与 patch 声明，无 CLI 内置包解析 | 本地提供的 format 1 JSON index，索引包名和版本存在性。忽略安装来源、图标及其它展示元数据，无远端索引发现或下载。包名可带 npm scope，Catalog key 使用摘要 | 主目录或明确选定 profile 的 `cordis.patch.yml` 顶层静态 row，限定 `@deepseek-ai/dsh-mcp-client`，区分 stdio 与 Streamable HTTP。身份保留文件、row ID 与 serverName。合成测试含未执行的 YAML tag；未覆盖嵌套组合、merge、project records 或动态配置 |

- Marketplace 与 Plugin 使用不同 Definition 和 ID。此轮仅解析包、静态目录和直接配置，不枚举插件组件或推断 owner 关系。关联到插件包的 MCP/Skills 组件和 owner 边尚未覆盖。配置层级与 trust 未合并，有效状态为 `Unknown`。
- Codex 和 Claude Code 只依据 `inventory::projects()` 的登记根读取上述项目配置。无 ClientRecord issuer 的目录不创建 Project Binding。没有扫描项目 marketplace。
- Rust 合成测试检查安装依据、marketplace 隔离、项目登记约束、MCP 配置只读及替换敏感哨兵后身份和返回 JSON 不变。命令、URL、凭据值、tags 和变量均未求值、连接或执行。未读真实客户端目录，未做 P2-4b 原生 IPC/E2E、真实安装版本或插件运行验证。

## P2-4c F46 静态组件归属

Codex 和 Claude Code 仅使用安装插件清单明确声明的包内 Skill 路径和本地 MCP JSON 文件。DeepSeek Harness 仅使用已选 profile 的 bundle package 清单所声明的本地 patch，并将该 patch 中明确的 MCP 记录关联到插件。组件与所属插件的详情均按 Binding ID 读取。Plugins 详情可打开有证据的组件，插件 Skills 与 MCP 详情可打开所属插件。缺少归属证据时显示未知，Market Catalog 保持独立。 [核心样板独立复核](review-p2-4c-f46-owner-edges.md)

未覆盖内联 MCP、按默认目录推断归属、Harness provider Skills、Commands/Hooks、同步或远端/运行时来源、实际客户端加载和安装版本。看不到明确的静态归属时不会建立关联。

## P2-5 F19 登记项目的 Skills

- Codex 保持已复核的 `<root>/.agents/skills/<name>/SKILL.md`。Claude Code 读取 `<root>/.claude/skills/<name>/SKILL.md`，按 Claude 规则解析可选元数据。DeepSeek Harness 读取 `<root>/.dsh/skills/` 和 `<root>/.agents/skills/`，支持直接子目录的 `SKILL.md` 与顶层 `<name>.md`。格式和范围依据 [P2-4 调研](p2-4-research.md) 与 [R18](decisions.md)。
- Skills 页的项目视图按显式登记项目筛选。物理文件共享 Resource ID，每个客户端和项目的关联保留各自的 Binding。解析结果按客户端分别得到，项目状态为 `Unknown`。未覆盖生效优先级、父级发现、未登记或嵌套项目、ClientRecord、同步、远端、运行时、自定义、托管及捆绑来源。

## P2-6 F18 资源副本比较

Skills 用户扫描快照保留同内容聚合和独立副本详情。项目 Skills 库存可在选定的登记项目内比较同名副本，保留各自的 Binding 入口。两侧用实际 Resource ID 调用只读比较，按 Binding ID 从项目比较视图打开对应详情。同一物理文件的两个 Binding 不能互比。比较显示路径、索引/当前版本以及带行号的新增和删除内容。文件变更或读取失败时显示错误并清除差异。插件提供的 Skills 库存已接入同名副本比较，从比较结果返回任一副本时可查看所属插件，待独立复核。 [Skills 比较核心独立复核](review-p2-6-f18.md)

已安装 Plugin 和 MCP 的比较核心已通过独立增量复审。库存 UI 已接入同名 Plugin 和同键 MCP 副本比较，待独立复核。Catalog 无比较入口。MCP 仅显示脱敏差异，公开版本摘要相同也会显示后端返回的差异。 [Plugin/MCP 比较核心独立复核](review-p2-6-f18-plugin-mcp-recheck.md)

## 插件本地配置声明（后续修复）

- Codex 插件按当前实例缓存目录中的市场、插件名匹配同一实例的 `config.toml` 中 `plugins."<name>@<market>".enabled`；多个缓存版本共享该逻辑插件的**用户配置**值，不代表选定版本或实际加载。依据：[Codex 插件本地缓存与配置](https://developers.openai.com/plugins/build/plugins)。
- Claude Code 根据用户安装记录中的完整插件 ID 匹配当前实例 `settings.json` 的 `enabledPlugins`。同名不同市场不合并；若同一清单对应多个不同 ID，不推断归属或启停。依据：[安装范围](https://code.claude.com/docs/en/plugins/install#choose-an-install-scope)。
- DeepSeek Harness 只报告明确出现在对应 profile 的 `dsh.profile.bundles` 中且具有已验证包清单的声明。未组合后续 patch 或执行客户端。依据：[Harness 架构](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/architecture.md)。
- 静态声明独立于原有效 `ConfigState`；不参与配置方案的生效判断。缺少显式配置不同于停用；相关配置字段无法解析、文件不可读或 ID 冲突时不标启停。Codex 其它适配器仍按既有契约对坏 TOML 中止刷新。市场标识来源仅是缓存位置或明确安装记录，不声称匹配市场目录或认证。
- 不执行插件、不读其他 scope、不写原生配置。隔离回归覆盖列表、详情、同名不同市场/实例/缓存版本、无记录、无效值、重复安装记录、SQLite 刷新/重开及敏感值不进入快照。
