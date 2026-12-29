# P2-2 Codex Skills 样板独立审查

日期：2026-12-19　结论：**退回**

## 结论摘要

Codex Skills 样板的基础测试、生成绑定和隐藏 WebView2→Tauri→SQLite 流程可独立复现；扫描对隔离样本保持只读，mock 演示数据与原生扫描入口有明确分界。但样板仍有可复现的发现和身份错误，尚不满足 D47 的扩展门槛：

1. 首次打开 Skills 页只读取旧 SQLite 快照，不会发现/扫描已存在的 Codex Skills；需要用户先点“重建索引”。
2. Windows 上配置路径大小写不同但指向同一文件时，停用配置被显示为“未配置”。
3. 两个 NTFS 硬链接路径指向同一文件时，系统建立两个 Resource ID、各一条 Binding；设计要求同一物理资源去重并保留所有关联。
4. 命令错误只有类别，没有 §5.2 要求的可安全展示上下文（例如发生错误的资源/配置路径）。

因此不建议解锁 Sol 的其他客户端扩展。F46 插件回溯、项目范围、三类资源和非 Skills 来源在此 Codex Skills 样板中没有实现或样本证据；报告将其标为未运行/未覆盖，不外推为通过或失败。P1 语言 radio 的失败可在去掉本轮 Skills 路由和页脚接入的隔离副本中复现，证据不支持将其归因于 P2。

## 基线、范围与环境

- 只在 `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie` 工作。复核前确认 git 根目录、分支、HEAD 分别为该目标目录、`cindy/proud-ritchie`、`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`；初始 status 中的 P0/P1/P2 文档和 `src/`、`src-tauri/` 均保留。未改实现、既有证据或其他管理文档。
- Windows 11 build 26300、PowerShell 7.7.1、Rust/Cargo 1.100.1 MSVC、Node 24.22.3、npm 12.2.3。独立环境记录：`work/review-p2-prototype-20261219-reviewer-1/environment.txt`。
- 所有构建目标、临时目录、CODEX_HOME、Playwright 输出及合成客户端数据均位于新建的 `work/review-p2-prototype-20261219-reviewer-1/`。该目录复核前不存在。未访问真实客户端配置，未操作桌面前台进程或系统级键盘输入。P1 Playwright 的页面级键盘事件运行于独立浏览器上下文。
- 以下四态按每项适用范围填写：通过、失败、未运行、受阻。通过只覆盖列出的行为，不代表整个 P2 阶段验收。

## 十二项审查结果

### P2-R1 实例发现与扫描边界 — **失败**

- **依据**：F1、F15、F16；§3.1、§4、§5.1；D2、D26、D47。
- **实现位置**：`src/features/resources/Skills.vue:71-93` 的 `discover('open')` 调用 `commands.listAgents()`；`src-tauri/src/commands/mod.rs:82-89` 的 `list_agents` 只读取当前数据库快照。实际发现与扫描只由 `rebuild_skills`、`register_agent` 触发（`commands/mod.rs:87-93`；`resources/mod.rs:171-195`）。
- **独立验证**：在隐藏原生 WebView2 流程中先创建隔离 `.codex/skills/fixture/SKILL.md`，再首次启动并进入 Skills 页、尚未点击扫描时读取生成绑定命令：`agents=[]`、`resources=[]`。随后显式点“Rebuild index”并登记第二个隔离实例，命令成功发现两个实例。`node work/review-p2-prototype-20261219-reviewer-1/codex-native-startup.mjs` exit 0；初始状态与后续成功结果见 `native-startup.log`。
- **判定理由**：F15 的发现入口虽能在手动重建时找出默认 Codex 根，但新启动流程没有执行设计 §3.1 的后台发现与扫描。请补齐首启/启动发现流程，或由 Lead 明确记录该原型范围变更后再复核。

### P2-R2 只读扫描与解析 — **通过**（限已覆盖样本）

- **依据**：F1、F14；§2、§5.1、§6、§7；D2、D28、D31、D39。
- **实现位置**：`src-tauri/src/agents/codex/mod.rs:72-171` 只读读取配置和 `SKILL.md`，解析 YAML front matter，计算内容摘要，不执行内容；解析失败标为 Invalid，缺失 `SKILL.md` 标为 Missing。错误通过 `Result` 返回。
- **独立验证**：`cargo test --locked` exit 0，10/10；其中 `resources::tests::snapshot_identity_and_preferences` 覆盖 BOM/CRLF、有效/损坏/缺失文件、配置停用、合成伪凭据不进入 DB、配置损坏失败后的状态及源字节不变。真实命令/SQLite 原生 E2E exit 0，`native-CJR0s8/before.json` 与 `after.json` 清单相等。日志分别为 `cargo-test.log`、`native-e2e.log`。
- **范围**：样本是隔离合成 Skills 与仓库内 Codex 0.159.2 控制配置形状，不是真实用户安装；界面明确标记“只读扫描快照 / 未验证实际加载”。没有证据声称客户端已加载 Skill。

