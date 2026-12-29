# AgentDeck 开发与验收指南

本指南面向维护后端、前端、打包和审查证据的开发者。设计基线见 [design.md](design.md)，阶段边界见 [handoff-current.md](handoff-current.md)，工具链细节见 [toolchain.md](toolchain.md)。仓库含未提交改动时先核对分支与基准 HEAD，保留全部本地改动，不执行提交、推送、清理或覆盖旧证据目录。

## P7 本机实测准备

2026-12-28，按用户要求准备真实用量实测。新版隔离 Debug 在 [work/p7-local-readiness-1798430117485](../../work/p7-local-readiness-1798430117485/) 构建。Windows 本机 [前端](../../work/p7-local-readiness-1798430117485/frontend-build.log)与 [Cargo](../../work/p7-local-readiness-1798430117485/debug-build.log) 离线构建通过，MSVC 报缺少部分静态库的调试符号。原生 WebView2 使用 `fixture/` 的合成数据，验证历史窗口、构成与模型明细、会话下钻、返回焦点和回到今天。[冒烟脚本](../../work/p7-local-readiness-1798430117485/smoke-native.mjs) · [结果](../../work/p7-local-readiness-1798430117485/native-smoke.log)

[Start-Local.ps1](../../work/p7-local-readiness-1798430117485/Start-Local.ps1) 为后续启动入口，设置独立的 `local/data`、`local/profile` 和 `local/tmp`。脚本启动时仅发现隔离数据根下的实例，真实来源须另行接入。准备阶段未运行该入口，也未接入真实文件。合成数据和旧索引均留在各自目录。

- 首轮只选一个客户端。Kimi Code、Gemini CLI、OpenCode 使用现有一次性手动用量导入。Codex、Claude Code、Harness 的现有登记会同时扫描资源，须在执行前核定允许读取的根和范围。以只读日志采集为首轮范围。
- 用已确认的本地日期逐项对照总览、模型占比、缓存指标和会话筛选。核对同一来源重复刷新增量、跨本地午夜的 UTC 范围，以及无记录和明确零用量。记录仅保留脱敏汇总和差异。
- 实测仍使用独立新索引和 WebView2 配置。资源写入、真实额度查询、生产启动与完整 Q1 验收需要各自的验证。当前准备记录不构成这些项目的通过证据。

### Codex 真实日志近七日核对

2026-12-22 至 2026-12-28，UTC+8，冻结时点为 2026-12-28 12:00:59。用户授权仅只读 Codex 用量日志。工作树下独立测试副本复用 Rust 采集器，选择自窗口起点以来更新过的 40 份 JSONL，在内存保留累计上下文和游标。只将冻结范围内的统计元数据写入新 SQLite，项目、账户和额度未接入。已知的 368 份不支持的数据库或压缩文件修改时间均早于窗口，未读取内容。未复制原日志、读取客户端配置或登记真实客户端根。[采集输出](../../work/p7-codex-local-1798430412885/collector.log)

| 项目 | 原始逐响应记录 | 当前索引及界面 |
| --- | ---: | ---: |
| Token | 680,056,832 | 178,064,558,956 |
| 用量记录 | 3,466 | 4,944 |
| 第一大模型占比 | 64.77% | 53.88% |
| 缓存命中率 | 98.69% | 99.08% |
| 会话 | 35 | 35 |

同批日志有 3,466 个独立的 `token_usage_record` 响应键。部分明确逐响应事件后跟随较早的 `token_count` 累计快照，交错比较触发计数器重置分支。该分支多计的 177,384,502,124 Token 与索引差额完全相等。会话身份集合一致。原生 WebView2 的总览、模型、缓存和下钻查询与索引一致，差异出在首次采集。[原始计数核对](../../work/p7-codex-local-1798430412885/source-counter-check.log) · [原生核对](../../work/p7-codex-local-1798430412885/native-check.log)

同一内存索引上增量复扫新增 0 条。强制全量复扫新增 1 条，位于冻结范围之外。冻结范围内记录键、计数和归属逐条相同。产品源码未修改。该结果阻断本机 Codex 用量准确性验收，修复后用空索引复验首次采集、交错事件和重复刷新。

### Codex 交错事件修复复验

仍使用 2026-12-22 至 2026-12-28（UTC+8），截止 12:00:59。新目录 `work/p7-codex-fix-1798431338882/` 从空索引开始，只读同一范围的 Codex 用量日志。修复后的采集器会保留逐响应结算建立的线程基线，滞后或等价的累计镜像不计数，也不能替换该基线。累计计数随后超过基线时仍只计可证明的增量。基线来源与已有计数一起持久化，SQLite 仍为 v9。

