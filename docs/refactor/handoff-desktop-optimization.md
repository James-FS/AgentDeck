# AgentDeck 桌面版交接｜继续优化，暂停发布

**2026-12-30 16:21（UTC+8） · Windows x64 · P7-UI 桌面工作台 · 实机试用中**

当前运行的是[合并后台刷新的预览版](../../work/overview-refresh-queue-live-1230/AgentDeck.exe)。实机试用与新一轮开发以当前共享工作树为基线。下一项优化由用户指定，发布仍暂停。

## 新对话可直接使用

> 请在 D:\Code\AgentDeck 接手。先读 AGENTS.md 和 docs/refactor/handoff-desktop-optimization.md，核对工作树和运行版本。延续当前黑白工作台、液态玻璃、统一托盘面板和已有统计口径。保留总览按范围刷新、后台请求合并以及手动操作即时响应。另一个对话在开发「栗子」，请保留它和共享工作树中的现有改动。用独立副本和合成数据验证，按我下一条需求确定范围。实机切换、提交、推送和发布以当次授权为准。

## 接手现场

- 唯一工作树为 `D:\Code\AgentDeck`。本地 `main` 与跟踪引用 `origin/main` 均指向 [ed0ef4223afceff1497faa8f50a8e96479e0a358](https://github.com/James-FS/AgentDeck/commit/ed0ef4223afceff1497faa8f50a8e96479e0a358)。交接前有 44 个已跟踪文件的未暂存修改、33 个未跟踪文件，暂存区为空。本文仍未跟踪。
- 15:43 按用户授权启动 [AgentDeck 0.1.0 预览版](../../work/overview-refresh-queue-live-1230/AgentDeck.exe)。16:21 复核单实例 PID `51336` 响应正常，沿用 `%LOCALAPPDATA%\AgentDeck-v2\`。版本号与旧预览相同，用程序路径和 SHA-256 `AFBA298F1EC20EDC1559ABDAC06EE2F8455ED87152607560E7DBB3FF7A41D85C` 辨认。211 个构建输入与当前工作树摘要一致。[自检和摘要](../../work/overview-refresh-queue-live-1230/verify-preview.log) · [构建输入](../../work/overview-refresh-queue-live-1230/inputs.sha256)
- 新版原生窗口已打开。进入总览前，用户按 Esc 停止了界面操作，所以最新实例的总览首屏与请求合并尚未实机复核。11:35 的上一版已用现有数据验证本地额度快照更新时间推进、占比就地更新和手动切换加载状态。两次验证的范围见[验收](acceptance.md#p7-ui-黑白工作台与液态玻璃--2026-12-30)。
- 用户关闭主窗口后，进程可能仍驻留托盘。若后续获准切换，先检查有无未保存草稿，从设置或托盘正常退出，确认旧进程退出后再启动一个实例。不要使用旧版程序打开已升级的索引。

在仓库根目录重新核对。检查结果如有变化，保留现场，以新结果为准。

```powershell
git worktree list
git status --short --branch --untracked-files=all
git rev-parse HEAD
git rev-parse origin/main
git log -5 --oneline
Get-Process -Name AgentDeck -ErrorAction SilentlyContinue | Select-Object Id, Path, Responding
```

## 两个对话的改动边界

| 范围 | 接手时关注 |
| --- | --- |
| 本轮 P7-UI，Lead 负责 | 总览、额度、托盘与趋势图刷新。主要文件见下节。共享样式、文案和图标也含更早的工作台改版。保留未跟踪的 [useRefreshQueue.ts](../../src/shared/useRefreshQueue.ts) 和 [appearance.spec.ts](../../src/tests/e2e/appearance.spec.ts)。 |
| 另一对话的「栗子」扩展 | 保留 `extensions/chestnut/`、`src/features/extensions/`、`src/overlay.html`、`src-tauri/src/extensions/`、`src-tauri/src/commands/extensions.rs` 和 `src-tauri/src/desktop/extension_activity.rs`。26 个专属输入已原样纳入最新构建。命令注册、桌面入口、设置、搜索、绑定、打包和测试也有共享改动，按差异合并。见[扩展说明](../../extensions/chestnut/README.md)。 |
| 其他工作树增量 | 最新预览还包含资源及历史页的搜索控件调整，包括未跟踪的 [SearchField.vue](../../src/shared/SearchField.vue)。交接只核对构建输入，保留现有修改，具体归属以协作记录为准。 |
| 共享记录与既有资料 | 进度、决策、验收分别含两边的记录。保留原有 `handoff-current.md` 改动、两份提案及 `assets/chestnut-poses.png`。不推定其他改动的归属。 |

需要同时改同一文件时，先协调写入范围。隔离副本从**当前工作树**带上所需的未跟踪输入，单独使用构建目录和端口。回写前比对源文件，遇到并行变化仅暂停冲突部分。不要拿旧副本整目录覆盖，也不要用清理或还原命令整理现场。

## 用户已选定的界面方向

用户选择「日常工作台」，参考 TokenTracker 的黑白层次和玻璃按钮。以[实际界面对照](../../work/neutral-ui-1230/review.html)为准，按空格切换前后。可直接看[浅色](../../work/neutral-ui-1230/candidate/overview-1280x800-1-zh-light-glass.png)与[深色](../../work/neutral-ui-1230/candidate/overview-1280x800-1.5-zh-dark-glass.png)总览。均为合成数据。旧 README 截图早于这次改版。

- [总览](../../src/features/overview/Overview.vue)突出今日用量、七日趋势与选中日的模型或客户端占比，右栏放额度、资源和待处理项。总览右上角的业务操作只保留刷新。主题和液态玻璃统一在「设置 → 外观」调整。
- [公共样式](../../src/shared/style.css)以黑白灰为主，绿色集中在图表和状态。液态玻璃默认关闭，开启时独立按钮、导航选中项、分段选择器、弹层和托盘操作都有对应效果。保留键盘焦点、强制颜色和降低透明度支持，切换不应挪动布局。
- [趋势图](../../src/features/usage/TrendChart.vue)的折线遇到缺失或未知值断开，零值落在基线。切换柱图保留所选日期。总览按本地自然日，[用量分析](../../src/features/usage/Usage.vue)按 UTC。[额度](../../src/features/overview/QuotaSummary.vue)过期时折叠历史比例，当前可用额度已用达到 90% 时仅原位强调。

按[正式方案](design.md)核对 F9–F13、F28–F34、F49、F51、F52 和 D1、D3、D8、D16、D19、D32、D39。详见[进度](progress.md#p7-ui-黑白工作台与液态玻璃--2026-12-30)、[决策](decisions.md#p7-ui-黑白工作台与液态玻璃--2026-12-30)与[验收](acceptance.md#p7-ui-黑白工作台与液态玻璃--2026-12-30)。

## 本轮刷新契约（F9、F28、F29、F31、F32）

| 行为 | 入口与验收 |
| --- | --- |
| 额度通知只读取额度快照 | [useSummary.ts](../../src/features/overview/useSummary.ts)独立维护摘要与额度结果。[Rust 命令](../../src-tauri/src/commands/mod.rs)的 `get_overview_quotas` 复用[摘要构建](../../src-tauri/src/desktop/summary.rs)中的同一配额读取。总览和统一托盘面板继续共用口径。 |
| 用量通知按日期更新占比 | [桌面事件](../../src-tauri/src/desktop/mod.rs)标记记录变化和额度变化。[应用分发](../../src/app/App.vue)传递记录变化的半开区间，`Overview.vue` 按本地自然日判断交集。无具体范围的批量变更按可能影响当前范围处理。 |
| 合并同一后台查询 | [useRefreshQueue.ts](../../src/shared/useRefreshQueue.ts)在执行中保留一次待补查，完成后执行。应用在摘要、额度、历史趋势、占比和总览的按模型趋势。旧版收到 4 次延迟通知发出 4 次请求，新版为 1 次执行加 1 次补查。 |
| 手动操作立即开始 | 手动刷新、新日期、模型／客户端维度切换直接启动查询。后台更新保持列表，显式切换统计范围时显示「正在读取用量」。较早返回的结果及旧范围的待执行请求失效。[端到端用例](../../src/tests/e2e/appearance.spec.ts) |

后台采集继续监听本机日志并增量读取。总览刷新读取快照。Codex 官方额度查询走授权后的额度操作，目前实机选中实例未授权。另一个曾讨论但未实现的优化是窗口隐藏时暂停界面重读，后台继续采集，重新可见时补读。若用户选择继续此项，先确认主窗口与托盘窗口各自的可见性和订阅，再用测试验证恢复刷新。

## 已完成并推送的工作

| 提交 | 交付内容 | 下一次修改从哪里看 |
| --- | --- | --- |
| `6dc6e9d`、`03dc0e9`、`c33cf2a` | Skill 正文搜索、旧版归档、桌面工作台、用量图表、资源分栏、项目工作空间和文档 | [项目工作空间记录](handoff-agent-workspace-live.md)及 [UI 规范](../../.agents/skills/agentdeck-ui-design/SKILL.md) |
| `2b30ef8` | 一体化标题栏、侧栏底部采集状态和新图标 | [App.vue](../../src/app/App.vue)、[WindowActions.vue](../../src/app/WindowActions.vue) |
| `e7fb5b8` | Codex 任务轮次计时、SQLite v12 历史补录、实时监控 | [轮次关联](../../src-tauri/src/usage/turns.rs)、[聚合查询](../../src-tauri/src/usage/query.rs)、[实时数据](../../src-tauri/src/usage/live.rs)、[监控页面](../../src/features/usage/Monitor.vue) |
| `3ed3bf8` | 合并托盘和独立悬浮窗，支持临时、置顶与迷你状态 | [托盘与窗口](../../src-tauri/src/desktop/tray.rs)、[统一面板](../../src/features/overview/Popover.vue)、[外观偏好](../../src/features/settings/Settings.vue) |
| `68aef77`、`ed0ef42` | 用户指南、README、合成数据截图和深浅色面板示例 | [项目首页](../../README.md)、[用户指南](p7-user-guide.md)、[截图目录](../screenshots/) |

## 继续优化时要保留的行为

1. **一个主窗口，一个快捷面板。** 托盘左键在工作区右下角临时打开，失焦收起。「置顶监控」和图钉复用同一个 `popover`，置顶后可拖动、折叠。重复打开应展开已有窗口。独立的 `MonitorWidget.vue` 已移除。透明度和自动收起在「设置 → 外观 → 快捷面板」。托盘右键仍是系统菜单。
2. **计时口径分开。** 近 60 秒输出均速来自日志写入量，日志可能延迟或成批写入。整轮吞吐量包含工具执行和等待。单次请求速度依赖请求计时，有生成区间才计为实测。无证据时保留缺失状态。没有主动调用模型测速，也没有接入代理。
3. **历史补录保留原始用量。** v11 升 v12 时已备份并核对已有记录。升级只为旧游标前的记录补关联，避免重复累计。缺失日志、未完成或被筛选截断的轮次不能强算。不要清空、重新创建或回退本机数据库来验证。
4. **界面延续桌面工作台风格。** 保留清晰分栏、紧凑列表、语义化绿色、浅深主题和可选液态玻璃。按需读取[项目技能](../../AGENTS.md)，尤其注意标题栏控件避让、键盘操作和窄窗口。不要将真实路径、账号、对话或用量截图放入仓库。

## 验证与剩余风险

- **最新实机构建快照** `work/overview-refresh-queue-live-1230`。在 `src` 运行 `npm.cmd ci`、`npm.cmd run build`、`npm.cmd test`（140/140）、`npm.cmd run test:e2e -- --config playwright.live-check.config.ts --workers=2`（78/78）。在 `src-tauri` 运行 `cargo.exe build --offline --locked --release --features custom-protocol -j 5`，有 LNK4099 调试符号警告。`AgentDeck.exe --verify-install 0.1.0` 通过。[端到端日志](../../work/overview-refresh-queue-live-1230/e2e.log) · [Release 日志](../../work/overview-refresh-queue-live-1230/cargo-build.log)
- **通知合并隔离专项** `work/overview-refresh-queue-1230`。Edge 12 对静态总览截图像素一致，已打开复核。沿用已验证调试后端的 WebView2 进程级 100%、125%、150% 各通过 11 页。旧版在同一延迟用例中按预期失败，新版通过。按通知范围刷新那一轮的 Rust 测试为 197/197。[截图](../../work/overview-refresh-queue-1230/overview-comparison.png) · [旧版用例](../../work/overview-refresh-queue-1230/baseline-e2e.log) · [WebView2](../../work/overview-refresh-queue-1230/webview.log) · [Rust 测试](../../work/overview-event-scope-1230/rust-test.log)
- **已有扩展隔离联调**覆盖 Ctrl+K 搜索「栗子」、权限展示、启用、隐藏、重新打开、停用和主题同步。相关成果保留在工作树。实机试用期间未代为启用扩展。[联调记录](../../work/neutral-ui-1230/verified-peer-native.log)
- 后续回归在新建的隔离副本中进行。工具链见 [toolchain.md](toolchain.md)。Debug 隔离使用 `AGENTDECK_TEST_ROOT` 和 `AGENTDECK_P0_WEBVIEW`，不要拿正式数据目录做测试。若涉及 IPC，从后端重新导出绑定并核对差异。
- 尚未完整验证跨屏拖动、Windows 系统级不同缩放、真实登录自启动、正式安装卸载和在线更新。Q1 完整进程树 420 MiB 门槛仍未通过，P7 待产品负责人签收。

## 下一步与边界

新对话由接手者按用户补充的目标确定文件范围。若继续验证实机，先复核 PID、程序路径和是否已有主窗口。需要界面操作时按当次授权打开总览，检查现有数据、后台用量更新时占比保持可见、手动刷新和日期／维度切换。重现连续通知与慢查询时使用隔离样本，实机可观察自然采集。上一轮 Esc 仅停止当时的界面操作，新的操作以新对话授权为准。

本地重新构建可按[打包说明](../../src-tauri/packaging/README.md)在仓库根目录先运行 `npm.cmd --prefix .\src ci`，再运行 `pwsh -NoProfile -File .\src-tauri\packaging.ps1 -OutputDirectory .\work\windows-local`，取日志 `Packaging run` 指向目录中的 `AgentDeck.exe`。切换前从设置或托盘正常退出旧版。此前已清理部分旧产物，历史报告中的本地二进制链接可能失效。

若继续做监控和面板，对照[正式方案](design.md)的 F30、F32、F34、F49 和 D4、D19、D44、D49。先复现具体问题，保留改前截图，再做小范围修改与回归。重大选型、产品范围、实机数据操作和发布使用当次授权。正式方案须经批准后修改。

上次发布为 [v0.1.0 预发行版](../releases/v0.1.0.md)。仅在用户重新要求发布后，再核对 GitHub 状态和版本号，按[打包说明](../../src-tauri/packaging/README.md)准备 Windows 安装版、免安装版、校验摘要和详细更新说明。此前的预览程序不作为发布资产。
