# AgentDeck 重构 · 验收证据（acceptance.md）

> **P7 待产品负责人签收。** [签收材料](#p7-23-产品签收材料)汇总当前缺项。查[本机能力复验](#p7-本机能力复验)和 [Q1 复验](#q1-本机隔离复验结果)时，请按各自的构建与样本区分结论。P0–P6 的记录仅适用于当时的范围。

维护：Lead（集成负责人）。最后更新：2026-12-31。

规则（AGENTS.md）：区分**通过 / 失败 / 未运行 / 受阻**；记录环境、命令及结果；不能用旧工程测试替代新工程验证；不得削弱断言或隐藏失败；未验证项不得记为通过。

## 扫描恢复与扩展目录复验

2026-12-31，基于 `main@a6ed4b9` 的未提交增量。Windows 隔离副本 `work/scan-ui-exn-1231`，使用合成数据。未替换实机程序。

- 通过。Rust 离线测试（含 `exn-native-proof`）204 项、Clippy、前端构建、165 项单测、UI Token 检查。工作台与外观 48 项通过，调整扩展数量和设置跳转后再跑工作台 35 项通过。IPC 生成绑定已更新，待独审。
- 通过。隔离 WebView2 进程缩放 100%、125%、150%。登记合成 Codex 后写入无效 TOML，刷新全部返回 Scan，面板显示 InvalidConfig 与脱敏来源。修正样本、手动刷新资源后告警消失，再点刷新全部，用量时间更新。截图见本机 `ui-webview-vG9O5a/<倍率>/`。未诊断真实配置，不代表系统 DPI 签收。
- 通过。`node extensions/news/build.mjs --check` 在统一 LF 后通过。资讯和离线验证工具的 Node 测试共 17 项通过。
- 失败。EXN-01 原生离线用例首次本地 CDP 连接返回 400，设置本进程 NO_PROXY 排除回环地址后进入原生测试。倍率 1 的 wrapper 三项均 denied，frame 三项均 not-settled，在 `extensions/native-proof/test.mjs` 第 189 行停止。见本机 `work/scan-ui-exn-1231/work/exn-evidence-7lxCjJ/result.json`。后续阶段未验，不能将超时视为拒绝。需定位内层请求未完成原因，原生复验与独审通过前不接入生产资讯。

## EXN 扩展中心与资讯

**2026-12-31 · 五源增量**。基于 `a6ed4b9` 未提交工作树。隔离 Windows WebView2 + custom-protocol 的 `work/news-live-0101/boards-live.log` 与 `ui-webview-p8frN7/1` 验证启用、五源加载、稍后读、重开、停用。详情见[逐源实证](exn-source-evidence.md)。桌面资讯包摘要 `2D05FFB28CD8564EAF979CE7585AE12144C9068F92E315727BFA2A448E61B8DC`。Rust 204 项、Clippy、前端构建、Node 17 项、Edge 中英文合成阅读流程通过。官网操作验证到固定链接和模拟点击，未实际打开系统浏览器。公共接口和网络权限变更待独审。

**2026-12-31 · Windows 本地接入，单 Agent 验证，独审待办。** 在 `a6ed4b9` 工作树增量中将 Wry 补丁应用到隔离的打包副本，未改全局 Cargo 缓存。普通不带 `news-panel` 的构建不加载资讯。前面的 EXN-01 失败记录保留用于追溯。

- 本地打包 `work/windows-local/build-20261231-231239-9095`。安装包和便携包内容检查、`--verify-install` 通过。正常退出旧程序后启动新程序，实机显示资讯面板和 IT之家刷新时间。开发构建中 Tauri 子视图 API 的功能开关已对齐，普通构建依然不注册资讯包。普通 Rust 测试和 news-panel 测试各 204 项通过，前端单测 165 项、资讯离线测试 15 项通过。
- 先前隔离样板 `work/exn-frame-0101/work/exn-evidence-yxAhof/result.json` 通过 WebView2 100%、125%、150% 的外层拒绝、子帧和 Worker 无 Tauri 调用接口、网络哨兵、关闭、撤权与栗子共存。该记录仅代表离线样板。
- 本次使用 `work/news-live-0101` 合成目录和 WebView2 独立配置，Debug + custom-protocol 加载打包资源。取消未授权，启用后沙箱无 ipc 和 __TAURI_INTERNALS__，IT之家 12 条、GitHub 11 条。稍后读、隐藏、离开释放、重开后读取保存项、停用通过。见本机 `verified.log` 和 `ui-webview-735krf/1`。包 SHA-256 与本地打包副本一致。
- V2EX 请求失败；知乎、微博、百度和哔哩哔哩未接通。未实测打开外部浏览器、七源全部可用或正式包全套隔离验证。用户指定单 Agent 开发试用，公共接口、存储与隔离尚未独审，未对外发布或签收 P7。

**2026-12-31 · 离线阶段合并记录（非产品签收）。** [PR #11](https://github.com/James-FS/AgentDeck/pull/11) 合并到 `main@2190e715`，[普通 Windows P0 检查通过](https://github.com/James-FS/AgentDeck/actions/runs/52898892198)。分支末次 [EXN 专项原生检查](https://github.com/James-FS/AgentDeck/actions/runs/52799159693)（`51619d04`）未通过；普通 CI 不能替代 WebView2 隔离、撤权、销毁及独立复核。[剩余验证](exn-package-acceptance.md)仍适用：[Issue #9](https://github.com/James-FS/AgentDeck/issues/9) 未关闭，生产资讯联网未开放，未签收 EXN-06/P7 或发布。以下条目分别保留各次验证的基准。

2026-12-31 · #9 阶段验证（非产品签收）：隔离 Chromium 跑通离线文本面板与 Worker；前端 build、155 项单测、87 项全量浏览器回归及额外的取消离页保护测试通过，UI token 零发现。资讯纯函数 5 项离线测试通过。首次 Windows 原生专用 CI 在编译处失败，不能作为原生隔离证据；带 Wry 类型修复后须复跑。原生 WebView2、安全否定证据、桌面成品新闻链路、DPI/P7/Q1 不据此签收。[七源联网核验](exn-source-evidence.md)单列，不等同宿主联网授权。

2026-12-30 · Windows / PowerShell，main / 55b9a2a。本次仅交付[方案](extension-center-news-plan.md)与[交接](handoff-extension-center-news.md)。已核对 Git 现场、现有扩展契约、导航、网络边界及回归入口。git diff --check 通过，Git 提示后续会按工作树设置转换 CRLF。PowerShell 已核对新增文档的本地链接、六张任务卡编号和行尾空白。

未运行工程构建、自动化测试、真实来源连通、Windows 原生面板隔离、三档缩放或独审。上一轮可交互示意仅用模拟数据，不能作为产品验收结果。EXN-01 至 EXN-06 待下一会话逐项记录，P7 状态不变。

## 首个本地扩展「栗子」 · 2026-12-30

- Windows x64，Node.js 24.22.3。以 `3ed3bf8` 隔离到 `work/chestnut-3ed3bf8-1610/`，副本使用独立端口及合成数据。回写时 HEAD 为 `ed0ef42`，逐文件核对基线。未切换已有客户端、使用真实用户数据或发布版本。[构建及测试入口](../../extensions/chestnut/README.md)
- 通过 `cargo fmt --check`、`cargo test --offline --locked` 197 项、`cargo clippy --offline --locked --all-targets -- -D warnings`、`cargo run --offline --locked -- --export`、`npm.cmd run build`、`npm.cmd run test` 140 项、`npm.cmd run test:e2e -- --workers=2` 70 项、栗子严格类型检查与 Node 测试 5 项。打包脚本在隔离目录校验安装和解压所得程序相同，162 个输入与项目一致。MSVC 静态库仍有 LNK4099 调试符号警告。
- Edge 预览检查浅深色、窄窗和减少动效。WebView2 进程级 100%、125%、150% 分别检查 11 页及独立扩展窗口。使用隔离 Debug 和内嵌前端 Debug 两种构建。合成用量 95,000 与总览一致，验证中止、完成、并发、停用、重新打开、时钟权限拒绝及额外 IPC 拒绝。见 `webview-final.log`、`pet-final.log`、`embedded-final-verified.log`。
- 独立审查曾退回同批完成及中止误庆祝、重复搜索未滚回权限区。追加复测发现右击上缘直接离开、鼠标静止右击后离开的缺陷。修复后独立重跑相关 Rust、Node、Edge 搜索与菜单测试通过。详见 `reviewer/final-*.log` 和 `reviewer/*-after-track.log`。
- 附加测试曾在模拟 DPR 1.5 的 Edge 子页面上误判移出。空白测试页同样只得到 155 像素高的视口。WebView2 三档实测子页面均为 224 × 232，连续跨越上下边缘通过。隐藏调试窗口重载后曾未收到首个快捷键，等按钮绘制后再发键，保留原断言。见 `check-input-scale2.log`、`preview-interaction.log`。
- 系统当前 200% 下，隐藏调试窗口实测位置越界校正、气泡翻转、重置、重开位置记忆及关闭主窗口后的右键隐藏。检查 Win32 交互区域、非激活标志及销毁。带着浮窗从设置退出，进程退出码为 0，采样的 9 个相关进程均已结束。见 `position-final.log`、`region.log`、`exit-verified.log`。未更改系统缩放，未做三档系统级实测、真实鼠标跨屏拖动或编辑器点穿验证。调试进程样本不用于 Q1 或发布性能结论。

## 统一快捷面板 · 2026-12-30

- 隔离工作目录 work/unified-panel-1229/，以合成数据检查旧面板与监控条、合并后的中英文浅深色面板。WebView2 进程级 100%、125%、150% 各检查 12 页，见 ui-webview-pcRikW/。复测置顶、展开、迷你、重复打开、今日用量与趋势跳转、额度定位和关闭。100% 下额外验证设置页偏好同步和自动收起。未改 Windows 系统缩放，未实测跨显示器拖动。
- Rust 测试 190 项、Clippy、IPC 导出、前端构建通过。新增面板偏好后两项启动测试误选了首个复选框，改为限定到启动区域，原断言保留。重跑单元测试 139 项、Edge 端到端测试 69 项均通过。Windows Release 编译成功，本机 MSVC 库调试符号警告仍在。
- 经用户授权从设置退出旧进程，使用原本机数据目录启动预览版。通过 Windows UI 自动化调用真实托盘图标，核对工作区右下角位置、临时面板失焦收起、主窗口置顶入口、迷你尺寸和托盘恢复同一窗口。确认本机用量与监控读数已加载。未执行独立审查。

## 首批实时监控 · 2026-12-29

- 隔离工作目录 `work/live-monitor-1229/`。`cargo test --locked --offline` 189 项、Clippy、绑定导出、`npm.cmd run build`、`npm.cmd test` 139 项和 `npm.cmd run test:e2e -- --workers=2` 68 项均通过。Windows Release 编译成功，本机 MSVC 静态库仍有调试符号警告。
- 用合成日志验证时间边界、缺失和零、多个来源、跨窗口整轮计时、暂停与恢复、开始和中止事件。Edge 六种视口检查中英文与浅深主题，见 `before1280.png`、`after1280.png`、`sheet.png`。实时监控为新页面，基线取相邻的用量分析页。
- WebView2 首轮 125% 下展开窗口高度不足，改为按 WebView 像素比设置物理尺寸。`native.mjs` 复测 100%、125%、150% 各 12 页，检查置顶开关、迷你展开、重复打开、关闭和 100% 下的自动收起。已查看 `ui-webview-r1c5UZ/` 中的监控、悬浮窗与迷你截图。未更改 Windows 全局缩放，未实测跨显示器拖动，未做独立审查。

## Codex 任务计时 · 2026-12-29

- Windows x64，隔离工作目录 `work/turn-perf-1229/`。通过 `cargo test --offline --locked`（187 项）、`cargo clippy --offline --locked --all-targets -- -D warnings`、绑定导出、`npm.cmd run build`、`npm.cmd test`（137 项）和 `npm.cmd run test:e2e -- --workers=2`（67 项）。本机 rust-lld 提示缺少 MSVC 调试符号，Release 编译成功。
- 合成测试验证旧索引补录、重复刷新、完成事件延迟、跨模型与局部筛选、无效首 Token 延迟、部分清理和请求计时隔离。Edge 同场景对照见 `before1280.png` 和 `after1280.png`。调整窄屏列宽后重跑构建、单元测试、六种 Edge 视口和 `native.mjs`，未重复全量端到端套件。
- WebView2 使用隔离进程和合成日志，在 100%、125%、150% 各检查 11 页，核对 `ui-webview-57xEYN/` 中的分析页和键盘切换，未更改系统显示缩放。未做独立审查。
- 经授权退出旧实例，在本机应用数据目录备份并校验 v11 索引后启动新版。v12 完整性和外键检查通过。与备份逐条核对，既有记录无缺失，输入、缓存、输出与推理计数无变化。截图对应的已完成轮次均匹配。未将用户数据或真实截图放入仓库。

## P0 技术验证

状态：**✅ 已签收（产品负责人，2026-12-19）** —「P0 签收，P1 框架与视觉现在开始」。
（此前状态：技术项全部通过（Lead 自测 + 独立复核实测）；产品负责人已裁定 Q1–Q4 全部四项 → §8.2 三条 P0 通过条件均已满足 → 提交签收。）

### 对照 §8.2 的三条 P0 通过条件

| §8.2 P0 通过条件 | 状态 | 证据 |
|---|---|---|
| ① Rust 与 Vue 通信及生成绑定可构建 | **通过**（Lead 自测 + 独立复核实测） | `cargo build`/`test`/`fmt`/`clippy`/`check.ps1` 全 exit 0；`bindings.ts` 由 Rust 生成；D37 打假被抓（手改必 exit 1） |
| ② SQLite 升级、链接创建与安全解除、文件监听、增量读取、窗口销毁重建 均有 Windows 实测证据 | **通过**（同一环境、两把不同的人独立复现） | 5 个 `#[cfg(test)]` 断言测试 5/5 + 稳定性 30/30；`measure.ps1` 3 轮 6→0→6 与中间态 6→2→0；UIA end-to-end 0→2 |
| ③ 正式性能门槛确定 | **通过**（Q1–Q3 已裁定，全部达标） | 见 `decisions.md` §2.1 / R10–R13 与下表 |

### 正式性能门槛（**全部已裁定**，产品负责人 2026-12-19）

| §7 指标 | 初步预算 | **正式门槛（产品负责人裁定）** | 实测 | 判定 |
|---|---|---|---|---|
| 冷启动至可操作 | ≤2 秒 | **≤4 秒**（整体按实测调整，不分段） | 3031–3727 ms（3 轮，空数据 Release，含首次 WebView2 启动） | **达标** |
| 正常窗口内存 | ≤180 MB | **工作集（含 WebView2 子进程、进程树之和）≤420 MB**（按实测同单位的 MiB 比较）；私有提交继续记录但**不作门槛** | 工作集：架构三轮 **392.19–404.38 MiB**、复核三轮 **351.62–356.66 MiB**（最大 404.38） | **达标**（404.38 < 420，余量 ~15.6 MiB）。⚠️ **单位提醒**：420 若按十进制 MB（=400.5 MiB）读，404.38 那轮会略超 → P7 复测前须确认同一单位口径 |
| 空闲后台平均 CPU | ≤0.5% | **≤0.5%（整机百分比，全部逻辑核之和）** —— 单核占比仅记录 | **整机 0.033%**（窗口开 30 s，0.156 CPU 秒 / 16 逻辑核）；关窗常驻 0 | **达标**（0.033% ≪ 0.5%） |
| 关窗常驻内存 | ≤80 MB | （沿用初步预算） | 工作集 24.96–27.82 MiB | 达标 |
| 已索引搜索 | ≤100 ms | 未测（P1 之后才有对象） | — | 未运行 |
| 常规页面切换 | ≤150 ms | 未测（同上） | — | 未运行 |
| 文件变化→界面更新 | ≤2 秒 | （沿用初步预算） | 173 ms（Lead）／156、24、22 ms（复核） | 达标 |
| 安装包（不含 WebView2） | ≤30 MB | 未测（P7） | — | 未运行 |
| 托盘唤起 | ≤1 秒 | 未测（P6） | — | 未运行 |

### 产品负责人裁定（2026-12-19，**Q1–Q4 全部已裁**；`decisions.md` §2.1 与 R10–R13）

| # | 议题 | **裁定** | 实测 | P0 判定 |
|---|---|---|---|---|
| Q1 | 「正常窗口内存」口径与门槛 | **工作集（含 WebView2）为口径，门槛 ≤420 MB** | 工作集 351.62–404.38 MiB | **达标** |
| Q2 | 冷启动至可操作怎么定 | **整体按实测调整初步预算为 ≤4 秒** | 3031–3727 ms | **达标** |
| Q3 | 空闲后台平均 CPU 按哪个口径 | **按整机百分比**（全部逻辑核之和），门槛 ≤0.5% | 整机 0.033% | **达标** |
| Q4 | CI 无真实 GitHub 运行记录怎么算 | **接受「本机对等验证 + workflow 已落盘」即满足 P0 这一条**；真实运行留到有推送授权时补 | workflow+ci.md 已交付、两方本机对等 `check.ps1` exit 0 | **通过（本机对等）** — 同时**必须保留「真实 Actions 运行 = 未运行」的事实标注** |

| 验证项 | 命令 | 结果 | 证据 | 备注 |
|---|---|---|---|---|
| Rust 工具链可用 | `rustc --version` / `cargo --version` | 通过 | rustc 1.100.1 / cargo 1.100.1（rustup 1.29.4，镜像安装） | 见 progress.md §0 |
| GNU 工具链可链接 | `rustc main.rs -o hello.exe`（`stable-x86_64-pc-windows-gnu`） | 通过 | 输出 `ok` | 备选路径。**开发成员已把这条走成完整可用路径**（MSYS2 mingw-w64 gcc 16.2.0 + 19 个包 SHA256 校验 + `%USERPROFILE%\agentdeck-toolchain\env.ps1`，test/clippy/fmt/release 全通过）——见 `toolchain.md` §8.1；**团队标准仍是 MSVC**（R7） |
| 真实依赖构建 | `cargo build`（probe crate：rusqlite bundled / serde / notify） | 通过 | 用官方 MSVC 组件 + rust-lld + 静态 CRT 构建成功，运行输出 `sqlite ok` | 2026-12-19 由 Lead 验证，环境见 toolchain.md |
| `src-tauri` 工程构建 | 见 toolchain.md 第 6 节环境变量，`cargo build` | 通过（Lead 自测，待架构自测与独立复核） | `Finished dev profile [unoptimized + debuginfo] target(s) in 1m 26s`；产出 `target/debug/agentdeck-p0.exe`（16.4 MB） | 2026-12-19 |
| 生成绑定（D37） | `agentdeck-p0.exe --export` | 通过（Lead 自测，待独立复核） | 产出 `src/generated/bindings.ts`（5134 B）：`commands.probe`、事件 `resources-changed`；首行「generated by Tauri Specta. Do not edit this file manually.」 | 2026-12-19 |
| **D37 打假实验：手改绑定必被检查抓到** | 手工在 `bindings.ts` 末尾追加一行注释 → `pwsh -File check.ps1` | **通过**（Lead 亲自执行 2026-12-19） | 篡改后 SHA256 变 `EED63C82…`；`check.ps1` 在「生成前后 SHA256 比对」一步**失败，exit 1**，报 `Bindings changed. Review and commit regenerated output.`；`check.ps1` 内的 `--export` 已把文件重生成为原内容（哈希回到 `D9B31844…`，5134 B，末行 `}`），**已自动还原，无需手工回滚** | 证明「生成文件禁止手改」这条约定有可执行检查，不是口头约定 |
| Tauri 通信与生成绑定 | 见上（Lead 自测通过） | 通过 | `src/generated/bindings.ts` | 待独立复核 |
| SQLite 升级（D26） | `cargo test --locked storage::tests::migration` | 通过 | 断言：新建库 user_version=2；v1 升级保留原有第 7 行；重开再次 migrate 幂等；重复主键失败并回滚后 count 仍为 0 | 架构自测见 `src-tauri/P0.md`；Lead 复跑 5/5 通过 |
| 目录链接创建与安全解除（D5） | `cargo test --locked library::tests::junction_lifecycle` + `denied_creation` | 通过 | 断言最终磁盘状态：创建后入口可读哨兵 `keep`；非递归解除后入口 NotFound 且源哨兵仍在；入口被普通目录替换 → 拒绝解除；改指其他源 → 拒绝解除；icacls 拒绝父目录建子目录 → `PermissionDenied`、无入口、源不变 | 同上；见 §「Windows 目录链接」补充实测 |
| 文件监听（D2） | `cargo test --locked desktop::tests::directory_event`；稳定性单独连跑 15 次 | 通过 | notify 只读监听单层目录，2 秒内收到带 `fixture` 来源事件 | 修复了一处测试竞态（一次写入会触发多个回调，改为 `Once` 只发首条；断言未削弱）。**Lead 2026-12-19 连跑 15 次：15/15 通过**（修前开发报告 4 跑 2 失败、整仓 3 跑 1 过，进程 0xc0000409 中止） |
| 增量读取（§7） | `cargo test --locked usage::tests::incremental` | 通过 | 断言按序恰得 1 至 6：半条记录不提交、补齐后得 2、3、同长度换文件重叠一条、可见缩短后重读、重复读为空；`seen.len()==6` | 仅验证内存游标（架构已在 P0.md 明示未覆盖的边界） |
| 窗口销毁重建（D35） | `.\measure.ps1`（Release + custom-protocol，MSVC 环境三轮） | 通过 | 三轮：WebView2 子进程 6→0→6，应用 PID 不变；工作集/私有提交见下「性能基线」 | 见 `src-tauri/P0.md`；**正式门槛已裁定：工作集 ≤420 MB（Q1）** |
| 性能基线测量（D34） | 见下「性能基线（Lead 补测）」与 `src-tauri/P0.md` | 部分（已有 4 项，仍有 3 项未测） | 已有：窗口内存/常驻内存/WebView2 生命周期（架构 3 轮）、**冷启动至可操作、空闲 CPU、文件变化→界面更新（Lead 2026-12-19 补测）** | 未测：安装包大小、托盘唤起、已索引搜索、常规页面切换（P1 之后才有对象） |
| 独立复核（第一步静态） | `docs/refactor/review-p0.md` | 完成，**不签通过** | 结论：静态可信；2 个阻断级缺口（CI 未交付、正式性能门槛未定）；8 条文档口径缺口；5 个探针级代码缺陷（不阻断 P0，正式实现须改） | 已据此做 P0-11/P0-12 |
| **独立复核（第二步实测）** | `docs/refactor/review-p0-measured.md`（21.9 KB） | **全部技术项通过**；P0 建议「暂缓签收」只因 2 项非技术未决 | 复核在**自己的一次独立执行**里复现：`fmt` exit 0、`clippy -D warnings` exit 0、`cargo test` **5/5**、`check.ps1` **exit 0**（七步）、release 构建 exit 0（11,172,864 B。LNK4099 是因官方静态 CRT 缺 PDB，不影响退出码）；**D37 打假**：改 `bindings.ts`→`check.ps1` exit 1 抓到；改 Rust 字段→`--export` 差异**恰 2 行**且精确落在该字段；C3 五个用例 `--exact` 全过 + 稳定性 `directory_event` 30/30、`denied_creation` 5/5 + **自己的 PowerShell 磁盘终态探针**（Admin=False、mklink /J 成功且 Target 正确、解除后源哨兵仍在且源目录仅 1 项、`/D` exit 1、换普通目录后删除不删源）；C5 **自建探针**（8 个唯一 ID / 14 行，含非单调 7,3,90,12,4,5,8,30 与重复，5 次追加含半条）→ 增量结果 == 完整扫描（集合一致、无重无漏、顺序一致），`seen.len()=8`；C6 `measure.ps1` 3 轮 **6→0→6 + 同 PID**，另采到**中间态 6→2→0**（约 1.2 s 内）；UIA `verify-ui.ps1` open/reopened 均 0→2；文件变化→界面更新 **156 / 24 / 22 ms**（与 Lead 的 173 ms 同量级，证实 P0.md「约 1 秒」是脚本写死的等待上限、非测量）；按 P0-11 逐条核对 D-1..D-5 与 E-1..E-8 **均已改到位**（并自己实测 D-1 的窗口标题 `AgentDeck P0 — 目录监听失败：文件系统通知异常`）；workflow 两个假设也验了（无参 `rustup toolchain install` 确实读 `rust-toolchain.toml`；`checkout@v7.0.1` / `setup-node@v7.2.0` 的 tag 真实存在） | **附 4 条低危建议 N-1..N-4（都不阻断）**：N-1 `ci.md` 的 rustup 步骤与 workflow 不一致（已由 Lead 按实际 workflow 改正）；N-2 `measure.ps1` 的 `WebViews>0` 断言偏松；N-3 `verify-ui.ps1` 缺失败路径断言；N-4 `measure.ps1` 关窗失败时诊断不清（复核实测：直接 `pwsh -File measure.ps1` 3/3 正常，`Start-Job` 载体偶发「关不掉窗」→ 属测量载体不稳定，非产品缺陷） |
| 复核意见修正（P0-11） | 见 `src-tauri/P0.md` §「P0-11 复核修正」 | 已处理（Lead 复跑确认） | D-1/D-2 → 监听/发送失败在原生窗口标题显示「AgentDeck P0 — 目录监听失败：…」，重建时重新显示，未改 IPC 契约；D-3 → 未知版本明确报 `unsupported schema version: 3` 并断言版本与旧行不变；D-5 → 创建前解析校验目标、补入口类型/源目录仅原哨兵/重复解除拒绝断言；E-2/E-4 加「GNU+Zig 是历史记录」标注；E-8 落盘 `verify-ui.ps1` + `verify-ui.stdout.txt` | Lead 复跑：`cargo test --locked` **5/5**、**`check.ps1` 全流程 exit 0**（fmt→test→clippy→生成哈希→npm ci→build→release）。失败路径实测：`AGENTDECK_P0_FIXTURE` 指不存在目录 → 标题显示监听失败（未注入运行期 notify/emit 异常） |
| 工具链版本固定（P0-12） | `src-tauri/rust-toolchain.toml` | 通过（Lead 复跑确认） | `channel = "1.100.1"`、`profile = "minimal"`、`components = ["rustfmt","clippy"]`、`targets = ["x86_64-pc-windows-msvc"]`；`rustup show` 显示 active toolchain = `1.100.1-x86_64-pc-windows-msvc`，**active because: overridden by …\src-tauri\rust-toolchain.toml** | Lead 在该固定工具链下复跑：`cargo test --locked` **5/5**、`cargo fmt --check` exit 0、`cargo clippy --locked --all-targets -D warnings` exit 0。补上复核 C1 第③条缺口（版本原来只写在文档里） |
| 基础 CI（D42） | `.github/workflows/p0-checks.yml` + `docs/refactor/ci.md` | **通过（本机对等）** — 产品负责人裁定 Q4：接受「本机对等验证 + workflow 已落盘」即满足本条；**真实 Actions 运行 = 未运行**（未 push，事实保留） | 触发 push + pull_request；`runs-on: windows-latest`；`shell: pwsh`；步骤：checkout → **无参** `rustup toolchain install`（读 `src-tauri/rust-toolchain.toml`，并断言 `rustc 1.100.1`）→ setup-node 24.22.3（npm cache 指向 `src/package-lock.json`）→ `pwsh -NoProfile -File src-tauri/check.ps1` | Lead 审阅 + 复核验证：**直接复用 check.ps1**（本机与 CI 同一条路），版本 pin 单一来源，**未写本机特有路径**；YAML 结构合法已解析。**未运行：没有任何一次真实 GitHub 运行记录**（本会话无推送授权）→ 裁定见 `decisions.md` Q4 / R12；**P0 之后第一项待办：推仓库跑一次并留运行记录** |

## 环境探测事实（Lead 在临时目录的隔离探测，**不作为新工程验收证据**）

用于给 §10「Windows 目录链接权限及客户端是否识别」提供本机边界事实，探测目录 `%TEMP%\link-probe`，不涉及项目代码与真实客户端数据：

| 探测 | 命令 | 结果 |
|---|---|---|
| 目录 junction 创建 | `mklink /J <link> <src>` | 通过，链接可读（`<link>\a.txt` 存在） |
| 目录符号链接创建 | `mklink /D <link> <src>` | **失败**：「You do not have sufficient privilege to perform this operation」；本机未开启开发者模式（`AppModelUnlock\AllowDevelopmentWithoutDevLicense` 为空），当前令牌也无 `SeCreateSymbolicLinkPrivilege` |
| 解除 junction 不删源 | `rmdir <junction>` | 通过，源目录内容仍在，链接已移除 |
| 递归删除是否穿过 junction | `Remove-Item -Recurse -Force <junction>` | 未穿过：源文件仍在，链接已移除（仍须在实现中以显式链接解除实现，不能依赖这一行为） |

推论（经架构原型确认，已写入 `src-tauri/P0.md`「非管理员目录链接」实测）：首期 Windows 上可用的是 **junction**（无需特权），符号链接需要管理员或开发者模式；权限受限时有显式失败路径（返回 `PermissionDenied`、不留入口、源不变），**未静默降级为复制**——符合 §10「未验证前不得自动改为复制」。

架构复跑（同名实测，独立于 Lead 的探测）：`Admin=False` / `SymlinkPrivilege=False` / `AllowDevelopmentWithoutDevLicense=`（空）；`mklink /J` 成功且 `LinkType=Junction`、目标正确、入口可读哨兵；`[IO.Directory]::Delete(entry,$false)` 解除后 `entry=False source=keep`；`mklink /D` 退出码 1「You do not have sufficient privilege」，无入口残留。

## 性能基线（Lead 补测，2026-12-19）

环境：Windows 11 家庭版 10.0.26300 / Ryzen 7 8845H（16 逻辑处理器）/ 31.3 GB / WebView2 159.0.4402.55。
构建：`cargo build --locked --release --features custom-protocol`，产物 `agentdeck-p0.exe`（11.1 MB）。空数据、单窗口、隔离临时目录（`TEMP`/`AGENTDECK_P0_WEBVIEW`/`AGENTDECK_P0_FIXTURE` 均在 `src-tauri/target` 下）。
方法：Release 应用以 PowerShell 后台作业启动（本机直接 `Start-Process` 会被「打开文件 - 安全警告」对话框阻塞；与产品行为无关，属测量环境问题）；界面文本经 Windows UI Automation 读取该窗口的 Text 控件。

| 指标 | 测量 | 结果 | 判读 |
|---|---|---|---|
| 冷启动 → 主窗口出现 | 3 轮 | 2398 / 1709 / 1892 ms（中位 1892 ms） | 参考值（正式门槛只对「至可操作」定） |
| 冷启动 → 可操作 | 3 轮（页面读到 Rust 往返结果 `AgentDeck P0`） | 3727 / 3031 / 3056 ms（中位 3056 ms） | **正式门槛 ≤4 秒（产品负责人 2026-12-19 裁定：整体按实测调整初步预算）→ 达标**（最大 3727 ms） |
| 空闲 CPU（窗口开，30 s） | 1 轮 | 0.156 CPU 秒；占全部 16 核 **0.033%**，占单核 0.52% | **正式门槛：整机百分比 ≤0.5% → 达标**（0.033%）。产品负责人 2026-12-19 裁定 Q3；单核占比仅记录、不作门槛 |
| 空闲 CPU（关窗常驻，6 s） | 1 轮 | 0 CPU 秒（0%） | 达标（整机口径 ≤0.5%；也是 0） |
| 文件变化 → 界面更新 | 1 轮 | **173 ms** | §7 初步预算「≤2 秒」：达标。**独立复核另测：156 / 24 / 22 ms**（25 ms 轮询）——同量级，证实 P0.md「约 1 秒」是脚本写死的等待上限、不是测量 |
| 窗口内存（含 WebView2） | 架构 MSVC 三轮（PID 52204/51992/47512） | 工作集 392.19–404.38 MiB / 私有提交 187.39–193.23 MiB | **§7 初步预算 180 MB 已被正式门槛取代**：产品负责人裁定 Q1 = **工作集口径 ≤420 MB** → 实测 404.38 达标（余量 ~15.6 MiB）。私有提交不作门槛 |
| 窗口内存（**独立复核实测**，同日 10:22 三轮） | 复核 `measure.ps1` 3 轮（PID 5308/34244/14964） | 工作集 351.62–356.66 MiB / **私有提交 161.70–176.75 MiB** | **同为人空样本、同机：私有提交落到 180 以内**。→ 同一口径在不同次测量间有 ~30 MiB 波动（**跨 180 线**），门槛判断需留余量或看分位数（见 decisions Q1） |
| 关窗常驻内存 | 架构 MSVC 三轮 + 复核三轮 | 工作集 24.96–27.82 MiB / 私有提交 5.07–5.35 MiB | 达标（≤80 MB） |
| WebView2 释放中间态 | 复核自写 50 ms 步长采样 | `open 6` → `close+79ms 2` → `+1615ms 0`（约 1.2 s 内完成）；另一次 200 ms 采样在 `close+217ms` 已为 0 | 确认释放确实发生（不是数不到） |
| Windows 事件循环重建 | 架构 MSVC 三轮 | WebView2 子进程 6 → 0 → 6，PID 不变 | 通过（D35 释放与重建） |

> 早期 GNU+Zig 环境另有 3 轮（工作集 402–406 MiB / 私有提交 189–194 MiB / 常驻 28.5–29.0 MiB）。两套环境量级一致；decisions R7 已统一到 MSVC，**正式口径以 MSVC 三轮为准**。

**口径提示**：工作集是进程树各项之和，WebView2 共享页会被重复计；私有提交更硬。**产品负责人已裁定 Q1：「正常窗口内存」= 工作集（含 WebView2）为口径、门槛 ≤420 MB**（见 `decisions.md` R13）。私有提交数值保留在本表供参考，**不作门槛**。⚠️ 420 若按十进制 MB（=400.5 MiB）读，404.38 那轮会略超 → P7 复测前须确认同一单位口径。

**未测（无对象或需后续阶段）**：安装包大小（P7 才有打包）、托盘唤起（P6）、已索引搜索与常规页面切换（P1 之后才有列表/页面）、真实数据规模下的内存。

## 网络可达性复查（2026-12-19，Lead）

复核报告（review-p0.md E-5）指出 `toolchain.md` 写的「aka.ms / crates.io / github.com 不可达」与实测不符。Lead 亲自复查：

```
curl -sS -I https://aka.ms/vs/17/release/channel            -> HTTP/1.1 200 Connection Established（GET 301）
curl -sS -I https://static.rust-lang.org/dist/channel-rust-stable.toml -> 200（GET 200，9 KB）
curl -sS -I https://github.com -> 200 ; curl -sS -I https://crates.io -> 200
```
带/不带 `--noproxy`、带/不带 `--ssl-no-revoke` 都能通。

**结论**：12-18 观测到的「直连 TLS 握手失败」**现在已不能复现**，很可能是当时的瞬时网络状态（代理进程已退出但 HTTPS_PROXY 仍指向它）。**已选方案不依赖这一假设**：官方组件已落地 `%USERPROFILE%\.msvc-toolchain`，不需要再联网。
**更正**：`toolchain.md` 中「aka.ms 被阻断是根因」「网络不可达」等表述需按本节更新（该文件归开发维护，已派工修正）。

## 环境故障与处置记录

| 时间 | 故障 | 处置 | 验证 |
|---|---|---|---|
| 2026-12-18 | 工作区 `D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie` ACL 缺当前用户 WRITE_OWNER，沙箱授权失败（`SetNamedSecurityInfoW failed (Win32 5)`） | 运行官方诊断脚本，补齐当前用户完全控制权限（未改文件内容、未改所有者） | 复核 `writeDac:true, writeOwner:true`，重试原操作成功；恢复命令见 `D:\Code\AgentDeck\.acl-recovery\acl-backup-1f4de33effb64d9ea3660612d8e7956b.json.ps1` |




## P1 框架与视觉（产品负责人已签收）

**状态**：产品负责人于 2026-12-19 明确签收 P1。P2 已获授权启动。验收人：**产品负责人**。
**P1 通过条件**（§8.2）：可运行三栏布局，验证拖动、主题、中英文、窗口缩放、启动与状态恢复，固定样本仅用于交互演示。

| 验证项 | 结果 | 证据 |
|---|---|---|
| F10 三栏 + 切资源不跳页 | 通过：Skills/Plugins/MCP 三栏、筛选、空态、选择详情更新及路由保持已独立复测 | 20 格 × 5 页矩阵与 `work/review-p1/follow-up-2026-12-19-reviewer-keyboard-final/`；详见 `review-p1.md` |
| F11 拖动改宽 + 缩放后可用 | 通过：两端 clamp、640/800 命中与拖动、缩放后再拖及跨进程宽度恢复均已验证 | Playwright 27/27；真实 WebView LevelDB `ui.listWidth=356`；分隔条键盘方向/Home/End 断言通过 |
| F12 首进总览 / 重开恢复 | 通过：真实 WebView 两个不同 PID 间恢复路由、筛选、选择与宽度；普通关窗和 `--cycle` 生命周期均按预期释放 WebView | 审查 profile PID 44320→33480；架构另用全新 profile 验证无参关窗 6→0 后退出、`--cycle` 首关释放并同 PID 重建 6 个、二关退出。证据见 `review-p1.md` 及 `src-tauri/target/p1-cycle-followup-a0423ca9a8bf4132960f4714617625b9/`。旧 PID 44320 argv 未记录，不能解释该次 5 秒存活 |
| F13 浅/深/跟随系统 | 浏览器动态验证通过；真实 WebView 暗色主题偏好跨进程恢复未单独量测（非阻塞遗留） | 20 格矩阵含 `data-theme` 与 computed background；固定主题覆盖反向系统主题通过 |
| F51 中/英 + 跟随系统 | 浏览器动态验证通过；真实 WebView 语言偏好跨进程恢复未单独验证（非阻塞遗留） | zh/en 矩阵、系统语言与设置切换测试通过；完整证据见 `review-p1.md` |
| F9 §3 视觉验收 | 通过：V1.1–V1.17 与 B1–B10 均有结论；完整键盘焦点遍历仍为非阻塞未验证项 | `review-p1.md` 的 V/B 表、70 场景 spacing 统计、20 格 × 5 页截图及 630/600px 补验 |
| 演示样本「仅交互演示」 | 通过：合成样本集中、资源页与总览有明显中英文标注；不作为真实发现/解析/用量证据 | `src/features/resources/demo.ts`；每格资源页矩阵断言；D1–D7 见 `review-p1.md` |

**开发验证**：在 docs/refactor/toolchain.md 所述 MSVC 环境下，`pwsh -NoProfile -File .\check.ps1`（工作目录 `src-tauri`）exit 0，覆盖 fmt、cargo test、clippy、绑定导出比对、npm ci、前端 build 与 release build；`npm.cmd --prefix src ls --depth=0` exit 0；Vitest 4 文件/26 tests、Playwright 27/27、独立 `npm run build` 均通过。开发的完整记录由 report_id iimgorbfd022n3mfpg502esu 和 `src/test-results/p1-dynamic-validation/check-ps1-transcript.txt` 支持。

**审查独立验证**：单测 26/26、Playwright 27/27；20 格 × 5 页共 100 张矩阵图，截图与日志在 `work/review-p1/independent-run-2026-12-19/`。真实 Tauri WebView 使用隔离 profile `src-tauri/target/p1-review-20261219-reviewer-htscfl`，PID 44320→33480 后恢复 `ui.page=skills`、query/selection `query-plan`、`ui.listWidth=356`；日志、恢复断言和截图路径见 `docs/refactor/review-p1.md`。审查没有独立运行 npm ci、build 或 check.ps1。

**P1-4 最终结论**：`docs/refactor/review-p1.md` 最终结论为“通过”。主题 radio 方向键问题已修复并由审查独立复测；V1.10、630/600px 导航、Plugins/MCP 交互及分隔条键盘边界均有证据。完整键盘焦点遍历、真实 WebView 暗主题/语言偏好跨进程恢复仍未单独验证，作为限制披露；不阻塞本次 P1。产品负责人已签收，P2 启动。

## P2 发现与识别（✅ Lead 2026-12-24 验收通过，附范围限制；未启动 P3）

**启动依据**：产品负责人已明确签收 P1，并授权按样板先行提案启动 P2。正式设计 `design.md` §8.2 要求先完成 Codex Skills 端到端样板并独立审查；审查通过后才能扩展其余客户端。

**当前任务状态**：P2-1 Codex 样板、P2-3a 登记契约、P2-3b Claude/Harness 适配模块、P2-3c 多客户端接线/原生 E2E、P2-3d 手工登记 UI 均已通过各自范围的独立审查。P2-4 已启动只读官方格式与样本调研，尚未开始实现；P2 阶段总体仍进行中。

### P2-3a 多客户端登记/适配契约（独立审查通过）

实现来源：Astra 报告 `itan8c2m5qbajihb6gl07hjk`。Rust 命令和生成绑定使用必填 `registerAgent(client, root)`；客户端 ID 区分 Codex、ClaudeCode、DeepSeekHarness；未接入客户端明确返回 UnsupportedClient。Codex 文件身份/摘要 helper 已抽取并保持回归行为。

独立审查：`docs/refactor/review-p2-client-contract.md`，结论通过共享登记契约与 Codex 回归。审查独立验证 Rust 19/19、fmt、Clippy、build、绑定哈希一致、Vitest 27/27、前端 build 和隐藏 WebView2 → Tauri → SQLite IPC。未覆盖项：Unix 文件身份分支仅静态复核；Claude/Harness 解析与配置状态未实现；运行时 Unknown 输出未覆盖。通过结论不外推至 P2-3b 或 P2 全阶段。

### P2-3b Claude Code 与 DeepSeek Harness Skills 适配（适配模块独立审查通过）

Sol 报告：`u1obpb378bc0li9aqli1qba1`。两个客户端的本地 Skills discover/scan 适配器、测试及 `p2-client-capability-matrix.md` 已交付。Windows 隔离合成样本；未运行真实客户端二进制，也未覆盖项目来源、其他资源、IPC/SQLite 聚合、Vue 或客户端 E2E。fmt、Clippy、debug build 通过；Rust 25/25（含 6 个适配测试），证据目录 `src-tauri/target/p2-sol-20261220-adapters-1/`。

独立审查：`docs/refactor/review-p2-client-adapters.md`；动态复测：`docs/refactor/review-p2-client-adapters-recheck.md`。适配模块与能力矩阵静态审查通过；按 `toolchain.md` §6 配置隔离环境后，Rust 25/25、跨 parser 专项 1/1、fmt、Clippy、debug build 均 exit 0。因此 P2-3b 本地适配模块验收通过。未覆盖客户端二进制、IPC/SQLite/Vue/E2E，不能外推为整条客户端接入或 P2 完成。

审查结论区分模块验收与共享接线：Claude/Harness 独立解析，不误用 Codex 缓存；同一物理文件可得到 Claude Normal、Harness Invalid。该差异不阻断本地适配模块，但当前 SQLite 对同一 Resource ID 只保存一份 Summary，且现有 Codex cache 不记录 parser 来源，**阻断共享扫描接线**。最低要求是顺序无关的 Summary 选择、Codex 对来源不明缓存重新解析，以及覆盖 agent 顺序/旧快照来源/刷新重开的同文件多客户端 SQLite 回归并保留全部 Binding。审查未要求公开 schema 变更；Astra 当前进行 P2-3c 最小共享实现，完成后独立复核。

### P2-3c 多客户端共享扫描与 SQLite 接线（独立审查通过）

Astra 报告 `ujep257rtsd1ttlm4ctiz6x6`：共享扫描已连接三客户端发现/解析；摘要按 Codex → Claude Code → DeepSeek Harness 固定优先级选择；私有缓存保存 parser 来源，Codex 只复用明确来自 Codex 的同物理 ID+摘要。无公开 binding 或 schema 变更。开发自测 Rust 27/27、fmt/Clippy/debug build 及隔离隐藏原生探针通过。

Sol 更新了 `src/tests/e2e/codex-native.mjs` 和能力矩阵。隔离原生 E2E 验证三个客户端默认根、显式同根登记、身份/Binding 分离、共享 Skill 三条 Binding、SQLite 重开后六实例与三条共享关联、9 对源清单完整性；`node --check`、E2E 和 `cargo build --locked` 均 exit 0。证据目录 `src-tauri/target/p2-3c-20261220-sol-e2e-1/`。

独立报告：`docs/refactor/review-p2-multiclient-wiring.md`，结论通过本节限定范围。审查运行 fmt、Rust 27/27、Clippy、debug build、`node --check` 和更新后的隐藏 WebView2→Tauri→SQLite E2E，全部 exit 0。明确未覆盖真实客户端、项目/Plugins/MCP、Unix 动态、Release 和 Vue 手工登记表单。因此 P2-3c 后端与原生集成通过，F15 多客户端手工 UI 仍待 P2-3d；不外推整个 P2。

### P2-3d 多客户端手工登记界面（独立审查通过）

Sol 报告 `r6gkx3ctk1w6jl2uxp1o8v0s`：界面可显式选择 Codex、Claude Code、DeepSeek Harness 并登记同一根；实例筛选保持按稳定 ID。成功/错误文案、参数和过滤覆盖中英文单测。Vitest 29/29、vue-tsc/build、Rust build 和更新后的隐藏原生 E2E 全部 exit 0，证据位于 `src-tauri/target/p2-3d-20261220-sol-ui-1/`。首次 Vitest 28/29 的翻译键重复已修复并全量复跑通过。独立审查待完成；真实客户端、非 Windows、Release 和完整浏览器视觉矩阵未运行。

独立报告 `docs/refactor/review-p2-client-registration-ui.md` 通过；审查独立验证 UI/i18n/unit 和真实隐藏原生表单集成，未发现本轮阻断问题。结论仍不外推至 P2-4 或整体 P2。

### P2-4 Plugins/MCP 与共享来源/范围契约（按已批准 R18 推进）

Luna 唯一新增报告 `docs/refactor/p2-4-research.md`，只读核对三客户端 Skills/Plugins/MCP 格式、身份、来源/范围证据、模型缺口及实现边界；未读真实配置、未运行客户端或 MCP，没有代码/fixture/公共契约变更。

产品负责人已在 `decisions.md` R18 批准范围：F19 资源项目筛选归 P2，项目根限显式登记/客户端明确提供；只解析有明确来源证据的本地静态资源；未安装 marketplace catalog 独立呈现，不伪装成 installed Plugin；插件 owner 只由明确 manifest/记录关联；配置优先级不完整时 Unknown；远端/synced/runtime 来源不进入 P2。F19 项目用量归属仍为 P5，design.md 阶段列原文未改。

Astra 首轮 P2-4a 独立审查 `docs/refactor/review-p2-4a-contract.md` 退回；修复由 Luna 在 `review-p2-4a-recheck.md` 和 `review-p2-4a-proof-recheck.md` 分两轮独立复审通过。第二轮确认显式登记签发 ProjectProof、replace 只接受已登记根、v2/v3→v4 迁移/失败回滚、MCP map member 原名及敏感 value 隔离。独立验证 Rust 38/38、fmt/build、production Clippy、npm build、绑定导出/hash 和 reviewer probes 均通过。第二轮 `all-targets` Clippy 的 Claude parser 顺序错误已由 Sol 本轮移走，Sol 报告的最终 all-targets Clippy exit 0 待独立复核。

Sol 已交付 P2-4b 三客户端静态 parser slice，Codex manifest R1 已独立通过。Astra backend 接线由 Luna 在 `review-p2-4b-backend-wiring.md` 通过（44/44 incl. reviewer probe、fmt、all-target Clippy、debug build；限 backend）。Sol 库存 UI 的 `listProjects()` 竞态修复由 Luna 在 `review-p2-4b-inventory-ui-recheck.md` 通过；Vitest 35/35、vue-tsc/Vite build 和 reviewer probes 2/2 通过。隐藏 WebView2→Vue→Tauri IPC→SQLite E2E 由 Luna 在 `review-p2-4b-inventory-native.md` 限定范围通过；一次 CDP 启动超时未复现，根因未知。F46 核心样板由 Astra 交付并经 Luna 在 `review-p2-4c-f46-owner-edges.md` 限定范围通过（Rust 44/44、fmt/check/Clippy/build、两项 reviewer probes）；F46 UI 由 Sol 交付并经 Luna 在 `review-p2-4c-f46-ui.md` 限定范围通过（冻结哈希、增量 Vitest 2 tests、一次 native E2E exit 0）。P2-5 Codex 登记项目 Skills 核心样板、Claude/Harness 扩展均由 Luna 在各自报告中限定范围独立通过：三客户端只读显式登记根下有明确格式证据的本地路径，Sol 扩展的定向 Rust 1/1、vue-tsc、构建与隐藏原生 UI→IPC→SQLite E2E 通过。P2-5 不覆盖未登记/父级/嵌套项目、runtime/remote/synced/managed 等来源，不外推整体 P2 完成。F18 Skills compare core、用户快照 UI 与 Project Skills inventory UI 均由 Luna 在各自报告中限定范围独立通过。R19 已批准本地已安装 Plugin 与脱敏 MCP 比较、排除未安装 Catalog；Astra 的 Plugin/MCP 投影 core 已冻结等待独审，测试 3/3、debug build、rustfmt 和绑定复导通过，敏感 sentinel 未出现在日志。P2 整体尚未验收。

### P2-6 Project Skills UI 独立复核通过（限定范围）

Sol 报告 `rzk4cttp6me739o1ticiifho`：Project Skills inventory 使用已登记 project scope 的真实 Resource IDs 调用比较，保留 Binding ID 用于回到副本详情；定向 13/13、vue-tsc、node check、离线 build 和隐藏原生 compare E2E 通过，26 项源清单不变。Luna 报告 `review-p2-6-f18-project-ui.md` 独立复核通过；尚未外推为全 F18。产品负责人已追加 R19：接下来比较实际安装 Plugin 和脱敏 MCP；uninstalled Catalog 不比较。

### P2-6 R19 Plugin/MCP compare core 独立审查退回

Luna 报告 `docs/refactor/review-p2-6-f18-plugin-mcp.md`：freeze 哈希、定向 Rust 3/3 与 rustfmt 通过；已覆盖真实 Resource IDs、安装记录/manifest/profile 复核、Catalog 拒绝、只读和 MCP 原始 sentinel 基础隔离。未声明 Plugin package 文件变化会产生相同投影和空差异；MCP 同 transport 下的 command/URL/env/header/token 变化也被忽略，现有测试把两种凭据值替换后的完整结果断言相同。R19 的已安装 Plugin 比较和脱敏 MCP 差异因此未达成。修复后需按报告重跑最小正反例、哨兵/零写入检查，再由 Luna复核；不改 R19 范围。

### P2-6 R19 Plugin/MCP compare core 独立复审通过（限定范围）

Luna 报告 `docs/refactor/review-p2-6-f18-plugin-mcp-recheck.md`（证据 `work/review-p2-6-f18-plugin-mcp-recheck-luna-20261223-1/`）：三项冻结哈希（`compare.rs`、`inventory/comparison.rs`、`inventory/comparison/private.rs`）验证前后均匹配；`rustfmt --edition 2024 --config skip_children=true --check` exit 0；`cargo test --offline --locked native_compare_ -- --nocapture` exit 0（6 passed / 50 filtered）。R1 安装 Plugin 普通文件投影（含未声明及二进制、越根链接 `InvalidRoot`）与 R2 MCP 仅内存字段级脱敏差异（同 transport 改 command/URL/env/headers/authorization/token/args/未知字段）均闭合；四类哨兵原文及 SHA-256 在日志中 0 命中；`db.total_changes()` 不增；Catalog 仍拒绝。未覆盖全量 Rust/Clippy/前端/UI/E2E。重要约束：私有差异不进入公开 `CopyVersion`，`changes` 非空时两侧版本可能相同，UI 必须以 `changes` 展示差异。已解锁 Sol 实现 R19 Plugin/MCP compare UI。

### P2-6 R19 Plugin/MCP compare UI 交付与独立复核通过（限定范围）

Sol 交付 R19 Plugin/MCP compare UI，冻结 6 文件（`work/p2-6-f18-plugin-mcp-ui-sol-20261224-1/frozen.csv`）：`Inventory.vue`、`SkillComparison.vue`、`translations.ts`、`inventory.spec.ts`、`inventory-native.mjs`、`p2-client-capability-matrix.md`。`src-tauri/**` 44 项 SHA-256 不变，`src-tauri/target` 不存在。开发首次 `--compare-plugin-mcp` 因 `/` vs Windows `\` 断言差异 exit 1（保留），修正后补跑 exit 0。

Luna 独立复核报告 `docs/refactor/review-p2-6-f18-plugin-mcp-ui.md` 结论 **通过**（证据 `work/review-p2-6-f18-plugin-mcp-ui-luna-20261224-1/`；首轮因缺 Vitest `--config` 与 cargo PATH 受阻，补齐命令后完成）：验证前后 6 项冻结哈希全匹配；`node --check`、`vue-tsc --noEmit`、定向 Vitest（3 文件 / 22 测试）、隔离 MSVC `cargo build --offline --locked` 和单次 `--compare-plugin-mcp` 隐藏原生 WebView2 E2E 均 exit 0；确认 Plugin 私有文件差异（四公开摘要相同）、同内容控制、Changed 清 diff、Catalog 无比较入口、MCP Stdio/Http 脱敏比较、源 SHA-256/size/mtimeNs 不变、外部请求 0、私有合成值及其 SHA-256 零命中。未覆盖 Release、非 Windows、完整视觉矩阵；插件提供 Skills 比较未接线，单独披露。

### P2 F20 / F21 / F22（关联 F39）Inventory UI 缺口补齐与独立复核通过

Sol 冻结 4 文件（`work/p2-f20-f21-f22-sol-20261224-1/frozen.csv`）：`Inventory.vue`、`translations.ts`、`inventory.spec.ts`、`inventory-native.mjs`。开发首次 `--preferences-and-origins` 因按钮名误写 exit 1（保留），修正后补跑 exit 0。

Luna 独立审查报告 `docs/refactor/review-p2-f20-f21-f22.md` 结论 **通过**（证据 `work/review-p2-f20-f21-f22-luna-20261224-1/`）：验证前后 4 项冻结哈希全一致；Vitest `inventory`/`translations` 2 文件 / 21 测试、`vue-tsc --noEmit`、`node --check`、隔离 MSVC `cargo build --offline --locked` 与单次隐藏原生 `--preferences-and-origins` E2E 均 exit 0；验证偏好切换/筛选/刷新重启、SQLite `preferences`/`local_entries` resource key 与 origin、Catalog 排除、Built-in 默认排除与显式可见、源 SHA-256/size/mtimeNs 不变、外部请求 0、哨兵原文与 SHA-256 零命中；`src-tauri/**` 无修改、`src-tauri/target` 不存在。

### P2-6 F18 插件提供 Skills 比较 UI 交付与独立复核通过

按用户 2026-12-24 要求补齐插件提供 Skills 比较 UI。Sol 冻结 4 文件（`work/p2-6-f18-plugin-skills-ui-sol-20261224-1/frozen.csv`）：`Inventory.vue`（生产代码仅放开 `comparisonKind` 条件）、`inventory.spec.ts`、`inventory-native.mjs`（新增 `--compare-plugin-skills`）、`p2-client-capability-matrix.md`（矩阵内仍保留“待复核”快照字样，实际结论以本报告为准）。

Luna 独立审查报告 `docs/refactor/review-p2-6-f18-plugin-skills-ui.md` 结论 **通过**（证据 `work/review-p2-6-f18-plugin-skills-ui-luna-20261224-1/`）：验证前后 4 项冻结哈希一致；定向 Vitest `inventory.spec.ts`（17/17）、`vue-tsc --noEmit`、`node --check`、隔离 MSVC `cargo build --offline --locked` 与单次隐藏原生 `--compare-plugin-skills` E2E 均 exit 0；覆盖三份插件 Skill 路径、实际行差异与 SHA-256、F46 `owner` 按钮、同内容无差异、`Changed` 清理、源 SHA-256/size/mtimeNs 不变、外部 HTTP 请求 0、哨兵原文及 SHA-256 零命中；`src-tauri/target` 不存在、`src-tauri/**` 无改动。

### P2 阶段验收汇总（Lead，2026-12-24）

对照 `design.md` §2/§8.2、R18/R19 与 D44：
- **通过范围**：F1、F3、F14–F17（资源部分）、F18（R19 全部视图：用户 Skills 快照、Project Skills、插件提供 Skills、已安装 Plugin、脱敏 MCP；Catalog 不比较）、F19（R18：三客户端登记项目 Skills + Codex/Claude 登记项目 MCP）、F20（7 类本地来源契约与 UI）、F21（默认隐藏 `Builtin`/`CacheOnly`、可筛选、`Disabled` 可见）、F22（自制标记独立来源、刷新重启保留）、F39（收藏持久化与快捷筛选）、F46（组件与 owner 双向导航）。
- **关键独立报告**：`review-p2-prototype-round4.md`、`review-p2-client-contract.md`、`review-p2-client-adapters-recheck.md`、`review-p2-multiclient-wiring.md`、`review-p2-client-registration-ui.md`、`review-p2-4a-recheck.md`、`review-p2-4a-proof-recheck.md`、`review-p2-4b-parser-recheck.md`、`review-p2-4b-backend-wiring.md`、`review-p2-4b-inventory-ui-recheck.md`、`review-p2-4b-inventory-native.md`、`review-p2-4c-f46-owner-edges.md`、`review-p2-4c-f46-ui.md`、`review-p2-5-codex-f19.md`、`review-p2-5-claude-harness.md`、`review-p2-6-f18.md`、`review-p2-6-f18-ui.md`、`review-p2-6-f18-project-ui.md`、`review-p2-6-f18-plugin-mcp-recheck.md`、`review-p2-6-f18-plugin-mcp-ui.md`、`review-p2-f20-f21-f22.md`、`review-p2-6-f18-plugin-skills-ui.md`。
- **明确限制 / 未覆盖（不得冒充已通过）**：① `Managed` 来源属 P4，远端/synced/runtime 不纳入 P2；② 未运行真实客户端程序（Claude/Harness 实际加载与版本未验）；③ Harness 项目根、ClientRecord issuer、Claude/Harness Catalog 自动定位、`CacheOnly` 生产定位器、内联 MCP/默认目录推断 owner、Commands/Hooks 独立管理未覆盖；④ 验证限 Windows/MSVC debug + 合成 fixture，未覆盖 Release、非 Windows、完整视觉矩阵；⑤ 2026-12-21 `cargo clean` 移除旧 `src-tauri/target`，历史 target 内日志失效，新证据均位于 `work/`；⑥ 真实 GitHub Actions 未运行（无推送授权）。
- **结论**：P2 按已批准范围与上述披露限制全部通过（验收人：Lead）；产品负责人已于 2026-12-24 批准启动 P3（R20）。

## P3 安全修改（✅ Lead 2026-12-24 验收通过，附范围限制；未启动 P4/P5）

### P3-1 核心独立审查（R2 通过，限定核心范围）

Astra 首轮冻结 10 文件（`work/p3-1-astra-20261224-1/frozen.csv`），`fmt`、64/64 Rust、`clippy -D warnings`、双次 `--export`（`5339ADA5…89BA`）均 exit 0。Luna 首轮 `docs/refactor/review-p3-1-core.md` 退回唯一阻断：`preview_restore` 缺可呈现差异与敏感配置脱敏。

R1（`work/p3-1-astra-repair-1/frozen.csv`）复用 `compare::changes`、仅 `.md` 返回明文行差异、非 Markdown 逐行掩码并拆出只读 `backup::location()`；67/67 Rust、`fmt`、`clippy -D warnings`、双次 `--export`（`55537F28…C85A`）通过。Luna 在 `docs/refactor/review-p3-1-core-recheck.md` 再退回 1 项安全细节：敏感配置 `Preview.current_version` 仍返回全文 SHA-256。

R2（`work/p3-1-astra-repair-2/frozen.csv`，3 文件）将 `Preview.current_version` 改为 `Option<String>`，敏感预览返回 `None`（JSON `null`），Markdown 保留 `Some(current_version)`；内部 `external_change` 与 `ExternalConflict` 语义不变；`fmt`、10/10 定向测试、`clippy -D warnings`、双次 `--export`（`EBD7C508…FF8`）均 exit 0，两哨兵原文及 6 摘要零命中。Luna 最终报告 `docs/refactor/review-p3-1-core-r2.md` 结论 **通过**（复用 `work/p3-1-astra-repair-1/target`，日志在 `work/review-p3-1-r2-luna-20261224-1/`；`src-tauri/target` 不存在）。

**后续 P3-2 备注**：敏感配置目前预览不返回摘要，若 P3-3 UI 需对敏感配置执行 `force=true` 恢复，P3-2 应评估不透明并发令牌（避免暴露 unsalted 配置 SHA-256）；D 盘已按 R21 授权清理回收 103.81 GiB，P3-2 与 P3-3a 已并行启动。

### P3-3a 操作历史/备份/恢复冲突 + Codex Skill 启停与文本编辑 UI（独立审查通过）

Sol 冻结 5 文件（`work/p3-3a-sol-20261224-1/frozen.csv`）：`History.vue`、`Skills.vue`、`translations.ts`、`history.spec.ts`、`skills.spec.ts`；未修改 `src-tauri/**` 或 `bindings.ts`。Luna 独立审查报告 `docs/refactor/review-p3-3a-ui.md` 结论 **通过**（证据 `work/review-p3-3a-luna-20261224-1/`）：冻结 5 项哈希前后全匹配；Vitest 3 文件 / 21 测试、`vue-tsc --noEmit` 与隔离 Vite build 均 exit 0；确认脱敏预览 `null` 版本禁恢复、外部变更须显式勾选确认、`VerificationFailed` 显示 `backup_id`、Codex 启停先取 `bindingVersion` 并确认备份、非 Codex 明确不支持、编辑草稿保护与切换清理。`src-tauri/target` 不存在。未运行 Cargo/native E2E（留待 P3-3b）。

### P3-2 MCP 静态校验与安全保存 + HMAC 不透明并发令牌（独立安全审查通过）

Astra 冻结 9 文件（`work/p3-2-astra-20261224-1/frozen.csv`，绑定 SHA-256 `A5F21F7EC32883DDE65C18A8027A87EED9A0F2F200CB08AF593B43498A2E8C7C`）。Luna 独立安全审查报告 `docs/refactor/review-p3-2-mcp.md` 结论 **通过**（证据 `work/review-p3-2-luna-20261224-1/`，复用 `work/p3-1-astra-repair-1/target`）：`cargo fmt --check`、`cargo test --offline --locked`（72 passed）、`cargo clippy --offline --locked --all-targets -- -D warnings` 均 exit 0；确认 F48 纯静态校验不执行/联网/展开变量且仅返回脱敏字段、MCP 写入走 P3-1 安全管线且排除插件只读包与 Catalog、Windows CNG 随机 32 字节密钥单用户 DACL 保护与丢失拒重建、RFC 4231 HMAC 向量通过、纯读预览不创建密钥且 `current_version` 为 `null`、Claude/Harness 启停保持 `UnsupportedOperation`、三哨兵原文及 SHA-256 零命中。

### P3-3b + P3-3b-R1 最终独立审查（通过）

Sol 首轮冻结 7 前端/测试文件并跑 `p3-native.mjs` 时捕获 **1 处真实安全泄漏**：`skills.db` 命中 `original-config` 的未加盐 SHA-256（来自 `agents.data.controls.version` 与非 Markdown `toggle` 的 `operations` 版本字段）。Astra 在 **P3-3b-R1**（`work/p3-3b-r1-astra-20261224-1/frozen.csv`，9 项 Rust 文件）将 `controls.version`、非 Markdown 操作/冲突/验证失败版本及 Plugin/Catalog manifest 比较版本统一改为 `v1:` DB 密钥 HMAC-SHA256，保留旧 SHA 历史校验与仅缓存记录时密钥丢失拒重建；74/74 Rust、`fmt`、`clippy -D warnings` 与双次 `--export`（SHA-256 保持 `A5F21F7E…E8C7C`）通过。Sol 复编译后复跑 `p3-native.mjs` exit 0（14 产物 × 27 模式零命中）。

Luna 最终独立审查报告 `docs/refactor/review-p3-3b-final.md` 结论 **通过**（证据 `work/review-p3-3b-final-luna-20261224-1/`）：双冻结清单 16 项 SHA-256 前后全一致，`bindings.ts` 保持 `A5F21F7EC32883DDE65C18A8027A87EED9A0F2F200CB08AF593B43498A2E8C7C`；`cargo fmt --check`、`cargo test --offline --locked`（74 passed）、`cargo clippy --offline --locked --all-targets -- -D warnings`、`cargo build --offline --locked`、Vitest 5 文件 / 45 测试、`vue-tsc --noEmit`、隔离 Vite build、`node --check` 与单次完整隐藏原生 `p3-native.mjs` 均 exit 0；12 项日志/IPC/SQLite/console 产物独立扫描零命中（原/新 `config.toml` 全文 SHA-256 与三哨兵原文/SHA-256 均 0），pageerror=0、外部 HTTP 请求=0、`src-tauri/target` 不存在。

### P3 阶段验收汇总（Lead，2026-12-24）

对照 `design.md` §2/§6/§8.2 与 D44（P3 验收人：Lead）：
- **通过范围**：F4（Codex Skill 启停复读确认，Claude/Harness 显式 `UnsupportedOperation`）、F8（Markdown/JSON/YAML/TOML 校验保存与格式保留）、F23（启停/保存/外部冲突恢复前显式确认）、F24（受限 ACL 备份与备份失败中止）、F25（差异预览、敏感配置脱敏及 HMAC 令牌、外部变更阻断直接覆盖、恢复前自备份）、F26（每资源保留最近 10 份可用备份与 `Available`/`Missing`/`Corrupted`/`Expired`）、F48（MCP 纯静态校验、单字段/Raw 安全保存、不执行/联网/展开变量、脱敏审计）。
- **独立报告链**：`review-p3-1-core.md`（R0 退回）→ `review-p3-1-core-recheck.md`（R1 退回）→ `review-p3-1-core-r2.md`（通过）、`review-p3-2-mcp.md`（通过）、`review-p3-3a-ui.md`（通过）、`review-p3-3b-final.md`（通过）。
- **明确限制 / 未覆盖**：① 编辑器不自动读盘回传敏感原文（需用户粘贴完整内容或做既有单字段编辑）；② MCP 表单仅更新既有可精确定位字段，不做跨传输联动或多行容器重写；③ Claude/Harness Skill 无单一权威启停开关，保持 `UnsupportedOperation`；④ F27 批量启停/导入/分发属 P4（§2 表），P3 仅验证单条安全操作与错误语义；⑤ 验证限 Windows/MSVC debug + 合成 fixture（无真实客户端运行、Release、非 Windows、完整视觉矩阵）；⑥ 真实 GitHub Actions 未运行（无推送授权）。
- **结论**：P3 按已批准范围与上述披露限制全部通过（验收人：Lead）；产品负责人已于 2026-12-24 批准并行启动 **P4 托管分发** 与 **P5 用量分析**（R22）。

## P4 托管分发（✅ 产品负责人 2026-12-25 签收，附范围限制；R23）

### P4-1 托管库/分发/转托管/回收站边界/健康检查核心（R1 独立审查通过）

Astra 首轮冻结 10 文件（`work/p4-1-astra-20261224-1/frozen.csv`，84/84 Rust、`fmt`、`clippy -D warnings`、双次 `--export` `7D7FCF15…4EEB`）。Luna 首轮 `docs/refactor/review-p4-1-library.md` 退回 2 项阻断：`SHQUERYRBINFO` packed ABI（20B vs 24B）及 `unlink` 句柄未重验 junction target 竞态。Astra R1（`work/p4-1-astra-repair-1/frozen.csv`，3 文件）改为自然对齐 `#[repr(C)]` 24B（偏移 0/8/16，只读 `SHQueryRecycleBinW(D:)` HRESULT 0）并在同一持有 `OPEN_REPARSE_POINT` 句柄上经 `FSCTL_GET_REPARSE_POINT` 重验 `SubstituteName` 规范目标；86/86 Rust、`fmt`、`clippy -D warnings` 全过。Luna 增量复审报告 `docs/refactor/review-p4-1-library-recheck.md` 结论 **通过**（证据 `work/review-p4-1-r1-luna-20261224-1/`；真实 `IFileOperation` 端到端未运行，已如实标注）。已并行启动 **P4-2**（Astra）与 **P4-3a**（Sol）。

### P4-2 批量逐项结果/GitHub 离线核心/MCP 模板/插件能力边界（独立安全审查通过）

Astra 冻结 8 文件（`work/p4-2-astra-20261224-1/frozen.csv`，复用 SQLite v6、13 个新 IPC、绑定 SHA-256 `E58B685C26E0A276452EB7EBF802ACE4FB7F48CDACCF859724C96BB74CA9CCD5`）。Luna 独立安全审查报告 `docs/refactor/review-p4-2-core.md` 结论 **通过**（证据 `work/review-p4-2-luna-20261224-1/`）：冻结 8 项前后全一致；`cargo fmt --check`、`cargo test --offline --locked`（90 passed）、`cargo clippy --offline --locked --all-targets -- -D warnings` 均 exit 0；确认批量逐项结果无伪全局回滚、GitHub 离线快照校验/更新备份回滚且无网络返回 `UnsupportedNetworkTransport`、MCP 模板凭据分离且有损阻断 `LossyConversionBlocked`、插件原生操作诚实 `UnsupportedOperation`、6 组哨兵及摘要日志 0 命中。

### P4-3b P4-2 UI 集成与完整 `p4-native.mjs` 独立审查（通过）

Sol 冻结 5 文件（`work/p4-3b-sol-20261224-1/frozen.csv`），补齐 `UnsupportedNetworkTransport` 与全部 `TemplateError` 文案、集成批量逐项结果/GitHub 离线导入与更新预览/MCP 托管模板/插件能力边界。Luna 独立审查报告 `docs/refactor/review-p4-3b-ui.md` 结论 **通过**（使用锁定 P4-2 exe `DB17874C…CC3D`，证据 `work/review-p4-3b-luna-20261224-1/`）：冻结 5/5 匹配、Vitest 32/32、`vue-tsc --noEmit`、隔离 Vite build、`node --check` 与单次隐藏原生 `p4-native.mjs` 均 exit 0；external HTTP `[]`、pageerror `[]`、SQLite/持久化/日志哨兵及 SHA-256 零命中；`src-tauri/target` 不存在。

### P4 阶段验收结论（产品负责人 2026-12-25 签收，D44 / R23）

- **签收结论**：产品负责人已于 2026-12-25 明确签收 **P4 托管分发**（附下列已知范围限制）；与已通过的 P5 一起满足进入 **P6 桌面整合** 的阶段门（`design.md` §8.2）。

- **独立报告链**：`review-p4-1-library.md`（R0 退回）→ `review-p4-1-library-recheck.md`（通过）、`review-p4-2-core.md`（通过）、`review-p4-3a-ui.md`（TS7053 并入 P4-3b）→ `review-p4-3b-ui.md`（通过）。
- **已验证覆盖**：F2、F6（本地复制/已发现/新建/GitHub 离线快照）、F7（真实 NTFS junction 多实例独立分发与同句柄非递归安全解除）、F27（批量逐项结果无伪全局回滚）、F40（离线更新差异预览/受影响关联/备份回滚）、F41（单目录拖放识别与模式选择）、F42（原生转托管备份校验建链与失败保全）、F43（禁止 `Builtin`/未登记/永久删除降级）、F44（零写入健康检测与显式修复）、F45（市场 vs 已安装区分与 `UnsupportedOperation`）、F47（MCP 模板凭据分离、`${VAR}` 保留与有损阻断 `LossyConversionBlocked`）。
- **明确限制 / 未覆盖**：① 真实 Windows Shell `IFileOperation` 回收动作未端到端执行（避免触碰用户回收站，仅验 24B ABI、`SHQueryRecycleBinW(D:)` 只读查询、不可用注入和取消确认）；② GitHub 真实 HTTPS 下载因离线/无 HTTP crate 显式返回 `UnsupportedNetworkTransport`；③ 外部插件 CLI 未调用，F45 原生安装/更新/卸载诚实返回 `UnsupportedOperation`；④ 仅用户级目录型 Skill 可分发/转换/回收，Plugin 仅本地复制导入，MCP 模板仅用户范围且需唯一已索引原生配置；⑤ 动态验证限 Windows/MSVC debug + 合成 fixture。

## P5 用量分析（✅ Lead 2026-12-24 验收通过，附范围限制）

### P5-0 三客户端用量/会话/额度数据源只读调研（已完成）

### P5-1 用量增量游标/去重/清理边界/统计聚合/额度授权核心 + SQLite v7（独立审查通过）

Astra 冻结 10 文件（`work/p5-1-astra-20261224-1/frozen.csv`，绑定 SHA-256 `5E1C73AD2D3A0A9F3D2E0EF74B18B95A561B2DAD1D11EB71763607D53239CF73`；获批仅更新两处旧测试的 v7 降级夹具与版本号 `6→7`）。Luna 独立审查报告 `docs/refactor/review-p5-1-usage.md` 结论 **通过**（证据 `work/review-p5-1-luna-20261224-1/`）：冻结 10/10 一致；`cargo fmt --check`、`cargo test --offline --locked`（94 passed）、`cargo clippy --offline --locked --all-targets -- -D warnings` 均 exit 0；6 组合成哨兵及 SHA-256 日志零命中；`src-tauri/target` 不存在。

### P5-3 用量五视图/热力图/会话下钻/额度/清理 UI 与 `p5-native.mjs` 独立审查（通过）

Sol 冻结 4 文件（`work/p5-3-sol-20261224-1/frozen.csv`）。Luna 独立审查报告 `docs/refactor/review-p5-3-ui.md` 结论 **通过**（使用锁定 P5-2 exe `D150A48B…4B22`，证据 `work/review-p5-3-luna-20261224-1/`）：冻结 4/4 一致；Vitest 11/11、`vue-tsc --noEmit`、隔离 Vite build、`node --check` 与单次隐藏原生 `p5-native.mjs` 均 exit 0；验证 Codex（17/6/10 TPS）、Claude（4+6+10/8）、Harness（6+11/7/2、缺测 `Unavailable`）、五维/热力图/下钻、额度未授权/离线错误、F36 半开范围清理后增量/全量不重导且范围外新增入库；源 SHA-256/size/mtimeNs 前后相等，SQLite/IPC/日志三哨兵原文及 SHA-256 零命中，HTTP `[]`、pageerror `[]`，`src-tauri/target` 不存在。

### P5 阶段验收汇总（Lead，2026-12-24）

对照 `design.md` §2/§5.3/§7/§8.2 与 D44（P5 验收人：Lead）：
- **通过范围**：F5（只读不改日志/配置）、F17（用量去重不双计）、F19（按已登记项目筛选，未知未归属单列）、F28（时间/Agent/Model/Project 筛选与 Token 分栏不重复求和，缺字段 `Unavailable`）、F29（额度授权默认关闭、未授权/撤权零请求、失败保留旧快照）、F30（Measured/Estimated/Unavailable 分离，禁止用任务总时长算速率）、F31（增量 == 完整）、F33（趋势/模型/Agent/项目/7×24 热力图五维）、F34（会话分页/详情/带筛选下钻）、F35（事务游标推进与重启续扫）、F36（`usage_exclusions` 清理不重导、新记录正常入库）。
- **独立报告链**：`p5-usage-research.md`、`review-p5-1-usage.md`、`review-p5-2-parsers.md`、`review-p5-3-ui.md`。
- **明确限制 / 未覆盖**：① 仅验证合成 JSONL v1 样本，未读取或验证真实发布版客户端日志；② Harness 仅支持 raw JSONL（不支持 Zstandard 帧或 SQLite provider）；③ 缺稳定请求 ID 时文件+偏移去重键仅近似；④ 未归属项目精确总量限定 Project 视图（后端 `null` 表示全部）；⑤ 额度为离线/mock `ProviderUnavailable` 边界（无真实网络调用，Codex/Claude 无受支持普通用户只读额度 API，DeepSeek `/user/balance` 需 API key 授权且无窗口/重置字段）；⑥ 验证限 Windows/MSVC debug + 合成 fixture。
- **结论**：P5 按已批准范围与披露限制通过（验收人：Lead）；**P4 已于 2026-12-25 签收（R23），P6 桌面整合已解锁**（本轮未启动，交由新会话继续）。

**原始构建/审查证据状态（2026-12-21）**：用户要求清理编译目录后，Cargo 清空了整个 `src-tauri/target`，移除了此前引用的 target 内原始日志、样本、数据库、profile 和编译产物；影响已写入 `progress.md`。旧 target 路径均已失效。审查报告、源码和 P1 evidence 目录仍保留。Astra 后续在 `work/p2-4c-20261222-astra-recovery-1/` 重新运行并保存 P2-4c 样板证据；它是新证据，不能恢复或替代已删除的历史输出。

### P2-1 开发自测（待独立复核）

来源：Astra 交付报告 `nhuy9siuoixvdyt65s6waqbf`。实现差异冻结；Astra 报告已核对目标工作树、分支及基准 HEAD，未改既有验收证据或真实客户端数据。

| 项目 | 开发报告结果 | 证据/范围 |
|---|---|---|
| Rust 格式、测试、静态检查 | 通过：fmt；cargo test 10/10；clippy exit 0 | `src-tauri/target/p2-1797681051134/` 下 `test-final.log`、`clippy-final.log`。Clippy 有既存 MSVC PDB 链接警告，但命令通过 |
| Rust 生成 TypeScript 绑定 | 通过；重复生成哈希一致 | `bindings.log`、`export-final.log`；哈希 `0CBC9509421F3693F234B9526D65104AE5C1399E6E7D9F730BAE0EF6528B2262` |
| 前端单测与构建 | 通过：27/27；build exit 0 | `unit-final.log`、`ui-final.log`，build 输出位于唯一 `ui-final` 目录 |
| 隔离样本真实 IPC 路径 | 报告通过 | 隐藏 WebView2 → Vue → Tauri → SQLite；`native-final.log` 与 `native-iFVooy/{before.json,after.json,skills.db}`。报告称两套隔离 Codex 根目录扫描前后文件哈希、大小及 mtimeNs 一致 |
| P1 浏览器回归 | **28/29；有 1 项失败，原因未定** | P1 `p1.spec.ts:291` 语言 radio 的 ArrowRight 后 `ui.language` 仍为 `system`（期望 `zh`）。报告称撤掉本次 Skills 路由与页脚接入的隔离对照也失败，但不据此归因；交独审复核，Astra 未改 Settings 或 P1 测试。 |

以上为 Astra 自测报告，审查已独立复现主要通过项并核查实现、断言和覆盖边界。报告明确未验证发布构建/正式性能，也未覆盖项目范围、缓存、插件/MCP、托管及其他客户端。审查发现 `serde_yaml 0.9.34+deprecated` 的维护风险，已列为扩展前需处理的事项。

### P2-2 独立审查（退回）

审查报告：`docs/refactor/review-p2-prototype.md`；审查输出与复测日志：`work/review-p2-prototype-20261219-reviewer-1/`。审查独立复现 Rust 10/10、Vitest 27/27、前端 build、绑定生成一致和隐藏 WebView2→Tauri→SQLite E2E。报告结论为**退回**，扩展门槛未满足：

| 项 | 独立发现 | 后续要求 |
|---|---|---|
| 首次发现 | Skills 页首次打开只读 SQLite 快照；无快照时不发现已有 Codex Skills，需手动重建索引 | 补齐设计 §3.1/F15 的首启或启动发现流程，并验证无既有快照场景 |
| Windows 路径状态 | 配置路径只做简化后字符串比较；大小写变化时 Disabled 被识别成 Unconfigured | 按 Windows 路径语义匹配，新增大小写变化的停用配置测试 |
| 资源物理身份 | junction 关联已有测试通过；NTFS 硬链接同一 file ID 被建成两个 Resource ID | 同一物理文件只保留一个 Resource ID，同时保留多个 Binding；独立副本仍有独立 ID |
| 错误上下文 | 错误有稳定类别，但缺少 §5.2 所需的安全展示上下文 | 保留类别并提供不泄漏敏感内容的路径/资源诊断信息，验证 IPC 传播 |
| YAML 依赖维护风险 | `serde_yaml 0.9.34+deprecated` 依赖 `unsafe-libyaml`；审查注明 RustSec 状态为 INFO Unmaintained，而非已知可利用漏洞 | 在扩展前迁移到维护中的解析器并复测 front matter 样本，或由 Lead 明确记录风险接受 |

审查另复跑 P1 Playwright 为 28/29；语言 radio ArrowRight 失败在隔离移除 Skills 路由/页脚接入的对照中同样出现。报告认为证据不支持归因于 P2，但缺少历史基线确认引入时间。未修改 Settings 或 P1 测试；该项独立跟踪，不作为 P2 样板通过证据。

### P2-1 审查退回后的修复（待重新独立复核）

来源：Astra 修复报告 `y4vtjuizsblml84bzdkwqy5p`；修复差异已冻结。输出位于新隔离目录 `src-tauri/target/p2-repair-20261219-astra-1/`。以下为开发报告，不代表复审结果：

| 退回项 | Astra 报告的修改与自测 |
|---|---|
| 首启发现 | App 启动时触发发现；SQLite 标记首次快照，仅首次无快照时扫描，既有快照重开读库；测试首次空库、首次后新文件、重启、回滚与 v1 升级 |
| Windows 状态匹配 | 配置路径用 Windows 大小写不敏感匹配并规范分隔符/长路径前缀；全大写路径且 enabled=false 仍为 Disabled |
| 硬链接身份 | Windows 使用同一文件句柄的卷序列号与文件 ID；Unix 用 dev+ino；硬链接保留多个 binding、同一资源 ID，独立副本仍分 ID |
| 安全错误上下文 | 错误保留稳定类别并附实例短引用、配置/技能文件或索引上下文；不回显原配置、解析错误原文或任意请求 ID；原生 Tauri 错误传播与 Vue alert 断言通过 |
| YAML 依赖 | 从 `serde_yaml`/`unsafe-libyaml` 迁移到 `yaml_serde 0.10.7`/`libyaml-rs 0.3.0`；报告有效/损坏 front matter、BOM、CRLF、哨兵和源文件完整性测试通过 |

开发报告的最终自测：fmt、Clippy、Cargo tests **13/13**、Vitest **27/27**、绑定二次生成哈希一致、前端 build 及隐藏原生 WebView2 E2E 均 exit 0。日志见隔离目录的 `outcomes.txt`、`rust2.log`、`nativeFinal.log`、`unitFinal.log`、`uiFinal.log`。独立复测尚未完成。既有 SQLite 快照不自动增量扫描；需要显式重建才能感知磁盘变化。Unix、Release、完整 P1 Playwright、非 NTFS 文件系统及性能预算未运行，后续审查需据设计范围判断是否阻塞。

### P2-1 第二轮独立复核（再次退回）

完整报告：`docs/refactor/review-p2-prototype-recheck.md`；独立日志与样本：`work/review-p2-prototype-recheck-20261219-reviewer-2/`。审查复现首启发现、空快照、回滚、v1 升级、硬链接身份、错误上下文、YAML 依赖、生成绑定、SQLite 与 UI 原生链路。仍有两项阻断：

| 项 | 独立发现 | 状态 |
|---|---|---|
| 既有快照变化检查 | 磁盘新增 Skill 在既有快照启动及 Skills 页面重开后仍不可见，只有全量“重建索引”后出现。设计 §3.1/§7 要求后续检查变化、手动刷新检查变化、显式重建才全扫；未见 D49 范围变更批准。 | 失败；需实现变化检查，或取得正式范围批准后更新记录 |
| Windows 长路径前缀 | 353 字符、无 `\\?` 前缀的配置路径指向同一 NTFS 文件，但扫描路径带前缀；enabled=false 被记录为 Unconfigured。配置路径也带前缀时显示 Disabled。 | 失败；修复路径等价比较并测试前缀有/无的正反用例 |

本轮其他复测：fmt、Rust 13/13、Clippy、build、绑定生成、Vitest 27/27、前端 build 和隔离隐藏原生 E2E 均通过；P1 语言 radio 问题未复跑，沿用首轮独立控制结论且不归因本轮 P2。复核通过的子项不代表核心样板整体通过；修复复测前不解锁 Sol。

### P2-1 第三轮修复（待独立复核）

来源：Astra 报告 `z98k6hbp1cuk52parmgll308`。新隔离输出目录 `src-tauri/target/p2-repair-2-20261219-astra-1/`。开发报告的最终验证：fmt、Clippy、Cargo tests **15/15**、Vitest **27/27**、绑定重复生成一致、前端 build，以及两次独立隐藏 WebView2 原生流程均 exit 0。两次流程覆盖既有快照增改删、启动检查、手动刷新、重复刷新、回滚、空快照重启后自动发现和 353 字符扩展路径的大小写/斜杠及前缀状态。详细输出见 `outcomes.txt`、`rustFinal.log`、`unit.log`、`build.log`、`nativeVerifiedA.log`、`nativeVerifiedB.log`。尚未独立复测。

开发报告披露：增量检查依赖文件身份、大小和修改时间；若外部程序修改正文但完整保留这些元数据，需显式重建才能识别。独立审查需判断该边界与设计、平台行为和安全预期相符，并验证启动检查、手动增量刷新、显式全量重建三者的区别。

### P2-1 第三轮独立复核（退回）

报告：`docs/refactor/review-p2-prototype-round3.md`；独立证据：`work/review-p2-prototype-round3-20261219-reviewer-3/`。其余 R1 普通增改删/回滚、R4 路径前缀/大小写/斜杠、硬链接身份、多实例关联、错误上下文、SQLite、YAML、绑定、Vue 与隔离用例均通过独立复测。

**R1 失败**：审查将 353 字符隔离 Skill 正文改写为等长内容，保留 Windows 文件 ID、大小 55 B 和 mtimeNs `1797688566804411500` 不变；SHA-256 从 `260c1cbc…` 变为 `a4abb414…`。手动刷新仍显示旧描述，显式重建才更新。按 design.md §3.1/§7，后续变化检查和手动刷新需能发现内容变化；未找到按 D49 批准元数据盲区的记录。应实现满足现有契约的变化检测，或由产品负责人明确批准并记录范围变更。修复及复测前不解锁 Sol。

### P2-1 第四轮修复（待独立复核）

来源：Astra 报告 `ibphhduyc15u38tbuxmfzsy6`；实现仅改 Rust Skills 索引/扫描模块，差异已冻结。启动变化检查与手动刷新现在比较 SKILL.md 和解析依赖配置文件原始字节摘要；摘要相同复用解析结果并保持 SQLite 零写入，摘要变化时重新解析。开发新增同 ID/长度/mtime 的等长 Skill/config 改写测试、权限拒绝及事务回滚测试。自测报告：Rust **18/18**、Vitest **27/27**、绑定生成一致、前端 build 和隐藏原生 WebView2 E2E 均通过；证据位于 `src-tauri/target/p2-repair-3-20261219-astra-1/`。以上等待第四轮独立复核，不作为通过结论。

### P2-1 Codex Skills 样板验收（通过）

最终独立报告：`docs/refactor/review-p2-prototype-round4.md`；独立证据：`work/review-p2-prototype-round4-20261219-reviewer-4/`。报告确认第四轮对同 ID/大小/mtime 下正文与 config.toml 改写、启动/手动增量刷新、零写入缓存、显式重建、稳定 ID/Binding/偏好、错误回滚、353 字符长路径、身份去重、Tauri 生成绑定和真实隐藏原生链路的独立验证通过。Lead 接受该 Codex Skills 核心样板，并据 D47 解锁后续客户端扩展。

范围限制：该结论不代表 F46 插件归属、项目范围、Plugins/MCP、其他资源类型/来源、Claude Code/DeepSeek Harness 或整个 P2 已通过。P2 阶段仍须完成其他客户端 Skills 适配和共享资源类型/来源/范围契约，并由审查成员独立复核。

**证据与执行偏差**：Playwright 配置的 outputDir 是 `src/test-results/playwright`，开发动态重跑自动清理了此前该目录的 32 张矩阵图。原 34 张中，8 张已复制留在 `docs/refactor/review-p1-evidence/`，2 张 Tauri 图仍在原处；其余 24 张旧矩阵图当前不可见。未继续尝试恢复或覆盖。当前 E2E 结果另存于 `work/review-p1/independent-run-2026-12-19/`。

审查焦点诊断期间曾误用全局 SendKeys 向前台应用“三角洲行动”（PID 28764）发送 5 次 Right 键；随后未再访问、读取或停止该进程。误采截图已保留但排除验收。另一项生命周期观察：Tauri PID 44320 的主窗关闭后 5 秒仍存活，审查为完成重开只终止了本次测试启动的该 PID；PID 33480 重开后状态一致并正常退出。该行为交由架构只读判断，未修改正式设计。

**决策**：沿用 design.md 与已批准 D1–D49，不新增产品范围，不修改正式设计；R16 记录测试输出使用独立目录以避免覆盖既有证据。GitHub CI 真实运行与推送仍按既有授权状态挂起，不作为 P1 阻塞。

**主题 radio 修复最终复测**：开发目标 E2E 2/2、Vitest 26/26、前端 build 均 exit 0；审查独立运行目标 E2E 2/2、exit 0。ArrowRight 从 System 选择 Light 并同步 aria-checked、localStorage `ui.theme`、`data-theme` 与 computed background；Space 选择 Dark；随后 Tab/ArrowRight 进入 Language 并选择简体中文，更新 `ui.language=zh` 和 `lang=zh-CN`。审查输出：`work/review-p1/settings-radio-keyboard-review-20261219-reviewer-htscfl/playwright.log`。使用隔离 `--output`，没有清理默认输出目录。

## P6 桌面整合验收（Lead，2026-12-26）

对照 `design.md` §2（F32/F49/F50/F52）、§3.1、§7、§8.2 与 D1/D35/D37/D39/D40/D41/D44：

### 通过范围与报告链

- **F32**：总览与托盘浮窗分别调用 `getOverviewSummary`/`getTraySummary`，共用额度与 Token 口径；可空 `today`/`trend`/`snapshot` 不伪造 0，时间戳明确标注“本次运行”，关注项按稳定枚举翻译并定位。
- **F49**：托盘菜单回调（打开、刷新、暂停/恢复、设置、退出）与 `setTrayLanguage` 中英同步；真实 WebView2 中原生回调验证通过；浮窗前端仅调用 `close`（不 `destroy`），同源数据深度相等通过。
- **F50**：自启动默认关闭、设置页可切换；隔离模式下使用 mock/不支持的适配器验证，未写真实 `HKCU\...\Run`。
- **F52**：`Ctrl+K` 键盘可用性、按 `target_kind` 校验并定位资源/客户端/项目/托管库项；`LibraryItem`/`Distribution` 进入 Skills 托管库并按 ID 解析，`Distribution` 经所属库项显示健康结果。
- **正式流程无占位**：总览/Agents 不读取演示数据；`BrowserSkills`/`demo.ts` 仅在非 Tauri 浏览器分支懒加载。
- **设置、暂停/恢复、退出、草稿保护**：设置页含通用/外观/资源目录/暂停/自启动/托盘语言/额度授权/清理重建/退出（数据包与更新诚实标 P7）；主窗 `onCloseRequested` 取消保留草稿、确认后 `destroy`，托盘重开恢复页面/筛选/有效选择；六类桌面事件（`resources-changed`/`scan-progress`/`usage-updated`/`quota-updated`/`desktop-action`/`desktop-state-changed`）抵达真实 WebView2 并驱动状态。
- **独立报告链**：`docs/refactor/review-p6-2-core.md`（PASS WITH NOTES）、`docs/refactor/review-p6-2c-recheck.md`（PASS WITH NOTES）、`docs/refactor/review-p6-checklist.md`、`docs/refactor/review-p6-3-ui.md`（PASS WITH NOTES；F1/F2 修复后增量复核 PASS）。
- **独立复跑**：Rust 103/103（P6-2b，复用冻结结论，P6-3 未改 `src-tauri/`）；前端 `vue-tsc --noEmit` 0、Vitest 98/98（11 文件）、Vite build 0、Playwright `p1.spec.ts` 29/29（`work/p6-4-recheck-20261226/`）；`bindings.ts` SHA-256 保持 `CCC96255DC3A0BF51879CE02A2F553CD2E12ED5F452876FAFD8788A80113C12D`；`src-tauri/target` 不存在；5173 无监听。
- **P6-4B 隔离原生 WebView2 E2E**（`work/p6-4-native-20261226/results.txt`）：14 项通过，含原生托盘 HWND 定向 `WM_COMMAND` 五命令回调、中英文 IPC/菜单映射单测、主 WebView2 总览/托盘 IPC 深度相等、暂停抑制与恢复监听事件、六事件端到端、草稿取消/销毁重建、Ctrl+K 定位资源/客户端/项目/库项、mock 自启动。

### 失败 / 受阻 / 未运行（如实披露）

| 项目 | 状态 | 说明 |
|---|---|---|
| P6-4B-01 `globalSearch` 不返回 `Distribution` | **失败（按冻结契约判为 Minor/合同覆盖说明，不阻断）** | 冻结契约 §4 搜索覆盖未含 `distributions`；`summary.rs` 实现与契约一致，非 P6-3 前端缺陷。按 R24 维持冻结契约：分发不直接出现在 `Ctrl+K`，通过所属托管资源（`LibraryItem`）检索并进入托管库显示健康结果。若产品后续要求按分发搜索，需扩展后端搜索契约并同步测试。 |
| 真实托盘左键打开浮窗 / 可视菜单 / popover 真实渲染与 `close` | **受阻（未验证）** | 原生 E2E 定向左键释放未打开浮窗；`Shell_NotifyIconGetRect` 多候选 ID 均 `E_FAIL`，`tray-icon 0.27.0` 左键回调提前返回；`m10`（`isolated`/失焦销毁风险）仍待真实环境验证。 |
| 真实 `HKCU\...\Run` 写入与重启 `--silent` | **未运行** | 未触碰真实注册表与登录重启；仅 mock/隔离适配器路径，隔离模式下返回 `Unsupported`；需产品负责人明确批准后另测。 |
| 真实客户端端到端 / Release 构建 / 非 Windows / 完整视觉矩阵 | **未运行** | P6 动态验证为 Windows/MSVC debug + 合成 fixture；真实客户端、Release 打包与跨平台留待 P7。 |
| 性能指标（≤420 MiB、冷启动 ≤4 s、空闲 CPU ≤0.5%、搜索 ≤100 ms、托盘唤起 ≤1 s 等） | **未运行（P7 复测）** | P6-4B 仅记录 1930 ms 单次 debug+Vite+CDP 启动观测，不作 P7 指标；P7 前须确认 MiB/MB 单位口径。 |
| P6-2c 残余（m5/m8/m9 部分/mixed batch/`review_library` 版本元数据/m11） | **保留披露，未闭合** | 进程内时间戳重启 null、固定 86400000 日界、三写命令无事件（仅当前视图主动刷新）、混合 library+resources 批次、`review_library` 不重写库项版本/身份、部分 root watch 失败重试策略均未改。 |
| 真实 GitHub Actions | **未运行** | workflow 已落盘但尚无推送授权运行记录。 |
| 真实 Windows Shell `IFileOperation` 回收 / 真实客户端额度网络调用 | **未运行** | 沿用 P4/P5 披露限制。 |

### P6 已关闭缺陷

- **P6-3-F1（Minor，已闭合）**：自启动写入失败后复选框视觉状态与后端不一致；修复为 `@click.prevent` 由后端状态控制，失败保持未勾选并显示错误，新增回归测试，修复前 2 项失败、修复后 10/10；reviewer 增量复核确认。
- **P6-3-F2（Minor，已闭合）**：首挂载/切换 `setTrayLanguage` 失败仅设置页可见；修复为全局页脚首屏可见，下一次成功同步清错；新增回归测试；reviewer 增量复核确认（无新变更时不自动重试仍为 Note）。
- **P6-3-N1（Note，保留）**：`translations.ts` 仍留未用的 `pending`/`demo` 键，正式路径不读取。

### P6 验收结论

- **结论**：P6 桌面整合按已批准范围与上述披露限制**通过**（验收人：Lead，2026-12-26；决定记录 R24）。满足 `design.md` §8.2 P6 通过条件：总览、托盘和主窗口同源同口径，设置、搜索、自启动（mock/隔离）、暂停、恢复和退出已验证，正式流程无占位数据。
- **进入下一阶段**：可开始 **P7 最终验收**（验收人：产品负责人；`design.md` §8.2），须按 §5.4 清单逐项验证并保留上述未验证项。
- **证据路径**：`work/p6-1-arch-20261225/`、`work/p6-2b-arch-20261226/`、`work/p6-2c-review-20261226/`、`work/p6-3-dev-20261226/`、`work/p6-4-review-20261226/`、`work/p6-4-native-20261226/`、`work/p6-4-fix-20261226/`、`work/p6-4-recheck-20261226/`。

## P7 最终验收汇总（Lead，2026-12-26；待产品负责人确认，未代替产品负责人签收）

对照 `design.md` §2（F1–F53）、§6、§7、§8.2、§10 与 D33/D34/D42/D44：

### 已完成交付

- **F37（应用更新与签名校验）**：`src-tauri/src/update.rs` + `settings/AppUpdate.vue`；SemVer 版本比较、Ed25519 签名绑定版本+SHA-256、缺失/无效/篡改/超限/IO 错误枚举、preview revision→confirm 重验、no-clobber 暂存（不执行/不替换 exe）。当前仅 debug `AGENTDECK_TEST_ROOT` 隔离更新源（update.json/update.bin）可用；生产更新源、生产签名证书、下载/执行安装/替换运行中 exe/回滚未实现（见限制）。
- **F38（本地数据包导入导出）**：`datapackage.rs` + `library/portable.rs` + `settings/DataPackages.vue`/`PackageContents.vue`；封闭 V1 JSON，包含设置/哈希偏好/统计计数与安全文档白名单子集（Skill `SKILL.md`、Plugin 仅 name 的 `plugin.json`、可选 README/LICENSE），排除凭据存储、原始认证配置、敏感备份、脚本/子目录/MCP 模板/链接/会话正文/路径；路径穿越/硬链接/重解析点/超限/摘要不符/未知字段拒绝；冲突只跳过不覆盖；导入事务备份+复读+失败清理；凭据需重绑提示。
- **F53（Windows 安装版/便携包）**：`src-tauri/packaging.ps1`、`packaging/setup.cpp`、`packaging/README.md`；离线构建 x64 Release（Windows GUI 子系统），生成自带资源解析的安装 EXE 与便携 ZIP，统一使用发布配置 `dev.agentdeck.app` + `appDirectoriesOverride.localData=$LOCALDATA/AgentDeck`（静态核对与隔离测试）；最终产物目录 `work/p7-2c-pack-20261226/build-20261226-194513-4690/`：
  - `AgentDeck.exe` 17,995,264 B，SHA-256 `885EC032510D9A968E376D8CA3A574E01C694A4482A30450F97C86D294749300`；
  - `AgentDeck-Setup.exe` 18,240,000 B，SHA-256 `94AEC23BEA8176D8220F4FC1A64215C4A36D7A1452B08C323B6F300DAE0481E3`；
  - `AgentDeck-Portable.zip` 6,390,255 B，SHA-256 `E156F9E0069714E3F7905C45DDD5EB489575A4DC6240B449042EFEB56800B4FF`；
  - 三件产物均 <30,000,000 B；Setup/ZIP 隔离载荷 SHA 与 Release 一致；源码快照 99 项 drift=0；`bindings.ts` SHA-256 `8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F`；`src-tauri/target` 不存在；5173 无监听。
- **独立审查链**：`docs/refactor/review-p7-1-core.md`（P7-1 PASS WITH NOTES + P7-1b 增量 PASS WITH NOTES）、`review-p7-2-packaging.md`（PASS WITH NOTES）、`review-p7-3-ui.md`（P7-5 PASS WITH NOTES + P7-6 PASS）、`review-p7-performance-architecture.md`（Astra 性能/架构复查）、`review-p7-10-recheck.md`（P7-11 PASS WITH NOTES）。
- **测试与验证**：Rust `fmt --check`、`cargo test --offline --locked` **116/116**、`clippy -D warnings`、`build`、`--export` 均 exit 0；前端 `vue-tsc --noEmit` 0、Vitest **104/104**（11 文件）、Vite build 0、Playwright `p1.spec.ts` **29/29**；`src-tauri/target` 不存在；绑定导出与仓库一致（8CC474ED…B42F）。
- **F1–F53 逐项矩阵**：`docs/refactor/p7-f1-f53-matrix.md`（按整项需求判定）：通过 10、通过（附限制）33、部分 9（F6/F29/F37/F40/F41/F43/F45/F50/F53）、受阻 1（F49）。
- **用户/开发文档**：`docs/refactor/p7-user-guide.md`、`docs/refactor/p7-developer-guide.md` 已交付；用户指南覆盖安装/便携版、标准数据目录、主要功能/快捷键、更新/数据包边界、故障与已知限制；开发指南覆盖工具链/离线依赖/测试审查/打包/契约/安全边界/命令/披露限制。

### 性能复测（P7-10，Release 优化 + 隔离 fixture 测试二进制，非最终生产载荷）

| 指标 | 结果 | 判定 |
|---|---|---|
| 安装包/便携包 | 18,240,000 B / 6,390,255 B | 通过（≤30,000,000 B） |
| 冷启动至可操作（3 轮） | 1389.39 / 1441.48 / 1491.61 ms，max **1491.61 ms** | 通过（≤4 s；含 CDP/IPC 开销，非生产 Release 实测） |
| Q1 正常窗口内存（稳定 idle-start/idle-end，6 点） | max **409.62 MiB**，GUI 子系统、0 conhost、6 WebView2 | 按“正常稳定窗口”口径通过；早期 open+4s 瞬态 426.21/425.92/417.31 MiB，最高 **426.21 MiB** 超 420 6.21 MiB，需产品负责人裁定口径或继续优化 |
| 空闲 CPU（30s，整机 16 逻辑核） | max **0.06166%** | 通过（≤0.5%） |
| 关窗常驻内存 | 29.75–30.97 MiB，WebView2=0 | 记录通过 |
| 已索引搜索（1200 Skill，真实 IPC，128 次） | p50 7.40 / p95 8.70 / max **9.40 ms** | 通过（≤100 ms，样本规模受限） |
| 页面切换（数据可用口径，5×4=20 样本） | max **59.1 ms**（Skills 30.3–59.1 ms，其余 ≤35.8 ms） | 通过（≤150 ms）；骨架口径 2.7–35.8 ms |
| 文件变化→界面更新（5 次） | UI max **1392.38 ms** | 通过（≤2 s） |
| 托盘唤起 | Shell_NotifyIconGetRect 0x80004005 阻断 | 受阻/未验证（≤1 s 未测） |

### 待产品负责人裁定 / 未验证项

| 项目 | 状态 | 说明 |
|---|---|---|
| Q1 早期瞬态 426.21 MiB（>420） | **待裁定/可能未通过** | 稳定窗口六点 max 409.62 MiB；若要求所有瞬态点 ≤420 则 Q1 未通过，需产品负责人确认口径或派后续优化（当前无 conhost，GUI 子系统修复已消除控制台宿主）。 |
| F37 生产更新/安装路径 | **部分 / 未实现** | 仅隔离测试源验签与暂存成功路径；无真实在线/受控更新源、生产签名凭据、下载、安装器替换运行中 exe 与回滚；不得写成 F37 生产完成。 |
| F53 最终生产 Release 动态运行 / 真实标准数据目录 | **部分 / 未验证** | 最终三件产物在隔离沙箱中提取/安装/哈希验证，未启动会扫描真实家目录/读取 HKCU Run 的最终生产 exe；标准数据目录仅静态核对与优化测试二进制隔离验证。 |
| F49 真实托盘左键/浮窗/可视菜单/托盘唤起时延 | **受阻 / 未验证** | P6/P7 均受 `Shell_NotifyIconGetRect` 0x80004005 阻断，未进行真实 Explorer 托盘/系统前台键盘点击。 |
| F38 安全文档白名单子集与非认证边界 | **通过（附限制）** | 不导出脚本/子目录/MCP 模板/复杂插件/凭据/原始配置/敏感备份；启发式过滤无法识别手写无标签秘密；明文包摘要仅检测损坏非来源认证；未验证真实 WebView 文件对话框与跨安装全链路。 |
| 真实客户端/真实 HKCU `Run`/登录 `--silent`/真实网络与外部服务 | **未运行** | 按 R25 不触碰真实用户数据、真实注册表、真实客户端、网络；沿用 P3–P6 限制。 |
| 真实 GitHub Actions CI | **未运行** | workflow 已落盘但无推送授权，无真实 GitHub Actions 运行记录。 |
| 真实 Windows Shell `IFileOperation` 回收 / 真实插件 CLI 安装更新卸载 / 真实额度网络 | **未运行** | 沿用 P4/P5 披露限制。 |
| F6/F29/F40/F41/F43/F45/F50 等部分项 | **部分（附限制）** | 详见 `p7-f1-f53-matrix.md`：GitHub 仅离线快照、额度无实时源、原生回收/插件命令不支持、原地登记仅限标准客户端 Skill 目录、自启动仅 mock 等。 |
| 旧代码清理（`apps/`、`packages/`） | **未执行（待产品负责人确认）** | `design.md` §8.2 要求先验证新版可独立运行并由产品负责人确认全面验收后再清理；清理不得触及用户数据，保留有效样本，清理后复跑构建回归。 |

### P7 验收结论（待确认）

- **Lead 汇总意见**：P7 实现、独立审查、性能复测、F1–F53 矩阵与用户/开发文档均已交付；安全/架构独立复查未发现新的 Blocker/Major 或严重数据安全问题。按原计划可提交产品负责人以 **“通过（附限制）/待裁定”** 确认，但**不得**宣称 Q1 全部时段正式达标或 F37/F53/F49 生产路径已通过。
- **待产品负责人明确**：① 是否接受 P7 以“通过（附限制）”签收；② Q1 按稳定窗口口径通过还是要求早期瞬态 ≤420 MiB 后继续优化；③ F37 生产安装/替换与 F53 生产 Release 动态运行是否接受为披露限制或要求补齐后再签收；④ 旧代码清理是否在确认后启动。
- **验收人**：产品负责人（`design.md` §8.2 / D44）；Lead 不代替产品负责人确认。
- **证据路径**：`work/p7-1b-arch-20261226/`、`work/p7-2c-pack-20261226/`、`work/p7-3-ui-20261226/`、`work/p7-3-review-20261226/`、`work/p7-3b-recheck-20261226/`、`work/p7-4-review-20261226/`、`work/p7-5-review-20261226/`、`work/p7-6-review-20261226/`、`work/p7-7-perf-20261226/`、`work/p7-9-arch-review-20261226/`、`work/p7-10-perf-20261226/`、`work/p7-11-review-20261226/`。

## 2026-12-26 · P7-12、P7-13 增量，非签收

[详细环境、失败记录、命令及限制](p7-release-gap-audit.md)。证据根 work/p7-12-13-1798300099557/。首轮 Release 优化测试二进制沙箱 6/10，Junction 创建被拒；相同二进制获准重跑 10/10。隔离 native2.log 验证静默、菜单消息、暂停恢复、关窗常驻和设置页恢复。popover3.log 只证明测试副本直接触发的隐藏浮窗可渲染、读同源摘要及关闭。Shell_NotifyIconGetRect 仍为 E_FAIL，退出有托盘移除错误，真实菜单和焦点未测。

最终 build-20261226-235642-6411/ 的 pack-final.log（位于证据根）与 artifacts.csv 记录隔离安装、解压及载荷一致。Release 17,995,776 B，SHA-256 9251883D7430A05CC554E9AFCC1CAA9620C593E57E4DA450887F26219E43DC2B。Setup 18,240,512 B，ZIP 6,390,787 B。打包配置共用 %LOCALAPPDATA%/AgentDeck-v2，正式进程未启动，F49/F50/F53 不升级状态，既有 §6 限制保留。

## 2026-12-27 · P7-14 首轮用量对账，P7-12/13 增量

[环境、复现、限制与日志索引](p7-release-gap-audit.md)。work/p7-12-14-1798301023700/ 内 red.log 旧实现复现漏计，green2.log 用量 8/8，fixed.log 三端合成 IPC 数值一致，upgrade.log 旧索引全量重建补 1 条、重复重建 0 条。inspect.log 验证夹具不变。install.log、verified-paths.txt 只证明指定目录安装、锁定保护和解压。shell.log 和 comparison.log 证明不同完整性级别探针表现不同。真实生产启动、登录、托盘和真实客户端计量均不得记为通过。

## 2026-12-27 · P7-14 第二轮增量

[详细复核](p7-release-gap-audit.md)。work/p7-14b-1798301619902/ 的 red.log 为旧实现 4 项失败，unit.log 54 项及 related.log 18 项通过，vitest.log 5 项通过，fmt、vue-tsc、Vite 成功。verify.log 记录同一物理 Skill 两个关联、真实监听以及三客户端已登记项目输出 4/6/7、未归属 9。仅合成数据、隐藏窗口与增量编译证据，无正式运行签收。

## 2026-12-27 · P7-UI 增量

[UI 验收记录](p7-ui-review-plan.md) 与 work/p7-ui-1798302954215/。vue-tsc、Vitest 106/106、Vite、Edge Playwright 29/29、Tauri debug 嵌入构建及合成 IPC 交互通过。旧原生场景脚本仅做语法核对。历史失败及未测范围见 UI 文档。F49、F50、F53 与 Q1 不改判。未独立复核，未签收。

## 2026-12-27 · P7-16 自测增量

F47/D30 的用户级 MCP 关联、独立解除、漂移保护和离线脱敏检查已有证据。隔离 Rust 135/135，Vitest 112/112，类型与构建通过。隐藏 WebView2 和真实 IPC 验证双分发、旧预览被拒与单条解除。详见 [P7-16 专项复测](p7-release-gap-audit.md#p7-16-专项复测) 和 `work/p7-16-1798340419223/`。系统安全存储绑定和真实客户端加载受阻。该增量由单 Agent 自测，等待独立复核，D44 签收状态与交接 §6 全部限制沿用。

## 2026-12-27 · P7-17 自测增量

F6/F40 新增公开 GitHub HTTPS 读取路径，模拟响应验证提交固定、子树处理和失败边界。隔离应用实测离线导入、分发、差异、过期拒绝、更新和旧源备份。见 [P7-17 专项复测](p7-release-gap-audit.md#p7-17-专项复测) 与 work/p7-17-1798341156435/。严格 Clippy 因既有 agents/mod.rs:36 告警未通过，默认 Clippy 带该告警完成。真实 GitHub 网络、TLS、实际远程仓库和跨卷配置未验证。沿用 §6、R25 与原验收状态。

## 2026-12-27 · P7-18 自测增量

F45/F46 三端能力证据、作用域、确认、备份与磁盘结果已有隔离测试。Rust 139/139、Vitest 114/114，类型和构建通过。隐藏 WebView2 实测三端目标、安装预览与真实 CLI 禁止。见 [专项复测](p7-release-gap-audit.md#p7-18-专项复测) 和 `work/p7-18-1798342695232/`。真实 CLI、市场和客户端加载未运行，验收状态沿用。

## 2026-12-27 · P7-19 自测增量

三端合成用量、重复/共用日志、Codex 本地额度、主窗口与托盘同源读、过期与撤权已有隔离证据。Rust 144/144，Vitest 115/115，类型及构建通过。真实客户端日志、官方额度请求、Claude Code 持久化额度和 Harness 压缩/SQLite 未验证。[专项复测](p7-release-gap-audit.md#p7-19-专项复测) 与 `work/p7-19-1798344035238/` 记录限制。原验收状态沿用。

## 2026-12-27 · P7-20 自测增量

F38 隔离验证通过 V1 导出、过期拒绝、跨数据根导入、设置与既有偏好备份、目录抢占、提交前进程中断及已发布目录外部改写保护。Rust 149/149、Vitest 116/116，类型与构建通过。真实用户数据、系统文件对话框、生产迁移与断电不在本轮证据中。见 [P7-20 专项复测](p7-release-gap-audit.md#p7-20-专项复测) 和 `work/p7-20-1798344896204/`。原验收状态沿用，待独立复核和 D44。

## 2026-12-27 · P7-21 自测增量

F37 通过离线、无效签名及载荷拒绝、预览后目标变化、两种隔离布局替换并核对备份、锁定保留旧文件的验证。Rust 152/152、Vitest 117/117，类型、构建及隔离 WebView2 真 IPC 通过。生产签名、网络下载、真实安装与回滚不在本轮证据中，F37 维持“部分”。见 [P7-21 专项复测](p7-release-gap-audit.md#p7-21-专项复测) 和 `work/p7-21-1798354531507/`。

## 2026-12-27 · P7-22 集成复验增量

Rust 152/152、Vitest 117/117、Playwright 29/29，生成绑定无漂移，Windows Release 构建、隔离安装与 ZIP 同源、锁定保留旧文件均通过。严格 Clippy 失败，真实 Actions 未运行。同口径隔离样本稳定工作集最高 392.20 MiB，开窗早期仍达 424.68 MiB，Q1 待裁定。 生产 Release 未动态启动，真实托盘、注册表、在线更新和客户端实装等仍受阻。见 [P7-22 质量复验](p7-release-gap-audit.md#p7-22-质量复验)，本轮不替代独立复核或 D44。

## P7-23 产品签收材料

**产品签收状态：待 D44 决定。** Lead 已逐项核对 [F1–F53 矩阵](p7-f1-f53-matrix.md)。技术证据为通过 10、通过（附限制）33、部分 9、受阻 1。R25 批准启动验收，有效范围仍为隔离样本。P7-23 由单 Agent 完成材料核对，独立复核状态取自各专项原记录。

### 可确认的证据

- [最近一次完整本机复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)覆盖 Rust 156/156、Vitest 120/120、Playwright 29/29、格式、严格 Clippy、绑定一致性和 Windows 打包。之后的适配器整理通过 15 项相关测试及严格 Clippy，未重新打包。历史 [P7-22 复验](p7-release-gap-audit.md#p7-22-质量复验)及 P7-23 的 `work/p7-23-1798359254699/evidence.json` 仅适用于原快照。
- 最近一次[产物清单](../../work/p7-local-1798371539585/work/packages/build-20261227-195225-4687/artifacts.csv)记录 Setup 19,144,704 B、ZIP 6,541,958 B。隔离安装与解压的应用载荷一致。正式启动、真实安装卸载及两种形式共用标准目录未验。
- 合成样本验证了模板隔离、冲突拒绝、关键文件备份与可验证恢复、F37 签名拒绝、F38 白名单数据包跨数据根恢复。交接 §6 保留现有安全、环境与功能边界。参见 [已知限制](handoff-current.md#6-必须持续披露的已知范围限制不得写成已通过)。

### 待产品负责人裁决

| 项目 | 当前结论 | 待确认事项 |
| --- | --- | --- |
| D44 整体验收 | 本机严格门禁已补验通过，隔离证据可供确认。生产证据仍缺失。 | 选择维持 P7 待签收，或仅签收已验证的隔离范围并保留生产验收开放。 |
| Q1 正常窗口内存 | 未通过。应用及 WebView2 整树工作集 ≤420 MiB。原频率配对首开最高 421.74 MiB，重建最高 418.14 MiB。额外探针下重建最高 427.77 MiB。 | [Q1 复验](#q1-本机隔离复验结果)保留早期超线，真实托盘唤起 ≤1 s 未验。 |
| D42 CI | `.dsh` 路径段修复后，本机严格 Clippy、离线依赖安装及构建通过。真实 GitHub Actions 未运行。 | 生产验收仍需获准的真实运行证据。 |
| D49 生产链路 | F37 本机接线、合成替换与恢复见[P7 本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)。生产信任链、线上源、真实更新及回滚未验。F49、F50、F53 仍缺真实托盘、登录自启动、生产启动与共用目录证据。 | 补验或逐项明确批准延期及适用范围。 |
| D49 功能范围 | F6/F40 真实 GitHub，F29 真实订阅额度，F41 真实拖放与对话框，F43 真实回收站，F45 真实插件 CLI；F14/F47 的真实客户端加载与系统安全存储联动仍未验证。 | 各项记录首发要求或明确批准延期。实际限制见矩阵及 P7-15 至 P7-21 专项记录。 |

建议维持 P7 全面签收待定。若只确认已验证的隔离范围，按实际回执记载范围和遗留项。D49 延期须逐项记录批准内容。D45 旧实现清理的前置条件仍为新版验证、P7 全面签收和另行授权。发布、推送和真实环境操作继续沿用 R25。

## P7 本机缺项补验增量

D42 本机严格 Clippy 已通过。此前 P7-23 引用的退出 101 属于旧快照。当前 Rust 152/152，锁定依赖离线安装、Vitest 117/117、生成绑定及 Windows 安装版和便携版载荷核验通过。Q1 原生对照仍超线，按路由拆包候选未合入；进程归因指向开窗早期的 WebView2 GPU 工作集。 真实 CI 和正式运行仍受阻，D44 待决定。见 [本机缺项补验](p7-release-gap-audit.md#p7-本机缺项补验)。

## Q1 本机同条件复测增量

Q1 三轮同条件复测稳定窗口最高 396.00 MiB，开窗约 4 s 最高 424.97 MiB，超 420 MiB 4.97 MiB，早期项仍未达标。 本轮保持 420 MiB 门槛及应用加 WebView2 的完整进程树口径。详见 [Q1 定位与复测](p7-release-gap-audit.md#q1-webview2-gpu-工作集定位与同条件复测)。D44 待签收。

## Q1 渲染对照与复测增量

当前版本 Q1 保留上一轮同条件结果，稳定窗口最高 396.00 MiB，开窗早期最高 424.97 MiB，仍超过 420 MiB。背景过渡候选正式峰值 421.96 MiB，独立交替比较也未显示稳定收益，未合入。 仍沿用进程树工作集含 WebView2 和 420 MiB 门槛。详见 [续测记录](p7-release-gap-audit.md#q1-渲染对照与剩余验证)。

## Q1 无 CDP 复测增量

无 CDP 三轮开窗约 4 s 样本为 413.58、414.45、420.73 MiB，最高超门槛 0.73 MiB，稳定窗口最高 388.55 MiB。同批有 CDP 三轮早期最高 419.59 MiB，稳定窗口最高 387.88 MiB。配对差方向不一致，Q1 早期超线仍未闭合。 420 MiB 门槛及应用与 WebView2 全进程树工作集口径沿用。历史 CDP 超线与本轮无 CDP 结果分别记录。见 [完整复测证据](p7-release-gap-audit.md#q1-无-cdp-完整三轮复测)。

## Q1 无 CDP 早期超线复现增量

无 CDP 超线可间歇复现，未固定在第三轮。原顺序重放第三轮 413.93 MiB，第二轮在约 4 s 和 8 s 分别为 427.95、428.12 MiB，GPU 保持 147.55 MiB 至 8 s。另六轮密集采样最高 416.55 MiB。420 MiB 门槛沿用，Q1 仍开放。 仍沿用 420 MiB 及应用和 WebView2 的完整进程树工作集口径。见 [复现证据](p7-release-gap-audit.md#q1-无-cdp-早期超线复现)。

## Q1 无 CDP 的 GPU 工作集回落复验

Q1 仍开放。原顺序无 CDP 三轮约 4 s 为 422.52、421.34、412.53 MiB。独立探针组约 4 s 最高 434.48 MiB，全部诊断点最高 434.73 MiB。三轮 250 ms 采样中 GPU 共享用量先降，约 6 s 后 GPU 进程私有驻留页下降 41.75 MiB。本批无 CDP 12 轮在约 8 s 均已大幅回落，历史延迟触发原因未定。沿用 420 MiB 完整进程树门槛，未改产品源码。 5 轮原顺序重放（含 2 轮有 CDP）、6 轮无 CDP 密集采样和 3 轮无 CDP 分时采样已完成，脚本核对通过。诊断探针组独立列示。正式 Release 正常可见窗口和真实托盘未验，D44/D49 状态未变。见[GPU 分时采样](p7-release-gap-audit.md#q1-无-cdp-的-gpu-工作集回落)及[主对照](../../work/p7-q1-gpu-1798368981237/replay.csv)、[密集采样](../../work/p7-q1-gpu-1798368981237/dense.csv)、[分时采样](../../work/p7-q1-gpu-1798368981237/phase.csv)。

## Q1 本机隔离复验结果

Q1 本机隔离复验未达标。原频率三组配对首开最高 421.74 MiB，重建最高 418.14 MiB。独立密集诊断捕获无 CDP 延迟轮，整树在 8054–8306 ms 从 427.51 降至 389.76 MiB，首次 GPU 共享用量下降已晚约 0.75 s。另两组密集重建最高 427.77 MiB。保持 420 MiB 完整进程树门槛，未改产品源码。 已核对 5 组共 21 个窗口样本（含两次有 CDP）、应用与 WebView2 身份、关窗回收、整树求和、计时及 GPU 计数。首版重建超时单列，未计入 21 个有效窗口。见[Q1 延迟轮与主窗重建](p7-release-gap-audit.md#q1-延迟轮与主窗重建)和[复算汇总](../../work/p7-q1-local-1798369709103/verified.json)。本机隔离验证已完成，Q1 未通过。用户确认暂无独立 Windows 环境，正式 Release 正常可见窗口、真实托盘仍未验。下次有独立环境时复测首开和重建，区分空闲与主动刷新。没有新的产品侧证据前，不改变默认采集、硬件加速或验收时点。D44/D49 未变。

## P7 本机能力复验

按 R25 单 Agent 补齐 Codex 授权查询和 Claude 可选状态栏快照、Windows 更新源与退出后替换、仅设置与偏好导出、插件 CLI 内容复核。Rust 156/156、Vitest 120/120、Playwright 29/29、格式、严格 Clippy、前端类型构建和两种发行包载荷核对通过。 详见[P7 本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)。原生托盘仍受阻，批量初测缺夹具已补测。Windows 安装演练仅使用合成载荷，实际生产更新未验。F29、F37、F45 仍为部分，F38 附限制。真实登录、Harness 可靠订阅来源、正式签名与线上更新、真实插件 CLI、真实 GitHub 与 CI 未验。用户本轮明确暂不做独立 Windows 验收。Q1 保持 420 MiB 完整进程树门槛，前轮未达标，本轮没有新性能通过证据。D44/D49 仍待产品负责人，未获清理或发布授权。

## P7 用量统计和外观增量自测

2026-12-28（UTC+8）。[命令与逐项结果](p7-token-ui-implementation.md#验证记录)覆盖 F9–F13 相关外观和 F28–F36 统计增量。隔离 Windows 的 Rust 168/168、Vitest 130/130、Playwright 30/30、格式、严格 Clippy、类型、绑定一致性与 Debug、Release 编译通过。原生 Debug 的六个合成来源重算和数据库完整性通过。跨根复制现有索引会保留原实例，改用空索引复测。链接调试符号和托盘退出告警见实施记录。没有使用真实记录，未做独立复核、生产启动、真实计费对照或发行包复验。Q1 的 420 MiB 完整进程树工作集尚未通过。D44、D49 保留。

## 工作空间扩展 A1–C2 · 2026-12-29

Windows x64，基线 `6dc6e9d`。使用 [隔离副本](../../work/agent-workspace-20261229/) 和合成客户端、项目、日志。运行目录为副本 `src-tauri` 或 `src`。

| 环节 | 实际结果 |
|---|---|
| Rust | `cargo fmt --check` 通过，`cargo test --offline --locked` 184/184，`cargo clippy --offline --locked --all-targets -- -D warnings` 通过 |
| 生成与构建 | `cargo run --offline --locked -- --export`、`npm.cmd run build`、Windows `cargo build --offline --locked --release --features custom-protocol` 通过。MSVC 报既有的 LNK4099 调试符号告警 |
| 前端 | `npm.cmd test` 131/131。隔离 Edge 回环端口执行 `playwright test --config localcheck-verified.config.ts p1.spec.ts project-documents.spec.ts`，41/41 |
| 原生 WebView2 | 调试程序使用独立数据与 WebView 配置，通过登记、指令扫描、惰性 Markdown、模板合成、数据库 v11 和文件选择器取消验证。选取流程的原生自动化无法定位可编辑文件名控件。成功选取后的绑定在 Edge 模拟 IPC 与 Rust 隔离样本中分别验证 |
| 独立审查 | [A1 复审](../../work/review-agent-workspace-a1-20261229-104153/) · [Codex 样板复审](../../work/review-codex-a2/recheck/) · [A2、A3、B1、B2、C2 复审](../../work/review-workspace-final-20261229/) |
| 视觉 | [浏览器模拟 IPC 截图](../../work/agent-workspace-20261229/src/test-results/playwright/) 覆盖中英文、明暗、玻璃、导航断点、800×600 与 DPR 1.5。另有 [原生指令页](../../work/agent-workspace-20261229/native-workspace-MxQLmQ/native-instructions.png) |

A1 独审复现并复测了列表竞争、路径大小写重复、联接改向状态和页签布局。A2 复核了大文件预算、上游候选的未知状态、Claude 条件导入及重复候选。A3 四条样本输出 540 Token，实测 60 tok/s、估算 30 tok/s，覆盖 2/4。B1 复测路径/身份绑定、BOM/CRLF、Windows 目录句柄、冲突恢复和写后记账失败的恢复副本。B2 核对片段顺序、模板与目标版本独立变化。C2 验证四类影响、拒绝跨项目范围，核对数据库变更数与配置文件内容保持原值。

C1 的本地 Codex 档案含累计观察和结算用量，但还没有同一请求可配对的流式 Token 增量证据。界面有计时依据时显示最近完成速度，只有用量时显示最近记录与缺失原因。运行时指令加载、原生系统 125%/150% 缩放、真实托盘完整交互以及 Q1 的进程树内存门槛没有在本次验证。P7 验收状态维持原记录。

## Claude Code 可选插件清单兼容修复 · 2026-12-29

合成样本混合有清单和无清单的已登记安装，再串联资源刷新和用量采集。修复前以 Claude Code inventory 的 NotFound 失败。修复后有清单的插件正常进入库存，合成用量入库，安装记录与日志内容保持原样。样本随后添加非法清单，校验继续返回 InvalidConfig。[隔离日志](../../work/claude-optional-manifest-20261229/)

Windows `cargo fmt --check`、`cargo test --offline --locked`（185/185）、`cargo clippy --offline --locked --all-targets -- -D warnings`、`cargo build --offline --locked --release --features custom-protocol` 通过。旧版通过应用退出，新版使用正式数据目录启动并打开总览。只读计数确认实机资源快照和用量记录已入库，未读取会话正文或修改客户端配置。

## P7-UI 工作台改版 · 2026-12-29

Windows x64，Node 24.22.3，Edge / WebView2 159，Cargo 1.100.1。工作区 `main`，HEAD `6dc6e9dcb1760a23979ef21deadb7822dbcdd81e`。在 [隔离目录](../../work/desktop-ui-20261229/) 使用合成实例、目录、库存、用量、账户标识和文档。用户正在使用的旧进程保持原样。主仓库没有生成新依赖树或编译目标。

**自测**

- 前端副本 `src` 执行 `npm.cmd ci --prefer-offline --no-audit --no-fund` 和 `npm.cmd run build`，类型检查与构建通过。[构建日志](../../work/desktop-ui-20261229/build-review.log)
- `npm.cmd run test` 通过 [132/132](../../work/desktop-ui-20261229/final-unit.log)。早期回归发现总览零异常数缺失、Skills 刷新与重建操作分组变动，均已修正。用量空状态新增设置入口后，补齐测试路由和空范围复验，未削弱原断言。
- 代理环境的本机地址曾被误判为端口占用，仅在测试进程设 `NO_PROXY=127.0.0.1,localhost` 后运行 `npm.cmd run test:e2e -- --workers=2`，Edge 通过 [50/50](../../work/desktop-ui-20261229/final-e2e.log)。包括原 41 项及 [工作台回归](../../src/tests/e2e/workbench.spec.ts) 9 项。
- 液态玻璃曾覆盖指标和面板布局，1280×800 样本的总览内容高从 776px 增至 785px，用量分析增加 22px。修正后总览两种材质均为 776px。30 场景 × 中英文 × 明暗 × 普通及玻璃共 240 个新画面，120 对的主区和关键面板几何一致。axe-core 4.14.1 在这些合成状态下对所选 WCAG A/AA 和 best-practice 规则报告 0 个违规项，不替代人工无障碍验收。[对照页](../../work/desktop-ui-20261229/review.html) 的 480 个图源已解码验证。[复验摘要](../../work/desktop-ui-20261229/review-check.log)
- [扩展矩阵](../../work/desktop-ui-20261229/shots/scaleFinal/audit.json) 另覆盖 360 个画面，含 960/961px、1440×900、1920×1080 和缩小逻辑视口的 DPR 1.25/1.5。另测 800×600、640px、长路径、十位数、空记录和分隔条两端。宽表在自己的区域内滚动。
- [技能](../../.agents/skills/agentdeck-ui-design/SKILL.md) 通过 `quick_validate.py`。按该技能构建独立调试版，用 [webview.mjs](../../.agents/skills/agentdeck-ui-design/scripts/webview.mjs) 复跑 11 页，进程缩放实测 DPR 1 / 1.25 / 1.5，逻辑视口依次为 1280×820、1024×656 和 854×547。已核对 [100%](../../work/desktop-ui-20261229/native-1.png)、[125%](../../work/desktop-ui-20261229/native-1.25.png)、[150%](../../work/desktop-ui-20261229/native-1.5.png) 截图。浮窗使用独立调试副本直接调用已有托盘浮窗入口，三档均能打开主窗和关闭浮窗。[主窗日志](../../work/desktop-ui-20261229/skill-webview.log) · [浮窗日志](../../work/desktop-ui-20261229/native-tray.log)

**独立审查与复测**

首次退回两处键盘遮挡。Skills 重建下拉在焦点离开后未收起，托管库详情拉到最窄时多行吸顶栏遮挡批量控件。修复后审查员在 Edge 英文深色玻璃、800×600、DPR 1.5 独立复跑菜单与分栏用例。Tab、Shift+Tab、Esc、菜单内点击、取消跳转保留草稿均通过，最窄详情反向检查 20 个焦点及宽栏 688/706px 复测通过。[独立证据](../../work/desktop-ui-20261229/reviewer/)

**本地构建与边界**

隔离副本按项目试用配置运行 `cargo.exe build --offline --locked --release --features custom-protocol -j 4`，并通过 `AgentDeck.exe --verify-install 0.1.0`。链接器报告缺少 MSVC 调试符号的 LNK4099 警告。前端 82 个文件、Rust 及相关输入 84 个文件与工作树逐项核对，试用配置按打包规则单独设置。发布副本与前端构建的 13 个 dist 文件逐一匹配。[试用程序](../../work/desktop-ui-20261229/preview/AgentDeck.exe) 为 20,729,344 字节，SHA-256 为 `6543DB0A433FB8A113F3CAA4E0993C3A225EE5E97C900CF0A097816F89A3342A`。[构建日志](../../work/desktop-ui-20261229/release-final.log)

未修改仓库 Rust 业务源码。隔离调试副本仅为开发服务改用 localhost 35482 端口。补跑 `cargo.exe fmt --check`、`cargo.exe test --offline --locked -j 4`（[185/185](../../work/desktop-ui-20261229/rust-tests.log)）、`cargo.exe clippy --offline --locked --all-targets -j 4 -- -D warnings`（[通过](../../work/desktop-ui-20261229/rust-clippy.log)）。在隔离目录运行调试程序 `--export`，导出绑定与工作树逐字节一致。

未在正式数据目录启动新版、切换 Windows 系统显示缩放或手动点击系统托盘。三档证据来自 Windows WebView2 进程缩放。P7、Q1、外部发布及此前的系统文件选择器待验项保持原结论。

## P7-UI 用量与总览 · 2026-12-29

基线 `03dc0e9`，范围为 [Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第一批。Windows x64，隔离工作区 [usage-ui-20261229](../../work/usage-ui-20261229/)。测试使用合成数据。实机试用在测试结束后单独进行。

**前端和视觉**

- 隔离副本执行 `npm.cmd ci --offline`、[`npm.cmd run build`](../../work/usage-ui-20261229/third-build.log)、[`npm.cmd run test`](../../work/usage-ui-20261229/candidate-unit.log) 和 [`npm.cmd run test:e2e -- --workers=2`](../../work/usage-ui-20261229/candidate-e2e.log)。类型检查与构建通过，Vitest 133/133、Edge Playwright 58/58。原柱子链接断言迁移至显式会话入口，仍校验时间边界。复测修正了新用例中的 URL 编码假设和窄表横向可见性判断，另核对每行上下边界、固定列及会话链接。
- [36 组同场景对照](../../work/usage-ui-20261229/review.html)覆盖 800×600、960×600、961×640、1280×800、1440×900 和 1920×1080，中英文、明暗、普通及玻璃。七天样本默认趋势首屏，1280×800 完整明细从 0 行升至 4 行，1440×900 从 2 行升至 6 行。800×600 首屏仍放不下完整明细，键盘跳至明细、返回趋势及表内横向滚动通过。见[原始测量](../../work/usage-ui-20261229/before/results.json)和[打包资源测量](../../work/usage-ui-20261229/release/results.json)。

**独立复核**

首轮退回两项。长列表向上定位采用了滚动中的表头容器，返回时也未重新定位；改为检测实际吸顶单元格并在挂载和选中变化时对齐。十位数峰值靠近图表两端时裁切，改为将标签限制在图表宽度内。独立审查员复测 89 天样本、800/960/961/1280px 宽度、双向翻页、Home/End、会话返回及三种明细模式，通过。新增 90 天 Playwright 回归。[复测记录](../../work/usage-ui-20261229/reviewer/extra-result.log) · [定位](../../work/usage-ui-20261229/reviewer/verified-afterReturn.png) · [峰值](../../work/usage-ui-20261229/reviewer/verified-tail.png)

**Windows 实测与交付**

- `cargo.exe build --offline --locked -j 4` 后执行项目 [WebView2 脚本](../../.agents/skills/agentdeck-ui-design/scripts/webview.mjs)，[三档各 11 页通过](../../work/usage-ui-20261229/native-final.log)。另将 44 天合成记录注入隔离客户端目录，通过原生 IPC 刷新，[三档各读入 44 条](../../work/usage-ui-20261229/native-usage-final.log)，复验总览、历史、趋势翻页、单日会话和返回。[100%](../../work/usage-ui-20261229/usage-webview-ISMV5v/1/analytics.png) · [125%](../../work/usage-ui-20261229/usage-webview-ISMV5v/1.25/overview.png) · [150%](../../work/usage-ui-20261229/usage-webview-ISMV5v/1.5/historical.png)。均为 WebView2 进程缩放，未改动 Windows 系统显示设置。
- [正式配置的本地试用构建](../../work/usage-ui-20261229/final-release.log)使用 `cargo.exe build --offline --locked --release --features custom-protocol -j 4`，版本校验通过。MSVC 调试符号缺失产生 LNK4099 警告。工作树与测试副本的 82 个前端文件、测试构建与打包的 13 个前端产物分别逐字节一致。未变更 Rust 业务代码及数据目录。另在隔离副本执行 `cargo.exe fmt --check` 和 `cargo.exe test --offline --locked -j 4`，格式检查通过，[Rust 测试 185/185](../../work/usage-ui-20261229/rust-tests.log)。
- 按用户授权，确认无未保存编辑提示后，从设置正常退出原试用程序，核对进程结束后启动 [新版](../../work/usage-ui-20261229/preview/AgentDeck.exe)。确认本机数据的汇总、趋势、明细及会话入口已加载。记录不含真实数据、界面截图或原始日志。未提交、推送或发布，P7 签收状态不变。

## P7-UI 资源工作区 · 2026-12-29

范围为 [Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第二批。Windows x64，[隔离工作区](../../work/resource-ui-20261229/) 以第一批完成时的源码为基线，测试使用合成资源与隔离客户端目录。实机预览在验证结束后单独启动。

**前端与截图**

- 隔离执行 `npm.cmd ci --offline`、[`npm.cmd run build`](../../work/resource-ui-20261229/fourth-build.log)、[`npm.cmd run test`](../../work/resource-ui-20261229/fourth-unit.log) 和 [`npm.cmd run test:e2e -- --workers=2`](../../work/resource-ui-20261229/final-e2e.log)。类型检查与构建通过，Vitest 134/134、Edge Playwright 62/62。另跑[工作台用例](../../work/resource-ui-20261229/fourth-workbench.log) 21/21。主脚本 gzip 由 159.08 kB 降至 149.38 kB，托管库按需加载 12.16 kB。
- [四页共 40 组改前改后](../../work/resource-ui-20261229/review.html)。覆盖中英文、明暗、普通及玻璃，尺寸从 800×600 到 1920×1080，包括 960/961px 断点、184px 列表与 220px 详情。已核对列表入口、客户端关联、组件和所属插件、配置及连接提示、分发目标与确认。对照[基线](../../work/resource-ui-20261229/before/results.json)和[打包资源测量](../../work/resource-ui-20261229/release/results.json)，新版主区域、列表与详情无横向溢出。[图集检查](../../work/resource-ui-20261229/verify-gallery.log)通过，40 组同尺寸图片和 12 张原生截图可打开。

**独立审查与复测**

首轮发现托管库在删除确认中按 Ctrl+K 切换对象，确认放弃后仍可能保留旧 ID 并显示新名称。修复后由确认对象保存名称、分发数和实际目标，导航获准后按托管资源与分发 ID 重建视图。取消跳转时保留原确认，放弃后不发送命令。独立审查员复测中英文、零分发与两项分发共四组。重新确认仅对新目标发出一次模拟删除命令，未执行实际删除。[复测记录](../../work/resource-ui-20261229/reviewer/verify-target.log) · [取消](../../work/resource-ui-20261229/reviewer/zh-2-3-cancel.png) · [放弃后](../../work/resource-ui-20261229/reviewer/zh-2-3-discard.png)

**Windows 原生与实机试用**

- `cargo.exe fmt --check` 通过，[Rust 测试](../../work/resource-ui-20261229/rust-tests.log) `cargo.exe test --offline --locked -j 4` 通过 185/185。执行 `cargo.exe build --offline --locked -j 4` 后复验[原生资源清单](../../work/resource-ui-20261229/native-inventory.log)、来源与偏好、插件和 MCP 对比、三类 Skills 对比及项目 Skills。未改动 Rust 业务代码。
- [WebView2 全页](../../work/resource-ui-20261229/final-webview.log)三档各 11 页。[专项检查](../../work/resource-ui-20261229/final-native.log)在隔离目录通过原生 IPC 预览、新建、分发、取消解除分发，核对插件归属、MCP 未知状态与敏感值不外露。示例为 [100% Skills](../../work/resource-ui-20261229/resource-webview-ZziO1N/1/skills.png)、[125% 托管库](../../work/resource-ui-20261229/resource-webview-ZziO1N/1.25/library.png)、[150% 确认目标](../../work/resource-ui-20261229/resource-webview-ZziO1N/1.5/remove.png)。缩放限定在 WebView2 进程，未调整 Windows 全局显示设置。
- [正式配置试用构建](../../work/resource-ui-20261229/final-release.log)使用 `cargo.exe build --offline --locked --release --features custom-protocol -j 4`，通过版本校验。链接器提示 MSVC 调试符号缺失（LNK4099）。工作树与测试副本的 82 个前端文件、测试产物与打包的 15 个前端文件逐字节一致。
- 按用户授权确认旧版无待保存编辑，经设置退出后再启动[第二批试用程序](../../work/resource-ui-20261229/preview/AgentDeck.exe)。沿用 `dev.agentdeck.app` 和 `%LOCALAPPDATA%\AgentDeck-v2`，已确认 Skills 本机快照、客户端关联、正文预览及编辑入口加载。未在真实资源上执行写入测试，记录不含用户真实配置、内容或实机截图。本批未提交、推送或发布，P7 签收状态不变。

## P7-UI 项目工作空间 · 2026-12-29

[Issue #3](https://github.com/James-FS/AgentDeck/issues/3) 第三批。Windows x64，在 [project-ui-20261229](../../work/project-ui-20261229/) 使用第二批完成时的前端基线、合成项目和隔离数据。实机发现的同名目录联接登记问题另作只读扫描修复，未调整数据库结构或 IPC。

- 隔离执行 `npm.cmd ci --offline`、[`npm.cmd run build`](../../work/project-ui-20261229/live-build.log)、[`npm.cmd run test`](../../work/project-ui-20261229/live-unit.log) 和 [`npm.cmd run test:e2e -- --workers=2`](../../work/project-ui-20261229/live-e2e.log)。类型检查与构建通过，Vitest 135/135、Edge 65/65。项目目录旧快捷链接断言随入口调整，覆盖登记后进入工作空间、实际查询的项目 ID、分页下限、草稿保留、用量与会话范围及返回。主脚本 gzip 150.85 kB。
- [45 组同场景截图](../../work/project-ui-20261229/review.html)对比目录、概览、文档、指令与配置方案。覆盖 800×600 至 1920×1080、960/961px 断点、双语、明暗与两种材质。修正内嵌清单继承文章样式导致的搜索框双层边框。[打包资源测量](../../work/project-ui-20261229/release/results.json)无页面溢出或控制台报错，[图集复核](../../work/project-ui-20261229/verify-gallery.log) 45 组同尺寸图片及 15 张原生图加载正常。
- 独立审查复现 22 个项目时 Ctrl+K 定位被弹窗的焦点恢复覆盖，以及靠近状态栏的行末菜单被截断。已在搜索框关闭后重新定位项目名，并让打开的菜单所在行完整滚入可视区。首次只调整菜单位置仍有 10.75px 裁切，新增的回归断言失败。修复后在 800×600 复测第 7、8 行，按钮下沿 566.75px，正文下沿 576px。重复搜索、Esc、异步计数乱序、放弃与取消草稿、用量返回均通过。[边缘菜单](../../work/project-ui-20261229/reviewer/last-edge.log) · [部分可见行](../../work/project-ui-20261229/reviewer/last-repeat.log) · [定位](../../work/project-ui-20261229/reviewer/last-locate.log) · [工作空间](../../work/project-ui-20261229/reviewer/last-workspace.log)
- `cargo.exe fmt --check` 和 [`cargo.exe test --offline --locked -j 5`](../../work/project-ui-20261229/alias-tests.log) 通过 186/186。[专项 WebView2](../../work/project-ui-20261229/alias-native.log) 使用隔离调试构建与本地合成 Codex、Claude Code 目录。通过原生 IPC 复测路径输入、刷新、登记、项目 Skills、MCP、文档、指令、配置方案、用量和会话的项目根目录、返回页签与取消登记。核对 [100% 概览](../../work/project-ui-20261229/project-webview-qQE8on/1/overview.png)、[125% Skills](../../work/project-ui-20261229/project-webview-qQE8on/1.25/skills.png)、[150% MCP](../../work/project-ui-20261229/project-webview-qQE8on/1.5/mcp.png)。[登记焦点补修前的全页脚本](../../work/project-ui-20261229/verified-webview.log)每档 11 页。缩放仅限 WebView2 进程，未改 Windows 系统显示设置。
- [试用构建](../../work/project-ui-20261229/alias-release.log)使用 `cargo.exe build --offline --locked --release --features custom-protocol -j 5`，通过 `--verify-install 0.1.0`。MSVC 调试符号缺失提示 LNK4099。82 个前端文件、82 个 Rust 构建输入和 15 个前端产物分别与受测副本逐字节一致。
- 本机空目录在后台扫描时反复替换输入框。[补测先复现](../../work/project-ui-20261229/focus-before.log)，再将加载占位限制到首次读取，保留已呈现的登记表单、焦点和现有概览数量。独立审查员用最终打包资源复核双语输入框、选区和延迟计数，验证[刷新](../../work/project-ui-20261229/reviewer/refresh.log)与[已有行定位](../../work/project-ui-20261229/reviewer/refresh-locate.log)。
- 用户授权登记当前仓库时，原生扫描拒绝 Claude Code 同项目同名目录联接，注册事务回滚。[相同样本的旧版失败记录](../../work/project-ui-20261229/alias-baseline.log)。修复后按项目内独立推导并校验的物理路径读取，保持客户端入口身份，未登记为托管分发。验证跨项目、异名、改指后拒绝与事务回滚。三档 WebView2 通过表单登记、刷新、同一 Skill 跨客户端身份及原联接保留检查。[独立复测 16/16](../../work/project-ui-20261229/reviewer/ntfs-results.log)。已有托管链接改指同名共享目录的组合情形只复核了代码路径。
- 依次通过应用内退出切换试用版，核对原进程结束后启动[最终构建](../../work/project-ui-20261229/workspace/AgentDeck.exe)。沿用正式标识和数据目录，按用户确认登记本仓库。实机已打开对应项目并核对三组七项与技能计数。未更改用户客户端配置、技能目录联接或资源正文。未提交、推送或发布，P7 仍待签收。

## P7-UI 窗口与采集状态 · 2026-12-29

Windows x64，基线 `c33cf2a`，隔离副本 [shell-ui-20261229](../../work/shell-ui-20261229/)。回归使用合成数据，用户授权的实机启动独立执行。

- `npm.cmd ci --offline`、[`npm.cmd run build`](../../work/shell-ui-20261229/third-build.log)、[`npm.cmd run test`](../../work/shell-ui-20261229/third-unit.log) 和 [`npm.cmd run test:e2e -- --workers=2`](../../work/shell-ui-20261229/third-e2e.log) 通过。类型检查、Vitest 136/136、Edge Playwright 67/67。首轮将监听警告错误提升为告警，修正后保持状态提示。品牌字号曾使 F9 超过 5 档，恢复共用标题字号后通过。明细可见性按主内容区底边复验。
- [130 组同场景对照](../../work/shell-ui-20261229/review.html)覆盖 13 个页面和子视图、640 至 1920px、双语、明暗和普通/玻璃。改前为 WebView 内容区，不含原生标题栏。补齐合成 IPC 事件解绑后复跑两版，检查[几何及控制台记录](../../work/shell-ui-20261229/release/results.json)和[图集](../../work/shell-ui-20261229/verify-gallery.log)。实看总览、分栏、托管库、项目、采集详情和窄窗。
- 独立审查发现 220px 详情栏的插件对比、MCP 编辑和历史标题叠入窗口按钮区。已限制标题可用宽度并收纳次要信息。另修复最大化状态读取失败时未处理的拒绝和采集读取失败后的过期提示。[窄栏复测](../../work/shell-ui-20261229/reviewer/verify-captions.log)与[异常和草稿检查](../../work/shell-ui-20261229/reviewer/verify-state.log)通过。
- `cargo.exe fmt --check`、`cargo.exe build --offline --locked -j 5`、[`cargo.exe test --offline --locked -j 5`](../../work/shell-ui-20261229/rust-tests.log) 通过，Rust 186/186。[原生 WebView2](../../work/shell-ui-20261229/third-webview.log) 进程缩放 100%、125%、150% 各 11 页，验证采集弹层、Esc、托盘就绪和关闭取消后草稿保留。100% 另验最大化、还原与标题区双击事件。未改 Windows 全局缩放，未实测拖到屏幕边缘贴靠或最大化按钮悬停布局。
- [试用版](../../work/shell-ui-20261229/third-release.log) 使用正式标识和目录，`--verify-install 0.1.0` 通过。链接器报告 MSVC 调试符号缺失 LNK4099。前端 83 个源文件、后端与图标等 83 个输入、15 个打包资源分别对照一致。旧版仅驻留托盘，核对路径、无窗口与 WebView 子进程后停止原托盘进程。启动[新程序](../../work/shell-ui-20261229/preview/AgentDeck.exe)并确认原本机用量总览、采集时间弹层、最小化和恢复。未发布或提交。

## P7-UI 黑白工作台与液态玻璃 · 2026-12-30

Windows x64，Node.js 24.22.3，Rust 1.100.1。隔离副本 `work/neutral-ui-1230` 使用合成数据、独立用户目录和构建目录。Edge 使用模拟 IPC，WebView2 使用隔离调试后端。测试端口 58790、58791 只配置在副本中。

- `npm.cmd ci --offline --no-audit`、[`npm.cmd run build`](../../work/neutral-ui-1230/final-build.log)、[`npm.cmd test`](../../work/neutral-ui-1230/final-unit.log) 140/140、[`npm.cmd run test:e2e -- --workers=2`](../../work/neutral-ui-1230/final-e2e.log) 74/74 通过。首轮待处理项的可访问名称回归已从界面修正，保留原断言。[新增 4 项用例](../../src/tests/e2e/appearance.spec.ts)覆盖材质与焦点、弹层阴影、断线与零值、过期快照。
- `cargo.exe fmt --check`、[`cargo.exe test --offline --locked -j 4`](../../work/neutral-ui-1230/integrated-rust.log) 197/197、[`cargo.exe clippy --offline --locked --all-targets -j 4 -- -D warnings`](../../work/neutral-ui-1230/integrated-clippy.log) 和 `cargo.exe build --offline --locked -j 4` 通过。
- [Edge 改前改后对照](../../work/neutral-ui-1230/review.html)覆盖 14 页各 12 种场景及普通、迷你托盘共 24 组，[384 张图片](../../work/neutral-ui-1230/verify-gallery.log)和 [63 组补充检查](../../work/neutral-ui-1230/finalChecks/checks.json)通过。独立复核通过 [84 组常规](../../work/neutral-ui-1230/reviewer/review-data.json)、[57 组边界](../../work/neutral-ui-1230/reviewer/stress-data.json)及 [16 组弹层复测](../../work/neutral-ui-1230/reviewer/layers-data.json)。覆盖强制颜色、降低透明度、两种材质、键盘与焦点返回。
- [WebView2](../../work/neutral-ui-1230/native-final.log) 进程缩放 100%、125%、150% 各验 12 页及两种托盘尺寸。初次集成复用了未包含扩展模块的旧调试产物，重建应用后[通过](../../work/neutral-ui-1230/native-recheck.log)。追加联调时随机调试端口被 Node 拒绝，隔离脚本改用空闲高端口后[三档复测通过](../../work/neutral-ui-1230/verified-peer-native.log)。Ctrl+K 定位「栗子」、权限展示、启用、隐藏、搜索重开、停用与主题同步正常。
- [本机预览构建](../../work/neutral-ui-1230/verified-preview.log)使用 `cargo.exe build --offline --locked --release --features custom-protocol -j 4`，MSVC 提示缺少调试符号 LNK4099。[版本自检](../../work/neutral-ui-1230/verify-preview.log) `--verify-install 0.1.0` 通过。19 个 UI 文件、37 个并行功能文件、159 个预览输入与 20 个前端产物分别核对一致。未替换运行实例、提交或发布。
- 未更改 Windows 全局缩放，未跨屏实测，未在真实用户目录运行新版。此次界面验收不覆盖 Q1，P7 仍待签收。

**2026-12-30 08:11（UTC+8）实机试用补记。** 上述隔离验收结束后，用户明确要求用本机数据启动。核对当时没有旧实例后启动[预览程序](../../work/neutral-ui-1230/preview/AgentDeck.exe)，确认总览和用量读数已加载。09:03 复核单实例响应正常，程序摘要与版本自检记录相同。未在实机执行回归测试。参见[桌面交接](handoff-desktop-optimization.md)。

**外观入口调整复验（F9、F13）。** 在 Windows x64 隔离副本 `work/overview-settings-1230` 中执行 `npm.cmd ci`、`npm.cmd run build`、`npm.cmd test`（140/140）与 `npm.cmd run test:e2e -- --workers=2`（74/74），全部通过。外观用例覆盖从设置切换、重载保留、键盘焦点、强制颜色和总览布局。[单元测试](../../work/overview-settings-1230/unit.log) · [端到端测试](../../work/overview-settings-1230/e2e.log)

- Edge 用合成 IPC 对照总览和设置各 12 组，覆盖中英文、浅深主题、两种材质、640–1920 像素窗口和 100%、125%、150% DPR。复核截图确认 640 像素宽时总览顶栏收为一行，刷新按钮与窗口控件保持间隔。[顶栏对照](../../work/overview-settings-1230/overview-header-comparison.png)
- `cargo.exe build --offline --locked -j 4` 通过，有 LNK4099 调试符号警告。WebView2 隔离调试端口使用 58794，进程级三档缩放各通过 11 页检查，已打开总览与设置截图复核。未调整 Windows 系统缩放，未切换实机预览程序。37 个「栗子」联调输入的摘要与交接记录一致。[WebView2 日志](../../work/overview-settings-1230/webview.log) · [三档截图](../../work/overview-settings-1230/webview-appearance.png)

**外观入口调整实机验收。** 2026-12-30 09:19（UTC+8）按用户授权，从共享工作树复制并验证 209 个构建输入。`npm.cmd ci`、`npm.cmd run build`、`cargo.exe build --offline --locked --release --features custom-protocol -j 4` 与 `--verify-install 0.1.0` 通过，链接器提示 LNK4099。实机程序的前端产物与隔离验证逐文件一致，37 个「栗子」联调输入的摘要与交接记录一致。用户从托盘正常退出旧版后启动新版，核对单实例读到现有数据，窗口停在总览，顶栏只保留刷新业务操作。实机检查只记录界面状态，未保存本机用量截图。[版本自检](../../work/overview-settings-live-1230/verify-preview.log)

**总览占比刷新复验（F9、F28）。** 在 `work/overview-refresh-1230/src` 中运行 `npm.cmd run build`、`npm.cmd test`（140/140）、`npm.cmd run test:e2e -- --workers=2`（75/75），均通过。使用同一模拟 IPC 延迟场景，旧版读取期间占比列表消失，修复后保留原列表和选中状态，同一范围的新结果原地更新。测试覆盖切换日期、切换维度和历史窗口中的后台更新。打开 Edge 三档 DPR 的刷新中截图核对。现有隔离 Debug 后端加载新前端，WebView2 进程缩放 100%、125%、150% 各通过 11 页检查。实机仍运行上一预览版。[改前改后](../../work/overview-refresh-1230/pending-comparison.png) · [端到端测试](../../work/overview-refresh-1230/e2e.log) · [WebView2](../../work/overview-refresh-1230/webview-final.log)

**按通知范围刷新复验（F9、F28、F29、F31）。** Windows 隔离副本 `work/overview-event-scope-1230` 通过前端构建、单元测试 140/140、端到端 76/76、`cargo fmt --check`、Rust 调试构建及 Rust 测试 197/197。后端重新导出的绑定仅增加额度命令及用量通知的两项标记。端到端验证额度通知只取快照、选中日零点前结束的变更不重查占比、选中日内的变更原地更新、切换日期和维度显示读取状态。Edge 三档 DPR 共 12 对截图布局一致，WebView2 进程缩放 100%、125%、150% 各通过 11 页。使用合成数据，未切换实机。[端到端日志](../../work/overview-event-scope-1230/e2e.log) · [界面对照](../../work/overview-event-scope-1230/overview-comparison.png) · [WebView2](../../work/overview-event-scope-1230/webview.log)

**按通知范围刷新实机验收。** 2026-12-30 11:35（UTC+8）完成 Release 构建与 `--verify-install 0.1.0` 自检。209 个构建输入复核一致，26 个「栗子」专属输入与工作树一致，前端产物与隔离验收逐文件一致。旧版从设置正常退出，启动新版单实例沿用现有数据。实机观察到本地额度快照更新时间推进，期间占比列表在 16 次采样中均可见。后台用量观察到 3 种占比读数，18 次采样均保留列表。手动切换模型／客户端和上一周时均出现「正在读取用量」，随后结果正常显示。最终留在今天的模型占比。当前额度实例未授权，未执行官方联网查询。[版本自检](../../work/overview-event-scope-live-1230/verify-preview.log)

**总览后台通知合并复验（F9、F28、F29、F31）。** Windows 隔离副本 `work/overview-refresh-queue-1230` 通过前端构建、单元测试 140/140、端到端 78/78。延迟 IPC 验证同一查询未返回时，4 次通知只启动 1 次查询，返回后补查 1 次。旧版在相同场景发出 4 次请求。验证手动刷新和切换维度立即执行，旧结果和旧范围的待执行请求失效。Edge 三档 DPR 的 12 对同场景截图像素一致，沿用原调试后端的 WebView2 三档各通过 11 页。实机仍为上一预览版。[端到端日志](../../work/overview-refresh-queue-1230/e2e.log) · [旧版对照](../../work/overview-refresh-queue-1230/baseline-e2e.log) · [WebView2](../../work/overview-refresh-queue-1230/webview.log)

**总览后台通知合并实机启动。** 2026-12-30 15:43（UTC+8）按用户授权启动基于当前工作树的 Release 预览版。构建前复制并核对 211 个输入，包含 26 个「栗子」专属输入。隔离副本 `work/overview-refresh-queue-live-1230` 通过 `npm.cmd ci`、`npm.cmd run build`、`npm.cmd test`（140/140）、`npm.cmd run test:e2e -- --config playwright.live-check.config.ts --workers=2`（78/78）、`cargo.exe build --offline --locked --release --features custom-protocol -j 5` 和版本自检。链接提示 LNK4099。原生窗口可见，用户在进入总览前按 Esc 停止了界面操作。16:21 复核进程路径、单实例响应和文件摘要，构建输入与工作树一致；总览加载与请求合并仍待在最新实例核对。[端到端日志](../../work/overview-refresh-queue-live-1230/e2e.log) · [版本自检](../../work/overview-refresh-queue-live-1230/verify-preview.log)

### EXN-05：门禁前离线阅读包验收

独立的零权限 `extensions/news/news.adext` 未注册到发行版。在两套合成 Chromium 流程中验证中英、宽窄与明暗模式、七源状态、纯文本摘要、外部打开拒绝/成功、稍后读、焦点返回、来源显隐与排序、清除确认及取消；实际打包的 Worker 空授权无资讯。打包可重复；本项不验收七源生产联网、宿主落盘、系统实际外链或 Windows 原生布局。

### EXN-02：目录交互（无新增生产宿主权限）

真实 Shell、目录、侧栏、Ctrl+K 及单一 `extensionPanel?panel=<id>` 路由共享同一面板注册快照。准入状态只来自宿主；排序、固定和最近路由只是本地显示偏好。无注册表时不显示假资讯。桌宠仍使用原方法，不显示面板开关。合成注册关卡覆盖取消零授权/打开、内容过期需重审、异步打开失败不丢已启用状态、重试、离开/迟到释放、键盘排序、取消固定后搜索打开、未知或被撤权路由回中心。真实宿主连接、实际停止在途请求、系统 DPI/托盘/发行包和七源生产回归后续单列，不能以合成注册验收。