| 核对项 | 修复后的隔离索引与原生日志对账 |
| --- | --- |
| Token 与记录 | 680,056,832 Token，3,466 条逐响应记录。逐条匹配响应键、会话、模型、输入、输出和缓存读取 |
| 模型占比 | 五个已知模型，按 Token 降序为 64.77%、22.02%、12.57%、0.51%、0.13% |
| 缓存 | 669,707,415 / 678,604,481 有效输入 Token，命中率 98.69%，覆盖 3,466 条记录 |
| 会话 | 35 场，会话标识集合一致。验证七日会话查询，以及 12 月 28 日当天 6 场会话下钻和返回焦点 |
| 重复刷新 | 增量刷新新增 0 条，全量重扫新增 0 条。冻结窗口内逐条完全一致 |

合成回归用例修复前多计 1 条，修复后通过。Rust `usage::` 相关 30 项测试和 Debug 编译通过。实测使用同一轮的 [采集输出](../../work/p7-codex-fix-1798431338882/collector.log)、[只读原日志逐条对账](../../work/p7-codex-fix-1798431338882/source-counter-check.log) 和 [原生 WebView2 对账](../../work/p7-codex-fix-1798431338882/native-check.log)。另见 [修复前回归](../../work/p7-codex-fix-1798431338882/regression-before.log) 和 [修复后测试](../../work/p7-codex-fix-1798431338882/regression-after.log)。

本轮验收对象为该七日样本。已经入库的虚增记录仍留在上一轮隔离索引里。全量重扫以去重方式补入记录，无法删除旧的误计项。真实日志、旧索引、生产 Release 与 Q1 均不在本次变更范围内。

### Claude Code 真实日志近七日核对

2026-12-22 至 2026-12-28（UTC+8），冻结时点为 2026-12-28 12:25:54。仅只读 Claude Code 的 `projects` 用量 JSONL。复用 Rust 采集器在内存中验证刷新，统计元数据写入 `work/p7-claude-local-1798431953918/data/skills.db` 的新空索引，原生 WebView2 使用同目录的独立配置。未读客户端配置、未登记真实根目录、未复制原始日志。单独核对脚本按会话、请求或消息与 attempt 归组。

| 项目 | 原日志、隔离索引和原生界面对账 |
| --- | --- |
| 请求与 Token | 23 条含用量事件对应 9 个唯一请求，重复事件的模型和计数一致。合计 656,698 Token，输入未缓存 82,806、缓存读取 556,288、缓存写入 0、输出 17,604 |
| 模型占比 | 1 个已知模型，656,698 Token，占 100% |
| 缓存 | 556,288 / 639,094 有效输入 Token，命中率 87.04%，覆盖 9 个请求 |
| 会话 | 1 场，仅 12 月 26 日有记录。会话标识、模型、Token 与会话下钻一致，返回时恢复日期和入口焦点 |
| 重复刷新 | 增量刷新新增 0 条，全量重扫新增 0 条。冻结窗口逐条一致 |

隔离副本执行 `cargo test --locked --offline --features custom-protocol usage::local_claude_smoke::claude_seven_local_days -- --exact --ignored --nocapture`，再运行只读原日志核对和原生 WebView2 检查。结果见 [采集与复扫](../../work/p7-claude-local-1798431953918/collector.log)、[原日志逐条对账](../../work/p7-claude-local-1798431953918/source-counter-check.log)、[Token 分项](../../work/p7-claude-local-1798431953918/token-parts.log) 和 [原生核对](../../work/p7-claude-local-1798431953918/native-check.log)。样本只覆盖一份日志、一个模型和一场会话，未覆盖子代理、多模型和重复事件计数冲突。产品源码未改动。

## 1. 工具链与离线构建

