# P2-4 官方格式与样本调研

调研日期：2026-12-20。目标工作树为 `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。开始时工作树已有修改及未跟踪文件；调研只读，不据此推断这些成果的归属。本报告是本任务唯一新增文件。

本报告核对了 `docs/refactor/design.md` §2、§3、§5、§7、§8.2、D6/D10/D30/D31/D47/D49，当前 P2 客户端能力矩阵和 Rust 资源类型，并查阅下列官方文档/仓库。在线文档按访问日记录；除特别注明外，均为滚动更新、未绑定到本地安装版本。没有读取真实客户端配置，没有运行客户端、Skill/插件内容或 MCP server，也没有创建或改动 fixture、实现、数据库及验收证据。

## 结论摘要

- 三个客户端的官方格式足以支撑静态识别 Skills、插件清单/组件关系及 MCP 配置，但根目录、来源证据、项目范围与“是否启用”的语义不同，必须由各自适配器解释，再由资源模块聚合。不能把当前仅覆盖 Skills 的适配器矩阵当成 Plugins/MCP 已覆盖的证据。
- P2 范围是发现、只读解析、来源和 Binding 关联、浏览及诊断。不能运行 Skill/插件脚本、Hooks、配置中的命令、环境变量表达式或 MCP server；不写入客户端配置，不做安装、卸载、启停、更新、分发或凭据登录。静态检索到的清单不证明组件已安装或运行。
- 设计已批准三类资源浏览、真实来源区分、绑定和物理资源身份分离、默认隐藏内置及仅缓存资源、Disabled 仍可见、自制标记独立于来源以及 MCP 静态检查。发现项目根全集、动态/远端来源覆盖、未安装市场条目的展示和局部状态是否可称为有效状态等问题时，应按 D49 交产品负责人决定。
- 当前 Rust `ResourceKind` 只有 `Skill`，`Source` 只有 `User/Custom/Builtin`，`Scope` 只有 `User`；没有 Plugin 实体/组件归属关系，也没有表达项目作用域的对象。`Summary.authored` 已与来源字段分开，后续需保持这一不变量。
- 设计 F19 行的需求文字说 P2 支持“按项目筛资源”，但该行阶段列标为 P5；§3.1 和 §8.2 的 P2 资源范围均支持前者。建议以需求文字理解为 P2 资源筛选，并在验收口径中澄清该阶段列，不能把 P5 的项目用量归属要求提前混入 P2。

## 版本、文档及范围限制

| 客户端 | 本次可核对的版本标识 | 限制/冲突 |
| --- | --- | --- |
| Codex | 当前官方 Skills 页面访问日 2026-12-20；页面提到 Codex CLI 0.176.0 的行为变化。项目矩阵中的本地适配目标是 0.159.2。OpenAI 的 `openai/codex` `main` 是移动分支。 | 在线文档、当前源码分支和 0.159.2 不是同一版本证据。页面列出的公开 Skills 根与当前 `main` 源码的旧兼容/插件根不完全相同；以下分开记录，不将 `main` 的行为外推到 0.159.2。 |
| Claude Code | 官方 changelog 在访问日列出最新条目 v2.1.353（2026-12-18）。 | 目标机器安装版本未知；在线 Skills、插件及 MCP 文档会更新。版本条件特性只能在目标二进制版本确认后采用。 |
| DeepSeek Harness | 官方 `deepseek-ai/deepseek-harness` `master` 文档/README，访问日 2026-12-20。 | `master` 未固定提交或发布版本；不能声称是用户安装版本。当前架构文档使用 profiles 与 `cordis.patch.yml`，旧资料还出现 `$DSH_HOME/config.yaml`，两种描述不应混为同一已验证格式。 |

直接版本依据：[Codex Skills](https://developers.openai.com/codex/skills/)、[Codex 源码 main 的 Skills roots](https://github.com/openai/codex/blob/main/codex-rs/ext/skills/src/host_roots.rs)、[Claude Code changelog](https://code.claude.com/docs/en/changelog)、[DeepSeek Harness Skills 子系统](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/skills.md)。

## 客户端与资源类型证据矩阵

矩阵中的“来源/范围”只说明官方文件或运行时记录能证明什么。单凭目录名、manifest `author`、插件缓存路径、Skill frontmatter 或 MCP 服务名，不能推断用户自制、有效启用或项目归属。

| 客户端 / 类型 | 官方发现格式、根及可回溯身份 | 配置状态、范围及不可推断事项 |
| --- | --- | --- |
| **Codex — Skill** | 官方文档列出项目 `.agents/skills`（从当前工作目录逐级到仓库根）、用户 `$HOME/.agents/skills`、管理员 `/etc/codex/skills` 与 Codex bundled SYSTEM Skills。Skill 为目录内 `SKILL.md`，要求 `name` 和 `description`，可有 `scripts/`、`references/`、`assets/`。本地矩阵还覆盖 `CODEX_HOME` 下的 Skills。当前 `openai/codex` `main` 另显示兼容根与插件 Skill roots；它不替代 0.159.2 的版本验证。 | `[[skills.config]]` 可按 name 或绝对 `SKILL.md` 路径设置 `enabled`；多条匹配取最后一条。trusted project 的 `.codex/config.toml` 可影响项目设置。缺少相关配置证据时状态 Unknown；插件包中的 Skill 需从 manifest/marketplace 关系识别为插件提供，不能因其实际位于 cache 就标为“仅缓存”。来源证据：[Skills 根及规则](https://developers.openai.com/codex/skills/)、[配置参考](https://developers.openai.com/codex/config-reference/)。 |
| **Codex — Plugin** | 新的 portable package 是根 `plugin.json`，固定 `name`/`version` 等身份；`skills/` 与 `mcp.json` 声明组件。Codex 兼容清单可用 `.codex-plugin/plugin.json`；当前 Plugin Creator scaffold 仍产生兼容目录及 `.mcp.json`，这与 portable `mcp.json` 的格式有差异。Repo marketplace 位于 `$REPO_ROOT/.agents/plugins/marketplace.json`，个人 marketplace 位于 `~/.agents/plugins/marketplace.json`；条目的 `source.path` 相对 marketplace root。 | 本地 `.codex/config.toml` 中 `plugin-name@marketplace-name` 的 `enabled` 只说明该配置范围的控制，trusted project 还有优先级规则。官方文档描述安装副本在 `~/.codex/plugins/cache/<market>/<plugin>/<version>/`；市场来源、插件身份与 cache 目录不可合并成同一 Source。市场列出的“可安装”不等于已安装。来源证据：[插件打包和兼容格式](https://developers.openai.com/plugins/build/plugins)、[本地 market 与启停](https://developers.openai.com/plugins/build/plugins#install-a-local-plugin-manually)。 |
| **Codex — MCP** | `config.toml` 的 `mcp_servers.<id>` 是配置定位键；stdio 可声明 command/args/cwd/env/env_vars，HTTP 可声明 url、headers、bearer/OAuth、enabled 与工具策略。Plugin MCP 还可由 plugin manifest 中的 `mcp.json` 或兼容 `.mcp.json` 声明，属于对应插件组件。 | user/system/managed/trusted-project 等设置的优先级与启用策略会影响有效值；读取单个文件只能说明该文件的声明。以客户端实例、作用域、配置文件和条目 key 定位定义；不按 server display name 或 URL 单独合并。配置可能含命令、环境、header、OAuth secret，样本只保留结构。来源证据：[Codex MCP](https://developers.openai.com/codex/mcp/)、[配置参考](https://developers.openai.com/codex/config-reference/)、[Plugin MCP](https://developers.openai.com/plugins/build/plugins)。 |
| **Claude Code — Skill** | 用户 `~/.claude/skills/<name>/SKILL.md`；项目及嵌套 `.claude/skills/`；managed settings directory；session 的 `--add-dir`；plugin `skills/`；另有 synced、MCP 提供和 bundled Skills。项目 Skill 搜索依启动目录、父目录、仓库/worktree 规则；`CLAUDE_CONFIG_DIR` 改变配置目录。Skills 为 Markdown + 可选 YAML frontmatter；普通文件的可选字段与插件命名规则需按官方规则解析。 | `skillOverrides` 和 bundled-skill 设置可影响可见性/调用；`disable-model-invocation`、`user-invocable` 主要表达调用策略，不是 AgentDeck 配置是否启用。Synced、MCP 和 bundled 条目不一定有普通的本地文件。Skills 页面称 MCP Skills 需 v2.1.331+、connector Skills 需 v2.1.347+；安装版本未知时不把这些列作已实测本地能力。来源证据：[Skills 根与范围](https://code.claude.com/docs/en/skills)、[Settings/`CLAUDE_CONFIG_DIR`](https://code.claude.com/docs/en/settings)。 |
| **Claude Code — Plugin** | 目录通常含 `.claude-plugin/plugin.json`；manifest name 是插件元数据，组件可在默认目录或显式相对路径，含 Skills、agents、hooks、MCP。安装记录 `installed_plugins.json` 有 scope/installPath/version；`known_marketplaces.json` 有 source/installLocation/lastUpdated；`cache/` 保存插件文件。`<name>@<origin>` 是客户端显示的插件 ID；marketplace entry 与 manifest name 可不同。 | 区分 local/shared project/user/managed/synced 的配置来源；项目声明插件不必然表示它已安装。marketplace 源/安装记录/cache 可提供归属链，但单独看到 cache 中的文件不能证实安装状态。marketplace/plugin manifest `author` 表示发布方，不是 F22 的用户自制标记。来源证据：[Plugin overview](https://code.claude.com/docs/en/plugins/overview)、[manifest reference](https://code.claude.com/docs/en/plugins/manifest-reference)、[plugin loading/source records](https://code.claude.com/docs/en/plugins/loading)、[install scopes](https://code.claude.com/docs/en/plugins/install)。 |
| **Claude Code — MCP** | 项目 `.mcp.json` 用 `mcpServers` 映射；用户/本地配置另存于 `~/.claude.json`，含每项目状态及 MCP 配置；Plugin `.mcp.json` 或 manifest 也可提供 server。传输包括 stdio、HTTP、SSE、WebSocket；同名 server 在多 scope 冲突时按优先级采用完整的一项，不跨文件合并字段。 | project server 有 trust/approval，`disabledMcpjsonServers` 可拒绝项目条目；local/project/user/managed、session flags 等均可能改变有效状态。仅拿到一部分配置应 Unknown。配置可用变量展开或 headers helper；不要展开变量、调用 helper 或连接。来源证据：[MCP 配置与 scopes](https://code.claude.com/docs/en/mcp)、[Settings](https://code.claude.com/docs/en/settings)。 |
| **DeepSeek Harness — Skill** | `master` Skills 文档列 project `.dsh/skills` → project `.agents/skills` → custom roots → `$DSH_HOME/skills` → `$DSH_AGENTS_HOME/skills`（默认 `~/.agents/skills`）→ optional bundled root；project root 是最近 `.git` ancestor，无 `.git` 时为 cwd。当前 filesystem provider 接受 `<name>/SKILL.md` 或 root top-level `<name>.md`，不递归扫任意子树；YAML frontmatter 要求 kebab-case `name`、`description`。注册表还能有 embedded/remote/runtime providers。 | 文档列 `project-dsh/project-agents/user-dsh/user-agents/custom/bundled/runtime` source 层次；用户目录 `.system` 跳过。local filesystem provider 不自动合成 builtin；provider registry 的内存发现 cache 不等于 F20 的“缓存资源”。一般 Provider/Runtime Skill 未必有 owning plugin ID，不能从 `source` 反推插件。当前客户端矩阵里 Harness adapter 仅覆盖选定 `skills/` root 和两种路径格式，官方文档列出的更广来源尚未在矩阵宣称已接入。来源证据：[Skills subsystem](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/skills.md)、[filesystem provider](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/skill/skill-filesystem/README.md)。 |
| **DeepSeek Harness — Plugin** | 官方架构以 `$DSH_HOME/profiles/<name>/package.json`（`dsh.profile.bundles`）和 profile `cordis.patch.yml` 组合插件；bundle package 的 `package.json` 声明 `dsh.bundle.patch`，home-level `cordis.patch.yml` 也可加入 rows。Plugin Manager 能显示 bundle/component inventory。可选 plugin market 是单独 JSON index，非默认必有，index 中 source 也不是插件已安装/运行证明。 | 静态关系可由 package identity、bundle 顺序、row ID/module、patch layer 建立；通用 provider Skill 不保证可回溯 owning plugin。CLI `dsh --dump-config` 可标注配置来源，但文档警告某些缺失 profile 文件会被初始化，因此不适合作为本任务的严格只读读取器。不要执行 package hooks 或动态 YAML。来源证据：[Harness architecture](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/architecture.md)、[Plugin Manager](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/client/ui-plugin-manager/README.md)、[Plugin market](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/user/guide/plugin-market.md)。 |
| **DeepSeek Harness — MCP** | 当前文档不是通用 `mcpServers` 配置文件。每个 MCP server 是 Cordis scope 内的 `@deepseek-ai/dsh-mcp-client` row；config 有 `serverName` 和 stdio (`command/args/env/cwd`) 或 Streamable HTTP (`url/headers`) 字段。serverName 是该 scope 内的工具命名空间，不是跨 profile/client 的唯一资源 ID。Plugin/bundle 或普通配置 patch 可以贡献该 row。 | 身份至少保留 client instance、profile/scope、patch row ID、serverName 和传输类型。env/header 可能有秘密或模板表达式，不解析为运行值。只静态读取配置，不启动 MCP client/server。来源证据：[MCP subsystem](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/subsystems/mcp.md)、[MCP client format](https://github.com/deepseek-ai/deepseek-harness/blob/master/packages/mcp/mcp-client/README.md)、[CLI config reference](https://github.com/deepseek-ai/deepseek-harness/blob/master/apps/cli/reference/README.md)。 |

## 身份、来源、项目与状态边界

### 资源身份和共享关系

- 对文件型 Skill/Plugin 包组件，按设计 §5.1 和 D6/D10，以文件系统物理文件身份确定 Resource；同一目标经符号链接、硬链接、多个扫描根或多个客户端配置引用时，一个物理 Resource 可有多个 Binding，不能丢掉每个真实入口、实例和项目关联。硬链接身份与跨客户端 dedupe 没有上述客户端格式文档保证，是 AgentDeck 自己必须按目标 OS 验证的规则。
- 同字节独立复制的文件仍是不同 Resource；内容摘要是版本/变更线索，不是身份。若 UI 聚合相同名字/内容，应保留分组下面的真实 Resource/Binding，写入目标也始终是明确 ID，符合 D10。
- MCP 不是普通文件资源。Resource identity 对应一条 MCP definition；采用客户端实例、scope、所在配置/插件和稳定 entry key 的可验证定位信息。不能按 service name 合并；同名但来源或配置不同的定义应保留独立 Binding。相同配置文件被两个实例读取时，资源和实例关系分别表达。
- Plugin 是带来源的实体；Skills/MCP 等组件与 Plugin 之间是可回溯关系，不应用“组件路径在 cache 下”取代 Plugin source。组件物理身份和 Plugin 归属分开保存，同一个文件被两个插件/入口引用时保留关系。

### 来源、Disabled、Unknown、Builtin/Cache 与 authored

- 只在可信配置、安装记录、manifest、marketplace/profile source 或客户端明确内置清单能串成证据链时标 User、Project、Custom、Plugin、Builtin、Cache。将“可从某个市场安装”与“此版本已安装”分开。Claude sync、Codex 管理配置、Harness runtime/remote 等无法从本地静态样本证明的项，不编造磁盘路径；能力清单可标明未覆盖或将有效归属标 Unknown。
- 安装于版本缓存的 Plugin 仍有 Plugin 的市场/安装来源；F21 的“仅缓存”只适用于没有可追溯逻辑来源、仅是孤立缓存材料的资源。Codex 的 SYSTEM Skills、Claude bundled Skills、Harness optional bundled provider 是否能枚举取决于产品明确的静态清单证据，目录命名本身不够。
- `Disabled` 仅在官方状态字段为 false 且相关优先级/作用域已解析时表示有效禁用。缺失文件、读取失败、未知配置层级、审批未决或 runtime 信息缺失不能变成 `Enabled`/`Disabled`；资源无可控开关时按设计区分 Unconfigured 与 Unknown。`disable-model-invocation`、`user-invocable` 和 Skills 被模型调用的条件不是客户端管理器的资源启停配置。
- F21 默认隐藏内置和“仅缓存”资源，但 Disabled 配置仍必须在可见列表中。隐藏应基于完整且可信的 Source 分类；Unknown 不可当 Builtin/Cache 以规避显示。
- F22 `authored` 是用户对 AgentDeck Resource 的独立偏好标记。frontmatter `author`、marketplace/插件发布者、Git 仓库提交者和 Custom 目录均不能推导 `authored=true`。刷新/重启保留的是该独立标记，不修改原始资源内容。

### 项目根证据

Codex 文档以运行时 CWD 向上直到 repo root 决定可见项目技能，并要求 trusted project 配置才可用；Claude 项目/嵌套 Skill 和 `.mcp.json` 按会话启动目录、工作区 trust、git/worktree 状态及本地登记规则作用；Harness 文档明定最近 `.git` ancestor、否则 cwd。项目范围必须保留实际 root 和可核对的依据（登记的 Project、相对路径或客户端记录），不可仅因绝对路径含 `project`、仓库名或 `.claude/.agents` 字样推断。没有足够依据的项目归属应是 Unknown/未绑定，不能填 User scope 来冒充已解决。

## 合成 fixture 最小形态与敏感字段处理

以下是后续测试可固定的**数据形态建议**，不是本任务实际创建的 fixture。所有路径在独立合成目录内，声明的命令、URL、密钥均为不可执行或保留域名哨兵。

| 覆盖点 | 合成形态 | 需要验证/脱敏的内容 |
| --- | --- | --- |
| 三客户端 Skill | Codex repo/user `.agents/skills/x/SKILL.md` 与 `.agents/skills/x/SKILL.md`；Claude `.claude/skills/x/SKILL.md`、`~/.claude/skills/x/SKILL.md` 与 plugin Skill；Harness `.dsh/skills/x/SKILL.md`、`.agents/skills/x/SKILL.md`、`skills/x.md`。YAML 一份有效、一份缺字段/坏 YAML；正文含 `BODY-SENTINEL-ONLY`。 | 只解析前置元数据；不执行 `scripts/`。保留 Skill 自身 parser 错误与客户端可能仍可加载正文的差异，不能把 parser error 声称成客户端必不加载。 |
| Plugin 及组件追溯 | Codex portable `plugin.json + skills/.../SKILL.md + mcp.json` 与独立兼容 `.codex-plugin/plugin.json + .mcp.json`；Claude `.claude-plugin/plugin.json + skills/... + .mcp.json`、合成 install/marketplace records；Harness profile `package.json`、bundle `package.json`、`cordis.patch.yml` 与 MCP row。每份仅有一套已知组件关系。 | 仅 parse manifest、相对路径、source/version/row identity；标记组件和父 Plugin 的双向关联。普通 marketplace entry 不冒充安装记录。Harness YAML 禁止 `!!js`/表达式执行。 |
| MCP 配置 | TOML `mcp_servers.fixture`、JSON `mcpServers.fixture`、Harness Cordis MCP-client row，覆盖 stdio 和 HTTP。command 使用不存在的 `fixture-never-run`；URL 使用 `https://example.invalid/mcp`；header/env 用 `${FIXTURE_TOKEN}` 或 `REDACTED-FIXTURE-VALUE`。 | 不扩展变量、不调用 headers helper、不读凭据实际值、不写回配置、不连接 URL、不运行命令；错误上下文不携带配置全文或 secret。保留配置文件/条目路径来说明定义身份。 |
| State/Scope | 同名 Skill 在 user/project 两层；显式 `enabled=false`、多条互相覆盖规则、审批/managed 缺失的 Unknown、无控制项的 Unconfigured；project 根有 `.git`，并放一个 nested root。 | 断言有效配置只有在所需来源和优先级完整时才标 Enabled/Disabled；Disabled 仍展示；project filter 只关联可证明的根。 |
| 物理身份 | 对一个合成 Skill 建 symlink 与同卷硬链接；另建内容相同的独立副本；同文件由两个客户端/多个根引用；另测链接不可用、外部目标缺失。 | 保存源文件前后 hash、大小、mtime 清单；同物理文件 Resource ID 一致且 Binding 全留；副本不同 Resource ID。符号/硬链接若当前 CI/文件系统权限不支持，应记未运行/受阻，不能用路径字符串 mock 伪称物理身份已测。 |