### P2-R3 三类资源与来源证据 — **未运行**（Codex Skills 子集通过）

- **依据**：F3、F14、F20、F21、F46；§2、§5.1、§8.2。
- **实现位置**：`resources/mod.rs:48-96` 当前只定义 `ResourceKind::Skill`、`Scope::User` 和 `Source::{User, Custom, Builtin}`；没有插件组件/归属或 MCP 资源模型。`Skills.vue:9-28,109-112` 只显示这些已实现来源。
- **判定**：当前样板未把插件、MCP、缓存、托管或项目来源伪装成已发现资源；样本无插件关联时 F46 按未覆盖处理。其余资源类型、来源矩陣和三客户端能力矩阵均未运行，不外推为 P2 通过。

### P2-R4 资源身份、聚合与共享关联 — **失败**

- **依据**：F17、F18；§5.1 Resource/ResourceBinding；D6、D10、D22、D47。
- **通过的子场景**：身份使用 `canonicalize()` 后的 `SKILL.md` 路径（`agents/codex/mod.rs:125-160`）；同名同内容独立副本按名称和 SHA-256 聚合但保留不同 ID（`resources/mod.rs:232-240`），可按具体副本 ID 取详情。Windows junction 共享目录测试保留两个实例关联且只索引一个资源（`resources/tests.rs:123-144`），10/10 Rust 测试通过。
- **失败 A：配置路径比较**：`codex/mod.rs:116-123` 用 `dunce::simplified` 后直接比较路径，未采用 Windows 大小写不敏感的文件身份比较。独立 E2E 把同一隔离文件的配置路径改成全大写；Windows 文件系统仍指向该文件，但页面将 `enabled=false` 显示为 `Not configured`。`node work/review-p2-prototype-20261219-reviewer-1/codex-native-case.mjs` exit 1，原始断言及页面状态见 `native-case-path.log`。预期状态是 Disabled。
- **失败 B：硬链接物理身份**：当前资源 ID 仅取 canonical path，不能区分两个路径是独立文件还是同一 NTFS 文件。独立合成 E2E 以 `linkSync` 建立硬链接，`fsutil file queryfileid` 对两路径都返回 `0x000000000000000000060000000b45ed`；隔离 SQLite 却保存两个不同 `skill:<path>` ID，各自只有一条 binding。证据见 `native-hardlink.log`、`native-hardlink-identity.txt`；探针源码 `codex-native-hardlink.mjs`。这违反 §5.1 同一物理资源多入口去重的要求。

### P2-R5 用户范围与项目范围 — **通过（用户）/ 未运行（项目）**

- **依据**：F19；§5.1 Project/ResourceBinding；D6、D23。
- **实现与验证**：模型和页面明确只有 `Scope::User`，详情标签为用户范围（`resources/mod.rs:85-88`；`Skills.vue:16,131`）。原生 E2E 覆盖用户范围，不将其声称为项目范围。
- **未覆盖**：Project 对象、可靠项目归属、项目 Binding 和项目筛选均不存在于本样板；项目范围未运行。保持此边界，不将 Codex Skills 样板扩展为 F19 已验收。

### P2-R6 SQLite 身份、事务与重读 — **通过**（现有样板路径）

- **依据**：§4 storage/resources 边界、§5.1、§5.2、§6；D26、D39。
- **实现位置**：`storage/mod.rs:1-24` 开启 SQLite 外键、事务建表、未知版本显式失败；`resources/mod.rs:199-224` 在单一事务内清空旧快照、扫描并写入 agents/skills/bindings，任一步失败都会回滚。`bindings` 对 skills 和 agents 有外键。
- **独立验证**：坏配置测试检查失败后既有收藏/资源仍可读取；权限拒绝测试检查 `PermissionDenied` 且没有部分 agent 写入。`cargo test --locked` exit 0；隐藏原生 E2E 在隔离 DB 重读收藏和实例，exit 0。`rusqlite = "=0.37.0"` 使用 `bundled`，`cargo tree --locked -i rusqlite` exit 0；测试和实际 E2E 均构建/执行成功，未见与当前设计冲突。数据库和源样本均在 review 输出目录下。
- **未运行/观察**：完整迁移测试不是本轮目标；`storage::tests::migration` 标注为 isolated probe，未将它当作产品迁移证据。`preferences.id` 没有 SQLite 外键，重扫删除已消失 Skill 后可能留下未关联偏好；当前契约未说明该生命周期，故未据此定失败，需在后续删除/失效资源语义验收时明确。

### P2-R7 Tauri 命令错误契约 — **失败**

