# AgentDeck 重构 · 项目进度（progress.md）

> **P7 待签收。** [本机复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)已完成，Q1 未达标。[产品签收材料](acceptance.md#p7-23-产品签收材料)列出 D44、D49 待决项。下文按时间保留历史状态，接续任务请按[重构导航](README.md)选择专项交接。

维护：Lead（集成负责人）。最后更新：2026-12-31。

依据：`docs/refactor/design.md`（正式定稿，产品负责人已批准，基准提交 `fd4679c`）。
状态取值：未开始 / 进行中 / 待独立审查 / 待修复 / 待产品负责人验收 / 已完成 / 受阻。

## EXN 扩展中心与资讯

**2026-12-31 · 资讯 1.1.0**。V2EX 的 WinHTTP 直连超时已修复，新增微博和百度实时榜。隔离原生验证五源可读，知乎和哔哩哔哩仅可跳转官网。[逐源结果](exn-source-evidence.md) · [验收记录](acceptance.md#exn-扩展中心与资讯)。未完成独审与发布签收。

**2026-12-31 本地试用增量**。Windows 打包入口已接入资讯中心，默认未启用。IT之家和 GitHub 实测有数据，V2EX 本次失败，其他四源仍显示限制。[原生验证与未验范围](acceptance.md#exn-扩展中心与资讯)。独审、正式签收及对外发布仍待办。下方为历史检查点。

2026-12-31 本机隔离增量。资讯包 Windows 换行校验已修复。EXN-01 原生内层页面三项调用未返回明确结果，生产面板与联网仍未放行。扫描错误详情、恢复状态与扩展目录调整见[复验证据](acceptance.md#扫描恢复与扩展目录复验)。IPC 变更待独审。

**2026-12-31 · 离线阶段已合入 main（`2190e715`）。** [PR #11](https://github.com/James-FS/AgentDeck/pull/11) 合并了扩展中心和离线资讯包；[Issue #9](https://github.com/James-FS/AgentDeck/issues/9) 仍开放。普通 Windows CI 通过，原生隔离和独审尚未放行，未接入生产资讯联网、存储或原文打开，未签收或发布。复验入口见[专项交接](handoff-extension-center-news.md)和[验收证据](acceptance.md#exn-扩展中心与资讯)。

**合并前快照** · #9 独立分支进行中。已准备离线原生判定载体、扩展中心目录/旧设置入口与 Ctrl+K、V2EX 数据样板和七源[逐源实证](exn-source-evidence.md)。真实资讯包未注册、未联网；生产接线仍待 EXN-01/03 门禁。

2026-12-30 · P7 增量。[实施方案](extension-center-news-plan.md)与[交接](handoff-extension-center-news.md)已编写，工程未开始。Lead 按方案 §6 派工。EXN-01 面板权限原型与 EXN-03 七源核验可先行，随后接入 EXN-02 中心、EXN-03 联网样板、EXN-04/05 资讯及 EXN-06 独审复测。原生 Plugins、栗子和发布暂停状态保持。后续推送和第三方市场不计入本轮交付。

## P7 · 首个本地扩展「栗子」 · 2026-12-30

F30、F32、F49、F50、F52，关联 D15–D17、D35、D37、D39、D49。已完成实现及独立复测，待产品负责人试用。主体提供通用浮窗和授权，栗子负责角色、动作与提示。入口为「设置 → 本地扩展」或 Ctrl+K。沿用本机采集，无索引变更。

Lead 负责命令、视图、加载及集成。美术负责插件图集，数据侧负责只读活动汇总，独立审查负责跨会话行为、权限与交互复测。输入为本地包和合成记录，输出为插件、预览页和 Windows 本机试用构建。[使用和开发](../../extensions/chestnut/README.md) · [验收记录](acceptance.md#首个本地扩展栗子--2026-12-30)

## P7 · 统一快捷面板 · 2026-12-30

F30、F32、F49 的托盘与监控入口共用一个面板。置顶、迷你模式和偏好设置已实现，保留原有托盘右键菜单。[操作说明](p7-user-guide.md#实时监控与桌面悬浮窗)

## P7 · 首批实时监控 · 2026-12-29

F30、F34 已实现本地滚动趋势、近期会话与原生悬浮窗，使用现有后台采集和 v12 索引。已完成隔离测试及 Windows 预览构建。[使用方法](p7-user-guide.md#实时监控与桌面悬浮窗) · [验收](acceptance.md#首批实时监控--2026-12-29)

## P7 · Codex 任务计时 · 2026-12-29

F30、F34 已完成日志适配、v11 至 v12 升级、历史补录、性能明细和会话视图。新版已在本机启动，等待用户试用反馈。[验收证据](acceptance.md#codex-任务计时--2026-12-29) · [用户指南](p7-user-guide.md#读懂统计与采集范围)

## 0. 环境事实（P0 前置调查，2026-12-18）

| 项目 | 观测结果 |
|---|---|
| 工作目录 | `D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e0` |
| 另一工作树 | `.cindy-worktrees\curious-lamarr`（同名分支，同 HEAD，无未提交改动） |
| 未跟踪文件 | `.claude/skills/**`（4 个 SKILL.md 副本，用户资产，保留不清理） |
| 旧实现 | 应用 `apps/{web,server,cli,desktop}` + 包 `packages/{contracts,core,adapters,storage,change-engine}`，TypeScript，无 Rust 代码 |
| Node / pnpm | Node v24.22.3（`.nvmrc` 为 24.7.0）、pnpm 11.22.0；npm registry 为 npmmirror |
| 根 `node_modules` | 仅主仓 `D:\Code\AgentDeck\node_modules` 存在；两个 worktree 均未安装 |
| Rust | 初始**不存在**；2026-12-18 经 rsproxy 镜像安装 rustup 1.29.4 + stable 1.100.1（msvc 与 gnu 工具链） |
| MSVC C++ 工具集 | 初始**不存在**（`vswhere -all` 返回 `[]`，无 `cl.exe`/`link.exe`/`MSBuild` C++） |
| Windows SDK | 存在 `10.0.26100.0`（Include + Lib） |
| WebView2 Runtime | 存在，版本 159.0.4402.55 |
| 硬件 / 系统 | AMD Ryzen 7 8845H，31.3 GB RAM，Windows 11 家庭版中文版（10.0.26300）；非管理员令牌（Administrators 组为 deny-only） |
| 网络 | 2026-12-18 首次观测：crates.io / static.rust-lang.org / aka.ms / github.com 直连 TLS 握手失败；rsproxy.cn、npmmirror、mirrors.tuna.tsinghua.edu.cn、download.visualstudio.microsoft.com 可用。**2026-12-19 复核复查：上述地址已直连可达（200），当初失败可能是瞬时网络/代理状态** —— 见 acceptance.md「网络可达性复查」。已选方案不依赖网络假设（官方组件已落地到用户目录） |
| 当前 Rust 构建状态 | **已打通（2026-12-19）**：Microsoft 官方 MSVC 14.44.35207 组件（编译器/CRT/头）+ 本机 SDK + rust-lld + 静态 CRT，装在 `%USERPROFILE%\.msvc-toolchain`，无需管理员权限。`cargo build`/`cargo test`/`fmt`/`clippy`/`--export` 全部通过，详见 `toolchain.md` |
| Git | 2.51.0；`LongPathsEnabled=1`；仓库无 `.github/` CI |
| 既有测试 | 旧工程 43 个 vitest 文件 + playwright 用例（作为现状参考，不作新工程验收） |

环境类故障与处置：工作区 ACL 缺少当前用户 WRITE_OWNER 导致沙箱授权失败，已用官方诊断脚本修复并验证；恢复命令与备份见 `D:\Code\AgentDeck\.acl-recovery`。

## 1. 阶段总览

| 阶段 | 状态 | 验收人 | 备注 |
|---|---|---|---|
| P0 技术验证 | **✅ 已完成（产品负责人 2026-12-19 签收）** | 产品负责人 | 全部通过条件满足；Q1–Q4 已裁定；证据见 acceptance.md |
| P1 框架与视觉 | **✅ 已完成（产品负责人 2026-12-19 签收）** | 产品负责人 | P1-0..P1-4 开发及独立复核均已完成；限制见 acceptance.md |
| P2 发现与识别 | **✅ 已完成（Lead 2026-12-24 验收通过，附范围限制）** | Lead | 全部 P2 切片（含插件提供 Skills 比较 UI）均经独立复核通过；限制见 `acceptance.md` |
| P3 安全修改 | **✅ 已完成（Lead 2026-12-24 验收通过，附范围限制）** | Lead | P3-1..P3-3b 全部独立审查通过；`p3-native.mjs` 全栈零命中（验收后按 R22 完成 P4/P5） |
| P4 托管分发 | **✅ 已完成（产品负责人 2026-12-25 签收，附范围限制）** | 产品负责人 | P4-1..P4-3b 全部独立审查通过；首个完整核心功能里程碑；限制见 `acceptance.md` 与 R23 |
| P5 用量分析 | **✅ 已完成（Lead 2026-12-24 验收通过，附范围限制）** | Lead | P5-0..P5-4 全部独立审查通过；`p5-native.mjs` 全栈零命中；P4 已签收，可启动 P6 |
| P6 桌面整合 | **✅ 已完成（Lead 2026-12-26 验收通过，附范围限制）** | Lead | P6-1..P6-4 全部落地并经独立审查/增量复核；原生 E2E 14 项通过、1 项合同覆盖说明、1 项环境受阻；限制见 `acceptance.md` |
| P7 最终验收 | **P7-23 材料就绪，D44/D49 待决定** | 产品负责人 | 当前隔离证据见 [签收材料](acceptance.md#p7-23-产品签收材料)。本机严格 Clippy 已补验通过。真实 CI、Q1 早期瞬态和生产验证仍开放 |

### P6 任务拆解（已完成，2026-12-26）

| 任务 | F/D | 负责人 | 状态 | 依赖 | 产物与通过标准 |
|---|---|---|---|---|---|
| P6-0 P6 验收清单、占位数据与离线依赖只读排查 | F32/F49/F50/F52、D1/D35/D39 | `reviewer` | **已完成（随 P6-2 合并交付）** | P4/P5 | `docs/refactor/review-p6-checklist.md`（不改代码） |
| P6-1 桌面核心、托盘/浮窗、自启动、真实监听、全局搜索与生命周期契约 | F32/F49/F50/F52、D1/D35/D37 | `architecture` | **已完成并经 P6-2/P6-2c 复核** | P4/P5 | 101/101 Rust 测试；`fmt`/`clippy -D warnings`/`--export`/`build` 全 0；证据 `work/p6-1-arch-20261225/` |
| P6-2 P6-1 独立审查 | D39/D41 | `reviewer` | **已完成 PASS WITH NOTES（无 Blocker；4 Major 非阻断）** | P6-1 | `docs/refactor/review-p6-2-core.md`、`docs/refactor/review-p6-checklist.md` |
| P6-2b 闭合 P6-2 M1–M4 及高性价比 Minor | D39/D41 | `architecture` | **已完成** | P6-2 | 103/103 Rust 测试，`fmt`/`clippy -D warnings`/`--export`/`build` 全 0；`bindings.ts` SHA-256 `CCC96255…C12D`；证据 `work/p6-2b-arch-20261226/` |
| P6-2c P6-2b 增量复核 | D39/D41 | `reviewer` | **已完成 PASS WITH NOTES（M1–M4 与 m1/2/3/4/6/7 闭合，m9 部分闭合，可放行 P6-3）** | P6-2b | `docs/refactor/review-p6-2c-recheck.md` |
| P6-3 总览、Agent 管理、设置、托盘浮窗、`Ctrl+K` 与草稿保护前端集成 | F32/F49/F50/F52、§3.1 | `developer` | **已完成并经 P6-4 独立审查（PASS WITH NOTES；修复后增量复核 PASS）** | P6-2 通过 | 26 个 `src/` 文件改动；零正式流程占位、同源同口径、设置项、六事件、草稿保护与 `Ctrl+K`、m9 主动刷新；Vitest 98/98、`vue-tsc` 0、Vite build 0、Playwright p1 29/29；证据 `work/p6-3-dev-20261226/`、`work/p6-4-fix-20261226/` |
| P6-4 P6-3 独立审查与隔离原生 WebView2 E2E | D39/D40/D41 | `reviewer` + `developer` | **已完成（审查 PASS WITH NOTES + 增量复核 PASS；原生 E2E 14 通过/1 合同覆盖说明/1 环境受阻）** | P6-3 | `docs/refactor/review-p6-3-ui.md`、`work/p6-4-review-20261226/`、`work/p6-4-recheck-20261226/`、`work/p6-4-native-20261226/results.txt` |
| P6-5 P6 Lead 验收 | D44 | Lead | **已完成（Lead 2026-12-26 验收通过，附范围限制）** | P6-4 | 更新 `progress.md`/`acceptance.md`/`decisions.md`/`handoff-current.md`；可进入 P7 |

### P7 任务拆解（Lead 汇总完成，待产品负责人确认；2026-12-26）

| 任务 | F/D | 负责人 | 状态 | 依赖 | 产物与通过标准 |
|---|---|---|---|---|---|
| P7-1 F37/F38 后端核心与契约（含 P7-1b 托管内容扩展与 m1/m2 修复） | F37/F38、§6、§10 | `架构` | **已完成并经独立审查/增量复核 PASS WITH NOTES** | P6 验收 | Rust 116/116；新命令/错误枚举；`bindings.ts` SHA-256 `8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F`；证据 `work/p7-1b-arch-20261226/`、`docs/refactor/review-p7-1-core.md` |
| P7-2 F53 本地 Windows 安装版/便携包与 Release 验证 | F53、§7、D33 | `developer` | **已完成（最终重打包 P7-2c；审查 PASS WITH NOTES）** | P6 验收 | `src-tauri/packaging.ps1`、`packaging/setup.cpp`、`packaging/README.md`；最终产物 `work/p7-2c-pack-20261226/build-20261226-194513-4690/`（GUI 子系统）；`docs/refactor/review-p7-2-packaging.md` |
| P7-3 F37/F38 设置页 UI 集成与中英文文案 | F37/F38、§3.1 | `developer` | **已完成并经独立审查 PASS WITH NOTES + 复核 PASS** | P7-1b 契约 | `Settings.vue`/`AppUpdate.vue`/`DataPackages.vue`/`PackageContents.vue`/翻译/测试；Vitest 104/104、Playwright p1 29/29；`docs/refactor/review-p7-3-ui.md`、`work/p7-3-ui-20261226/` |
| P7-4/P7-5/P7-6 P7 核心/UI/打包独立审查与修复复核 | D39/D41 | `reviewer` | **已完成（P7-1b/P7-3/P7-6/P7-10 均 PASS WITH NOTES/PASS）** | P7-1..P7-3 | `review-p7-1-core.md`、`review-p7-3-ui.md`、`review-p7-6` 追加、`review-p7-10-recheck.md` |
| P7-7/P7-10 性能复测与边界修复（Q1/GUI 子系统/Skills 数据就绪） | D34、§7 | `developer` + `架构` 复查 | **已完成（两处修复已验证；Q1 早期瞬态待产品负责人裁定）** | P7-1..P7-3 | `work/p7-10-perf-20261226/results.txt`、`docs/refactor/review-p7-performance-architecture.md`、`review-p7-10-recheck.md`；GUI subsystem=2 无 conhost；稳定窗口 max 409.62 MiB；早期 +4s 瞬态 426.21 MiB 披露；数据可用页面切换 max 59.1ms |
| P7-8 F1–F53 矩阵与用户/开发文档 | §8.2 P7 | `架构` | **已完成** | P7-1..P7-7 | `docs/refactor/p7-f1-f53-matrix.md`（通过 10/通过附限制 33/部分 9/受阻 1）、`p7-user-guide.md`、`p7-developer-guide.md` |
| P7-9 架构与性能独立复查（Astra） | §8.2 P7 | `架构` | **已完成（只读复查，无新安全 Blocker/Major）** | P7-7 | `docs/refactor/review-p7-performance-architecture.md`、`work/p7-9-arch-review-20261226/` |
| P7-11 Lead 汇总与产品负责人验收准备 | D44 | Lead | **已完成汇总，待产品负责人确认** | 全部 P7 | 更新 `progress.md`/`acceptance.md`/`handoff-current.md`；旧代码清理待产品负责人确认后另行执行 |

### P3 任务拆解（进行中）

| 任务 | F/D | 负责人 | 状态 | 依赖 | 产物与通过标准 |
|---|---|---|---|---|---|
| P3-1 备份、安全写入、格式保留、SQLite v5 历史恢复核心 + Codex 启停/文本保存样板 | F4/F8/F23–F26、D6/D11/D13/D26/D37 | Astra | **已完成（R2 独立复审通过）** | P2 | `review-p3-1-core-r2.md` 通过；绑定 SHA-256 `EBD7C508…FF8`；D 盘余 ~0.87 GiB，待清理确认后再推进 P3-2/P3-3 |
| P3-1 独立审查 | D39/D41 | Luna | **已完成（R2 通过）** | P3-1 | `review-p3-1-core.md`、`review-p3-1-core-recheck.md`、`review-p3-1-core-r2.md` |
| P3-2 MCP 静态检查与表单/原始配置保存（F48）+ 敏感配置不透明并发令牌 + 其余客户端写能力边界 | F4/F48、D30/D31 | Astra | **已完成（独立安全审查通过）** | P3-1 独审 | `review-p3-2-mcp.md` 通过（`fmt`、72/72 Rust、`clippy -D warnings`、HMAC CNG 密钥/ACL/RFC 4231、三哨兵零命中） |
| P3-3a 操作历史/备份/恢复冲突 + Codex Skill 启停与文本编辑 UI + 单测 | F4/F8/F23–F26 | Sol | **已完成（独立审查通过）** | P3-1 独审 | `review-p3-3a-ui.md` 通过（Vitest 3/21、`vue-tsc`、隔离 build 均 exit 0） |
| P3-3b MCP 编辑/静态检查 UI + 敏感配置令牌恢复 + P3 原生 WebView2 E2E | F4/F8/F23–F26/F48 | Sol + Astra（R1） | **已完成（最终独立审查通过）** | P3-2 独审 + P3-3a 独审 | `review-p3-3b-final.md` 通过（`fmt`、74/74 Rust、`clippy -D warnings`、build、Vitest 5/45、`vue-tsc`、Vite build、`p3-native.mjs` 均 exit 0，零命中） |
### P4 / P5 任务拆解（进行中，R22）

| 任务 | F/D | 负责人 | 状态 | 依赖 | 产物与通过标准 |
|---|---|---|---|---|---|
| P4-1 托管库、本地导入/新建、目录链接分发/解除、原生转托管、回收站安全边界与健康检查核心 + SQLite v6 | F2/F6（本地与新建）/F7/F42/F43/F44、D5/D7/D12/D22/D24 | Astra | **已完成（R1 独立安全审查通过）** | P3 | `review-p4-1-library-recheck.md` 通过（`fmt`、86/86 Rust、`clippy -D warnings`、绑定 `7D7FCF15…4EEB`；真实 `IFileOperation` 未端到端运行） |
| P4-2 批量逐项结果、GitHub 导入/更新核心、MCP 托管模板分发与插件市场能力边界 | F6（GitHub）/F27/F40/F45/F47、D29–D31 | Astra | **已完成（独立安全审查通过）** | P4-1 独审 | `review-p4-2-core.md` 通过（`fmt`、90/90 Rust、`clippy -D warnings`、绑定 `E58B685C…CCD5`、6 哨兵零命中） |
| P4-3a 托管库/分发/转托管/回收站/健康修复/拖拽 UI + 单测 | F2/F6（本地/新建）/F7/F41–F44 | Sol | **主体通过（因并行 P4-2 缺 `UnsupportedNetworkTransport` 键，并入 P4-3b 修复）** | P4-1 独审 | `review-p4-3a-ui.md`：Vitest 3/27 全过；TS7053 并入 P4-3b 一次收口 |
| P4-3b P4-2 UI 集成 + 补齐缺键 + 完整 P4 隐藏原生 WebView2 E2E | F2/F6/F7/F27/F40–F45/F47 | Sol | **已完成（独立审查通过）** | P4-2 独审 | `review-p4-3b-ui.md` 通过（Vitest 32/32、`vue-tsc`、Vite build、`node --check`、单次 `p4-native.mjs` 均 exit 0，零命中） |
| P4-4 P4 独立审查与产品负责人签收 | D39/D44 | Luna + 产品负责人 | **已完成（产品负责人 2026-12-25 签收，R23）** | P4-3b | 全部 P4 技术项与独立审查通过并签收；限制见 `acceptance.md` |
| P5-0 三客户端用量、会话与额度数据源只读调研 | F5/F17/F19/F28–F31/F34–F36、D2/D14–D18/D23/D36 | Luna | **已完成** | P3 | `docs/refactor/p5-usage-research.md`；已明确三客户端 Token 子集口径、累计/去重规则、性能计时与额度授权边界 |
| P5-1 增量采集游标、去重、轮换/截断/重置、清理排除边界与额度授权核心 + SQLite v7 | F5/F17/F19/F29–F31/F35/F36 | Astra | **已完成（独立审查通过）** | P5-0 + P4-2 独审 | `review-p5-1-usage.md` 通过（`fmt`、94/94 Rust、`clippy -D warnings`、绑定 `5E1C73AD…CF73`、6 哨兵零命中） |
| P5-2 三客户端只读用量解析器与脱敏固定总量样本 + `refresh_usage` | F5/F14/F17/F19/F28/F30/F31/F34 | Astra | **已完成（独立审查通过）** | P5-1 独审 | `review-p5-2-parsers.md` 通过（`fmt`、96/96 Rust、`clippy -D warnings`、绑定 `EADF7A67…F50E`、三哨兵零命中） |
| P5-3 用量分析五视图、热力图、会话下钻、额度与清理 UI + 原生 E2E | F28–F30/F33/F34/F36 | Sol | **已完成（独立审查通过）** | P5-2 独审 | `review-p5-3-ui.md` 通过（Vitest 11/11、`vue-tsc`、Vite build、`node --check`、单次 `p5-native.mjs` 均 exit 0，零命中） |
| P5-4 P5 独立审查与 Lead 验收 | D39/D44 | Luna + Lead | **已完成（Lead 验收通过）** | P5-3 | 满足 `design.md` §8.2 P5 通过条件；限制见 `acceptance.md`；**P4 已于 2026-12-25 签收，可启动 P6** |

## 2. P0 通过条件（design.md §8.2）

- Rust 与 Vue 通信及生成绑定可构建；
- SQLite 升级、链接创建与安全解除、文件监听、增量读取、窗口销毁重建均有 Windows 实测证据；
- 正式性能门槛确定（§7 初步目标 → 实测后由产品负责人确认）。

对应 §10 待验证行：类型生成版本、WebView 释放及正式性能阈值；Windows 目录链接权限及客户端是否识别。

## 3. P0 任务拆解

（详见下方任务卡，随派工更新状态。）

| 任务 | 阶段 | F/D | 负责人 | 状态 | 依赖 | 产物 |
|---|---|---|---|---|---|---|
| P0-1 环境与工具链就绪 | P0 | D19 | 开发 | **已完成** | — | `docs/refactor/toolchain.md`（19 KB，含两套环境、命令矩阵、弯路） |
| P0-2 隔离工程骨架 | P0 | D19/D37/D38 | 架构 | 已交付，待独立复核（第二步） | P0-1 | `src/`、`src-tauri/`、`P0.md`（15 KB） |
| P0-3 Tauri 通信与生成绑定 | P0 | D37 | 架构 | 已交付，待独立复核 | P0-2 | tauri-specta 2.0.0-rc.30 + specta 2.0.0-rc.29；`src/generated/bindings.ts` |
| P0-4 SQLite 结构与升级验证 | P0 | D26 | 架构 | 已交付，待独立复核 | P0-2 | `storage::tests::migration`（v2 建库 / v1 升级 / 幂等 / 回滚） |
| P0-5 目录链接创建与安全解除 | P0 | D5 | 架构 | 已交付，待独立复核 | P0-2 | `junction_lifecycle` + `denied_creation`（权限受限） |
| P0-6 文件监听与增量读取 | P0 | D2/D18 | 架构 | 已交付，待独立复核 | P0-2 | `directory_event`（notify 只读）+ `usage::tests::incremental` |
| P0-7 窗口销毁重建与 WebView 释放 | P0 | D35 | 架构 | 已交付，待独立复核 | P0-3 | `measure.ps1` MSVC 三轮（WebView2 6→0→6，常驻 27.8 MiB） |
| P0-8 性能基线测量 | P0 | D34 | 架构 + Lead | **已完成：数据已齐 + Q1–Q3 门槛全部裁定达标** | P0-2 | `acceptance.md`「性能基线」+「正式性能门槛」表（Q1 工作集 ≤420 MB、Q2 冷启动 ≤4 s、Q3 CPU 整机 ≤0.5%） | |
| P0-9 基础 CI | P0 | D42 | 开发 → Lead 代补 ci.md | **workflow + ci.md 均已落盘**；无真实 GitHub 运行记录 | P0-2 | `.github/workflows/p0-checks.yml`、`docs/refactor/ci.md` |
| P0-10 P0 独立复核 | P0 | D39 | 审查 | **两步都已完成：技术项全部通过** | P0-2..P0-9 | `docs/refactor/review-p0.md` + `review-p0-measured.md`（21.9 KB） |
| P0-10-pre 复核基线准备 | P0 | D39/D41 | 审查 | 已完成 | — | `docs/refactor/review-p0-checklist.md`（28557 B） |
| P0-11 复核意见修正 | P0 | §4 / D5 / D26 | 架构 | **已完成**（Lead 复跑确认） | P0-10 | `src-tauri/P0.md` §「P0-11 复核修正」 |
| P0-12 工具链版本固定进仓库 | P0 | §7 / D42 | 架构 | **已完成**（Lead 复跑确认） | P0-11 | `src-tauri/rust-toolchain.toml`（channel=1.100.1、components rustfmt+clippy、targets msvc） |

### 复核（P0-10 第一步）结论摘要

`docs/refactor/review-p0.md`（26.5 KB，135 行）：静态层面基本可信；**代码里确有与 P0 每项对应的实现与断言，未发现「假通过」**（逐条证据位置、`assert` 强度都在报告第 2、5 节）。**不签 P0 通过**，认定 2 个阻断级缺口：

1. **CI（D42）未交付**（`.github/workflows/` 与 `ci.md` 不存在）→ 已派开发（P0-9），尚未落盘。
2. **「正式性能门槛确定」未决**（开窗 ~400 MiB vs §7 初步预算 180 MB）→ 属产品负责人决定，见 decisions.md Q1–Q3。

另有文档口径缺口（E-1..E-5、E-8 → 派架构 P0-11 + 开发更 toolchain.md；E-6/E-7 是 Lead 的文件，已自行修正）与 4 个探针级代码缺陷（D-1 吞错、D-2 notify 线程 expect、D-3 错误语义、D-5 残余物风险——不阻断 P0，正式实现须改）。
复核另指出两条要记住的：`rusqlite` 目前在 `[dev-dependencies]`（正式实现要挪进 `[dependencies]`）；仓库**无 `rust-toolchain.toml`**（版本只写在文档里，没进仓库）。

### 复核（P0-10 第二步 · 实测）结论摘要

`docs/refactor/review-p0-measured.md`（21.9 KB）：**技术项全部实测通过** —— 复核在**自己的一次独立执行**里复现了每条：

- `cargo fmt --check` exit 0、`cargo clippy --locked --all-targets -- -D warnings` exit 0、`cargo test --locked` **5/5**、`check.ps1` **exit 0**（七步）、`cargo build --release --features custom-protocol` exit 0（11,172,864 B）
- **D37 打假**：改 `bindings.ts` → `check.ps1` **exit 1** 抓到；改 Rust 字段 `name`→`label` → `--export` 差异**恰 2 行**、精确落在该字段（随后已还原，整树哈希回基线）
- **C3**：5 个用例 `--exact` 全过；稳定性 `directory_event` 30/30、`denied_creation` 5/5；**自写 PowerShell 磁盘终态探针**（Admin=False、`mklink /J` 成功且 Target 正确、解除后源哨兵仍在且源目录仅 1 项、`/D` exit 1、换普通目录后删不删源）
- **C5**：**自建探针**（8 唯一 ID / 14 行，含非单调 7,3,90,12,4,5,8,30 与重复、5 次追加含半条）→ 增量 == 完整扫描（集合一致、无重无漏、顺序一致），`seen.len()=8`
- **C6**：`measure.ps1` 3 轮 **6→0→6 + 同 PID**（工作集 351–357 / 私有提交 161.7–176.8 MiB），另自采**中间态 6→2→0**（约 1.2 s 内）
- **C1 端到端**：`verify-ui.ps1` open/reopened 均 0→2；文件变化→界面更新 **156 / 24 / 22 ms**（与 Lead 173 ms 同量级）
- 逐条核对 P0-11 的 D-1..D-5、E-1..E-8：**均已改到位**（自己实测了 D-1 的窗口标题 `AgentDeck P0 — 目录监听失败：文件系统通知异常`）
- workflow 两个假设：无参 `rustup toolchain install` 确实读 `rust-toolchain.toml`；`checkout@v7.0.1` / `setup-node@v7.2.0` tag 真实存在

**复核的 P0 结论：技术项通过；签收暂缓 —— 只因 2 项非技术未决**：① Q1–Q3 性能门槛（产品负责人）；② CI 无真实 GitHub 运行记录（复核建议记「**部分通过** + 未运行」，并把「推仓库跑一次」列为 P0 之后第一项待办）。

> **后续（2026-12-19 同日）**：产品负责人已裁定 **Q1（工作集含 WebView2 ≤420 MB）、Q2（冷启动 ≤4 秒）、Q3（CPU 整机 ≤0.5%）、Q4（接受本机对等验证 + workflow 已落盘即满足 CI 这一条）** —— **Q1–Q4 全部裁定，四项均达标/通过**（见 `decisions.md` §2.1 与 R10–R13）。
**4 条低危建议 N-1..N-4（不阻断）**：N-1 `ci.md` 的 rustup 步骤与 workflow 不一致（**Lead 已改正**）；N-2 `measure.ps1` 的 `WebViews>0` 断言偏松；N-3 `verify-ui.ps1` 缺失败路径断言；N-4 `measure.ps1` 关窗失败诊断不清（复核证实直接调用 3/3 正常、`Start-Job` 载体偶发）。

---

### 自测状态（Lead 亲自跑过，2026-12-19）

- 统一环境（MSVC 官方组件 + rust-lld + 静态 CRT）下：`cargo build` 通过、`cargo test --locked` **5/5 通过**、`cargo fmt --check` 通过、`cargo clippy --locked --all-targets -D warnings` 通过、`--export` 产出 `src/generated/bindings.ts`（重复生成 SHA256 不变）。
- 架构已在统一环境复跑通过（`P0.md`「MSVC 补测」，PID 52204/51992/47512 三轮）。
- 开发独立复核了同一套环境（独立 `CARGO_TARGET_DIR`，源码未改）：build/test/fmt/clippy/`--export`/release/`check.ps1` 全部 exit 0；release exe 11,114,496 B；`dumpbin` 显示不依赖 VCRUNTIME140.dll（`+crt-static` 生效）。
- **环境变量必要性**（开发实测矩阵，见 toolchain.md §11）：`INCLUDE`、`LIB`、PATH 两段**必需**；`CC=cl.exe` 可省；`-C linker=rust-lld` 可换默认 link.exe；`+crt-static` 可去但会依赖本机 VCRUNTIME140。
- **`TEMP` 必须显式设置**：受控上下文里 `cargo test` 5 个测试全 `PermissionDenied`（默认 `%TEMP%`），脚本里要 `$env:TMP="$PWD\target"; $env:TEMP=$env:TMP`。

> P0-3..P0-7 已并入 P0-2 的一次性架构派工，避免重复加载上下文。

## 4. 文件边界（P0 并行写入约束）

| 路径 | 唯一写入者 | 说明 |
|---|---|---|
| `src/`、`src-tauri/`、新工程根级配置 | 架构 | 开发不写 |
| `docs/refactor/toolchain.md` | 开发（现由 Lead 代管，开发卡在 error 态） | 架构不写 |
| `docs/refactor/ci.md` | 开发 → **Lead 代做** | 架构不写 |
| `docs/refactor/review-p0-checklist.md`、`docs/refactor/review-p0.md` | 审查 | Lead 不写 |
| `src-tauri/**`（含 P0.md、verify-ui.ps1） | 架构 | 开发不写 |
| `docs/refactor/{progress,decisions,acceptance}.md` | Lead | 其他成员只读 |
| `.github/workflows/` | 开发 | 已交付 `p0-checks.yml` |
| `apps/`、`packages/`、`.agents/` | 无（P0 不改） | 旧实现仅作参考 |

## 5. 当前阻塞

| 阻塞 | 影响 | 需要谁 | 状态 |
|---|---|---|---|
| 本机缺 MSVC C++ 工具集，VS 生成工具安装需管理员确认 | 新工程无法完成 Rust 链接与运行 | — | **已解除（2026-12-19）**：改用 Microsoft 官方下载域的官方组件（编译器 + CRT + 本机 SDK）+ rust-lld + 静态 CRT，安装到 `%USERPROFILE%\.msvc-toolchain`，**无需管理员权限**。`src-tauri` 真实工程 `cargo build` 已通过、`--export` 已产出 `src/generated/bindings.ts`。详见 `toolchain.md` |
| **CI（D42）：已裁定满足（本机对等）；真实 GitHub 运行仍未发生** | 不再阻断 P0 | — | **Q4 裁定（2026-12-19）：接受「本机对等验证 + workflow 已落盘」即满足 P0 这一条**；**事实仍保留「真实 Actions 运行 = 未运行」**；P0 之后第一项待办 = 推仓库跑一次 |
| **正式性能门槛** ✅ **Q1–Q3 全部裁定并达标** | 已闭合 | — | **Q1：工作集（含 WebView2）≤420 MB → 达标**（实测 404.38 最大）；**Q2：冷启动至可操作 ≤4 s → 达标**；**Q3：CPU 整机 ≤0.5% → 达标**（0.033%）。见 `decisions.md` §2.1 / R10–R13 |

**除上述两条外无阻塞。** 原先候选的「允许一次 UAC」已不再需要。

## 6. P0 收尾待办（Lead 视图）

| # | 待办 | 负责 | 状态 |
|---|---|---|---|
| 1 | `.github/workflows/p0-checks.yml` 已落盘（无参 rustup + 断言 1.100.1 + Node 24.22.3 + windows-latest + push+PR）；`docs/refactor/ci.md` 已补（**N-1 已按实际 workflow 改正**）；**仍无真实 GitHub 运行记录** | 开发 / Lead | 完成，真实运行待推仓库 |
| 2 | 产品负责人答复（**Q1、Q2、Q3、Q4 全部已答**） | 产品负责人 | **Q1–Q4 全部已裁定**（Q1 工作集 ≤420 MB / Q2 冷启动 ≤4 s / Q3 CPU 整机 ≤0.5% / Q4 CI 本机对等记法） |
| 3 | 第二步实测复核（干净复现构建、D37 打假实验、C3 真令牌重测、C6 复测、C5 独立样本、C1 端到端） | 审查 | **已完成：技术项全部通过**（`review-p0-measured.md`） |
| 4 | 复核意见修正（E-1..E-4/E-8 文档口径；D-1 吞错、D-2 notify expect；D-3/D-5） | 架构 | **已完成（P0-11）**，复核已逐条验过 |
| 5 | `toolchain.md` 网络事实更正（R8） | 开发 → **Lead 代做** | **已完成**（复核已验） |
| 6 | **复核 N-1..N-4 低危建议**（都不阻断 P0）：N-1 ci.md 已改 ✓｜N-2 `measure.ps1` 的 `WebViews>0` 断言偏松（建议收紧为 ≥起始数）｜N-3 `verify-ui.ps1` 缺失败路径断言｜N-4 `measure.ps1` 关窗失败诊断不清（且**复测命令别用 `Start-Job`**，直接 `pwsh -File measure.ps1`） | 架构（P1 前可顺手） | 待安排 |
| 7 | 记入后续阶段的遗留项（不阻断 P0）：`rusqlite` 暂在 `[dev-dependencies]`，正式实现要挪；`storage`/`usage` 目前只有探针无产品代码；`source` 硬编码 `fixture`；事件去重/合并策略待定；`target/` 里 zig 包装器与旧日志可清理；**复核注意到的沙箱差异**：`workspace-write` 沙箱下 `cargo` 无法经管道启动、`denied_creation` 因沙箱 deny ACE 失败——**复测需完全访问** | Lead 记录 | 已记本表 |
| 8 | 汇总 P0 验收材料提交产品负责人 | Lead | 已完成。Q1–Q4 的裁定与技术证据见 [P0 验收记录](acceptance.md#p0-技术验证)。 |

### 中途中止记录（Lead 维护）

| 时间 | 事件 | 处置 |
|---|---|---|
| 2026-12-19 | **开发、审查两名 Worker 同时因上游服务商 503（`no_healthy_account`）异常终止**；他们的会话、工作目录、未提交改动均保留 | Lead 已查看工作区确认无丢失（`.github/workflows/p0-checks.yml` 保住了），并已向两人 `send_to_worker` 派工续做；开发队列里两条重叠指令已 `merge_queued_messages` 合并为一条。**架构未受影响**（已完成 P0-11/P0-12，空闲） |
| 2026-12-19 | Lead 自己做的 D37 打假实验（写坏 `bindings.ts`） | `check.ps1` 内部 `--export` 已自动还原；Lead 复核哈希回到 `D9B31844…`、无残留篡改文本 |






---

# P1 框架与视觉（2026-12-19 由产品负责人批准开始）

## 7. P1 通过条件（design.md §8.2 P1 行 + §3 视觉验收 + §2 F 编号）

> **§8.2 P1 行**：Astra 搭建骨架，Flash 实现组件 ｜ 通过条件：**可运行三栏布局，验证拖动、主题、中英文、窗口缩放、启动与状态恢复，固定样本仅用于交互演示** ｜ 验收人：**产品负责人**

| F | 验收行为 | 阶段 |
|---|---|---|
| F9 | 中性低饱和界面，通过第 3 节视觉验收 | P1 |
| F10 | 资源页常驻导航、列表、详情三栏，切换资源不跳页 | P1 |
| F11 | 拖动调整列表与详情宽度，窗口缩放后仍可操作 | P1 |
| F12 | 首次进入总览，再次打开恢复上次页面 | P1 |
| F13 | 浅色、深色及跟随系统均可切换 | P1 |
| F51 | 简体中文、英文，默认跟随系统，可手动切换 | P1 |

**§3 视觉约束（硬）**：参考 Linear 的克制与 VS Code 的信息密度；中性色、低饱和强调色、字体层级、留白、细分隔线。统一线性图标，常用操作直接可见。
**禁止**：卡片堆叠、大面积渐变、饱和背景、装饰光效、无必要动效、Emoji 功能图标、过度圆角阴影、宣传文案、重复统计区。
**演示要求**：P1 要在**两种语言、明暗主题、不同窗口宽度**下演示真实操作。**固定样本仅用于交互演示**（不得当集成证据）。

## 8. P1 任务拆解

| 任务 | F/D | 负责人 | 状态 | 依赖 | 产物 |
|---|---|---|---|---|---|
| P1-1 三栏骨架 + 主题 + i18n 基础设施 | F9/F10/F11/F13/F51 | 架构 | **已完成**（Lead 已核对代码） | P0 | `src/app/{main,App,router,preferences,translations}`、`src/shared/{SplitView,style.css}`、`src/features/**`（6 页 + demo.ts） |
| P1-2 组件与状态恢复 + 回归测试 | F10/F11/F12/F51 | 开发 | **已完成（开发验证与独立复核通过）** | P1-1 | 开发：Vitest 26/26、Playwright 27/27、build 与 `check.ps1` exit 0；审查独立复跑 Vitest 26/26、Playwright 27/27；主题 radio 目标 E2E 开发/审查各 2/2。审查未运行 `npm ci`、build 或 `check.ps1` |
| P1-3 固定演示样本（仅交互演示） | F9 | 开发 | **已完成（样本与标注通过复核）** | P1-1 | Skills/Plugins/MCP 合成样本及页头演示标记；不构成真实发现/解析证据 |
| P1-4 独立复核 + 视觉验收证据 | D39 | 审查 | **已完成（独立复核通过）** | P1-1..P1-3 | `review-p1.md`；V1.1–V1.17/B1–B10、F9–F13/F51、20 格 × 5 页矩阵与返修复测均有证据 |
| P1-0 复核基线（§3 视觉验收 → 可打勾清单） | D39/D41 | 审查 | **已完成**（35.8 KB，已落盘） | — | `docs/refactor/review-p1-checklist.md` |

### P1 阶段结论与未验证限制

- **已完成**：P1-0 至 P1-4。开发验证的 Vitest 26/26、Playwright 27/27、前端 build 与 `src-tauri/check.ps1` 均通过；审查独立复跑 Vitest 26/26 与 Playwright 27/27，并验证矩阵、布局/资源交互及真实 WebView 路由/筛选/选择/宽度恢复。D35 生命周期另由架构使用两个隔离 profile 补验：普通启动关窗释放 WebView 并退出；`--cycle` 首关释放、同 PID 重建 WebView、再次关窗退出。审查未运行 `npm ci`、build 或 `check.ps1`。Settings 主题 radio 的 ArrowRight/Space 行为另经开发及审查目标 E2E 各 2/2 通过。详细证据见 `docs/refactor/acceptance.md`、`docs/refactor/review-p1.md`。
- **未单独验证（非阻塞）**：真实 Tauri WebView 的暗主题偏好与语言偏好跨进程恢复；完整键盘焦点遍历。固定演示样本只用于交互验收，不证明真实发现、解析或用量功能。
- **阶段状态**：产品负责人已于 2026-12-19 明确签收；P2 已按样板先行启动。GitHub Actions 尚无真实运行记录，推送待授权，按既有决定不阻塞 P1。

## 9. P1 文件边界

| 路径 | 唯一写入者 |
|---|---|
| `src/app/**`、`src/shared/**`、`src/features/**` 骨架与主题/i18n 机制 | 架构 |
| `src/` 组件实现与状态恢复 | 开发 |
| `docs/refactor/review-p1.md`、`docs/refactor/review-p1-checklist.md` | 审查 |
| `docs/refactor/{progress,decisions,acceptance}.md` | Lead |
| `docs/refactor/design.md` | 不改（未经批准） |




## 10. P1 进展记录（Lead 维护）

| 日期 | 事件 |
|---|---|
| 2026-12-19 | **P0 已由产品负责人签收**；同条消息批准 **P1 框架与视觉开始** |
| 2026-12-19 | P1-0（审查，复核基线）**完成**：`docs/refactor/review-p1-checklist.md`（35.8 KB）——§3 视觉约束的**可测量版本**（V1.1–V1.17 评分项 / B1–B10 禁否决项）、F9–F13/F51 逐项判定、演示矩阵（2 语言 × 2 主题 × 4 宽度 + 总分页）、演示样本合规 D1–D7、假通过形态 S1–S14、取证手段、**基线阶段看到的疑点 N-a..N-f** |
| 2026-12-19 | P1-1（架构）**完成**：`src/app/{main,App.vue,router,preferences,translations}`、`src/shared/{SplitView.vue,style.css}`、`src/features/**`（overview/resources/agents/usage/history/settings + `resources/demo.ts`）。依赖 pin：vue-router 4.6.3 / pinia 3.0.3 / reka-ui 2.6.1 / lucide-vue-next 0.548.0 / tailwindcss + @tailwindcss/vite 4.1.17。Lead 已核代码：**三栏（SplitView：min 184 / 详情 minmax(220,1fr) / 键盘方向键+Home/End / aria separator）**、**主题用 `light-dark()` + `color-scheme` + `[data-theme]` 三档**、**i18n zh/en 同结构 `typeof zh`**、**路由首进 overview + `localStorage['ui.page']` 恢复 + 非法值兜底**、资源页搜索/来源/选择/详情与 localStorage 持久化。架构自测：`check.ps1` exit 0（含 5/5 cargo test）、`verify-ui.ps1` exit 0（首次与重建 IPC 0→2）、Edge Playwright 16 组矩阵无栏内横溢 |
| 2026-12-19 | P1-2（开发）**已派**：回归测试（Vitest 单测 + Playwright E2E 矩阵 + **真 Tauri 窗口重开恢复**）+ 按 V/B 项自查修补（含 N-a 字号档、N-d 228/220 魔数、N-e 演示样本仅 9 条、N-f ≤630 侧栏仅图标） |
| 2026-12-19 | Lead 恢复现场：工作树、分支与 HEAD 与当时的交接记录一致；保留既有未跟踪成果。实际 Orca 团队为开发、审查、架构三人；P1-1 已完成。 |
| 2026-12-19 | 开发完成 P1-2/P1-3：Vitest 26/26；Playwright 27/27，zh/en × light/dark × 1440/1280/1024/800/640 共 20 格、每格 Skills/Plugins/MCP/Overview/Settings 五页（100 张图）；前端 build 与 src-tauri/check.ps1 均 exit 0。真实 WebView 在独立目录跨 PID 恢复路由、筛选、选择和宽度。 |
| 2026-12-19 | P1-4 首轮退回的四项缺陷由开发修复：图标尺寸三档、资源页醒目演示标记、无结果详情空态、忽略 Playwright 输出。审查静态复核确认修复，并要求固定主题覆盖反向系统主题断言；开发补上。 |
| 2026-12-19 | P1-4 首次独立动态复测：审查复跑单测 26/26、E2E 27/27，并在隔离 Tauri WebView 中验证两个不同 PID 间的路由/筛选/选择/宽度恢复；当时 V1.10、≤630px 侧栏及 Plugins/MCP 交互仍待补验，完整键盘焦点遍历未验证。后续补验证据与最终状态见 `docs/refactor/review-p1.md`。 |
| 2026-12-19 | 架构用两个新隔离 profile 补验 D35：普通无参运行关窗后 WebView2 子进程 6→0、应用退出码 0；--cycle 首关后同 PID 释放并重建 6 个 WebView2、第二次关窗后退出码 0。符合预期；旧 PID 44320 的启动参数未记录，原因不能追溯。证据位于 src-tauri/target/p1-cycle-followup-a0423ca9a8bf4132960f4714617625b9/。 |
| 2026-12-19 | P1 Settings 主题 radio 方向键缺陷由开发修复；审查独立目标 E2E 2/2 通过，确认 ArrowRight/Space 状态同步。P1-4 最终报告结论改为通过；P1 材料已准备提交产品负责人签收，签收前不进入 P2。复测路径与限制见 docs/refactor/review-p1.md 和 acceptance.md。 |
| 2026-12-19 | **P1 阶段汇总**：P1-0..P1-4 开发、自测和独立复核均完成；最终复核通过。未单独验证真实 WebView 暗主题/语言偏好跨进程恢复及完整键盘焦点遍历，演示数据不证明真实发现/解析/用量；均作为非阻塞限制记录。等待产品负责人签收，P2 未启动；GitHub Actions 真实运行仍待授权，不阻塞 P1。 |
| 2026-12-19 | 验证过程偏差：Playwright 默认 outputDir 清理了旧 32 张矩阵图；8 张精选副本留在 docs/refactor/review-p1-evidence/，2 张 Tauri 图仍在，另 24 张旧矩阵图在当前路径不可见。另一次焦点诊断误向当时前台的“三角洲行动”（PID 28764）发送 5 次 Right 键；随后未再访问或停止该进程。事实与后续约束记录在 acceptance.md。 |
| 2026-12-19 | 不改正式设计，不改变已批准决策；P1 最终签收前不进入 P2。真实 GitHub CI 未运行、推送仍待授权，按既有决定不阻塞 P1。 |

### P1 遗留待办（Lead 视图）

| # | 待办 | 负责 | 状态 |
|---|---|---|---|
| 1 | P1-2/P1-3 实现、回归与开发验证 | 开发 | 已完成；证据见 acceptance.md 与 review-p1.md |
| 2 | P1-4 独立复核与返修复测 | 审查 + 开发 | **已完成，通过**；未覆盖项与限制已列入 acceptance.md/review-p1.md |
| 3 | **P0 之后第一项待办：推仓库跑一次 CI 并留运行记录**（本会话无推送授权） | 待授权 | 挂起 |
| 4 | P1 交付后 **提交产品负责人验收**（§8.2：P1 验收人 = 产品负责人） | Lead | **已签收（2026-12-19）** |

## 11. P2 发现与识别（样板先行）

依据：`design.md` §2（F1、F3、F14–F16、F18、F20–F22、F39、F46）、§4–5、§8.2、D47–D49。产品负责人已签收 P1 并授权启动 P2；不改变正式设计或已批准决策。

| 任务 | F/D | 负责人 | 状态 | 文件边界 | 交付与通过标准 |
|---|---|---|---|---|---|
| P2-1 Codex Skills 端到端核心样板 | F1/F3/F14/F15/F16/F18/F20/F21/F22/F39、D37/D47/D49 | Astra | **已完成（独立审查通过）** | `src/`、`src-tauri/` | 第四轮独立报告 `review-p2-prototype-round4.md` 通过；只验收 Codex Skills 核心样板，不外推全 P2。 |
| P2-2 核心样板独立审查 | D39/D47 | 审查 | **已完成（通过）** | 仅审查报告文件，未改实现 | 四轮审查记录均保留；最终报告 `docs/refactor/review-p2-prototype-round4.md`，隔离复测通过。 |
| P2-3a 多客户端登记与适配契约 | F14/F15/F16、D37/D47/D49 | Astra | **已完成（独立审查通过）** | `agents/mod.rs`、Codex 通用文件身份/摘要机制、`resources/mod.rs`、`commands/mod.rs`、生成绑定及对应测试；不实现 Claude/Harness 解析器 | `docs/refactor/review-p2-client-contract.md` 独立审查通过：显式客户端身份、未接入客户端明确 UnsupportedClient；Codex 共用 helper 与回归通过。仅覆盖共享契约和 Codex，不表示新适配器已完成。 |
| P2-3b Claude Code 与 DeepSeek Harness Skills 适配 | F1/F3/F14/F15/F16/F18/F20–F22/F39、D47 | Sol | **已完成（独立审查通过；仅适配模块）** | `agents/claude/mod.rs`、`agents/harness/mod.rs`、两模块专属测试/合成 fixture、能力矩阵 `docs/refactor/p2-client-capability-matrix.md`；未接共享分派 | 静态报告 `review-p2-client-adapters.md` + 动态复测 `review-p2-client-adapters-recheck.md`：Rust 25/25、跨 parser 1/1、fmt/Clippy/debug build 均通过。结论限模块，不代表共享 SQLite/IPC/UI/E2E 接线通过。 |
| P2-3c 多客户端 Skills 扫描与 SQLite 共享接线 | F1/F3/F14/F15/F16/F18/F20–F22、D37/D47/D49 | Astra（后端）+ Sol（原生 E2E/矩阵） | **已完成（独立审查通过，范围受限）** | 后端：`agents/mod.rs`、`agents/codex/mod.rs` 私有缓存、`resources/mod.rs` 与测试；Sol：`src/tests/e2e/codex-native.mjs`、能力矩阵。不得改公开绑定/DB schema | `docs/refactor/review-p2-multiclient-wiring.md` 通过：三客户端扫描/SQLite 接线及隐藏原生 E2E；不覆盖完整 Vue 手工多客户端登记流程、项目/插件/MCP 等。 |
| P2-3d 多客户端手工登记界面 | F14/F15/F16、D47 | Sol | **已完成（独立审查通过）** | `src/features/resources/Skills.vue`、`src/app/translations.ts`、对应 unit/E2E 测试；不改 Rust/共享 schema | `docs/refactor/review-p2-client-registration-ui.md` 通过：三客户端 UI 登记、同根多实例筛选、双语状态及真实隐藏原生表单 E2E；不外推 P2-4。 |
| P2-4a Plugins/MCP 共享资源、来源与项目契约 | F3/F19–F22/F46、D6/D10/D30/D31/D49、R18 | Astra | **独立审查通过（契约范围）** | `resources/inventory.rs`、inventory/tests、storage、commands、生成 bindings；不做 client-specific parser 或 Vue | `review-p2-4a-recheck.md` 与 `review-p2-4a-proof-recheck.md` 通过：登记 ProjectProof、MCP key/value 分离、迁移、身份与绑定。ClientRecord issuer、Harness Cordis 和 UI 仍未覆盖；all-targets Clippy 有独立 Claude parser lint 遗留。 |
| P2-4b 三客户端 Plugins/MCP 适配与浏览 | F3/F14/F19/F20/F21/F46、D30/D31/D47/D49、R18 | Astra（后端）+ Sol（Vue） | **parser/backend/UI/native E2E 均按各自范围独立复审通过** | `review-p2-4b-parser-recheck.md`、`review-p2-4b-backend-wiring.md`、`review-p2-4b-inventory-ui-recheck.md`、`review-p2-4b-inventory-native.md` | Isolated hidden WebView2→Tauri→SQLite inventory E2E passed; F46 edges were completed and reviewed separately in P2-4c. |
| P2-4c F46 核心样板与 UI | F46、R18 | Astra（核心）+ Sol（UI） | **核心样板与 UI 均按限定范围独立复核通过** | `review-p2-4c-f46-owner-edges.md`、`review-p2-4c-f46-ui.md`、`work/p2-4c-20261222-sol-f46-ui-1/`、`work/review-p2-4c-20261222-luna-ui-1/` | 核心 44/44；UI 增量 Vitest 2 tests、单次 native E2E exit 0；没有重跑全量 Rust/Clippy/视觉矩阵。 |
| P2-5 F19 已登记项目根 Skills 范围 | F1/F3/F15/F19/F20/F21/F22、R18 | Astra（Codex 核心）→ Luna 独审 → Sol（Claude/Harness 扩展） | **三客户端核心与扩展均按限定范围独立审查通过** | 仅登记的 Project roots；新证据置于 `work/` 独立目录 | Project 筛选不能扩大成全盘扫描；每个客户端只按已证实的本地项目 Skills 路径接入。 |
| P2-6 F18 不同内容副本对比与真实路径 | F18、D6/D10/D47、R19 | Astra（比较核心）→ Luna 独审 → Sol（界面） | **全部已批准视图均独立复审通过（含插件提供 Skills）** | compare API / Inventory & Skills UI；不得改写客户端资源 | 用户快照、Project Skills、插件提供 Skills、已安装 Plugin、脱敏 MCP 均已通过；未安装 Catalog 不比较。 |

### P2-3a 独立审查结论

报告：`docs/refactor/review-p2-client-contract.md`，2026-12-20 通过。独立验证 Rust 19/19、fmt、Clippy、build、隔离绑定生成哈希一致、Vitest 27/27、前端 build，以及隐藏 WebView2 → Tauri → SQLite IPC 流程。审查覆盖显式 Client、登记拒绝边界、持久化/身份、未接入客户端错误和 Codex 回归。Unix 文件身份仅静态复核；Claude/Harness 格式解析、配置状态和运行时 Unknown 输出未覆盖。按审查建议解锁 P2-3b，不将该结论外推为 P2-3b 或 P2 通过。

### P2-3b 适配模块验收（独立审查通过）

Sol 报告：`u1obpb378bc0li9aqli1qba1`。实现依据 Claude 与 DeepSeek Harness 官方 Skills 文档；新增适配器专属 discover/scan 测试和能力矩阵。Rust 25/25（含 6 个新适配用例）、fmt、Clippy、debug build 均 exit 0；隔离证据目录 `src-tauri/target/p2-sol-20261220-adapters-1/`。本轮只验证 Windows 合成样本，不覆盖真实客户端二进制、项目/插件等其他来源、IPC/SQLite 聚合、Vue 或新客户端 E2E。

Sol 新增反例：同一物理文件按 Claude 与 Harness 格式解析可得到不同 Summary（Claude Normal、Harness Invalid），但当前 SQLite 资源级 Summary 只能保留一份；同一资源 ID/摘要也可能让 Codex 缓存错误复用其他 parser 的结果。独立审查需判断该冲突是否阻断适配器验收，并给出接线前必须闭合的最小边界；共享资源/UI/数据库契约尚未获授权变更，暂不接线。

独立审查报告：`docs/refactor/review-p2-client-adapters.md`；动态复测：`docs/refactor/review-p2-client-adapters-recheck.md`。首轮缺少 PATH 中的 `link.exe`；按 `toolchain.md` §6 在全新隔离目录重跑后，Rust 25/25、跨 parser 专项 1/1、fmt、Clippy、debug build 均 exit 0。适配器静态与动态审查通过；结论只覆盖本地模块和能力矩阵，未覆盖共享 IPC/SQLite/Vue/E2E。

审查确认跨解析器差异不阻断模块本身，但阻断共享接线：须先实现顺序无关的单一 Resource Summary 选择；Codex 不得把来源不明的摘要作为自身 parser cache；并增加同物理文件多客户端 SQLite 刷新/重开回归（变更 agent 顺序、旧快照来源，保留所有 Binding）。不需扩展公开 schema。P2-3c 由 Astra 负责核心实现，完成后仍须独立复核。

### P2-3c 共享接线实现交付（待独立审查）

Astra 报告 `ujep257rtsd1ttlm4ctiz6x6`：三客户端静态分派及默认/环境根发现已接通；Resource Summary 按 Codex → Claude Code → DeepSeek Harness 固定优先级选择，同客户端再按实例 ID、入口路径排序。私有 SQLite `IndexedSummary` 保存 parser 来源；Codex 仅复用明确标记为 Codex 的同物理 ID+摘要缓存，旧来源不明记录重新解析。无 schema/绑定变更。共享回归覆盖 agent 顺序、不同旧快照来源、刷新/重开、Codex Invalid 状态和所有 Binding 保留；Rust 27/27、fmt/Clippy/debug build 和隔离隐藏 WebView2 探针通过。初次 `cargo test --no-run` 与写测试并发时 exit 101；最终完整测试通过。

Sol 随后更新 `src/tests/e2e/codex-native.mjs` 与 `p2-client-capability-matrix.md`。报告验证三个默认根、同根显式登记三个客户端、共享 Skill 的三条 Binding、关闭进程后 SQLite 只读内容及重启快照一致；源文件 9 对清单保持一致。`node --check`、隐藏原生 WebView2/Tauri E2E 与 `cargo build --locked` 均 exit 0。证据目录 `src-tauri/target/p2-3c-20261220-sol-e2e-1/`。未覆盖真实客户端、项目/Plugins/MCP、完整前端 UI 流程及 Release。以上均为开发验证，独立审查待完成。

### P2-3c 独立审查结论与后续界面缺口

独立报告：`docs/refactor/review-p2-multiclient-wiring.md`。fmt、Rust tests 27/27、Clippy、debug build、`node --check` 和更新后的隐藏 WebView2 → Tauri → SQLite E2E 均 exit 0。审查通过范围仅为共享多客户端扫描/SQLite 接线和本轮原生 E2E；确认固定摘要优先级、parser 来源缓存隔离、旧快照重解析、Binding、事务/零写入及源样本完整性。未覆盖项目/Plugins/MCP、真实客户端、Unix 动态、Release、完整 Vue 手工多客户端登记。

该审查指出 `Skills.vue` 仍固定调用 Codex，F15 的多客户端手工登记 UI 未覆盖。Lead 将其拆为 P2-3d 交 Sol 补齐；完成并独立复核后再开始 P2-4。

### P2-3d 多客户端手工登记界面（待独立审查）

Sol 报告 `r6gkx3ctk1w6jl2uxp1o8v0s`：`Skills.vue` 新增本地化客户端选择并将显式 Client 与根目录传给登记命令；同一根可登记、筛选 Codex/Claude Code/DeepSeek Harness 三个实例。配置未读取时继续显示 Unknown；成功/错误反馈和路径状态有中英文单测。更新后的隐藏原生表单 E2E 验证三客户端登记、列表筛选、SQLite、重启及 Codex 回归。

独立验证最终结果：Vitest 29/29、vue-tsc/前端 build、Rust debug build、E2E `node --check` 与隐藏原生 E2E 均 exit 0；隔离证据 `src-tauri/target/p2-3d-20261220-sol-ui-1/`。初次 Vitest 28/29 暴露翻译键重复，Sol 改为明确的 `clientCodex` 等键并全量复跑通过。未覆盖真实客户端、非 Windows、Release 和完整浏览器视觉矩阵；本地适配实现待独立审查。

P2-3d 独立报告：`docs/refactor/review-p2-client-registration-ui.md`，结论通过本轮 UI/i18n/unit 与 UI 表单原生集成。审查独立复跑 Vitest 29/29、typecheck/build、Rust build、`node --check` 与隐藏 WebView2/Tauri/SQLite E2E，全部 exit 0。确认同根三客户端登记与稳定 ID 筛选、错误时保留选择、成功清空路径、Unknown 文案、可访问标签、重启状态与 Codex 回归。结论不包括完整视觉矩阵或整个 P2。

### P2-4 调研完成及待裁定范围

Luna 的只读报告：`docs/refactor/p2-4-research.md`。核对三客户端 Skills/Plugins/MCP 的官方格式、根、插件/组件关系、配置状态、来源、项目证据和当前模型缺口；没有改代码或读取真实配置。报告结论区分 P2 静态识别与 P3/P4 写入/安装/分发，建议仅根据明确本地证据建关联，未证实的运行时、远程、synced 或 provider 资源标为未知/未覆盖。

产品负责人已通过 R18 裁定：F19 资源筛选在 P2、仅限明确项目根；仅本地静态来源；未安装 catalog 与已安装 Plugin 分开；owner 只按显式证据关联；不完整状态 Unknown；远端/synced/runtime 不纳入。P2-4a 的 ProjectProof/MCP key 后续改动已由 Luna 独立复审通过（`review-p2-4a-proof-recheck.md`），Sol 已解锁 P2-4b。当前只支持明确登记的项目根；ClientRecord issuer、Harness Cordis、项目 UI/native E2E 未覆盖。MCP key 保留配置 map member 原值，由各 adapter 解析各自格式，不读取 values 作为身份。

### P2-4a 共享契约开发交付（独立审查退回）

Astra 报告 `k5tlrm6u6883lh666dwecj4c`：新增 `resources::inventory` 共享只读清单契约，可表示 Skill/Plugin/Catalog/MCP、用户或明确项目 scope、来源证据与物理存储位置、有效配置完整度、Plugin owner 和安全 MCP transport。文件类资源按物理身份加类型定位；MCP/Catalog 结合类型、实例、scope、配置文件身份与稳定 entry key。owner edge 要求同一 instance/scope 及 Manifest/InstallRecord 证据。敏感 command/URL/env/header 值不进入共享适配接口，也不执行。

SQLite 升至 v3，增加本地 inventory 表和索引；列表按 Binding 分页/过滤，Catalog、Builtin/CacheOnly 默认隐藏，Disabled 保留，自制标记仍独立。v2→3 测试保留已有 Skills binding 与 preferences。Rust tests 29/29、fmt、Clippy、debug build、Vitest 29/29、前端 build 和绑定两次导出哈希一致均通过；证据位于 `src-tauri/target/p2-4a-astra-1/logs/`。

仅合成数据验证共享类型、身份、过滤、owner、事务/零写入、脱敏哨兵和迁移；没有真实 client Plugins/MCP parser、Project registration entry、Vue inventory UI、原生 E2E、Release 或跨平台验证。所有以上目前为 Astra 开发验证，待独立审查。

### P2-4a 独立审查结论（退回）

审查报告：`docs/refactor/review-p2-4a-contract.md`。Rust 29/29、fmt、Clippy、debug build、绑定导出/hash、Vitest 29/29 与前端 build 均独立通过；迁移和 reviewer-authored rollback/duplicate projection probes 也通过。结论仍退回，阻断 P2-4b 的两个实现问题：MCP Resource ID 不得带 instance/scope；Skill 不得同时经 `local_entries` 与旧 Skills snapshot 重复查询。报告另要求 MCP key/proof 需安全强约束、ProjectProof 只能由明确登记/真实 client record 生成。Astra 修复并重新独立审查前，Sol 不开始 P2-4b。

### P2-4a 修复交付（独立审查通过）

Astra 报告 `inpma0gjahtdyxu45xagu1a9`：MCP Resource ID 改为 `kind + config physical file ID + stable server-map entry key`，instance/scope/target 移入 Binding；跨实例/Project 同一引用共享 Resource ID 的测试通过。Inventory CTE 对匹配的旧 User Skill snapshot 做反连接，list/detail 不重复，删除新投影后旧 Binding 可恢复。MCP key 只能由 server-map object member 签发；普通 MCP 需 Configuration proof，插件 MCP 需 Manifest/InstallRecord 与 owner；敏感配置不返回版本指纹。生产 ProjectProof 暂无签发入口。

修复自测：SQLite v3 阶段 Rust 30/30、fmt/Clippy/build、Vitest 29/29、绑定导出通过；独立复审 `docs/refactor/review-p2-4a-recheck.md` 通过。其后 Astra 增加显式项目登记持久化与不限制 Unicode/空格/标点的 MCP map member key，SQLite 升至 v4。Luna 在 `docs/refactor/review-p2-4a-proof-recheck.md` 独立复核根规范化、登记/replace gate、v2/v3→v4 保留与失败回滚、key/value 隔离和绑定生成；Rust 38/38、fmt/build、production clippy、npm build 与双次绑定哈希一致均通过。该轮 `cargo clippy --all-targets` 的 Claude parser 顺序错误随后由 Sol 在 P2-4b 变更中移走，开发自测 all-targets Clippy exit 0，待独立复审。该复核不涵盖 ClientRecord issuer、Harness Cordis 项目行、Vue/native E2E 或整个 P2。

### P2-4b 三客户端静态 parser 交付（独立审查退回）

Sol 报告 `sfaq7q7e3hpfqh88c22ppai6`：仅改 `src-tauri/src/agents/{codex,claude,harness}/{mod.rs,plugins.rs,mcp.rs}` 与能力矩阵。Codex/Claude/Harness Plugin、Catalog、MCP 解析局限于报告列明的本地静态文件格式；Catalog 与 installed Plugin 分开，Catalog 与 Plugin ID 不混用，未从目录推断 owner。Codex/Claude MCP 的项目配置只关联已显式登记的根；Harness 项目、ClientRecord issuer、动态/远端/synced/managed 数据和实际客户端未覆盖。未接入 app scan 或 Vue，未运行 IPC/native E2E。

开发验证位于 `src-tauri/target/p2-4b-20261220-sol-final-1/`：Rust 41/41（含 8 个 slice 用例）、fmt、all-targets Clippy、debug build、绑定重复导出 hash 一致、Vitest 29/29 和含 vue-tsc 的前端 build 均 exit 0。一次初始 Rust 测试因移动 Claude 测试块遗留重复定义失败；修正后全套复跑通过。

Luna 独立报告 `docs/refactor/review-p2-4b-parser-slice.md` 结论退回 R1：`codex/plugins.rs` 对 portable manifest 未要求 `$schema`，对 `.codex-plugin/plugin.json` 兼容格式未要求字符串 `version`；隔离 probe 证实两种缺字段输入均被登记为 Plugin。最小修复是验证已声明支持的格式必需字段，并补齐有效、缺失、错误/不支持 schema 的合成断言。其余 parser/来源边界与独立验证通过；不外推到 app scan、UI/IPC/E2E 或整体 P2。

### P2-4b Codex manifest R1 修复交付（待二次独立审查）

Sol 报告 `n86c0xc2u3wn3ryyb9605yiu`：仅改 Codex Plugin parser/合成回归及能力矩阵 Codex 行。portable manifest 只接受 Agent Plugins 1.0.0 精确 `$schema`，按该格式允许省略 version；Codex 兼容 manifest 要求非空字符串 version，声明版本必须与 cache path 匹配。无效 portable 不回退到兼容 manifest；无效输入返回 InvalidConfig，不生成 Manifest proof。测试覆盖缺失/错误/不支持 schema、缺失或非字符串/空白/不匹配 version 和 portable 错版本。

隔离证据 `src-tauri/target/p2-4b-20261220-sol-r1-1/`：fmt、Rust 42/42、all-targets Clippy、build、连续两次绑定导出均 exit 0；正式/生成绑定 SHA-256 一致。未运行真实客户端/配置；差异冻结，等待 Luna 对 R1 定点复核。

Luna 在 `docs/refactor/review-p2-4b-parser-recheck.md` 通过该 R1：43 Rust tests（含独立 reviewer probe）、fmt、all-targets Clippy、debug build、绑定双次导出/hash 均 exit 0；验证两种格式有效/无效边界、坏 portable 不回退。结论仅关闭 manifest R1，不代表 app scan、Vue/UI、IPC/native E2E 或整体 P2 完成。后续 Astra 接通 inventory parser 到 refresh/SQLite/query，Sol 接真实库存浏览 UI；F46 组件/owner 显示仍只能依明确证据。

### P2-4b 库存 UI 交付（待独立审查）

Sol 报告 `oiwna3kbyvdeaft8mk6uftq3`：新增 `src/features/resources/Inventory.vue`，改 `Resources.vue`、`App.vue` 的真实 Plugins/MCP 页标记、i18n 与 `src/tests/unit/inventory.spec.ts`。Plugins 分开请求 Installed/Catalog，MCP 请求 Mcp；搜索、来源、scope 和分页走现有 binding；详情按 Binding ID 读取。项目列表来自 listProjects，登记只在用户提交表单时调用 registerProject。Owner/components 仅呈现 API 明确返回值。Overview 和 Skills 的 P1 演示未改。

Luna 在 `docs/refactor/review-p2-4b-inventory-ui.md` 首轮退回一项 `listProjects()` 过期响应竞态。Sol 只改 `Inventory.vue` 与 `inventory.spec.ts`，为项目加载加独立 revision，并用两个 deferred 请求反序完成断言登记后项目仍存在。Luna 在 `docs/refactor/review-p2-4b-inventory-ui-recheck.md` 二次通过，独立 Vitest 35/35、vue-tsc/Vite build exit 0，额外 probe 覆盖旧 success 晚于新 error 与旧 error 晚于新 success（2/2）。随后 Sol 交付原生库存 E2E，Luna 在 `review-p2-4b-inventory-native.md` 限定范围通过；视觉矩阵未执行。

### P2-4b 后端库存接线交付（独立审查通过）

Astra 报告 `fxcnjp2t075hu8f5er23vgem`：改 `agents/{mod.rs,codex/mod.rs,claude/mod.rs,harness/mod.rs}`、`resources/{mod.rs,inventory.rs,tests.rs,inventory/tests.rs}`，无 schema、commands 或 TS 绑定变更。`write_snapshot` 同事务读取已登记 Projects，按 agent 生成本地 Plugin/Catalog/MCP entries 并调用完整批次 `inventory::replace`；初始化/刷新/重建均共用，旧 Skills snapshot/Binding 语义保留。显式源路径：Codex bounded cache 与 DefaultHome marketplace；Claude user install records、DefaultHome `.claude.json`；Harness home patch 与 `profiles/<name>` 直接子项。项目 MCP 只读已登记 roots。Claude/Harness Catalog 没有可证明 production locator，当前不自动发现。项目路径末段 `.codex`/`.claude` 的 DefaultHome 映射未覆盖重定向 home/junction；Harness Project、ClientRecord、F46 package owner/component 仍未覆盖。

新隔离证据 `src-tauri/target/p24b-wire-astra1/`：Rust 43/43、fmt、all-targets Clippy、debug build 与集成回归均 exit 0；16 个合成源文件前后内容/size/mtime/SHA256 清单一致。事务覆盖三 client、Plugin/MCP/Catalog/Skill、Project 登记门槛、零写入、重开/重建以及失败回滚。Luna 在 `docs/refactor/review-p2-4b-backend-wiring.md` 独立复核通过，44/44（含 reviewer-only probe）、fmt、all-target Clippy、debug build 均 exit 0；确认晚阶段客户端解析失败可回滚前序写入、重复刷新零写。未运行真实 WebView IPC/native E2E、客户端、Release 或 Unix；结论限后端 wiring。

### P2-4b 原生库存集成 E2E（限定范围通过）

Sol 报告 `xf01ovcopbwgm3vp68a0naul`，仅新增 `src/tests/e2e/inventory-native.mjs`。隔离隐藏 WebView2→Vue→Tauri IPC→SQLite 流程通过真实库存 UI 登记三客户端根和项目根；覆盖 3 Plugins、1 Codex Catalog、5 MCP，以及项目筛选仅显示 Codex/Claude 的已登记项目 MCP。关闭后只读核对 SQLite，再启动核对 UI/IPC/DB 快照；16 个合成源文件 SHA-256/size/mtime 前后相同，敏感哨兵未出现在 IPC/DB/日志，无外部 HTTP。Luna 报告 `docs/refactor/review-p2-4b-inventory-native.md` 独立复核通过：build、node --check、两次完整 native E2E 重跑均 exit 0，源文件和敏感哨兵断言通过。第一次独立启动的 CDP 等待超时 exit 1，后两次未复现，根因未知，作为稳定性观察保留。开发及复核输出分别在 `src-tauri/target/p2-4b-20261220-sol-inventory-e2e-1/` 与 `src-tauri/target/p2-4b-20261220-reviewer-inventory-e2e-1/`。结论仅限本轮原生集成；不覆盖真实客户端、远端、Harness Project、Claude/Harness Catalog locator、F46 package/component owner、Unix 或 Release，不代表整体 P2 通过。

### P2-4c F46 插件组件与 owner 关联（核心样板与 UI 均限定范围通过）

Astra 报告 `a1rvez0e4bawb9twziaoqac5`：冻结 7 个 Rust 文件，新增 `agents/components.rs`，接入 Codex/Claude 明确 skills 相对目录和本地 plugin MCP JSON 声明；Harness 只接 profile→bundle→patch 顶层 MCP row。以 `owned_by`、Manifest、Plugin origin 和 Unknown 建立可证实关联，稳定排序组件详情并保留双向 Binding detail。测试覆盖 4 个 Plugin、6 个 owner edges、1 个无归属 MCP、同物理 Skill 的多插件 Binding、未声明文件、敏感命令/env 哨兵、刷新零写、重开关系稳定、重复字段/越界回滚及移除声明清边。无 schema、IPC、UI 或 Lead 文档变更。Rust 44/44、fmt、all-targets Clippy（`-D warnings`）和 debug build 均 exit 0；隔离证据在 `work/p2-4c-20261222-astra-recovery-1/`。Luna 报告 `review-p2-4c-f46-owner-edges.md` 独立通过：fmt/check/Rust 44/44/all-target Clippy/build 及两项 reviewer-only storage/跨 Agent rollback probes 均 exit 0；七文件哈希匹配 Astra frozen.csv。早期 reviewer probe 自身编写错误已在独立副本修正，未修改冻结实现。此通过仅限 F46 核心样板；未覆盖内联 MCP、默认目录推断、Harness provider Skills、Commands/Hooks、远端/runtime、原生 UI/IPC 和 Unix。

Sol 报告 `mr9i60nbm8ocwm31on711gea`：改 `Inventory.vue`、`Skills.vue`、`translations.ts`、库存 unit/native E2E tests 和能力矩阵。Plugin detail 可列 Skill/MCP components；资源 detail 通过真实 Binding ID 双向打开 owner；独立 Skills 快照保留并标 owner Unknown。Luna 在 `review-p2-4c-f46-ui.md` 限定范围通过：冻结 6 文件哈希全匹配；定向 Vitest 2 tests 和一次隐藏原生 E2E exit 0，验证 5 条边、反向导航、重启 UI/IPC/SQLite 一致、23 项源清单不变及敏感值隔离。按用户要求未跑全 Rust/Clippy/视觉矩阵。新证据在 `work/p2-4c-20261222-sol-f46-ui-1/` 和 `work/review-p2-4c-20261222-luna-ui-1/`，`src-tauri/target` 未重建。未覆盖真实客户端、inline/未声明 owner、Harness provider Skills、Commands/Hooks、remote/runtime/synced、Release/非 Windows或完整视觉矩阵；结论不代表整体 P2 通过。

### P2-5 F19 已登记项目根 Skills 范围（三客户端按限定范围独立审查通过）

Astra 报告 `tl5ux2fu0smfx38pldsh8mja` 已冻结 Codex 核心实现；Luna 在 `docs/refactor/review-p2-5-codex-f19.md` 独立增量复核通过。实现只从 inventory 已登记 Project roots 读取 `<root>/.agents/skills/<直接子目录>/SKILL.md`；不根据 CWD 向上遍历、不递归项目子目录，也不读未登记根。Project scope、物理 Resource identity 与 Binding 分开表达，覆盖刷新、重开、失败回滚和根外路径拒绝。审查核对 Astra 四文件 frozen.csv 哈希一致，定向 `codex_project_skills` 2/2、项目登记迁移/重开 1/1、四文件 rustfmt 检查均 exit 0；实现证据在 `work/p2-5-codex-astra1/`，审查证据在 `work/review-p2-5-codex-f19-luna-20261222-1/`。

Sol 报告 `lhqstu9zqv9hzd5n7vx8ql7b` 已冻结 Claude/Harness 扩展；Luna 报告 `docs/refactor/review-p2-5-claude-harness.md` 限定范围独立通过。只扫描已登记根直属 Claude `.claude/skills/<name>/SKILL.md` 与 Harness `.dsh/skills` / `.agents/skills` 调研确认的 bundle、顶层 Markdown 形式；不搜父级/嵌套或未登记项目，不接受重定向根，两个客户端使用各自 parser。Skills 页增加 Project skills 库存入口并按 project ID 筛选，配置状态 Unknown。Sol frozen.csv 9 项哈希均匹配；独立定向 Rust 1/1、rustfmt、vue-tsc、node --check、离线 debug build 和一次隐藏原生 UI→IPC→SQLite E2E 均 exit 0，28 项源清单不变；证据在 `work/p2-5-sol-20261222-1/` 与 `work/review-p2-5-claude-harness-luna-20261222-1/`。未跑全 Rust/Clippy/全前端单测、旧 E2E 或完整视觉矩阵。此结论仅覆盖三客户端登记项目 Skills 路径，不外推为整体 P2 完成。

### P2-6 F18 不同内容副本对比（用户与 Project Skills UI 按限定范围通过）

正式设计 `design.md` F18 与 §5.2 明确要求：同名同内容副本聚合；不同内容副本按两个真实资源 ID 比较差异和各自版本。Astra 报告 `amjihcn06qap2by96wwsdhz3` 冻结只读 `compare_resources(left_id,right_id)` 核心，仅支持 Skill 实际文件；Luna 在 `docs/refactor/review-p2-6-f18.md` 独立增量通过。按索引/当前 SHA-256 校验，返回两侧版本和分段差异，不写 DB 或日志；覆盖真实 ID、same-id/聚合键拒绝、缺失/替换/变化/非法 UTF-8/MCP 不支持、项目副本与零 DB 写入。定向 compare 测试 3/3、debug build、绑定双次导出 hash 一致、rustfmt 均 exit 0，证据在 `work/p2-6-f18-astra-1/` 与 `work/review-p2-6-f18-luna-20261222-1/`。

Sol 报告 `he2syso5ocp46sqzd06c2ew7` 冻结 Skills 用户快照 UI：按当前筛选与分页内同名 Group 选择两个实际 Resource IDs 调 compareResources，显示双方路径、索引/当前 SHA-256、行差异，可打开任一真实详情；错误或版本变化会清除旧结果。Luna 在 `review-p2-6-f18-ui.md` 限定范围通过；定向 Vitest 9/9、vue-tsc、离线 debug build、node check 与单次隐藏原生 compare E2E 均 exit 0，26 项源清单未变。首个开发 E2E 因未等待第二次展开加载失败一次，修正脚本等待后通过，初始日志保留。项目 Skills inventory view 已由 Sol 接线，待 Luna 独立复核；Plugin/Catalog/MCP 比较仍按实际对象/安全内容另行判边界，不外推 F18 全通过。

Sol 报告 `rzk4cttp6me739o1ticiifho` 已把共同比较面板接入 Project Skills inventory：选定已登记项目后，按当前项目/Skill/Project origin 查询完全同名项，使用 Resource ID 比较，使用 Binding ID 回真实详情；同物理 Resource 不同 Binding 明确不可比较，错误或变化清空旧差异。Luna 在 `review-p2-6-f18-project-ui.md` 独立通过；定向 Vitest 13/13、vue-tsc、node check、offline debug build 与一条真实隐藏原生项目比较 E2E 均 exit 0；26 项源清单保持一致，数据库不含正文哨兵。证据在 `work/p2-6-f18-project-sol-20261222-1/` 与 `work/review-p2-6-f18-project-ui-luna-20261222-1/`。本次通过仅限 Project Skills UI。

产品负责人 2026-12-22 在 R19 明确批准 F18 P2 范围：本地静态 Skills 和已安装 Plugin；MCP 仅展示脱敏差异；未安装 Catalog 不比较。Astra 核心修复经 Luna 在 `docs/refactor/review-p2-6-f18-plugin-mcp-recheck.md` 独立复审通过（限 compare core）。Sol 交付的 R19 Plugin/MCP 比较 UI 经 Luna 在 `docs/refactor/review-p2-6-f18-plugin-mcp-ui.md` **独立复核通过**：冻结 6 项哈希验证前后一致、`node --check`、`vue-tsc --noEmit`、定向 Vitest（3 文件 / 22 测试）、隔离 MSVC `cargo build --offline --locked` 与单次 `--compare-plugin-mcp` 隐藏原生 WebView2 E2E 均 exit 0；Plugin 私有文件差异（四公开摘要相同）、同内容控制、Changed 清 diff、Catalog 无比较入口、MCP Stdio/Http 脱敏比较、源清单不变、零外部请求及哨兵原文/SHA-256 零命中均通过。证据在 `work/review-p2-6-f18-plugin-mcp-ui-luna-20261224-1/`。插件提供 Skills 比较未接线，作为明确限制保留。

### Lead 核对：F20 / F21 / F22（2026-12-24，对照 `design.md` §2 与现有代码/证据）

- **F20**（托管/用户安装/自定义目录/项目/插件提供/内置/缓存来源）：后端 `Origin` 枚举覆盖全部 7 类本地来源（`Managed` 属 P4，`design.md` §8.2）；`Inventory.vue` 提供全部 7 类中英文标签与筛选。真实缺口：UI 单测与原生 E2E 尚未覆盖 `Builtin`/`CacheOnly` 的界面筛选与展示（仅后端 `local_contract` 与 `snapshot_identity_and_preferences` 覆盖）。
- **F21**（默认隐藏内置及仅缓存，可筛选查看，已停用配置仍可见）：后端 `resources/mod.rs:501`（默认排除 `Builtin`）与 `inventory.rs:489`（默认排除 `Builtin`/`CacheOnly`，不隐藏 `Disabled`）均已实现并有 Rust 测试证据；`Skills.vue` 已有 `配置停用` 单测与原生 E2E。真实缺口：`Inventory.vue` 尚无 UI 测试验证默认排除 `Builtin`/`CacheOnly`、显式筛出及 `Disabled` 可见。
- **F22**（自制标记独立于来源，刷新及重启后保留；关联 F39 收藏）：`Skills.vue` 快照已验证；`Inventory.vue` 补齐切片经 Luna 在 `docs/refactor/review-p2-f20-f21-f22.md` **独立复核通过**（定向 Vitest 2 文件 / 21 测试、`vue-tsc`、`node --check`、隔离 MSVC `cargo build --offline --locked` 与单次 `--preferences-and-origins` 隐藏原生 E2E 均 exit 0；偏好切换/筛选/刷新重启、SQLite `preferences`/`local_entries` join、Catalog 无偏好入口、Built-in 默认排除与显式可见、源清单一致、外部请求 0、哨兵原文与 SHA-256 零命中）。证据：`work/review-p2-f20-f21-f22-luna-20261224-1/`。

### P2 阶段验收结论（Lead，2026-12-24）

依据 `design.md` §2/§8.2 与 D44（P2 验收人为 Lead），P2 全部已批准核心与 UI 切片（P2-1..P2-6、R18/R19、F1/F3/F14–F19/F20–F22/F39/F46）均已完成独立审查并有隔离证据，**P2 判定通过（附明确范围限制）**。限制见 `acceptance.md`（插件提供 Skills 比较 UI 未接线、未运行真实客户端程序、无 Release/Unix/视觉矩阵、无远端 CI、Harness 项目根/ClientRecord/CacheOnly 生产定位器等）。**按用户指令，本轮不启动 P3。**

### 2026-12-21 target 清理影响记录

产品负责人要求清理可清理的编译目录。Lead 核对候选后执行 `cargo clean --target-dir <src-tauri/target>`；Cargo 实际清除了整个 target 根，报告移除 193,723 个文件、70.3 GiB，而不只是默认 `debug`/`release`。target 内的 P2 日志、SQLite/合成样本、WebView2 profiles、源清单和隔离审查输出也一并删除；Astra 原输出 `p24c-astra1` 同样被删除。D 盘空闲由约 0.98 GiB 增至 68.16 GiB。源码、测试脚本、报告及 `docs/refactor/review-p1-evidence/` 仍在；未尝试恢复旧 target 证据。随后 Astra 核对现存源码并恢复 P2-4c 到新的 `work/p2-4c-20261222-astra-recovery-1/`，此为新交付验证，不是旧 target 证据恢复。其他旧 `src-tauri/target/...` 报告路径仍失效；后续新动态验证须使用唯一隔离目录并标注为重新运行。

### P2-1 交付记录

- Astra 交付报告：`nhuy9siuoixvdyt65s6waqbf`；审查报告：`docs/refactor/review-p2-prototype.md`，结论退回。独立复现 Rust 10/10、Vitest 27/27、前端 build、绑定哈希及隐藏原生 E2E；验证输出位于 `work/review-p2-prototype-20261219-reviewer-1/`。
- 必须修复：R1 首启只读旧快照，没有自动发现/扫描；R4 Windows 路径大小写差异导致 Disabled 显示 Unconfigured，且硬链接同一文件被建成两个 Resource ID；R7 命令错误缺 §5.2 要求的可安全展示上下文。依赖审查另要求解决 `serde_yaml 0.9.34+deprecated` / `unsafe-libyaml` 维护风险，或在扩展前明确接受该风险。
- P1 浏览器 E2E 28/29 的语言 radio ArrowRight 失败，在移除本轮 Skills 路由/页脚接入的隔离对照中同样复现；审查认为证据不支持归因于 P2，但无历史基线证明其引入时间。Astra 未修改 Settings/P1 测试；此问题继续作为独立遗留记录，不混作 P2 通过证据。
- Astra 修复报告 `y4vtjuizsblml84bzdkwqy5p`：新增启动发现与快照标记/迁移；Windows 配置路径按系统语义匹配；Skills 文件身份使用卷序列号+文件 ID（Unix dev+ino）；错误携带安全的实例/配置/技能上下文；解析器迁移到 `yaml_serde`/`libyaml-rs`。报告自测 Rust 13/13、Vitest 27/27、绑定、前端构建及原生隐藏 WebView E2E 通过，证据位于 `src-tauri/target/p2-repair-20261219-astra-1/`。当前均为开发自测，待审查独立复现。
- 修复报告注明：已有快照不自动增量发现磁盘变化，显式重建时才感知；未覆盖 Unix、Release、完整 P1 浏览器套件、非 NTFS 文件系统及性能预算。审查需核对这些限制与设计范围是否一致。
- 二轮独立复核报告 `docs/refactor/review-p2-prototype-recheck.md` 再次退回：R1 首启发现/空快照等路径通过，但已有快照无法检查新增磁盘资源、必须显式全量重建；这与 design.md §3.1 后续检查变化、§7 手动刷新查变化/显式重建全扫不符。R4 短路径大小写/分隔符及带 `\\?` 前缀长路径通过，但 353 字符无前缀配置无法匹配扫描的扩展路径，enabled=false 显示 Unconfigured。独立验证其它重点通过；Sol 仍锁定。
- Astra 二轮修复报告 `z98k6hbp1cuk52parmgll308`：实现既有快照下按启动检查与独立手动增量刷新，显式重建保留全量扫描；无定时轮询。长路径比较规范扩展盘符/UNC 前缀，再按 Windows 大小写规则匹配。报告自测 Rust 15/15、Vitest 27/27、生成绑定、build 与两次隐藏原生重启流程通过；证据位于 `src-tauri/target/p2-repair-2-20261219-astra-1/`。特别待独审评估报告中“元数据完全不变的正文修改需显式重建”这一边界。
- 第三轮独立复核报告 `docs/refactor/review-p2-prototype-round3.md` 仍退回：审查在真实隔离 WebView2→Tauri→SQLite 流程中保留 353 字符 Skill 的文件 ID、长度 55 B 和 mtimeNs 不变，只改正文 SHA-256；手动刷新继续展示旧描述，显式重建才读到新内容。§3.1/§7 未定义元数据盲区，且无 D49 批准。Astra 随后在报告 `ibphhduyc15u38tbuxmfzsy6` 中改用实际摘要比较 Skill/config 原始字节；摘要不变复用解析结果并保持 DB 零写入，变化时重解析。新增等长改写、权限拒绝/事务回滚用例。开发自测 Rust 18/18、Vitest 27/27、绑定、build 与隐藏原生 E2E 通过，证据位于 `src-tauri/target/p2-repair-3-20261219-astra-1/`；等待第四轮独立复核。
- 当前未验证 P2 全阶段能力：项目范围、缓存/插件/MCP、托管与其他客户端等；P2-1 不代表三客户端验收。Sol 扩展仍冻结，直到 P2-2 通过。

## 2026-12-26 · P7-12、P7-13 进行中

依据用户要求单人继续，P7 未签收。[审计、后续计划和增量结果](p7-release-gap-audit.md)。P7-12 新版目录隔离与打包复核已做，生产动态验证未做。P7-13 隐藏生命周期已测，测试入口能打开和关闭浮窗，真实左键仍受阻。下一步需要独立交互式 Windows 环境，继续遵守 R25，不修改当前账户。旧代码清理未授权。

## 2026-12-27 · P7-12 至 P7-14

[本轮审计及复验记录](p7-release-gap-audit.md)。安装器隔离路径、锁定保护和替换通过，正式运行环境受阻。托盘低完整性注册探针失败，中完整性隐藏对照成功，真实 F49 仍受阻。P7-14 已启动，修复合成 Codex 跨行会话归属漏计，下一步补三端版本样本及用户共享范围证据。P7-12 候选未包含该修复。无签收、无清理。

## 2026-12-27 · P7-14 第二轮

[复核记录](p7-release-gap-audit.md)。修复默认客户端发现、Codex 与 Harness 默认用户共享 Skill、Windows 项目归属及未归属分页。三端合成 IPC 对账通过，真实版本样本、跨轮上下文和非默认共享路径仍待核实。工作区与历史产物保留，P7 未签收。

## 2026-12-27 · P7-UI

[审查结论、参考与 UI-1 至 UI-10 任务卡](p7-ui-review-plan.md)。基于 P7-14 第二轮，Lead 单人负责前端实现、隔离验证和记录。沿用现有 IPC，无新增真实客户端或线上操作授权。

### P7-UI 首轮结果

十个主路由与公共框架已调整。[交付范围、自测结果与暂缓项](p7-ui-review-plan.md) 见末节。106 项 Vitest、29 项 Playwright、类型、构建和隔离原生交互自测通过。单人实施，未独立复核、未签收。P7-14、P7-15/16 业务差距继续由原计划跟踪。

## 2026-12-27 · P7-16 MCP 模板生命周期

Lead 单 Agent 实施 F47、D30 及 §6 相关配置写入、库关联、界面确认和自测。输入为已保存模板和唯一既有用户配置，输出为已验证的服务项和 SQLite v9 关联。已通过三种格式的独立解除及失败边界自测。凭据按引用处理，系统安全存储绑定与真实客户端加载受阻。证据见 [P7-16 专项复测](p7-release-gap-audit.md#p7-16-专项复测) 与 `work/p7-16-1798340419223/`。独立复核与 D44 产品签收仍待办。

## 2026-12-27 · P7-17 GitHub 导入与更新

Lead 单 Agent 实施 F6、F40、§6。公开仓库按默认分支或显式提交预览，确认固定已预览提交。保留离线快照路径，更新复核差异、受影响链接和备份，失败保留或恢复原树。Rust 137/137、Vitest 113/113、类型、构建和隔离 WebView2 离线路径通过。真实 GitHub 验证按 R25 受阻。证据见 [P7-17 专项复测](p7-release-gap-audit.md#p7-17-专项复测) 与 work/p7-17-1798341156435/。等待独立复核和 D44。

## 2026-12-27 · P7-18 原生插件管理

Lead 单 Agent 实施 F45/F46 相关目标识别、能力、预览确认、配置备份、原生执行入口和结果核验。Claude Code 用户级安装、更新、卸载，Codex 个人本地市场安装、卸载，Harness 已证明归属的 profile 依赖卸载经隔离验证。Rust 139/139、Vitest 114/114、类型、构建、隐藏 WebView2 和原生执行隔离拒绝验证通过。真实 CLI 和客户端加载仍按 R25 受阻。[专项复测](p7-release-gap-audit.md#p7-18-专项复测) 与 `work/p7-18-1798342695232/` 记录每端范围及命令。D44 未签收。

## 2026-12-27 · P7-19 用量与额度

Lead 单 Agent 完成 F28/F29/F31/F32/F35 的隔离增量。修复同轮不同累计快照与共用日志归属，接入 Codex 可验证的本地额度窗口和过期状态。Rust 144/144、Vitest 115/115、类型、构建与隐藏 WebView2 真实 IPC 通过。真实授权、实际日志版本、Claude Code 状态栏及 Harness 压缩/SQLite 仍受阻。见 [专项复测](p7-release-gap-audit.md#p7-19-专项复测) 和 `work/p7-19-1798344035238/`。D44 未签收。

## 2026-12-27 · P7-20 数据包

Lead 单 Agent 完成 F38 的 V1 白名单跨数据根复测、导入前设置和偏好备份、目录冲突与中断处理。Rust 149/149、Vitest 116/116，类型、构建与隔离 WebView2 真 IPC 通过。真实用户数据、系统文件对话框、生产迁移与断电未验证。详见 [P7-20 专项复测](p7-release-gap-audit.md#p7-20-专项复测) 和 `work/p7-20-1798344896204/`。待独立复核和 D44 签收，下一项 P7-21。

## 2026-12-27 · P7-21 更新

Lead 单 Agent 完成 F37 的清单检查、预览确认和 Windows 两种隔离布局替换。Rust 152/152、Vitest 117/117、类型与构建通过，隔离 WebView2 实测离线、拒绝、暂存及合成旧文件替换。生产源、签名凭据、安装替换和回滚仍受阻。见 [P7-21 专项复测](p7-release-gap-audit.md#p7-21-专项复测) 和 `work/p7-21-1798354531507/`。F37 保持“部分”，下一项 P7-22。

## 2026-12-27 · P7-22 质量复验

Lead 单 Agent 在当前源码快照重跑 Rust 152/152、Vitest 117/117、Playwright 29/29、生成绑定与 Windows Release 两种发行形态。严格 Clippy 仍被既有 `.dsh` 路径检查阻断。同口径隔离样本稳定工作集最高 392.20 MiB，开窗早期仍达 424.68 MiB，Q1 待裁定。 原生隔离与生产受阻证据见 [P7-22 质量复验](p7-release-gap-audit.md#p7-22-质量复验) 和 `work/p7-22-1798357487804/`。下一项 P7-23，D44 待签收，D49 缺项待裁决。

## 2026-12-27 · P7-23 产品签收准备

Lead 单 Agent 已更新 F1–F53 的证据与当前发布缺口，复核 P7-22 冻结输入、日志及产物哈希。技术矩阵为通过 10、通过（附限制）33、部分 9、受阻 1。材料已就绪，D44 签收和 D49 缺项裁决待产品负责人明确回复。证据见 [签收材料](acceptance.md#p7-23-产品签收材料) 和 `work/p7-23-1798359254699/`。

## 2026-12-27 · P7 本机缺项补验

严格 Clippy 已修复并在当前源码通过，Rust 152/152、离线依赖安装、类型、前端和隔离封装已验证。Q1 原生对照仍超线，按路由拆包候选未合入；进程归因指向开窗早期的 WebView2 GPU 工作集。 用户确认暂无独立 Windows 验收环境。详见 [本机缺项补验](p7-release-gap-audit.md#p7-本机缺项补验)。D44/D49、真实 CI 和生产验证仍开放。

## 2026-12-27 · Q1 GPU 瞬态定位与复验

Q1 定位到 WebView2 硬件栅格化路径。Q1 三轮同条件复测稳定窗口最高 396.00 MiB，开窗约 4 s 最高 424.97 MiB，超 420 MiB 4.97 MiB，早期项仍未达标。 详见 [Q1 定位与复测](p7-release-gap-audit.md#q1-webview2-gpu-工作集定位与同条件复测) 和 `work/p7-q1-1798363730674/`。D44 与独立生产环境验证仍待办。

## 2026-12-27 · Q1 渲染对照与本机续测

当前版本 Q1 保留上一轮同条件结果，稳定窗口最高 396.00 MiB，开窗早期最高 424.97 MiB，仍超过 420 MiB。背景过渡候选正式峰值 421.96 MiB，独立交替比较也未显示稳定收益，未合入。 [续测证据](p7-release-gap-audit.md#q1-渲染对照与剩余验证)。D44/D49 和生产验证仍开放。

## 2026-12-27 · Q1 无 CDP 完整复测

无 CDP 三轮开窗约 4 s 样本为 413.58、414.45、420.73 MiB，最高超门槛 0.73 MiB，稳定窗口最高 388.55 MiB。同批有 CDP 三轮早期最高 419.59 MiB，稳定窗口最高 387.88 MiB。配对差方向不一致，Q1 早期超线仍未闭合。 [完整证据与对照](p7-release-gap-audit.md#q1-无-cdp-完整三轮复测)。D44 与生产验证待办。

## Q1 无 CDP 早期超线复现

无 CDP 超线可间歇复现，未固定在第三轮。原顺序重放第三轮 413.93 MiB，第二轮在约 4 s 和 8 s 分别为 427.95、428.12 MiB，GPU 保持 147.55 MiB 至 8 s。另六轮密集采样最高 416.55 MiB。420 MiB 门槛沿用，Q1 仍开放。 [复现记录](p7-release-gap-audit.md#q1-无-cdp-早期超线复现)。正式 Release、可见窗口及 D44 验收继续开放。

## 2026-12-27 · Q1 无 CDP 的 GPU 工作集回落

Q1 仍开放。原顺序无 CDP 三轮约 4 s 为 422.52、421.34、412.53 MiB。独立探针组约 4 s 最高 434.48 MiB，全部诊断点最高 434.73 MiB。三轮 250 ms 采样中 GPU 共享用量先降，约 6 s 后 GPU 进程私有驻留页下降 41.75 MiB。本批无 CDP 12 轮在约 8 s 均已大幅回落，历史延迟触发原因未定。沿用 420 MiB 完整进程树门槛，未改产品源码。详见[GPU 分时采样](p7-release-gap-audit.md#q1-无-cdp-的-gpu-工作集回落)。

## 2026-12-27 · Q1 延迟轮与重建

Q1 本机隔离复验未达标。原频率三组配对首开最高 421.74 MiB，重建最高 418.14 MiB。独立密集诊断捕获无 CDP 延迟轮，整树在 8054–8306 ms 从 427.51 降至 389.76 MiB，首次 GPU 共享用量下降已晚约 0.75 s。另两组密集重建最高 427.77 MiB。保持 420 MiB 完整进程树门槛，未改产品源码。 见[Q1 延迟轮与主窗重建](p7-release-gap-audit.md#q1-延迟轮与主窗重建)。

## P7 本机额度、更新及安全复验

按 R25 单 Agent 补齐 Codex 授权查询和 Claude 可选状态栏快照、Windows 更新源与退出后替换、仅设置与偏好导出、插件 CLI 内容复核。Rust 156/156、Vitest 120/120、Playwright 29/29、格式、严格 Clippy、前端类型构建和两种发行包载荷核对通过。 详见[P7 本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)。F29、F37、F45 仍为部分，F38 附限制。真实登录、Harness 可靠订阅来源、正式签名与线上更新、真实插件 CLI、真实 GitHub 与 CI 未验。用户本轮明确暂不做独立 Windows 验收。Q1 保持 420 MiB 完整进程树门槛，前轮未达标，本轮没有新性能通过证据。D44/D49 仍待产品负责人，未获清理或发布授权。

## 工作树整理

2026-12-27，单 Agent。新增[项目导航](../README.md)，根说明区分新版和旧版。当前交接移除 13 份历史快照及旧指令，保留工作边界、已知限制和专项索引。清理 14 个历史 Rust 增量目录中约 11.92 GiB 的可再生编译数据，保留锁文件、原始验收记录、复现脚本、样本和候选包。原文及本次变更前的源码副本见 `work/tidy-1798382898115/before/`。

删除三个适配器接线前的 dead_code 豁免，Harness 仅显式样本使用的市场解析及其三个结构移至测试模块，生产扫描路径不变。隔离副本 `cargo fmt --check`、`cargo clippy --offline --locked --all-targets -- -D warnings`、`cargo test --offline --locked agents::`（15/15）、`vue-tsc --noEmit --noUnusedLocals --noUnusedParameters` 通过。见[编译检查](../../work/tidy-1798382898115/clippy.log)与[测试记录](../../work/tidy-1798382898115/tests.log)。未重跑整套或重打包。此次整理未移除旧版，D45 清理仍以 P7 全面验收为前置条件。

## 文档与工作目录收尾

2026-12-27，单 Agent。第二轮整理仅处理本工作树的 work 目录，原有 123 个目录保留，减少约 86.05 GiB。清理前后比对 55,554 个保留文件，哈希全部一致。保留测试输入、复跑脚本、原始日志、安装包及依赖还原位置，详见[清理清单](../../work/tidy2-1798383771000/README.md)。历史 Cargo 目录和部分测试依赖已不完整，复跑请使用新隔离目录。

已将 P0 签收前摘要和 P1 转 P2 的旧启动交接从活动文档移除。阶段结论以[验收记录](acceptance.md)、[决策](decisions.md)和独立复核报告为准。本次仅核对文档及证据引用，未修改产品源码、正式方案或验收状态。

## 总览与导航显示优化

2026-12-27，当前工作树仅安装 [UI UX Pro Max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/tree/6232af2d96dd32274d7fbbac67c3ae3f3fffc71d/.claude/skills/ui-ux-pro-max) 至 `.agents/skills/ui-ux-pro-max/`，保留 MIT 许可。总览突出当日趋势与客户端占比，额度保留完整 UTC 详情，窄屏重排指标。隔离 Vite、类型检查、Vitest 121/121、Playwright 29/29 和 Windows debug custom-protocol 构建通过。首轮端口探测受阻，使用独立空闲端口及 loopback 直连复跑。合成样本 WebView2 已核对[中文浅色](../../work/ui-1798385281348/finalzh.png)、[英文暗色](../../work/ui-1798385281348/finaldark.png)、[窄窗](../../work/ui-1798385281348/finalnarrow.png)及键盘展开额度详情。退出仍有托盘图标移除告警。旧发行包不含此轮界面，Q1 未复测，P7 签收状态不变。

## P7 总览、用量分析与玻璃外观

2026-12-28（UTC+8），单 Agent。已按用户指示实施[用量提案](p7-token-dashboard-plan.md)。交付本地日七日总览、按模型堆叠、缓存及性能样本、时间窗口、会话范围与整场对比、焦点返回和默认关闭的液态玻璃开关。Codex 处理线程累计与归属，Harness 增加多帧压缩会话，另有 Kimi Code、Gemini CLI 与 OpenCode 一次性用量导入。保留旧工程、数据库 v9 和正式方案。源码、参考项目、适配边界、实测与[截图入口](p7-token-ui-implementation.md)已归档。

本机隔离自测完成，Rust 168、Vitest 130、Playwright 30 项通过。Debug 原生交互和 Release 编译通过。未运行正式 Release 或重打包，旧安装包不包含本次改动。Q1 保持 420 MiB 完整进程树门槛，未达标。下一步按[当前交接](handoff-current.md)复核样本和实际版本，独立 Windows 环境继续暂缓。

## 工作空间扩展 A1–C2 · 2026-12-29

基线 `main / 6dc6e9d`，沿用当前工作树的 UI 成果。负责人为本会话主代理，关键差异由独立审查角色复核。授权和证据见 [决策](decisions.md#agent-工作空间扩展--2026-12-29) 与 [验收](acceptance.md#工作空间扩展-a1c2--2026-12-29)。

| 任务 | 依据 | 文件边界与交付 | 验收入口 |
|---|---|---|---|
| A1 | F19 / D6、D26、D37 | storage v10、documents 及项目页。多选关联、分类排序、惰性 Markdown、重定位、解除及移除影响 | 合成文件、ACL、Windows 联接、v9 升级、前端流程 |
| A2 | F14 / D7、D9、D39 | agents/instructions、资源页和项目页。Codex、Claude 静态候选和按需规则，Harness 手工关联 | 实例隔离、预算、路径条件、导入循环与独立复审 |
| A3 | F28、F30、F34 / D16–D18 | usage/query 与会话页。按筛选分页、实测覆盖和缺失说明 | 540 Token、60/30 tok/s、2/4 实测覆盖、重复采集去重 |
| B1 | F8、F25、F26 / D11 | documents/write、编辑器和 History。预览确认、备份、复读、外部冲突及失败副本 | BOM/CRLF、硬链接、恢复冲突、写后记账失败 |
| B2 | D7、D28、D31 | storage v11、instruction_templates、模板库和指令详情。片段版本、组合、确认应用及字节估算 | 片段顺序、目标漂移、解除关联、覆盖说明 |
| C1 | D2、D4、D16 | Codex 最近用量记录，能测速时显示计时依据 | 本地记录与事件语义对照、无计时记录 |
| C2 | D6、D27 | 项目配置方案、库存只读预览。Skill、MCP 及文档模板目标 | 逐项分类、全局影响、登记范围 |

## Claude Code 可选插件清单兼容修复 · 2026-12-29

F1、F14、F28 / D7、D9、D17。首轮全量扫描会在已登记的 Claude Code 插件缺少可选清单时回滚，连带中止首次用量采集。现在在确认安装目录属于实例缓存后，仅略过清单缺失的清单详情，继续处理其他资源。保留实际存在的清单在权限、路径和格式校验失败时的错误。范围为 Claude 插件适配、原生操作目标的调用名及隔离回归样本。新版已用实机索引重新启动。

## P7-UI 工作台改版 · 2026-12-29

F9–F13、F15–F16、F18–F23、F25、F28–F34、F46–F49、F51–F52，D1、D3、D6、D8、D16、D19、D37、D39–D41。负责人为本轮 Lead，复核人为独立 UI 审查员。基线为 `main` 的 `6dc6e9d` 加接手时未提交的 A1–C2 和兼容修复，前端原样副本见 [base](../../work/desktop-ui-20261229/base/)。已保留共享工作树和旧版试用进程。

| 工作 | 范围与交付 | 状态 |
|---|---|---|
| 桌面外壳和各工作区 | `src/app`、`src/shared`、`src/features`、`src/index.html`。共用导航、快捷跳转、分栏、主题和焦点规则，优化 11 个主页面、托管库、托盘浮窗和项目子视图 | 已实现，视觉和交互回归通过 |
| 可复验规范 | `src/tests`、`AGENTS.md`、[UI 技能](../../.agents/skills/agentdeck-ui-design/SKILL.md)。使用已锁定的前端依赖和 Windows WebView2 隔离环境 | 已运行三档缩放，独立复审通过 |
| 交付 | [30 个场景改前改后](../../work/desktop-ui-20261229/review.html) · [本地试用程序](../../work/desktop-ui-20261229/preview/AgentDeck.exe) · [验收记录](acceptance.md#p7-ui-工作台改版--2026-12-29) | 已构建并验证版本，未接管实机进程，P7 仍待产品签收 |

## P7-UI 用量与总览 · 2026-12-29

[Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第一批，基线 `main@03dc0e9`。适用 F12、F19、F28–F34、F51 和 D17、D19。Lead 负责前端、验证与集成，独立 UI 审查员复核。边界为 `src/features/usage`、总览、翻译、相关测试与界面规范。沿用已有 IPC、分页、采集及数据目录。

已完成筛选收纳、趋势点选、时段会话入口、明细定位、今日读数和单一模型占比精简。独立复审通过，[本地试用程序](../../work/usage-ui-20261229/preview/AgentDeck.exe) 已按用户要求接管本机数据。见[验收记录](acceptance.md#p7-ui-用量与总览--2026-12-29)。资源页与项目工作空间留待后续批次。

## P7-UI 资源工作区 · 2026-12-29

[Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第二批。基于 `main@03dc0e9` 与第一批未提交成果，适用 F9–F11、F18–F23、F39–F48、F51–F52，沿用 D3、D6、D7、D10、D19。Lead 负责 `src/features/resources` 的 Skills、Plugins、MCP 和托管库，以及共享样式、翻译、测试和界面规范。独立审查员复核前端差异。依赖现有快照、托管库和导航契约。

已分开集合与单项操作，调整详情阅读顺序，增加托管库按名称搜索。修复跨托管项导航残留旧确认的问题，独立复测通过。[40 组对照](../../work/resource-ui-20261229/review.html)和[验收证据](acceptance.md#p7-ui-资源工作区--2026-12-29)已整理。已按授权切换到[第二批试用程序](../../work/resource-ui-20261229/preview/AgentDeck.exe)，使用本机数据打开 Skills。项目工作空间未纳入本批。

## P7-UI 项目工作空间 · 2026-12-29

[Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第三批，基于 `main@03dc0e9` 和前两批未提交成果，适用 F9–F11、F19–F20、F23、F28、F51–F52，沿用 D3、D5–D7、D10、D19。Lead 负责项目目录、工作空间、资源与用量导航、交互、翻译和回归。独立审查员复核项目定位、草稿、操作目标及链接读取边界。

项目名统一进入工作空间，页内切换文档、指令、配置方案、Skills 和 MCP，并按根目录进入分析与会话。实机补修后台刷新导致登记表单失焦、项目内同名原生目录联接阻断登记。沿用现有客户端扫描和托管验证，无新增写入操作。用户明确选择登记本仓库，已用[本机试用构建](../../work/project-ui-20261229/workspace/AgentDeck.exe)登记并打开工作空间。[对照图](../../work/project-ui-20261229/review.html) · [验收记录](acceptance.md#p7-ui-项目工作空间--2026-12-29)

## P7-UI 窗口与采集状态 · 2026-12-29

用户选择方案 B，要求合并标题栏、收纳采集状态、更换客户端图标并启动实机版。基线 `main@c33cf2a`，适用 F9–F11、F49、F51、D1、D8、D19。Lead 负责应用外壳、窗口配置、各页标题区、托盘图标、测试与技能，复核人独立检查窄栏、异常、焦点及关闭流程。依赖既有窗口事件和本机数据目录。

已完成，[本机版](../../work/shell-ui-20261229/preview/AgentDeck.exe) 在总览运行。见[截图对照](../../work/shell-ui-20261229/review.html)和[验收记录](acceptance.md#p7-ui-窗口与采集状态--2026-12-29)。

## P7-UI 黑白工作台与液态玻璃 · 2026-12-30

用户选定「日常工作台」，要求减少绿色装饰，并让按钮随液态玻璃开关切换。基线 `main@ed0ef42`。适用 F9–F13、F28–F34、F49、F51、F52 和 D1、D3、D8、D16、D19、D32、D39。

Lead 负责总览、用量、监控、托盘、共用样式、图标、界面文案、外观测试与 UI 技能。沿用现有桌面状态、偏好与用量接口。并行扩展只作为集成输入。独立复核覆盖中英文、宽窄窗口、两种材质、键盘与弹层。

已实现并复测。2026-12-30 08:11（UTC+8）按用户要求启动实机试用，待反馈。[桌面交接](handoff-desktop-optimization.md) · [界面对照](../../work/neutral-ui-1230/review.html) · [本机预览](../../work/neutral-ui-1230/preview/AgentDeck.exe) · [验收记录](acceptance.md#p7-ui-黑白工作台与液态玻璃--2026-12-30)

实机试用反馈（F9、F13）。Lead 已移除总览的液态玻璃和主题入口，沿用设置中的「外观」控件，并更新外观回归。隔离验证在 `work/overview-settings-1230` 完成。2026-12-30 09:19（UTC+8）按用户授权切换到[新预览程序](../../work/overview-settings-live-1230/AgentDeck.exe)，使用现有数据在总览核对结果。

同日占比刷新（F9、F28）。Lead 在 `Overview.vue` 保留同一日期和维度的占比列表及同一历史窗口的已加载数据。切换统计范围时显示读取状态。额度采集逻辑沿用现有实现。验证目录为 `work/overview-refresh-1230`。

总览按通知范围刷新（F9、F28、F29、F31）。新增独立额度快照查询，沿用总览和托盘的额度计算。用量通知区分记录变化与额度变化，按本地自然日筛选占比刷新。隔离验证在 `work/overview-event-scope-1230` 完成。2026-12-30 11:35（UTC+8）按授权切换到[新预览程序](../../work/overview-event-scope-live-1230/AgentDeck.exe)，在本机总览验证快照更新、占比原地更新和手动切换加载状态。

总览合并后台刷新（F9、F28、F29、F31）。同一查询进行中时，后续后台通知合并为一次补查。手动刷新和统计范围切换立即执行，并使旧查询结果失效。隔离验证目录为 `work/overview-refresh-queue-1230`。

2026-12-30 15:43（UTC+8）按用户授权启动[合并后台刷新的预览版](../../work/overview-refresh-queue-live-1230/AgentDeck.exe)，继续使用现有数据。程序及原生窗口已启动，最新实例的总览检查在用户按 Esc 后停止。接手先读[桌面交接](handoff-desktop-optimization.md)。


## EXN-01～06 独立扩展中心与资讯插件 · 2026-12-31

以下为合并前的分支检查点；之后的状态见[本页 EXN 进展](#exn-扩展中心与资讯)。

[Issue #9](https://github.com/James-FS/AgentDeck/issues/9) · [独立开发 PR #11](https://github.com/James-FS/AgentDeck/pull/11) · [七源核验证据](exn-source-evidence.md) · [隔离打包交接](exn-package-acceptance.md)

已实现通用面板目录、确认启用、固定与排序、Ctrl+K 及回退焦点，宿主未授予生产面板。零权限独立资讯包可重建，合成界面和读取状态、稍后读通过；V2EX / IT之家日榜 / GitHub Trending 的官方响应已用于独立匿名适配器观测，其余四源受阻。Windows 原生隔离、实例和撤权负例需在确切提交上完成并独审。当前不接生产网络/存储/外链，不合并或关闭 Issue，不签收 EXN-06/P7。云端 Chromium、Windows 进程缩放及系统 DPI 是不同验证。最新证据见 PR 的具体 commit/checks；任何运行中的测试尚不算通过。