测试样本里也不需要放真实 token/个人路径/marketplace 私有 URL。调试日志和 SQLite cache 只留适配所需的已解析 path/enabled、内容 digest、清洗后来源和诊断类别；不持久化原始 MCP 配置、配置正文、secret、credential、动态表达式或无关设置。完整源文件完整性应通过运行前后清单证明，不靠日志复制敏感原文。

## 当前模型缺口

只读核对 `src-tauri/src/resources/mod.rs` 的类型：`ResourceKind::Skill`、`Source::{User,Custom,Builtin}`、`Scope::User`、`Binding { instance_id,target,source,state,scope,management,operations }`、`Summary { kind,id,name,description,path,status,version,favorite,authored }`。目前已有 `ConfigState::{Enabled,Disabled,Unconfigured,Unknown}` 和独立 `authored`，但这些并不代表 P2 已支持全部状态/来源。

面向后续设计讨论的缺口（**本报告不提出 schema 变更**）：

1. 缺 Plugins 与 MCP kind，以及 Plugin 的 manifest/安装来源/市场版本/组件列表和组件归属关系。
2. Source enum 缺 Managed、Project、Plugin、Cache 等 F20 来源值；还缺保留来源证据的结构，使同一个物理文件可以同时有 plugin ownership、cache location 和项目/user Binding，而不是被压成单一粗粒度来源。
3. Scope enum 仅 User；Binding 没有 Project ID/root 关联，也没有明确区分声明状态与解析后的有效状态。
4. MCP definition 需要配置来源、entry key、transport、客户端范围/身份定位；不能把 endpoint/service name 当 Resource ID。敏感字段在读取和错误显示时还需要专门脱敏边界。
5. `Capability` 目前只宣告 Skills 读取能力；没有表示 Plugin/MCP 元数据“只读识别”、客户端无法提供归属、runtime-only 或 cache inventory 不可见等限制。
6. `authored` 目前已存在于 Skill Summary；通用 ResourcePreference 的设计约束意味着未来按 Resource ID 保存、与来源相互独立。

