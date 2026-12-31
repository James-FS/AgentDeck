# 新会话交接｜P7 扩展中心与官方资讯

**接手现状（2026-12-31）**：[扩展中心离线阶段](progress.md#exn-扩展中心与资讯)已合入主线。接手时核对实际 HEAD 和[最新验收](acceptance.md#exn-扩展中心与资讯)，不要重做离线目录和已留证的来源核验。下一道门槛是获准的隔离 Windows 环境中的 EXN-01 原生验证与独立复核；通过前不接生产资讯网络。本交接不授权启动或安装到用户实机、发布或改动既有门禁。

以下为 **2026-12-30 23:57 UTC+8 的开工快照**。提示词、角色和命令留作溯源，不是当前进度或授权。

## 可直接粘贴给新会话

> 请在 AgentDeck 仓库根目录接手实施。先读 AGENTS.md、docs/refactor/handoff-extension-center-news.md 和 docs/refactor/extension-center-news-plan.md，再核对工作树与适用技能。已确认做 AgentDeck 扩展中心和官方资讯插件，允许资讯按授权联网，原有客户端 Plugins 保持不变，第三方市场后置。请按 EXN-01 至 EXN-06 完成 A+B，先在隔离环境验证面板权限和七个来源，再实现中心与资讯、测试、独审复测和记录。保留栗子、已有改动和发布暂停状态。缺少某源的实测证据就逐项报告，继续其他可做工作。无需重复询问已批准范围。不要切换实机版本、提交、推送或发布。

## 现场与范围

- 编写方案时为唯一 Git 工作树，main 跟踪 origin/main。文档提交前本地与远端 main 的基线均为 `55b9a2ab66f9cb953d2e245bece9ec2c3a4e0c5d`。本地时间采用 China Standard Time。
- 开工时暂存、未暂存、未跟踪均为空。此次文档提交新增[实施方案](extension-center-news-plan.md)与本文件，更新 [progress](progress.md)、[decisions](decisions.md)、[acceptance](acceptance.md)。没有改动生产代码、依赖、正式 design.md 或原生 Plugins。接手时核对当前 HEAD 和文件可见性，若有其他差异先辨认归属，保留现有成果。
- 本次仅做调研和文档。上一会话交互示意使用合成数据，展示过侧栏固定、热榜、稍后读、关注和提醒预览。它不在工程中，不是交付依赖。正式实现按方案 §3，推送预览和文本工具不作为本轮正式功能。
- [正式方案](design.md) §2、§3、§4–5、§7–10，[扩展增量决策](decisions.md#exn-扩展中心与资讯) 与 [栗子说明](../../extensions/chestnut/README.md) 为开工依据。F45/46 保持原生行为，F49–53 检查桌面集成，F30/32 只回归。重点 D2、D4、D17、D19–20、D24、D29、D33–35、D37–41、D44、D49。旧 [通用提案](extension-center-proposal.md) 供参考，其中的第三方运行环境、发行和在线市场未获批准。
- 用户已确认本轮范围及资讯联网。原定后续批次 C 包含 RSS、关注词、系统推送及任务联动。不得把授权解释为所有插件均可联网。保留 [桌面优化交接](handoff-desktop-optimization.md) 的暂停发布约束。P7 未签收，Q1 未达标。不要依据历史路径启动或覆盖实机预览。

## 从哪里开始

在仓库根目录执行以下只读核对。若 HEAD 已变化，先比较本轮涉及的文件，不重置工作树。

```powershell
Get-Location
git worktree list
git status --short --branch
git rev-parse HEAD
git diff --stat
git diff --cached --stat
Get-ChildItem -LiteralPath docs/refactor -Filter '*extension*'
```

1. Lead 读方案 §6 的任务卡并登记进度。UI 读 [agentdeck-ui-design](../../.agents/skills/agentdeck-ui-design/SKILL.md)，独审读 [agentdeck-review](../../.agents/skills/agentdeck-review/SKILL.md)。关键机制归 Astra，开发沿样板工作，审查冻结对应差异，不并发写同一文件或生成绑定。
2. EXN-01 先读 [注册表](../../src-tauri/src/extensions/mod.rs)、[命令](../../src-tauri/src/commands/extensions.rs)、[IPC 入口](../../src-tauri/src/desktop/mod.rs)、[视图桥](../../src/features/extensions/bridge.js) 和 [浮窗接线](../../src/features/extensions/overlay.ts)。用第二个离线测试包和栗子验证 panel 与 overlay 并存。特别检查子帧对主窗口 IPC 的实际访问。没有原生否定证据不得开放联网桥。
3. EXN-03 可同步完成七源公开访问核验，按方案 §5 逐项登记。先核对访问规则和实际返回，不用真实 Cookie 或账户。看 [HTTPS](../../src-tauri/src/https.rs) 现有能力，优先做一个合成样本与真实来源对照的完整样板。不要让联网测试依赖用户配置或 CI。
4. EXN-02 对照 [App.vue](../../src/app/App.vue)、[router.ts](../../src/app/router.ts)、[GlobalSearch.vue](../../src/app/GlobalSearch.vue)、[useExtensions.ts](../../src/features/extensions/useExtensions.ts) 和 [Settings.vue](../../src/features/settings/Settings.vue)。现有 [单测](../../src/tests/unit/desktop.spec.ts) 和 [工作台 E2E](../../src/tests/e2e/workbench.spec.ts) 断言设置页定位。迁移到中心时保留首次授权、重复定位、可见性和取消离开等原意，补测原设置直达入口，不能删断言换通过。
5. EXN-04 和 EXN-05 补齐七源与面板、构建内置包、更新用户说明。EXN-06 做隔离打包、回归、独审和复测，更新三份记录。按方案 §7 分项提交证据，未覆盖项不得标记通过。

## 验证记录与执行命令

本次在仓库根实际执行了 `Get-Location`、`git worktree list`、`git status --short --branch`、`git branch --show-current`、`git rev-parse HEAD`、`Get-Date`、`Get-TimeZone`，用 `Get-Content` 和 `rg` 核对正式方案、记录、代码和测试。工作树基线如上。文档末轮检查见 [acceptance](acceptance.md#exn-扩展中心与资讯)。本次未运行产品构建或测试，未实测七个源、原生权限及系统缩放。

以下供下一会话执行。按 [工具链](toolchain.md) 在仓库的 work/ 下建立独立副本，保留 src、src-tauri、extensions、所需夹具及构建配置的相对位置。不要复制真实用户数据或复用已运行的配置。确保有独立测试根目录、开发端口和 target。以下示例从副本根开始，每一步检查退出码，失败先查明原因。静态 UI 检查从原仓库根执行，参数指向被测副本。

```powershell
# 原仓库根，将示例目录名换成本轮实际副本目录名
node.exe .agents/skills/agentdeck-ui-design/scripts/check-ui-tokens.mjs --root work/exn-verify
```

```powershell
# 隔离副本根
$copyRoot = (Get-Location).Path
$env:CARGO_TARGET_DIR = Join-Path $copyRoot 'target'
$env:NO_PROXY = '127.0.0.1,localhost'
Set-Location src
npm.cmd ci
Set-Location ../src-tauri
cargo.exe fmt --check
cargo.exe run --offline --locked -- --export
cargo.exe test --offline --locked
cargo.exe clippy --offline --locked --all-targets -- -D warnings
Set-Location ../src
npm.cmd run build
npm.cmd run test
npm.cmd run test:e2e -- --workers=2
Set-Location ..
node.exe src/node_modules/typescript/bin/tsc -p extensions/chestnut
node.exe --test extensions/chestnut/test/state.test.mjs
Set-Location src-tauri
cargo.exe build --offline --locked
Set-Location ../src
node.exe ../extensions/chestnut/test/webview.mjs
```

对比导出绑定与提交候选，保证重复生成一致。从副本 src 运行原仓库 .agents/skills/agentdeck-ui-design/scripts/webview.mjs，按实际路径调用。按现有脚本的隔离约定新增资讯包构建、单测与原生面板验证，并把真实命令补入验收记录。既有栗子脚本和 11 页截图不能代替新增面板的验证。区分 Edge 模拟、WebView2 进程缩放和 Windows 系统实测。

## 停止条件与交付

- 如隔离失败、能够越权、停用后仍可发起请求，停止该能力接入，修复根因后独立复测，其他不依赖部分继续。不得降低系统安全控制或引入未批准的运行引擎。
- 单源不可用时报告原因、证据和影响，继续其他来源。需要额外付费服务、集中代理、改变七源目标、第三方安装或扩大权限时只暂停相应部分并向产品负责人说明。
- 交付包括工程差异、测试与截图位置、各来源实测表、独审和复测结果、已知限制。未确认的安装、实机切换、提交、推送和发布均不执行。交接文档本身不授予额外权限。
