# AgentDeck 当前交接｜P7 用量与外观已自测，Q1 未达标

> **2026-12-30 最新交接**　请先读[桌面版继续优化与发布暂停说明](handoff-desktop-optimization.md)。下文保留历史记录，旧提交状态、运行路径和下一步安排已更新。

**2026-12-28 09:51（UTC+8）现场核对。** P0–P6 已验收，P7 未签收。保留 §6 全部限制。

**2026-12-28（UTC+8）本地工作树归并。** 当前唯一工作树是 D:/Code/AgentDeck，唯一的本地分支是 main，HEAD 为 6dc6e9d。此提交包含 Skill 正文搜索、旧版源码清理和暂缓事项。对应 GitHub 预发行标签仍指向 25898d0，本地提交尚未推送。其他工作树的本地文档及验证材料移至主目录和 work/，路径冲突和旧目录归入 work/local-cleanup-1798446090847/。

**2026-12-28（UTC+8）旧版源码清理。** 用户确认移除旧 Web、Electron、CLI 及其构建入口和专用测试。保留合成样本、旧数据和 v0.1.0 标签。当前工作树改动待提交。生产启动、系统集成、Q1 和 P7 签收仍待核验。 [归档位置与暂缓事项](legacy-retirement.md)

清理后在 `work/p7-legacy-cleanup-1798445504628/` 隔离复验。前端离线 npm ci、生产构建、131 项单测和 30 项 Playwright 浏览器测试通过。Playwright 仅在隔离副本中改用本机空闲回环端口。后端格式检查、170 项 Rust 测试、Clippy、IPC 绑定一致性及 Windows Release 编译通过。Release 验证限于 `cargo build --locked --release --features custom-protocol`。