## F/D 对照与已批准边界

| 编号 | 本项调研对应约束 | 已批准或需裁定 |
| --- | --- | --- |
| F3、F14、F15、F16 | 三客户端三资源类型统一浏览；各自真实格式/能力矩阵；自动发现和手工根；多实例独立且可以共享来源。 | 范围已批准。实际安装版本/运行时发现和本地静态能力要分开标证据。 |
| F18、D6、D10 | 文件物理身份去重、保留各入口/客户端/项目 Binding；展示可聚合但真实 ID/副本仍可定位。 | 已批准。相同内容不能作为身份。MCP 按 definition 定位而不是 service name。 |
| F19、§3.1、§5.1 | 按项目筛资源；Project root 有可靠依据，项目 Binding 指向对应 Project。 | 需求文字和 §3/§5 支持 P2 资源筛选；F19 行的阶段列误标 P5，需澄清验收表列。P5 用量归属不在此调研范围。 |
| F20、F21 | 能辨别托管/用户安装/custom/project/plugin/builtin/cache；默认隐藏 Builtin 与仅 Cache，Disabled 保留可见。 | 已批准。分类根据来源证据，不能按路径猜或把安装缓存归类为 Cache-only。 |
| F22、D6 | authored 是独立标记，跨刷新/重开保存。 | 已批准。不能从 Author 字段、Custom 或用户路径推导。 |
| F46 | Plugin 详情有组件，Skills/MCP 能回溯所属 Plugin。 | 已批准。仅当适配器取得实际组件到 Plugin 的关系时建立；Harness 通用 provider 未提供 owner 关系时不能猜。 |
| D30、D31 | MCP 凭据与模板分离；只静态检查，不启动服务。 | 已批准。所有样本采用哨兵，禁止运行配置命令/变量/连接。 |
| D47、D49 | P2-1 Codex Skills 全链路样板经独审后扩展；实现细节可由 Astra 决定，重大范围/选型/既定决策变更需产品负责人批准。 | Lead 提供 P2-3a/b/c/d 均通过的状态；此报告不重做 P2-1，不外推 P2-4/整个 P2 已通过。超出 F/D 的覆盖和模型选择按下节送产品决定。 |