- **依据**：§4 commands、§5.2、D37、D39。
- **通过的子场景**：命令参数/结果和错误枚举由 Rust 定义，`Result` 通过生成类型返回；权限拒绝、无效配置、NotFound 等有稳定类别。隐藏原生 E2E 的 `getResource('fake')` 返回 `{status:"error",error:"NotFound"}`，单测覆盖配置及权限错误。
- **缺口**：`IndexError`（`resources/mod.rs:8-16`）是无上下文的单纯 enum；路径、读取或数据库失败位置没有安全上下文。`commands/mod.rs:82-109` 直接透传该枚举，`Skills.vue:17-18,26-28,118` 只将类别本地化。实际 NotFound 结果也不含资源路径/标识上下文。§5.2 要求稳定类别及可安全展示上下文；目前用户无法区分哪个实例/路径失败。需补齐对诊断有用且不泄漏敏感内容的上下文，并测试其传播。

### P2-R8 Rust 生成绑定 — **通过**

- **依据**：§4、§5.2、§7、§8.2；D19、D37、D39。
- **实现位置**：命令、参数、Result 错误类型定义在 `src-tauri/src/commands/mod.rs:5-45,82-109`；绑定头标记自动生成。`src-tauri/check.ps1:11-14` 先记录绑定 SHA，再运行生成并要求不变。`src/generated/bindings.ts:8-15,60-161` 包含对应类型化命令及 Skill/实例/来源类型。
- **独立验证**：为避免写原工作树生成文件，将 `src` 与 `src-tauri` 复制到 review 目录后运行 `cargo run --locked -- --export`，exit 0；复制品绑定 SHA-256 前后均为 `0CBC9509421F3693F234B9526D65104AE5C1399E6E7D9F730BAE0EF6528B2262`。`npm.cmd run build -- --outDir <review>/ui-build` exit 0，包含 `vue-tsc --noEmit`。证据：`binding-export.log`、`frontend-build.log`。

### P2-R9 Vue 列表与详情真实数据路径 — **通过**（当前 Skills 样板）

- **依据**：F3、F18；§3.1、§4、§5.2；D10、D37。
- **实现位置**：`Skills.vue:43-69` 用生成绑定按真实 ID 查详情/列表，`120-152` 以 `Group.ids` 切换具体副本并显示实际来源与关联；偏好写入使用 `summary.id`（`84-90`）。
- **独立验证**：隐藏原生 E2E exit 0，实际生成绑定调用 Tauri 命令、SQLite；覆盖两实例登记、停用状态、独立副本切换、收藏重读、空搜索和 NotFound。`native-e2e.log` 与 `native-CJR0s8/skills.db`。单测 `skills.spec.ts:14-50` 明确是 mock，只作为组件交互证据，不充当集成证明。

### P2-R10 演示样本与真实扫描数据边界 — **通过**

- **依据**：F14、F15；§2、§7、§8.2；D2、D39。
- **实现位置**：浏览器 Skills 路由映射到带演示数据的 `Resources.vue`，且有 Demo 提示；Tauri Skills 路由映射到 `Skills.vue` 的真实命令（`src/app/router.ts:11-14`、`App.vue:20-25,41-44`）。原生详情明确标记只读快照、用户范围、实际加载未验证（`Skills.vue:16,131`）。
- **独立验证**：原生 E2E 使用 review 目录下合成 `.codex` 根，调用真实 Rust/Tauri/SQLite 命令，样本前后哈希、大小、mtime 清单一致；没有把 mock 或演示行作为真实发现证据。应用不声称客户端已经加载资源。

### P2-R11 测试有效性、样本完整性与隔离 — **通过**（已执行用例）；**P1 回归另列**

- **依据**：§7、§8.2；D39、D40、D41；P0 隔离与证据约束。
- **独立结果**：`cargo fmt --check` exit 0；`cargo test --locked` exit 0（10/10）；`cargo clippy --locked --all-targets -- -D warnings` exit 0（有已记录 MSVC CRT PDB LNK4099 linker warning）；`cargo build --locked` exit 0；`npm.cmd test` exit 0（27/27）；前端 build exit 0；原生 E2E exit 0。Release 构建/性能未运行，本次样板未据此作性能结论。日志均在 review 目录。测试使用 `tempfile`、显式 `AGENTDECK_TEST_ROOT`、新 CARGO_TARGET_DIR/TEMP/TMP/CODEX_HOME；未碰真实 `%USERPROFILE%\.codex`、旧数据库或受版本管理样本。
- **断言强度**：扫描字节、DB 哨兵、错误类别、复制 ID、junction 关联、偏好重读和 UI 真实 IPC 均有语义断言；但没有硬链接身份或配置路径大小写负向用例，且 E2E `pageerror` 处理只是 `console.error`，不令测试失败，不能用其单独证明页面无未处理错误。
- **样本完整性**：原生 E2E 自带前后目录清单比较并通过。所有独立探针只写 `work/review-p2-prototype-20261219-reviewer-1/`。