**2026-12-28（UTC+8）Skill 正文搜索。** 在 Skills 资源快照按当前筛选显式查找，单批最多 50 组，单文件最多 256 KiB。复用预览的物理文件、摘要和敏感内容检查，返回高亮片段和跳过数量。点结果可打开详情，无命中时仍可查下一批。名称和描述搜索仍按输入即时匹配。只读访问既有索引和候选 SKILL.md，不建立正文索引，SQLite 仍为 v9。[操作说明](p7-user-guide.md#当前源码预览版新增操作) · [功能取舍](decisions.md#p7-旧版功能取舍)

本轮在 proud-ritchie 的 cindy/proud-ritchie 上完成，基线 c8f2100，origin/main 为 v0.1.0 对应的合并提交 25898d0。源码改动待提交，resources/search.rs 为本轮新增文件。交接与决策仍为本机文档。隔离目录为 ../../work/p7-skill-search-1798444571347/。在其中从 src-tauri 执行 cargo fmt --check、cargo run --locked --offline -- --export、cargo test --locked --offline --jobs 4 resources::tests -- --test-threads=2，从 src 执行 npm run build 与 npm test -- --cache=false --maxWorkers=2 tests/unit/skills.spec.ts tests/unit/translations.spec.ts。21 项 Rust 资源测试和 19 项前端单测通过。覆盖筛选、空批续查、BOM 和 CRLF、过大或陈旧文件、敏感内容和按文本渲染。未做原生窗口视觉复核。

当时旧版入口和数据仍保留。后续源码清理见本页开头的记录。生产 Release 的启动依赖独立 Windows 环境，Debug 的 AGENTDECK_TEST_ROOT 不作用于生产数据路径。Q1 继续按整棵进程树工作集 420 MiB 核对。 [Q1 测量条件](handoff-q1.md)


**2026-12-28 v0.1.0 已预发行。** [PR #2](https://github.com/James-FS/AgentDeck/pull/2) 已按用户指示合并至 `main`，合并提交与 `v0.1.0` 标签指向 `25898d0`，旧版入口保留。[GitHub 预发行版](https://github.com/James-FS/AgentDeck/releases/tag/v0.1.0)包含未签名、关闭自动更新的安装版、免安装 ZIP 和 SHA-256 清单。三件附件已核对公开摘要。Q1 和 P7 正式验收状态见[发布准备记录](github-release-prep.md#v010-预发行记录)。

**2026-12-28 PR #2 Windows CI 通过。** Windows runner 的默认所有者问题及长路径测试夹具已修复，`c8f2100` 已推送。PR 与 push 两条检查均通过，最新未签名、关闭自动更新的 Windows 候选包从该提交重建，载荷一致。草稿 PR 未合并，未打标签或创建 Release。 [发布准备记录](github-release-prep.md) · [草稿 PR](https://github.com/James-FS/AgentDeck/pull/2)

**2026-12-28 v0.1.0 预发行准备。** 已按用户指示加入 MIT 许可证，已重建本地未签名候选包并关闭自动更新。分支 `cindy/proud-ritchie` 已推送，当前 [PR #2](https://github.com/James-FS/AgentDeck/pull/2) 为草稿，目标 `main`。CI 隔离临时目录后，PR 与 push 两轮均结束，Rust 均为 116 项通过、53 项失败，备份与版本密钥文件保护仍待排查。未合并、打标签或创建 Release。 [发布准备记录](github-release-prep.md)

**2026-12-28 新版已本地提交。** `cindy/proud-ritchie` 上的 `2aa1263` 纳入新版源码、必要文档与 CI 共 152 个文件，上一版继续保留。日志、索引、构建产物、未跟踪技能与历史维护记录留在本机。未推送或创建标签。发布范围、许可证、目标分支、标签、签名与 P7 验收事项见[发布准备记录](github-release-prep.md)。

**2026-12-28 GitHub 发布准备。** 整理了桌面版入口、旧版边界及本地源码与证据清单。目标远端为 `James-FS/AgentDeck`，新版源码和文档多数仍未跟踪。最新快照的 Rust 169 项、Vitest 130 项、Playwright 30 项和绑定一致性通过，已生成本地 Windows 候选包、校验清单和发布说明草稿。P7 签收、Q1、生产验收和项目许可仍待确认。[发布准备记录](github-release-prep.md)

**2026-12-28 Claude Code 真实日志七日样本通过。** 使用新的隔离空索引，只读核对 656,698 Token、9 个请求、1 个模型、87.04% 缓存命中率与 1 场会话。增量刷新和全量重扫均新增 0 条。样本只有 12 月 26 日有记录，没有覆盖子代理、多模型或重复事件计数冲突。[实测与证据](p7-developer-guide.md#claude-code-真实日志近七日核对)。

**2026-12-28 Codex 真实日志修复复验通过。** 较旧或等价的累计镜像无法覆盖较新的逐响应线程基线。用新建空索引只读复测同一近七日冻结窗口，680,056,832 Token、3,466 条记录、五个模型占比、98.69% 缓存命中率与 35 场会话均同原日志对上。增量刷新与全量重扫均新增 0 条。[修复复验](p7-developer-guide.md#codex-交错事件修复复验) · [修复前证据](p7-developer-guide.md#codex-真实日志近七日核对)。历史误计仍保留在旧隔离索引，本轮未迁移或修复旧库。P7 签收、生产 Release 与 Q1 状态见 §6。

**2026-12-28 本机实测准备。** 以包含总览历史与柱子明细的源码新建隔离 Windows Debug，前端构建、离线 Cargo 构建与原生 WebView2 合成数据冒烟通过。[本机实测入口与首轮核对项](p7-developer-guide.md#p7-本机实测准备)。真实来源和读取范围待确认，实测目录仍为空。P7 签收、生产 Release 和 Q1 仍未验收。

**2026-12-28 总览历史与明细增量。** 最新源码支持按七天翻页和按结束日跳转，图下按构成或模型显示对应柱子明细。前端构建、23 项相关单测及隔离浏览器交互验证通过。[本轮截图与结果](p7-token-ui-implementation.md#总览历史日期与柱子明细)。下面的原生 Debug 仍是上一版，用户需要测试本轮原生界面时，在新目录独立构建并创建合成数据。继续保留 Q1 与正式验收限制。

**2026-12-28 总览增量。** 近七天柱子和日期现在用于选日，图下固定读数及右侧占比跟随，整日或模型会话由明确链接进入。从会话页头返回会恢复日期与入口焦点。[截图、验证命令和范围](p7-token-ui-implementation.md#总览日期选择与会话入口)。本轮[原生 Debug 预览](../../work/p7-overview-debug-1798426928347/Preview.ps1)已打开，使用新建的隔离数据和 WebView2 配置，首轮截图基于模拟 IPC。P7 签收、Q1 和独立 Windows 验收仍开放。

## 新对话可直接使用

> 请在 D:/Code/AgentDeck 的本地 main 单 Agent 接续 AgentDeck P7。先读 AGENTS.md、docs/refactor/handoff-current.md 和 p7-token-ui-implementation.md。核对分支、HEAD、未跟踪源码和当前预览，再按我在新对话给出的反馈优化。UI 参考 TokenTracker，采集与统计参考 Magpie 和各客户端上游。沿用 R25 和 420 MiB 完整进程树门槛，只使用隔离合成数据。独立 Windows 验收暂缓。完成后记录改动、验证结果和剩余风险。上次的关机指令已执行，本次不关机。

## 从当前客户端接手

- 用户当前可查看上方总览增量的原生 Debug 预览。若需对照上一轮，使用该轮的 [Preview.ps1](../../work/token-ui-1798387753/Preview.ps1)。启动时应使用对应脚本设置隔离环境。脚本启动固定版本，修改源码后要用新隔离目录构建才能看到改动。
- [19 张截图对照](../../work/token-ui-1798387753/gallery.html)可用左右键切换。先看浅色与深色，再打开“设置 → 外观 → 液态玻璃”。默认关闭。演示数据日期固定，跨日后可在用量分析选择全部时间。数字只用于演示。
- 本轮仅更新交接，按[上轮清单](../../work/token-ui-1798387753/verified-delivery.json)复核 151 份工程文件，摘要一致。下方测试数字来自上轮，未重跑。新版 src/、src-tauri/ 和多份文档仍未跟踪，HEAD 无法单独还原当前现场。既有修改归属未逐项确认，保留原样。

## 下一轮建议顺序

以下按用户新反馈调整。当前没有要求立即执行的优化任务。

1. **先复现用户看到的问题。** 从[总览](../../src/features/overview/Overview.vue)切换模型堆叠和命中率，进入[用量分析与会话](../../src/features/usage/Usage.vue)，再返回核对日期、筛选和焦点。样式入口在[共享样式](../../src/shared/style.css)和[设置](../../src/features/settings/Settings.vue)。改动后检查明暗主题、玻璃开关、键盘和 640、800、1280 宽度。
2. **数字有差异时先核对范围。** 总览按本地日，分析按 UTC，列表是筛选范围，详情是整场。速度来自历史请求。先查[汇总查询](../../src-tauri/src/usage/query.rs)与[采集入口](../../src-tauri/src/usage/collect.rs)。Codex、Claude Code、Harness 按登记实例采集。Kimi Code、Gemini CLI、OpenCode 仅支持[手动导入](../../src-tauri/src/usage/manual.rs)。核账使用干净索引，核对重复导入和已清理区间。
3. **涉及性能再按 [Q1 交接](handoff-q1.md)复测。** 已简化大面板的边框与阴影。单独移除模糊、渐变或过渡均未解决高占用。先区分 GPU 与渲染进程，保留原采样时点。需要真实数据、独立环境或变更正式方案时，暂停相关部分并说明依赖。

| 核对项 | 当前基线 |
| --- | --- |
| 分支与 HEAD | `cindy/proud-ritchie` · `ac7c4e06488a0f30efcd01a88adc2e34f8838e13` |
| 工作树状态 | 85 条，暂存 0，未暂存 .gitignore 与 README.md，未跟踪 83 条（含折叠目录）。 |
| 绑定与数据库 | SQLite v9，`src/generated/bindings.ts` SHA-256 `1E9C6B0E9587DE7CE4D4A304D329C29355B97E55326DE63DC1E6849D555F7965`。 |
| 本轮证据 | [用量、玻璃、六个来源与复验](p7-token-ui-implementation.md)，work/token-ui-1798387753/。 |

## 当前范围与下一步

- 本次范围为 F9–F13、F28–F36 的相关增量。Rust 168/168、Vitest 130/130、Playwright 30/30，Debug 界面与六种合成来源重算通过，Release 只编译。镜像目录不能连同已登记旧根的 skills.db 一起复制后核账。复查时先用干净索引，按来源验证首扫、重复、改写和清理，异常即停并保留证据。未获授权不得读取真实日志。
- 本轮 [Debug 独立样本](p7-token-ui-implementation.md#玻璃外观的工作集对照)普通和玻璃整树最高采样为 543.03、561.46 MiB。不得用这一数据集替代原 Q1 的环境、负载和采样顺序。预览及截图入口见实施记录开头。
- [前轮打包及本机复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)包含 Rust 156/156、Vitest 120/120、Playwright 29/29 和两种发行包载荷核对。此后整理适配器并[优化总览和导航](progress.md#总览与导航显示优化)，Vitest 121/121、Playwright 29/29 通过，未重打发行包。
- [签收材料](acceptance.md#p7-23-产品签收材料)列出未决项。下一次独立复核优先检查额度授权与撤权、安装器失败恢复、数据包范围及 CLI 内容漂移。Q1 继续按 420 MiB 完整进程树工作集核验，见 [Q1 专项交接](handoff-q1.md)。
- 用户暂不做独立 Windows 验收。没有合适环境时保留生产启动、托盘、登录自启动等缺项。实网、真实账户和 GitHub Actions 仍需相应授权。D44 由产品负责人签收，D49 延期须逐项批准。
- [文档与工作目录收尾](progress.md#文档与工作目录收尾)记录两轮整理后的状态。[重复依赖保留位置](../../work/tidy2-1798383771000/README.md)可用于重建隔离副本。不要直接复用旧 Cargo 输出目录。

---

## 工作区与构建

**保护约束（硬规则）**：
1. 当前源码工作树为 `D:\Code\AgentDeck` 的 main。重新构建和测试时使用新的隔离目录。
2. **保留全部既有改动**：未经用户明确授权，不执行 `git commit`、`git push`、`git merge`、`git reset`、`git checkout`、`git clean` 或切换/重建工作树。`.claude/skills/**` 是用户资产，必须保留。
3. **编译与测试产物隔离**：禁止写入 `src-tauri/target`；所有 Cargo `CARGO_TARGET_DIR`、`TEMP`/`TMP`、SQLite、WebView2 profile、Vite dist 与日志必须放在新的 `work/<唯一目录>/` 下，不覆盖旧证据。
4. **不触碰桌面前台与真实用户数据**：不发送系统级键盘输入，不读写用户真实客户端配置/日志/回收站/真实开机启动注册表 `HKCU\...\Run`；动态测试使用隔离合成 fixture 与 mock 自启动适配器。P7 已按 R25 确认默认边界（离线/mock、不写真实 Run、不碰真实客户端数据、不对外发布）。
5. **不改 `docs/refactor/design.md`**：任何范围或决策变更须先经产品负责人批准并记入 `decisions.md`。
6. **复核期间冻结差异**：发现缺陷交原负责人修复后再由 `reviewer` 增量复核，`reviewer` 不直接改被审实现。
7. **不重复跑已验收全套**：按增量原则只跑本次改动相关的测试与审查；不要重做 P0–P6 与已通过的 P7 审查（除非发现新问题）。
8. Lead 独占 `docs/refactor/{progress,decisions,acceptance,handoff-current}.md`。
9. 旧代码清理（`apps/`、`packages/`）必须等产品负责人确认新版全面验收后，另经确认执行；清理不得触及用户数据，保留有效样本，清理后复跑构建回归。

---

在 `src/` 使用 npm，在 `src-tauri/` 使用 Rust。开工前按[工具链](toolchain.md)和[开发指南](p7-developer-guide.md)设置隔离构建目录与临时目录。前次端口、磁盘余量和进程状态不代表本次现场。

## 主要文档与证据索引

[项目导航](../README.md)汇总常用入口。按阶段查[进度](progress.md)、[验收记录](acceptance.md)、[决策记录](decisions.md)和[发布差距审计](p7-release-gap-audit.md)。P1 结论见[验收记录](acceptance.md#p1-框架与视觉产品负责人已签收)和[独立复核](review-p1.md)。历次 P7 复测使用各自的快照和哈希，当前源码的变化见进度末尾。

---

## 6. 必须持续披露的已知范围限制（不得写成“已通过”）

- **环境**：P0–P7 动态验证主要为 Windows/MSVC debug 或 Release 优化隔离 fixture；最终生产 Release 未动态启动，真实客户端、Release 生产性能、非 Windows 未验证。
- **性能**：Q1 本机隔离复验未达标。原频率三组配对首开最高 421.74 MiB，重建最高 418.14 MiB。独立密集诊断捕获无 CDP 延迟轮，整树在 8054–8306 ms 从 427.51 降至 389.76 MiB，首次 GPU 共享用量下降已晚约 0.75 s。另两组密集重建最高 427.77 MiB。保持 420 MiB 完整进程树门槛，此前 Q1 未改程序。后续可选玻璃已根据独立诊断简化大面板绘制，未改变 Q1 判据。 真实托盘唤起 ≤1 s 与正式生产 Release 动态验证仍受阻。
- **F37**：Windows 更新源、验签、退出后安装及失败恢复已有代码和隔离证据。正式源和公钥未配置，未验证生产密钥运维、真实更新、完整启动健康和断电恢复。见[P7 本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)。
- **F38**：仅安全文档白名单子集（Skill `SKILL.md`、Plugin 仅 name 的 `plugin.json`、可选 README/LICENSE），不含脚本/子目录/MCP 模板/复杂插件/凭据/原始配置/敏感备份/链接；启发式秘密过滤无法识别任意手写无标签秘密；明文包摘要仅检测损坏、不认证来源；已测提交前进程中断、目录抢占、发布后外部改写及隔离跨数据根恢复；真实用户数据、系统文件对话框、生产迁移、断电和任意恶意并发未验证。单个不安全或超大托管文档可能阻断完整导出，可显式选择只导出设置、偏好与计数。备份只保护设置和既有偏好，无法自动清理中断留下的目录。
- **F53**：最终三件产物大小/哈希/隔离载荷一致，但未启动生产 Release，未动态验证真实 `%LOCALAPPDATA%\AgentDeck-v2` 数据目录与真实安装/卸载；安装器无提权、无注册表/快捷方式/启动项/卸载项；依赖预装 WebView2；本地未签名。
- **F49/P6 原生 E2E**：真实托盘左键/可视菜单/浮窗页面/焦点/`close`/m10 失焦销毁未到达（`Shell_NotifyIconGetRect` 返回 `E_FAIL`/`0x80004005`）。
- **自启动**：未写真实 `HKCU\...\Run`、未执行登录重启 `--silent`；仅 mock/隔离适配器。
- **CI**：`.dsh` 路径段判断修复后，当前本机严格 Clippy 已通过。离线 `npm ci`、生成绑定、前端构建和 Windows Release 打包均有证据。真实 GitHub Actions 未运行。
- **P6-4B-01**：`globalSearch` 不返回 `Distribution`，Ctrl+K 不直接显示分发；经所属 `LibraryItem` 检索并进入托管库显示健康结果（R24）。
- **P6-2c 残余**：m9 三命令无事件（仅当前视图主动刷新）；mixed library+resources 批次跳过库复核；`review_library` 不重写库项版本/身份；`setTrayLanguage` 不持久化且 F2 修复后无自动重试；全局搜索大索引性能仅测 1200 Skill；m5 进程内时间戳重启 null；m8 总览已按两端本地午夜计算，前端跨夏令时用例通过，真实 Windows 夏令时切换未验；m11 部分 root watch 失败重试策略未改。
- **P3/P4/P5 沿用限制**：Claude/Harness 无权威开关返回 `UnsupportedOperation`；敏感配置不自动回填原文；真实 Shell 回收未执行；GitHub 公开仓库 HTTPS 路径已实现并经模拟，隔离运行拒绝真实网络，实网下载未验证；外部插件 CLI 未调用，F45 部分原生路径已实现并经模拟，真实市场、CLI 与客户端加载未验证；仅用户级目录型 Skill 可分发/转换/回收；用量使用合成 JSONL、多帧 Zstandard 和 OpenCode 只读数据库，Harness SQLite 未覆盖。Codex 本地额度窗口已按显式日志字段接入，实际日志仍待验证；Codex 可用已配置 CLI 发起授权查询，Claude Code 可选本地状态栏接收，真实账户与客户端仍未验证。Harness 尚无可靠订阅窗口。
- **F1–F53 矩阵部分/受阻项**：F6、F29、F37、F40、F41、F43、F45、F50、F53 为“部分”；F49 为“受阻”；其余“通过/通过（附限制）”，详见 `p7-f1-f53-matrix.md`。
