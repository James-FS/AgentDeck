# P7-9 架构与性能独立复查

2026-12-26 · Astra（只读复查） · 分支 `cindy/proud-ritchie` · HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`

## 结论

**安全/架构复查：未发现新的 Blocker、Major 或严重数据安全问题。** P7-1b 的 F38 扩展、P7-3 界面和 P7-6 打包修复与已审查范围一致；原始性能统计与 `stats.json` 在舍入误差内一致。

**性能判定不能写成“全部正式门槛通过”。** 有两项需要产品负责人裁定，或在修复后复测：

1. **Q1（正常窗口工作集 ≤420 MiB）在严格进程树口径下未通过**：早期窗口点最高 **420.48 MiB**，超 0.48 MiB。该样本包含约 7.55 MiB 的 conhost。PE 检查确认性能测试 exe 与最终发行 exe 的 Subsystem 均为 3（Windows 控制台子系统），因此 conhost 不是可以当然剔除的纯测试工具进程。按 P0 的 `Start-Process -NoNewWindow` 同口径补测为 405.16–406.50 MiB，但该口径让应用复用 PowerShell 已有控制台，conhost 位于应用进程树之外，与常见双击启动不等价。
2. **常规页面切换 ≤150 ms 仅按“骨架可见”通过**：补测 4–38 ms 等待的是标题/页面容器可见；按真实数据可用等待，Skills 为 **1243.2–1372.4 ms**（5/5 超过 150 ms），其余页为 15.7–75.8 ms。

因此建议把 P7 作为 **“通过（附限制）/待产品负责人裁定”** 提交，**不得**标注为所有性能指标达标。若产品负责人把 Q1 的 conhost 计入且把页面切换理解为页面数据可用，这两项应记为未达标，需修复（Release 使用 Windows GUI 子系统、优化或延后 Skills 同步加载）并复测后再签收。

## 1. 基线、证据与可复现性

- 独立重算对象：`work/p7-7-perf-20261226/{results.txt,stats.json,perf.mjs,summarize.mjs,verified-source.csv,host.json}`、`run-auMIhJ/`、`memory-followup-20261226-192158/`、`route-followup-pfoF56/`、`frozen-check.txt`。本轮新增的只读计算结果在 `work/p7-9-arch-review-20261226/`。
- 源文件冻结：按 `verified-source.csv` 对前端 37 项、后端 60 项、打包 2 项共 **99 项**重新计算实时 SHA-256，**drift=0**。`bindings.ts` 为 `8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F`；`src-tauri/target` 不存在。P7-6 最终三件发行产物哈希与 P7-2b `artifacts.csv` 独立核对一致。
- 被测二进制：`AgentDeck-OPTIMIZED-FIXTURE.exe` 为 Release 优化并强制 `debug-assertions=yes` 的隔离测试二进制（SHA-256 `333663C2…8188C`），通过 `AGENTDECK_TEST_ROOT` 访问合成 fixture。**它不是最终生产载荷**；生产 Release 的 `debug_assertions` 关闭，本轮未启动。
- 样本：1200 个合成 Skill、1 条合成用量记录、0 个库项；每轮新 WebView2 profile；主轮 3 轮；WebView2 159.0.4402.78；宿主为 Ryzen 7 8845H / 16 逻辑核 / 32 GiB 级内存。
- 成功运行链完整：`perf.mjs` 生成独立 `run-*`、fixture 和 profile，记录 `launch.jsonl`；`perf-run5.log`、`route-followup.log`、`perf-run*.exit.txt`、`build-resume.log` 与原始 JSONL 均存在。早期失败日志保留且未用于结论。
- 可复现性小缺口：`memory-followup-20261226-192158/` 只有 `memory-followup.json` 和三份树采样 JSON，未保存生成它们的脚本/完整命令，只能按 `results.txt` 描述复现；`route-followup.mjs` 在点击后才读取 `location.hash`，故原始 `routes-shell.jsonl` 的 `from` 字段等于目标路由，不能还原来源页（不影响 `shellReadyMs`）。这些属于证据便利性问题，不改变本次数值核验。

## 2. 独立统计复核与测量偏差

| 项目 | 原始记录独立重算 | `stats.json`/结果声明 | 判断 |
|---|---|---|---|
| 冷启动 | n=3，2079.69 / 2469.98 / 2087.07 ms，p50=2087.07，max=2469.98 | 相同 | 数值一致；仅隔离测试二进制，且含 CDP 连接与 IPC |
| 正常窗口内存 | 9 个开窗点最高 420.4766 MiB；剔除 conhost 后最高 412.92 MiB；idle-end 最高 407.94 | 420.48 / 412.92 / 407.94 | 数值一致；见 §3 Q1 |
| P0 同口径补测 | 405.242 / 405.156 / 406.504 MiB，6 个 WebView2，0 个 conhost | 405.24 / 405.16 / 406.50 | 数据一致；与双击启动进程树不等价 |
| 空闲 CPU | 0.04864% / 0.01944% / 0.03890%（整机容量），无丢失 PID | 相同 | 数值一致；远低于 0.5% |
| 关窗常驻 | 37.29 / 37.31 / 38.52 MiB，WebView2 数 0，含 7.54 MiB conhost | 相同 | 数值一致；仍低于 80 MiB 初步预算 |
| 已索引搜索 | n=128，7.80 / 12.50 / 17.20 / 21.00 ms，32 个无命中查询均返回 0 | 相同 | 数值一致；仅 1200 Skill 索引 |
| 骨架路由 | n=20，4 / 6 / 23.4 / 38.0 ms | 相同 | 数值一致；仅证明骨架可见，不证明可操作 |
| Skills 数据就绪 | n=5，1243.2–1372.4 ms，p50=1267，max=1372.4 | 相同 | 超过 150 ms；见 §4 |
| 文件变化→UI | n=5，1543.32–1603.14 ms，p50=1570.29 | 相同 | 数值一致；5/5 通过 2000 ms |
| 包体 | Release 17,995,264 B；Setup 18,240,000 B；ZIP 6,390,216 B | 相同 | 来自 P7-2b 最终产物，静态核对通过 |

补充口径说明：

- `perf.mjs` 的冷启动计时从 Node spawn 前开始，到 Playwright 连接 CDP、执行真实 IPC `get_desktop_state`、等待 Overview 可点击摘要链接为止。它**计入测试 harness 的 CDP/Playwright 开销**，而窗口在隔离模式下不可见；因此不能与 P0 可见窗口、空样本的 3.0–3.7 s 当作完全相同条件，但该误差方向偏保守，且结果仍小于 4 s。最终生产 Release 冷启动仍是“未运行”。
- 搜索通过页面内 `window.__TAURI_INTERNALS__.invoke` 执行，计时包含 IPC 序列化与 SQLite 查询，不包含 Playwright 外层调用；预热在计时外。样本未包含大规模库项，结论不能外推到更大索引。
- 路由补测的 4–38 ms 从页面内点击前开始，到标题和页面根容器可见为止，未把 WebView/Native 路由或测试 harness 成本计入；但选择器过浅：Skills 只等 `main .split`，Settings 只等 `.settings-page`，不等数据列表/可操作控件。`perf.mjs` 的深选择器结果才是用户实际可用的页面数据时机。
- 文件变化计时从 Node 写文件前开始，到 WebView 收到 `resources-changed`（约 1.516–1.569 s）并更新列表 DOM（1.543–1.603 s）。主要是 watcher 约 350 ms 批处理加全量扫描成本，误差不来自 CPU 计时；最大 1603.14 ms 距 2000 ms 余量约 397 ms。
- CPU 使用应用进程树 `cpuTicks` 差 /（经过秒数 × 16 逻辑核），包含 conhost，且测试时宿主背景繁忙 43%–48%，对应用 CPU 占比影响有限，结果仍远低于 0.5%。没有丢失或新增 PID。
- 关窗常驻通过真实 WebView IPC 关闭窗口，确认 6 个 WebView2 子进程降为 0，Tauri 主进程保留 4 秒；样本含 conhost，不能与 P0 的 24.96–27.82 MiB 直接混用，但均低于 80 MiB 预算。
- 托盘：`Shell_NotifyIconGetRect` 对 uID 0–3 均返回 `0x80004005`（`E_FAIL`），未向真实 Explorer 托盘发送点击，也未读取真实键盘/前台。该项**受阻/未运行**，不能声称 ≤1 s 通过。

## 3. Q1（420 MiB）明确裁定建议

**不能按当前证据把 Q1 写成无条件通过。**

证据链：

1. 主测量 9 个开窗/空闲采样中，最高值为 `round-2 open+4s` 的 **420.48 MiB**，比门槛 420 MiB 高 **0.48 MiB**；同一轮剔除 conhost 后为 412.92 MiB。三份 `idle-start/idle-end` 样本均低于 420 MiB，但门槛“正常窗口”没有排除启动后早期稳定点。
2. 该 conhost 是应用 PID 的子进程（原始 `process-tree.jsonl` 中 parent=34964），并非与测试脚本无关的旁路进程。P0 的 `measure.ps1` 使用 `Start-Process -NoNewWindow`，应用复用 PowerShell 已有控制台，所以 conhost 不在应用的子树中；因此 406.50 MiB 的“P0 同口径”不能证明双击启动时也低于 420。
3. 进一步只读检查 PE Optional Header：测试 exe 与 P7-2b 最终发行 `AgentDeck.exe` 的 Subsystem 都是 **3（Windows console subsystem）**。也就是说，最终产品从 Explorer 启动时同样可能创建/附带控制台宿主；conhost 约 7.55 MiB 不能简单归为“Node 测试开销”从产品口径中剔除（若系统使用 Windows Terminal 作为默认终端，还会引入额外宿主，更不能用当前 420.48 直接推导生产上限）。
4. 主测量还使用了“隔离隐藏窗口 + 1200 Skill”与 P0 的“可见窗口 + 空数据”不同条件，因此 412.92 或 420.48 都不能直接与 P0 404.38 基线做无歧义的等条件比较，但严格读数已经越线。

建议二选一，由产品负责人确认：

- **严格口径（推荐作为回归门槛）**：把应用进程树中实际随应用启动的 conhost 计入。当前判定为 **未通过（420.48 > 420.00）**；修复方案应使 Release 产物成为 Windows GUI 子系统（消除不受控控制台窗口和 conhost，需改代码/构建配置），或用实例回收/释放 WebView2 工作集的方式降低峰值，然后以最终生产载荷或相同 Release 配置复测 3 轮。不能通过修改测试脚本剔除 conhost 来“变绿”。
- **例外口径**：若产品负责人明确接受“测试/启动辅助进程 conhost 不计入，且将 420.48 视为测量噪声或允许 0.48 MiB 容差”，应把该例外写入 decisions/验收记录，并同时接受最终发行 exe 仍为 console subsystem 的用户体验风险。即使例外，也不应将结果写成“严格 ≤420 MiB 全部达标”。

## 4. 页面切换口径与裁定建议

- 若指标定义为“点击导航后页面骨架/首屏布局可见”，4–38 ms 全部通过 ≤150 ms，但该指标只能说明路由和外壳渲染，不能说明目标页可操作。
- 若指标定义为“目标页内容可用”（设计 P7 的常规页面切换，用户实际感知的目标页），则本轮 Skills 5 轮全部为 1243.2–1372.4 ms，远超 150 ms；其余页（analytics 19.6–75.8 ms、settings 15.7–45.5 ms、overview 31.2–41.1 ms）通过。原因是每次进入 Skills 都重新执行 `listAgents` / `listResources` 及页面数据加载，1200 Skill 扫描/列表成本进入切换路径。
- **建议**：以“内容可用”作为正式验收口径，至少要求 Skills 首次/重复页面切换的可用数据时间 ≤150 ms；当前应记为 **部分/未通过**，而不是用 4–38 ms 骨架值覆盖数据就绪值。如果产品负责人坚持骨架口径，需在验收记录中明确写出 Skills 数据加载另有 1.24–1.37 s 延迟并接受该体验。无论哪种裁定，P7-7 结果中两项数据均已如实披露，问题在“判定口径”而非造假。

## 5. P7 架构与安全最终复查

### 5.1 已核对的安全边界

- **F37 更新/签名**：`update.rs` 仅在 `debug_assertions` 且存在 `AGENTDECK_TEST_ROOT` 时启用本地固定源；清单/载荷使用版本 + SHA-256 签名消息，Ed25519 验签后再校验载荷摘要；确认前重新验证 `revision`，以 no-clobber 方式暂存，不执行、不替换 exe。超限、缺失、损坏、无效签名、预览漂移分别有错误码。测试密钥不进入运行产物；生产环境无更新源，返回离线/不可用。未发现绕过签名或生产越权写入。
- **F38 数据包**：`datapackage.rs` 与 `library/portable.rs` 使用封闭 V1 JSON 和白名单（Skill `SKILL.md`、Plugin 仅含 `name` 的 `plugin.json`，可选 `README.md`/`LICENSE`）；拒未知字段、重复项、路径穿越、链接/硬链接、非 UTF-8、超限和摘要不符。导入只写应用托管根和 SQLite；冲突按 ID/名称/目录跳过；事务 + 读回复核，备份与新目录仅在提交成功后保留，失败由 TempDir/NamedTempFile 清理。备份受 ACL 保护。未发现路径逃逸、覆盖已有库或外部客户端写入。启发式秘密过滤无法识别所有手写秘密、明文摘要不认证来源，已在代码说明、UI 与用户文档中披露。
- **F53 打包/安装**：`packaging.ps1` 强制输出在 `work/`、禁止源 `target`、冻结输入清单并比对编译输入的 `setup.cpp` 哈希，校验 Setup/ZIP 载荷哈希与大小预算；`setup.cpp` 仅写安装目录的 `AgentDeck.exe`，无提权、无注册表/快捷方式/启动项修改。最终 P7-2b 产物与 P7-6 哈希一致；P7-5 的说明文案和安装器副本校验两项 Minor 已由 P7-6 复核闭合。
- **F37/F38 界面**：`AppUpdate.vue` 只有预览验证后才显示确认；`DataPackages.vue` 显示实际文件清单、冲突动作、参考计数、明文/手写秘密/凭据重绑提示，并在确认成功后应用 settings。P7-5 的翻译与安全提示问题已修复。
- **已有已知残余（不升高为严重问题）**：P7-1b-m1（单个异常库项会让整个数据包操作 fail-fast，无项级诊断）；P7-1b-n1（不列出未导出的项）；明文包与启发式秘密过滤的边界；P7-2 构建非逐位可复现、无卸载登记/快捷方式/签名；P6 真实托盘点击与浮窗未验。P7-7 证据与源码冻结无漂移。

### 5.2 新发现与建议

- **P7-9-M1（性能/发布形态）**：最终发行 exe 与测试 exe 都是 Windows console subsystem，且主测量因 Node spawn 多出 conhost 子进程导致 Q1 早期点 420.48 MiB 超线。建议在 Release 构建配置 GUI 子系统后重新打包和复测；若保持控制台子系统，则 product owner 需明确 conhost 是否计入 Q1。此问题不构成数据安全问题，但影响用户启动体验和性能门槛判定。
- **P7-9-M2（性能口径）**：Skills 页面 1243–1372 ms 的数据就绪时间超过 150 ms，当前只有骨架 4–38 ms。建议将“数据可用”作为页面切换正式口径或明确接受骨架口径及延迟。
- **P7-9-m1（证据便利性）**：内存补测没有可复现脚本；route-followup 的 `from` 记录在导航后取值。建议后续把补测命令/脚本落在 `work/`，记录真实来源页。当前原始数值仍可由树 JSON 复核，不作为阻断项。
- **P7-9-n1（冷启动可比性）**：P7 冷启动是隐藏测试二进制 + CDP 开销 + 1200 Skill，P0 是空样本可见 Release；虽 P7 max 2469.98 ms < 4000 ms，仍不能替代最终生产 Release 的同条件复测。

## 6. 未验证项与验收建议

**未验证（不得写成通过）**：

- 最终生产 Release（非 `debug-assertions=yes` 的隔离二进制）动态运行、标准数据目录 `%LOCALAPPDATA%/AgentDeck/` 的实际读写、安装版和便携版共用目录的运行验证。
- F37 生产在线/受控真实更新源、生产签名证书、下载、执行安装器、替换运行中 exe 与回滚。
- F49 真实系统托盘左键、可视菜单和浮窗；本轮的 `Shell_NotifyIconGetRect` 全部 E_FAIL，托盘唤起 ≤1 s 未测。
- 真实客户端、真实用户数据、真实回收站 Shell 动作、真实网络 GitHub/额度、真实 `HKCU\...\Run` 与登录静默启动。
- 真实 GitHub Actions 运行（workflow 已落盘但未推送执行）；本轮仅在本地隔离环境验证。
- P0/P6 的性能数据不能替代本次隔离二进制结果；本轮也未启动生产 Release 做最终静态产物动态复测。

**建议**：架构与安全方面可按原计划提交产品负责人作 **“通过（附限制）”** 确认，前提是报告明确保留上述未验证项和两项性能裁定；性能方面不能出具“Q1 与页面切换正式门槛全部通过”的无保留结论。若产品负责人要求所有正式阈值按原义达标，应先处理 P7-9-M1/M2 并复测，再签收。本报告不代替产品负责人最终确认。

## 7. 本轮只读证据

- `work/p7-9-arch-review-20261226/stats-recheck.json`：脚本独立重算结果（与 `stats.json` 一致）。
- `work/p7-9-arch-review-20261226/pe-subsystem.txt`：测试 exe 与最终 `AgentDeck.exe` 的 PE Subsystem 读取结果。
- 未改写任何源码、既有报告、性能原始数据或 Lead 文档；未启动生产 Release、未触碰真实用户数据/注册表/网络。