P2 只读发现与 P3/P4 分界：P2 可解析现存配置和 manifests、列出已存在资源/插件/marketplace 记录、显示来源、Binding、状态依据及可读诊断。F4/F8/F48 的配置启停/编辑/保存归 P3；F40/F45/F47 的更新、插件安装/启停/卸载/分发、marketplace 远端操作、MCP template 写入归 P4。D29 不建设在线插件市场；浏览本地已配置 catalog 不等于远端市场服务，也不应把可安装条目标成已安装资源。

## D49 可能需要产品负责人裁定的选择

以下只列规范未充分确定且会影响用户看到的资源范围/身份语义的选项；本报告不作产品决定。

| 选择 | 选项与影响 | 建议 |
| --- | --- | --- |
| 项目 root 与扫描域 | A. 只对已登记或当前 client session 明确的项目 root 扫描；B. 全盘枚举仓库、历史工作目录及所有 nested roots。B 会扩大隐私/耗时和误归属风险，且不同客户端的项目语义不一。 | 选 A；保留客户端明确提供的子项目 roots，无法确定的挂 Unknown。与 §5.1 “仅可靠证据关联”一致。 |
| 未安装 marketplace 项 | A. Plugin 页只把 install record/磁盘组件确认为已安装，catalog entry 单列“可安装”；B. F3 插件搜索将 catalog entry 与 installed Plugin 混为一类。 | 如需 P2 列出本地 marketplace，选择 A：按 catalog entry 与 installed Plugin 分状态和 ID。不要因有 marketplace 文件就创建已安装资源；远端 marketplace 浏览/安装仍属 P4/D29。 |
| 运行时/账号/远端/托管来源 | A. 仅纳入可静态读到且来源链明确的本地条目；B. 为 synced、managed、remote provider、系统内置或 MCP Resources 增加运行时枚举。B 需要 client API、权限/登录和版本支持，不是文件扫描。 | 选 A 作为 P2 首期；能力矩阵标明不可见/未覆盖，不伪装为空。若产品要求把 B 纳入 P2，需要批准数据源与隐私/授权边界。 |
| Plugin 与组件所有关系缺证据 | A. 只在 manifest/profile/installed record 建立明确 owner edge；B. 根据目录层级、source、marketplace 或 provider 推断 owner。B 可能把第三方/运行时 Skill 错挂到 Plugin。 | 选 A，证据不足显示“所属插件未知/不适用”；Harness 上游 Skills API 的显式 owner 可用，普通 provider 不能推断。 |
| F20 “Cache” 与“Plugin Cache” | A. 有 installed plugin/marketplace 记录的缓存副本保留 Plugin source，孤立缓存才是 Cache-only；B. 一律按物理 cache 根隐藏。B 会隐藏用户已安装插件及组件。 | 选 A，以 F20 来源语义区分逻辑来源和存储位置；确认用户是否也希望显示缓存路径/版本作为详情。 |
| 配置状态的显示口径 | A. 只有完整来源优先级已解析才显示有效 Enabled/Disabled，其他 Unknown；B. 显示某文件中的局部声明并当作最终状态。B 会把项目 trust、managed 设置、scope 覆盖和客户端 approval 混成错误状态。 | 选 A；如要展示局部声明，单独标注“该配置文件中的值”，不改变有效 ConfigState。 |