- Rust 版本由 `src-tauri/rust-toolchain.toml` 固定为 **1.100.1**，目标 `x86_64-pc-windows-msvc`，组件含 rustfmt 与 clippy；Node 为 **24.22.3**，前端依赖在 `src/` 使用 `package-lock.json`。
- MSVC 14.44.35207、Windows SDK 与 `rust-lld` 环境按 [toolchain.md §6](toolchain.md) 设置。每次用 PowerShell 执行 Cargo 前设置 `PATH`、`INCLUDE`、`LIB`、`CC`、`RUSTFLAGS`，并设置独立 `CARGO_TARGET_DIR`、`TEMP`、`TMP` 到新的 `work/<任务-日期>/`。不得写入或清理 `src-tauri/target`。
- P7 更新与数据包使用已缓存的 `ring = 0.17.14`；`semver = 1.0.28`、`tempfile = 3.23.0` 已在离线锁中。P7-1 更新锁定导致离线解析把 `autocfg` 从 1.5.2 回退到缓存中的 1.5.1；P7-1b 未再改 `Cargo.lock`。不要无依据添加 crate，新增必须可离线锁定并保留锁文件变化证据。
- 不要从根目录安装旧 pnpm 依赖。前端在 `src/` 操作。网络主要用于真实更新、GitHub 或额度时才需要，本轮默认离线/mock，不能用真实请求替代离线证据。

以下命令从已设置独立构建路径和临时目录的工程副本根目录执行。按需要选择命令，只有契约变更或专项复核才重新导出绑定。

```powershell
Set-Location src-tauri
cargo fmt --check
cargo test --offline --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo build --offline --locked
cargo run --offline --locked -- --export
Set-Location ../src
./node_modules/.bin/vue-tsc.cmd --noEmit
npm.cmd test
npm.cmd run build
```

命令选择取决于改动范围。后端契约改动后执行绑定导出并记录 `src/generated/bindings.ts` 的 SHA-256；不要把重新导出的变化静默当成通过。打包、原生 E2E 与性能复测各有独立脚本，完整检查流程见 `src-tauri/check.ps1` 与 `.github/workflows/p0-checks.yml`。真实 CI 尚未运行，本地通过不替代真实 Actions。

## 2. 契约、模块与自动化验证

- 新 IPC 命令在 `src-tauri/src/commands/mod.rs` 通过 `collect_commands!` 注册，并在 `main.rs` 声明模块。命令参数、返回值和错误类别由 Rust/specta 生成到 `src/generated/bindings.ts`，该文件禁止手改。先评审语义契约，再导出并冻结哈希，最后接前端；错误用稳定枚举，由翻译层呈现，避免把自由路径或凭据送到界面。
- 常用模块：`resources/` 发现、库存、比较与安全写入；`library/` 托管、分发、模板及可移植内容；`usage/` SQLite 元数据与增量采集；`quota/` 授权和快照；`desktop/` 托盘、监听、摘要和自启动；`storage/` 迁移；`backup/` 受限权限与备份；`update/` 验签与暂存；`datapackage.rs` 设置与偏好导入导出。
- Rust 测试优先覆盖边界、事务、回滚和真实文件状态。[最近一次完整本机复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)列出各套件结果。模拟 IPC、普通浏览器、隔离 WebView2 和真实系统点击应分别记录。
- 独立审查流程：冻结待审文件和绑定哈希，给出可复现命令与隔离输出目录，审查者复跑、核对前后差异及泄漏哨兵，记录 PASS、PASS WITH NOTES 或退回问题。诊断日志只写当次 `work/`，不覆盖历史证据，不把失败尝试改写成成功记录。

## 3. 打包与两种分发形态

从工程副本根目录运行[打包脚本](../../src-tauri/packaging.ps1)。安装器实现见 [setup.cpp](../../src-tauri/packaging/setup.cpp)，更新源配置见[打包与签名说明](../../src-tauri/packaging/README.md)。

```powershell
$out = Join-Path 'work' ('windows-package-' + [guid]::NewGuid().ToString('N'))
pwsh -NoProfile -File src-tauri/packaging.ps1 -OutputDirectory $out
```

脚本要求输出目录位于仓库 `work/`，每次创建新构建目录并隔离 Cargo、临时文件、后端快照、前端产物和 Tauri 配置。它把 Vite 生产资产嵌入 Windows x64 Release 可执行文件，使用静态 CRT 和 `rust-lld`，打包配置将标准数据目录设为 `%LOCALAPPDATA%/AgentDeck-v2/`，标识为 `dev.agentdeck.app`。`setup.cpp` 将内嵌可执行文件安装到 `%LOCALAPPDATA%\Programs\AgentDeck\AgentDeck.exe`，支持 `--install-dir`，不注册快捷方式、卸载项、开机启动，也不启动应用。压缩包只含便携 `AgentDeck.exe`。两者均不包含 WebView2，产物未做 Authenticode 签名。