### P2-R12 安全与异常状态 — **通过**（受限于样板范围）；依赖风险待处理

- **依据**：§4、§5.2、§6、§7；D2、D26、D28、D31；`AGENTS.md`。
- **实现位置与证据**：`codex/mod.rs:72-171` 只读文件，不执行 Skill 内容或访问服务；异常路径返回错误或显式 Invalid/Missing 状态。`resources/tests.rs:24-27,100-120` 以合成 token sentinel 检查数据库不含原始配置值，并确认源样本未变；解析/扫描代码没有命令执行入口。权限拒绝测试确认非空成功结果不会掩盖读取失败。
- **依赖评估**：`src-tauri/Cargo.toml:18` 精确 pin `serde_yaml = "=0.9.34"`，锁文件实际为 `0.9.34+deprecated`；`cargo tree --locked -i unsafe-libyaml` exit 0 显示直接链路 `agentdeck-p0 → serde_yaml → unsafe-libyaml 0.2.11`。解析 YAML front matter 是必要功能，但这个具体解析器选择不是功能所必需。上游已归档并标 deprecated；RustSec 将底层 `unsafe-libyaml` 记录为 **INFO Unmaintained**（不是已知可利用漏洞，且无 patched version）。建议 Astra 在扩展扫描范围前迁移到维护中的 YAML 实现并复跑当前 YAML 正负样本，或由 Lead 明确接受该维护风险。官方 YAML 组织的 `yaml_serde` 提供 API 兼容的包名重命名路径，后端使用其维护的 `libyaml-rs`；该实现仍是 libyaml 的 unsafe Rust 翻译。若目标是避免这类翻译解析器，则需要评估不同 parser 及样本兼容性，不能把换 crate 当作已完成验证。
- **参考**：[serde_yaml 0.9.34 发布说明](https://github.com/dtolnay/serde-yaml/releases/tag/0.9.34)、[RustSec RUSTSEC-2024-0449](https://rustsec.org/advisories/RUSTSEC-2024-0449)、[yaml_serde 迁移说明](https://github.com/yaml/yaml-serde#readme)、[libyaml-rs 说明](https://github.com/yaml/libyaml-rs#readme)。

## P1 语言 radio 回归归因

- **独立复跑**：`npm.cmd run test:e2e -- --output <review>/playwright/p1-full` exit 1，29 项中 28 通过、1 失败。`p1.spec.ts:291` 在语言组获得焦点后按 ArrowRight，预期 `localStorage.ui.language="zh"`，实际仍为 `system`。完整输出：`playwright-full.log`。
- **隔离对照**：将当前 `src/` 复制到 `work/.../p1-control/src/`，只恢复 App 页脚/原生事件接入并将 Skills 路由改回浏览器 P1 的 Resources。Settings.vue、preferences.ts、p1.spec.ts 与工作树副本 SHA-256 相同（见 `p1-control-hashes.txt`）。同一测试 `npm.cmd run test:e2e -- --grep "theme radio arrow keys" --output <review>/playwright/p1-control` 仍以相同预期/实际失败，exit 1；日志 `p1-control.log`。
- **判断**：测试断言本身有效：先确认主题组键盘选择，再确认 Tab 后语言 System radio 获焦，ArrowRight 后检查持久化值、选中态和文档语言。P2 改动没有修改 Settings/preferences/test；隔离后仍失败，且浏览器模式不会走原生 Skills 路由。证据不支持认定为 P2 引入；倾向这是独立的 P1/RadioGroup 行为问题。由于无可用历史代码基线，本审查不声称已证明其确切引入时间，也不重审 P1 签收。

## 扩展门槛

退回 Astra 修复并复测：

1. 按 §3.1/F15 接通首次或启动时的 Codex 自动发现/扫描；验证无既有 SQLite 快照时不要求用户先点重建索引。
2. 按 Windows 路径语义匹配 `skills.config.path`，新增大小写变化的 `enabled=false` 负向断言。
3. 按实际文件身份区分硬链接与独立副本；同一物理文件应保留多个 Binding 且只有一个 Resource ID。保留现有 junction 与独立副本断言。
4. 错误类型保留类别并携带可安全展示的诊断上下文，新增端到端传播断言。
5. 对 `serde_yaml` / `unsafe-libyaml` 链路作依赖决策；若更换解析器，复测 BOM、CRLF、有效/损坏 front matter、哨兵与源文件完整性。

修复完成前不建议解锁 Claude Code / DeepSeek Harness 扩展。Codex Skills 当前有限样本中的通过项不代表 F3/F14/F17/F19/F20/F46 或整个 P2 已验收。