## 建议的 P2-4 实现顺序与文件边界

1. 先由 Lead/产品负责人确认 D49 上表中会改变资源范围和有效状态的选择，并将矩阵从“Skills 适配器范围”明确扩展为三类资源的格式/来源/未知项；固定官方来源 URL、访问日、版本或分支、实际样本版本。
2. 各客户端独立处理自己的 discovery roots 与 Skills 格式，例如 `agents/{codex,claude,harness}/{skills,plugins,mcp}`。Codex portable 与兼容 manifest、Claude `.claude-plugin`/scope 文件、Harness profiles/patch rows 不能先强行归一化成一个 parser。只 parse 静态数据，读取失败按适配器稳定错误返回。
3. 再做每个客户端的 Plugin manifest/install-source parser，保留 Plugin ID、market/source/版本、安装路径和声明组件的来源链；只支持本地可读取的规则，路径越界或来源缺失要明示，不能 `--dump-config` 后掩盖其可能写入 profile 的行为。
4. 单独实现每个 client 的 MCP config parser：抽取实例、scope、来源文件、entry key、transport、未展开的字段形状和状态依据；secret 路径只做 redaction，不取值，不执行 YAML/JS 表达式。
5. 在 `resources` 边界执行物理身份去重、Source evidence/Plugin-component 关系、Binding 保留、Project root 关联、状态归并及 F21 默认过滤。共享代码限于身份/聚合/脱敏等有真实共性；客户端 schema 和 parser 留在各自目录，避免新的泛化格式框架。
6. Tauri 命令仅返回生成的 Rust 类型；Vue 用后端结果按 Resource/Plugin/MCP 分别呈现并保留真实 Resource/Binding ID，不在页面读取配置或重新判来源。Rust parser/identity/SQLite 先以 D40 的隔离合成样本覆盖，前端只断言命令路径及呈现。每次扫描前后比较 fixture 清单/散列。

以上只是拆分建议，没有创建目录、变更公共契约或修改数据库 schema。

## 未验证项

- 没有在 Codex、Claude Code 或 DeepSeek Harness 任一实际客户端版本上执行扫描；所有格式和目录结论来自官方文档/公开仓库。Claude 安装版本、DeepSeek Harness 安装提交、Codex 0.159.2 与访问日当前线上格式之间的完整兼容关系未验证。
- 未访问真实用户目录、真实 marketplace、安装插件、凭据或项目配置；未启动 MCP server、插件、Hooks 或任何 MCP tool。
- 未对操作系统文件身份、junction/symlink 权限、不同文件系统硬链接或客户端实际加载做运行验证；设计中的独立 ID/Binding 行为仍需隔离测试。
- F46 对无法提供 owning-plugin 关系的 Harness runtime/provider Skill，以及无法落盘的 bundled/synced/client-managed 项，不能从这些格式资料证明完整可见性；应按能力边界明确标示。
- 报告针对 P2-4 调研，不构成 P2-4 实现审查、三客户端端到端通过或 P2 阶段验收。