脚本检查构建输入与编译器使用的 `setup.cpp` 副本哈希，验证单文件 ZIP、大小预算和安装/便携载荷哈希一致；P7-6 已复核正反例。**载荷一致只证明该次安装版和压缩包搭载同一可执行文件，不能证明当前源码已打包，也不能证明生产标准数据目录已运行动态验证。** P7-2 旧产物早于 P7-1b 后端和 P7-3 设置页，后续更改后需重新打包，不把旧产物当成当前源码证据。旧包目录留下的安装、解包和 CSV 记录用于证明历史构建流程，动态启动及真实用户目录仍为未验证范围。

## 4. 数据目录、备份与安全边界

- 标准数据目录由 Tauri 本地数据路径解析，Windows 发布配置指向 `%LOCALAPPDATA%\AgentDeck-v2\`。`commands::data_dir` 在 debug 且设置 `AGENTDECK_TEST_ROOT` 时使用隔离根，其他情况走应用本地数据目录。开发测试不得继承真实客户端根或写入真实 `HKCU\...\Run`。
- 默认索引 `skills.db` 与 `library/` 位于应用目录；用户另选托管根时由 `library_root` 管理。`backups/` 保存受限 ACL 的修改备份和相关密钥；备份保留最近 10 份，恢复前校验当前版本，外部变化阻断直接覆盖。写入走预览、版本确认、备份、写入、复读；敏感原文只做本地比对，输入摘要或脱敏差异不得泄漏到日志、SQLite 或 IPC。
- 目录链接只通过受限 NTFS junction 管理。删除前核对预期源与链接，链接目标不可递归进入源目录；原生配置修改仅限用户明确选择的资源与真实 ID。资源复制与转换先备份并验证身份、版本，失败保留原件与诊断状态。凭据存储在系统安全存储，不属于普通数据库、数据包或日志。
- F29 在 `quota/codex.rs` 通过 [Codex App Server](https://learn.chatgpt.com/docs/app-server#6-rate-limits-chatgpt) 的标准输入输出请求 `account/rateLimits/read`。使用用户显式配置的绝对路径 `AGENTDECK_CODEX_EXE`，绑定已登记的 CODEX_HOME，CLI 管理认证。仅接收 codex 桶，不接受具名账户查询。限制响应流 1 MiB、握手和应答 15 秒。发送前和提交时检查授权。隔离 debug 拒绝调用真实 CLI。
- F29 的 `--claude-statusline` 读取 [Claude Code 状态栏](https://code.claude.com/docs/en/statusline) 标准输入，只投影 five_hour 和 seven_day 的 used_percentage 与 resets_at。观测时间取接收时刻。Release 使用已存在的 AgentDeck-v2 数据库，按 CLAUDE_CONFIG_DIR 或默认 .claude 精确匹配已登记实例。debug 只使用测试根。无额度字段不造值，暂停时不写。没有自动接管客户端配置或新建登录凭据。[DeepSeek 余额接口](https://api-docs.deepseek.com/api/get-user-balance/) 不能作为订阅周期证据。
- F37 的 debug 受控源继续使用固定测试公钥，仅在隔离根允许暂存或用 `AGENTDECK_TEST_UPDATE_LAYOUT=installed|portable` 替换合成文件。Windows Release 仅接受构建时指定的主机和非夹具公钥。打包与签名流程见[打包说明](../../src-tauri/packaging/README.md)。预览、确认分别验证清单、载荷及旧程序摘要。安装器等待应用正常退出，核验旧程序，保存旁路备份，替换后比对嵌入载荷、执行 `--verify-install` 版本检查，再启动新程序。版本检查或启动调用失败时仅在新旧摘要仍匹配时回滚。没有验证完整 GUI 启动健康、跨断电恢复和真实线上签名运维。
- F45 将 CLI 文件内容 SHA-256 纳入预览令牌，Windows 读取至实际启动期间的文件句柄不共享写入或删除权限。用户仍须选择可信程序，内容一致性不证明发布者身份。
- F38 显式选择仅偏好导出时跳过库文档，保留设置、偏好、参考计数，完整导出错误不会自动降级。F38 V1 是封闭、拒绝未知字段的 JSON（上限 16 MiB），不是归档。导出仅含主题/语言、匹配本地 ID 的资源偏好、库项和会话计数，以及根层安全文档：Skill `SKILL.md`、Plugin 只含 `name` 的 `plugin.json`，可选 `README.md`、`LICENSE`。拒绝路径穿越、重复键/项、非白名单路径、链接、硬链接、超限、摘要不符。保守文本过滤不能识别所有手写秘密，明文包不认证来源。导入仅新增无冲突条目，冲突按 ID、名称、目录顺序跳过，不覆盖已有分发、不重放链接、不写客户端配置；偏好只更新已索引本地资源。凭据恢复后需重绑。提交前先保护并保存设置与既有偏好备份，在托管根内暂存新增目录，以无覆盖方式发布并复核。失败时回滚 SQLite 及可验证的本批目录。无法安全回滚时返回 `RecoveryRequired`，报告备份和暂存标识并保留现场。提交前进程中断后，SQLite 中未提交的写入回滚，已发布但未入库的目录仍受冲突检查保护。

## 5. P7 命令与错误契约

| 类别 | IPC 命令 | 主要错误类别 |
|---|---|---|
| F37 | `check_app_update`、`preview_app_update`、`confirm_app_update` | `SourceUnavailable`、`SourceIo`、`SourceTooLarge`、`InvalidManifest`、`InvalidSignature`、`MissingSignature`、`IntegrityMismatch`、`NoUpgrade`、`PreviewChanged`、`AlreadyStaged`、`StageFailed`、`FixtureUnavailable`、`FixtureReplaceFailed`、`FixtureRecoveryRequired` |
| F38 | `export_data_package`、`export_preferences_package`、`preview_data_import`、`confirm_data_import` | `EmptyPackage`、`TooLarge`、`CorruptPackage`、`UnsupportedVersion`、`UnsafeEntry`、`PreviewChanged`、`Database`、`LibraryIo`、`BackupFailed`、`VerificationFailed`、`RecoveryRequired` |

F37 的离线表示源缺失，不表示已是最新版；源存在但读取失败或超限有独立错误。F38 的 `content` 清单含每项动作和文件大小/摘要；备份文件名仅返回基名。完整字段与类型以生成绑定和 `src-tauri/src/{update.rs,datapackage.rs,library/portable.rs}` 为准，前端不得自行复制一套枚举。

## 6. P7 验收披露限制

即使矩阵显示“通过（附限制）”，以下限制仍须保留：生产 Release 可执行文件未动态运行；真实注册表启动项和登录静默启动未验证；真实托盘左键、可视菜单和浮窗焦点未验证；真实客户端、真实用户数据、真实回收站动作未触碰；真实 HTTPS 更新/GitHub 下载、真实额度源和外部插件 CLI 未调用；GitHub Actions 仅 workflow 落盘，未真实运行；性能须按 R25 的 420 MiB 工作集口径和同条件复测，P0/P6 数据不能替代本阶段；F38 是安全文档子集，不是完整备份或凭据迁移；安装包尚未签名。性能、CI 和最终产品签收由 Lead/产品负责人按证据决定，开发者不得把未运行项标记为通过。

核验结果见 [F1–F53 矩阵](p7-f1-f53-matrix.md)，用户流程见 [用户指南](p7-user-guide.md)。

## 2026-12-27 P7-14 / P7-15 增量

隔离副本导出的 bindings.ts SHA-256 为 93841976C346892047F03D319ACFAA2E1F3305CC8D46063AE9B4C2AD4E0C1050。新增 preview_skill、inspect_import、choose_directory、unregister，Group 增加 clients，IndexError 增加 StillLinked、StaleSkill、RestrictedPreview。每次导出均核对差异。Windows 直接引用锁文件已有的 windows 0.62.2，Cargo.lock 仅新增根包依赖关系。目录选择使用 WebView STA，取消返回空选择。不得把原生对话框编译成功作为实际交互证据。

登记、取消和重新发现通过 SQLite 立即事务读取和发布索引。混合监听批次保留资源刷新和库健康复核，仅发送一次资源变更通知。复核不改写托管源元数据。具体范围和验证日志见 p7-release-gap-audit.md 末节。

## P7-15 索引变更

> **2026-12-27 P7-15 增量**　项目范围分发、独立目录登记及批量逐项撤销已实现。见 [P7-15 复测](p7-release-gap-audit.md#p7-15-专项复测)。证据 work/p7-15-1798306802421/。数据库 v8，新绑定 SHA-256 为 80680176BCD7C59EE7F97D3AF10793F2535F2F84B838AC4A2B8289D8AE5B8EFB。此前包与预览不含本轮修改。单人自测，未独立验收。保留交接 §6 全部披露，D44 待签收，禁止清理。

旧构建不支持 v8，请使用独立测试库。项目范围由 Project 携带登记 ID，后端解析受信任路径。共享配置批量写入及回退用例见 resources/write/tests.rs 和审计末节。
