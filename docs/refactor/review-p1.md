# P1 独立复核报告

日期：2026-12-19\
最终结论：**通过**。初审四项缺陷均已修复；完整 E2E、20 格 × 5 页矩阵、补充间距/窄窗/资源交互及 WebView 生命周期证据已完成。本次针对主题 radio 的独立 Playwright 复测 2/2 通过：ArrowRight 从 System 选择 Light 并同步焦点、aria-checked、localStorage、data-theme 与 computed background；Space 选择 Dark；随后 Tab/ArrowRight 进入 Language 组并选择简体中文、更新 lang。未发现新的阻断缺陷。真实 WebView 暗主题和语言偏好跨进程恢复、完整键盘焦点巡检仍未单独完成；演示样本不构成真实扫描、解析或用量验收。先前审查 PID 44320 的启动 argv 未记录，5 秒存活原因无法归因；Lead 后续受控 D35 生命周期验证通过，因此不作为阻塞。

## 范围与环境

- 范围：冻结的 src/、src-tauri/ 和根级工程配置；适用 F9–F13、F51、D39/D41。依据正式设计 docs/refactor/design.md §2–§8、D39/D41、review-p1-checklist.md 与 agentdeck-review 流程。
- 工作树：D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie；分支 cindy/proud-ritchie；HEAD ac7c4e06488a0f30efcd01a88adc2e34f8838e13。
- 环境：Windows 11 家庭版中文版 10.0.26300；Node v24.22.3；npm 12.2.3；Playwright 1.56.1；Microsoft Edge 与 WebView2 159.0.4402.55。
- 独立单测：npm.cmd --prefix src test，exit 0，4 个 test files、26/26 tests。原始输出：[unit.log](../../work/review-p1/independent-run-2026-12-19-unit.log)。
- 独立 E2E：npm.cmd --prefix src run test:e2e -- --output D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p1\independent-run-2026-12-19，exit 0，27/27 tests，41.5s。输出目录指定在 work/review-p1 下；未写入或清理 src/test-results。原始输出：[e2e.log](../../work/review-p1/independent-run-2026-12-19-e2e.log)。
- E2E 包含 20 个矩阵测试，每格实际进入 Skills、Plugins、MCP、Overview、Settings 五页并截图，共 100 张矩阵 PNG。按源码循环展开统计显式 expect 调用为 1,316；Playwright CLI 不汇总 expect 次数，计数及分项见[运行摘要](../../work/review-p1/independent-run-2026-12-19/independent-run-summary.txt)。不计 locator assertion 的内部重试次数。
- 真实 Tauri 复测使用已有 src-tauri/target/release/agentdeck-p0.exe，没有重新 build。通过 ProcessStartInfo.UseShellExecute=false 启动，AGENTDECK_P0_WEBVIEW 指向新建的隔离目录 src-tauri/target/p1-review-20261219-reviewer-htscfl。进程、存储和截图证据见[生命周期日志](../../work/review-p1/independent-run-2026-12-19/tauri-lifecycle.txt)、[恢复断言](../../work/review-p1/independent-run-2026-12-19/tauri-reopen-assertions.txt)、[重开截图](../../work/review-p1/independent-run-2026-12-19/tauri-reopened-window.bmp)和[重开前截图](../../work/review-p1/independent-run-2026-12-19/tauri-open-window-capture.png)。
- 本轮缺项仅用 Playwright 管理的无头 Edge 与进程内 Vite 服务补验；未操作桌面或 OS 级键鼠。输出目录为 work/review-p1/follow-up-2026-12-19-reviewer-keyboard-final/，结果见[补验 JSON](../../work/review-p1/follow-up-2026-12-19-reviewer-keyboard-final/follow-up-results.json)和[运行日志](../../work/review-p1/follow-up-2026-12-19-reviewer-keyboard-final/run.log)。窄侧栏截图包括 navigation-zh/en-630/600.png，交互截图为 settings-keyboard.png、plugins-keyboard.png、mcp-keyboard.png。
- 测试输出仅有 npm 的 Unknown env config global-ignore-file 和 NO_COLOR/FORCE_COLOR 警告，测试均通过。没有独立运行 npm ci、build 或 check.ps1；Lead 转交的开发记录称 check.ps1 exit 0，该结果不是本次独立验证。

复测期间没有修改 src/、.gitignore、src-tauri/ 或 Lead 独占文档。src/test-results/playwright/.last-run.json 的时间戳为 2026-12-19 15:53:05；根 .gitignore 第 10 行的 src/test-results/ 规则由 git check-ignore 确认生效。本报告只写 review-p1.md，原有 8 张验收图和其他旧文件均保留。

## 初审四项缺陷与修复复验

| 初审缺陷 | 初审位置、复现和影响 | 复验结果 |
|---|---|---|
| V1.15 图标有 4 个尺寸档位 | App.vue:31,36；Resources.vue:30,32,46；Overview.vue:23。初审扫描值为 14/15/16/20px，超过最多 3 档要求，导致图标视觉层级不统一。 | **已解决**。当前为 14/16/20px 三档；每个矩阵页面均测量 SVG 实际宽度，断言档位数 ≤3。 |
| 资源页演示标记只在页脚 | 初审位置 App.vue:41-44、Resources.vue:28-42。进入 Skills、Plugins 或 MCP 时，只有页脚小字说明演示性质，用户可能误以为是实际发现结果。 | **已解决**。Skills/Plugins/MCP 页头均显示“仅用于交互演示 / For interaction only”；矩阵逐页断言。 |
| 无匹配资源时详情正文消失 | 初审位置 Resources.vue:19,45-58。打开 Skills 并搜索 no-such-resource 时 current 为空，article 被 v-if 隐藏，右栏只留标题，无法区分空结果与加载失败。 | **已解决**。空列表详情改为 role=status 空态；中文、英文用例均断言明确文案。 |
| Playwright 产物未忽略 | 初审时根 .gitignore 没有规则，git check-ignore 对 src/test-results/playwright/.last-run.json 返回无匹配，测试截图可进入提交候选。 | **已解决**。第 10 行忽略 src/test-results/；git check-ignore 命中。 |

## 已修复缺陷的独立复测

### 主题 radio 的 ArrowRight 选择行为

- 初审缺陷位置：src/features/settings/Settings.vue:12-15。初审复现为英语 Settings 中从 Theme/System 按 ArrowRight：焦点移到 Light，但 checked 与 localStorage ui.theme 未变，需 Space 才选择。
- 修复位置：src/features/settings/Settings.vue:6-14、22-23；主题组 Arrow 键处理更新 v-model。
- 独立复测：`src/tests/e2e/p1.spec.ts` 的 `theme radio arrow keys select immediately and preserve language radio selection` 从 System 按 ArrowRight，断言 Light 获焦且 aria-checked=true、System=false，localStorage ui.theme=light、data-theme=light、computed 根背景 rgb(255, 255, 255)；随后 Tab 进入 Language/System，ArrowRight 选择简体中文并断言 localStorage ui.language=zh、aria-checked=true、lang=zh-CN。`Space still selects the focused theme radio` 断言 Space 可选择 Dark，更新 aria-checked、localStorage、data-theme 及 computed 根背景 rgb(27, 29, 32)。目标 E2E 两项均通过。
- 结论：**已解决**。测试由 Playwright `page.keyboard` 定向发送，无 OS 级焦点或键盘操作。

## V1.1–V1.17 视觉测量

| 项 | 状态 | 证据与判定 |
|---|---|---|
| V1.1 颜色 token | 通过 | 静态扫描仍确认主题色由 CSS token 提供，主要 Vue 组件无额外颜色字面量。 |
| V1.2 强调色饱和度 | 通过 | 复算 light 35.1%、dark 35.9%，均 ≤45%。 |
| V1.3 中性色 | 通过 | surface/panel/line/ink/quiet 最大饱和度 light 13.5%、dark 14.3%，均 ≤20%。 |
| V1.4 对比度 | 通过 | 原复核算值仍满足 ≥4.5：light ink/surface 15.59、ink/panel 14.53、quiet/surface 5.54、quiet/panel 5.17、accent/active 5.54；dark 分别 13.90、14.63、7.24、7.62、6.61。 |
| V1.5 状态不只靠颜色 | 通过 | 当前态同时使用路由状态、aria-pressed、字重/描边；E2E 覆盖主题渲染和资源选择。 |
| V1.6 字号档位 | 通过 | 矩阵每页检查 computed font-size 档位 ≤5、最大/最小比例 ≤2；静态 CSS 为 12/13/14/17/21px。 |
| V1.7 字体层级 | 通过 | 标题、正文、元信息和二级标题由字号/字重区分；矩阵检查所有页面渲染。 |
| V1.8 数字等宽 | 通过 | style.css 的 KPI 使用 tabular-nums；总览矩阵检查两个 KPI。 |
| V1.9 行高与样本密度 | 通过 | 每格资源数为 Skills/Plugins/MCP 12/11/12，前 10 行行高断言 28–44px；矩阵页面截图可见样本密度。 |
| V1.10 间距网格 | 通过 | 两种语言 × 7 个宽度 × 5 个页面共 70 个渲染场景，测量可见 nav/main/section/header/article 的非零 computed padding/margin/rowGap/columnGap 共 1,538 项；188 项非 4px 倍数，占 12.22%，低于 20% 上限。自动居中 margin 和 3vw 响应式 padding 是主要离网格项，原始值在补验 JSON 中。 |
| V1.11 分隔线 | 通过 | 结构线为 1px var(--line)；分隔条焦点/hover 的 3px 是交互提示。 |
| V1.12 卡片容器 | 通过 | 静态 CSS 未发现内容区“圆角+背景+边框/阴影”卡片三件套。 |
| V1.13 三栏与溢出 | 通过（640–1440px） | 20 格 × 5 页全矩阵截图；每页断言 document/main 无横向溢出，资源页断言列表≥184px、详情≥220px。 |
| V1.14 图标库与笔画 | 通过 | 页面图标来自 lucide-vue-next；style.css 统一 stroke-width 1.65。 |
| V1.15 尺寸档位 | 通过 | 初审超出上限的 15px 档已移除；当前矩阵实际 SVG 宽度最多 3 档。 |
| V1.16 常用操作可见 | 通过（600–1440px） | 630/600px 两种语言均无 document/main 横溢；导航 10 个链接的文字 span 隐藏，但每项仍有非空 title/aria-label，并可按可访问名称定位。设置页 radio 在 Tab 顺序中可达。 |
| V1.17 图标标签 | 通过（已测控件） | 搜索/清除、导航和设置控件可用可访问名称；E2E 使用标签定位搜索与 radio。主题 radio 的 ArrowRight/Space/Tab 与 Language ArrowRight 行为已通过独立复测；完整键盘焦点巡检仍未完成。 |

## B1–B10 禁用项

| 项 | 状态 | 证据 |
|---|---|---|
| B1 卡片堆叠 | 通过 | CSS 无卡片三件套容器；全矩阵截图未见卡片堆叠。 |
| B2 大面积渐变 | 通过 | src CSS/Vue 扫描无 gradient 命中。 |
| B3 饱和背景 | 通过 | 背景由低饱和主题 token 提供；强调色用于状态或图表短柱。 |
| B4 装饰光效 | 通过 | blur、drop-shadow、backdrop-filter、box-shadow 扫描均为 0 命中。 |
| B5 无必要动效 | 通过 | transition、animation、@keyframes、requestAnimationFrame 扫描均为 0 命中。 |
| B6 Emoji 功能图标 | 通过 | Extended_Pictographic 扫描为 0 命中。 |
| B7 过度圆角阴影 | 通过 | 最大圆角 5px，阴影 0 处。 |
| B8 宣传文案 | 通过 | 中英文文案为操作/状态短语，未见营销文案。 |
| B9 重复统计区 | 通过 | 总览额度、今日 Token、趋势与资源摘要各一处。 |
| B10 无必要装饰 | 通过 | 无 hero、装饰插图或大段说明。 |

## F9–F13、F51

| 功能 | 状态 | 判定 |
|---|---|---|
| F9 视觉验收 | 通过（浏览器） | 原 20 格 × 5 页断言、本轮 70 场景 spacing 统计和本次主题 radio 修复复测均通过。 |
| F10 三栏与资源切换 | 通过 | Skills 原有交互通过；Plugins/MCP 本轮分别验证键盘来源筛选、搜索空态、第二行 Enter 选择、详情与存储更新、路由不变及 Tab 行序。 |
| F11 拖动、缩放与恢复宽度 | 通过 | 既有两端 clamp/窄窗命中和真实 WebView 356px 跨 PID 恢复通过；本轮 Plugins/MCP 中 Tab 可达 separator，ArrowRight +16、Home=184、End=max 且持久化通过。 |
| F12 首次总览与进程重开恢复 | 通过（受控生命周期） | 首次总览、隔离 WebView 状态跨 PID 恢复已验证。Lead 受控记录：普通无参 PID 25396 关窗后 WebView2 子进程 6→0、退出码 0；--cycle PID 10724 首关 6→0、同 PID 重建 6 个、二关 6→0 并退出码 0，证据目录 src-tauri/target/p1-cycle-followup-a0423ca9a8bf4132960f4714617625b9/。PID 44320 早前 5 秒存活观察仍无法归因，因为未记录 argv；受控验证已不再将 D35 作为阻塞。 |
| F13 主题 | 通过（浏览器） | 每个矩阵格断言 data-theme 与根 computed background；system light/dark、两种“固定主题覆盖反向系统主题”及设置页 ArrowRight/Space 即时更新均通过。真实 WebView 暗色主题未单独截图/测量。 |
| F51 语言 | 通过（浏览器） | zh/en 矩阵、设置页中英文切换及系统语言首启路径通过；本次主题操作后 Tab/ArrowRight 选择简体中文并更新 lang 通过。未单独做真实 WebView 的语言偏好进程重开复测。 |

## 矩阵逐格对照

每个格目录实际包含 skills.png、plugins.png、mcp.png、overview.png、settings.png 五张图。矩阵的 20 个测试全部通过。每个路由均断言标题、data-theme、根 computed background、页面横向溢出、字号和图标档位；资源页还断言行数、页头演示标记、前 10 行行高和两栏最小宽度；总览检查演示提示及 KPI 数量，设置检查 6 个 radio。固定主题的反向系统主题用例另断言 prefers-color-scheme、data-theme、根 computed background 和 --surface。

| 语言 | 主题 | 宽度 | 格目录 | 结果 |
|---|---|---:|---|---|
| zh | light | 1440 | p1-F9-matrix-zh-light-1440/ | 通过，5 页 |
| zh | light | 1280 | p1-F9-matrix-zh-light-1280/ | 通过，5 页 |
| zh | light | 1024 | p1-F9-matrix-zh-light-1024/ | 通过，5 页 |
| zh | light | 800 | p1-F9-matrix-zh-light-800/ | 通过，5 页 |
| zh | light | 640 | p1-F9-matrix-zh-light-640/ | 通过，5 页 |
| zh | dark | 1440 | p1-F9-matrix-zh-dark-1440/ | 通过，5 页 |
| zh | dark | 1280 | p1-F9-matrix-zh-dark-1280/ | 通过，5 页 |
| zh | dark | 1024 | p1-F9-matrix-zh-dark-1024/ | 通过，5 页 |
| zh | dark | 800 | p1-F9-matrix-zh-dark-800/ | 通过，5 页 |
| zh | dark | 640 | p1-F9-matrix-zh-dark-640/ | 通过，5 页 |
| en | light | 1440 | p1-F9-matrix-en-light-1440/ | 通过，5 页 |
| en | light | 1280 | p1-F9-matrix-en-light-1280/ | 通过，5 页 |
| en | light | 1024 | p1-F9-matrix-en-light-1024/ | 通过，5 页 |
| en | light | 800 | p1-F9-matrix-en-light-800/ | 通过，5 页 |
| en | light | 640 | p1-F9-matrix-en-light-640/ | 通过，5 页 |
| en | dark | 1440 | p1-F9-matrix-en-dark-1440/ | 通过，5 页 |
| en | dark | 1280 | p1-F9-matrix-en-dark-1280/ | 通过，5 页 |
| en | dark | 1024 | p1-F9-matrix-en-dark-1024/ | 通过，5 页 |
| en | dark | 800 | p1-F9-matrix-en-dark-800/ | 通过，5 页 |
| en | dark | 640 | p1-F9-matrix-en-dark-640/ | 通过，5 页 |

合计 20 格、100 张矩阵截图。初审时 800px 以下及 Plugins/MCP/Settings 页面缺证据的问题已解决；当前矩阵最低为 640px，未覆盖 630px 以下侧栏断点。

## 演示样本边界 D1–D7

| 项 | 状态 | 证据 |
|---|---|---|
| D1 单一显式模块 | 通过 | 样本仍集中于 src/features/resources/demo.ts；页面没有内联资源数组。 |
| D2 界面标注清晰 | 通过 | 总览和 Skills/Plugins/MCP 页头有“仅用于交互演示”；矩阵每个资源路由均断言。 |
| D3 代码标记 | 通过 | demo.ts 注释说明合成元数据，不读取文件系统/客户端。 |
| D4 合成且无敏感内容 | 通过（静态） | 样本路径为 demo/...；未读取真实客户端目录，源码样本未发现真实凭据或用户路径。 |
| D5 不作集成证据 | 通过 | 本报告明确界面样本只验证 P1 交互/视觉，不证明发现、扫描、解析或用量。 |
| D6 可置换边界 | 通过（静态） | 样本留在前端 demo.ts，没有注入 Rust command。 |
| D7 数字不冒充真实数据 | 通过 | 总览页有醒目的演示提示；矩阵断言中英文标签与 KPI。 |

## S1–S14 假通过排查

| 项 | 状态 | 依据 |
|---|---|---|
| S1 单格冒充全矩阵 | 未命中 | 20 个格、每格五页，逐格通过并保存 100 张截图。 |
| S2 单语言/单主题 | 未命中 | zh/en × light/dark 每种组合都有 5 个宽度。 |
| S3 只证明“能拖” | 未命中 | 两端 clamp、640/800 命中测试、缩放后拖动、键盘 Home/End/箭头和真实 WebView 宽度恢复均有证据。 |
| S4 用热重载冒充重开 | 未命中（带限制） | 两个不同 PID 的路由/筛选/选择/宽度与 LevelDB 相符；Lead 另完成受控正常关闭及 --cycle 生命周期验证。旧 PID 44320 的启动 argv 未知，保留未归因限制。 |
| S5 用“小圆角/轻阴影”绕开禁项 | 未命中 | 最大圆角 5px，box-shadow 为 0。 |
| S6 静态截图藏动效 | 未命中 | 动效扫描无命中；矩阵有完整页面图。 |
| S7 文案夹 Emoji | 未命中 | Extended_Pictographic 静态扫描无命中。 |
| S8 使用旧工程截图 | 未命中 | E2E 截图由当前 src 页面生成；Tauri 截图标题与当前 release binary 一致。无效采集图未用于结论。 |
| S9 把演示样本当扫描证据 | 未命中 | 本报告和 UI 均只将其作为交互演示。 |
| S10 跟随系统未反转验证 | 未命中 | 两种反向系统/固定主题组合均检查 media query、data-theme、根背景和 --surface。 |
| S11 未量对比度 | 未命中（静态计算） | 两主题 ink/quiet/accent 对比度均 ≥4.5，数值见 V1.4。 |
| S12 三栏页面只测 Skills | 未命中 | Plugins/MCP 在 20 格矩阵中验证布局，且本轮分别通过来源筛选、空结果、键盘选择详情和路由保持。 |
| S13 键盘/命中测试只测一部分 | 部分覆盖 | 列表与 separator 的 Tab/Enter/Arrow/Home/End、Theme radio 的 ArrowRight/Space 和 Tab 到 Language 后 ArrowRight 均通过；完整键盘焦点遍历仍未验证。 |
| S14 测试产物混入提交候选 | 未命中 | git check-ignore 确认 src/test-results/ 被根规则忽略，E2E 输出在 work 独立目录。 |

## N-a 至 N-f 基线疑点复核

| 疑点 | 结论 |
|---|---|
| N-a 字号档位 | 通过：静态为 12/13/14/17/21 五档；矩阵 computed 检查 ≤5 档、比例 ≤2。 |
| N-b light-dark() | 通过（浏览器）：全矩阵和固定主题反向系统主题测试通过；真实 WebView 暗色只读未测。 |
| N-c 路由 key | 通过：选择不改变当前路由；RouterView 以 route path 为 key；真实重开后 ui.page=skills。 |
| N-d 分隔条 max | 通过：边界测试覆盖 1440/800/640；Tauri 重开恢复宽度 356，LevelDB ui.listWidth=356。 |
| N-e 样本行数 | 通过：矩阵每格验证 Skills/Plugins/MCP 为 12/11/12，且资源页行高满足范围。 |
| N-f 窄侧栏文字 | 通过：630/600px 两种语言均隐藏文字但保留 title/aria-label，10 个导航链接均可由可访问名称定位；document/main 无横向溢出。 |

## 未覆盖与复测记录

### 未覆盖项

- 真实 WebView 暗主题和语言偏好跨进程恢复未单独验证。
- 完整键盘焦点遍历与所有控件的辅助技术行为未完成；本次仅复测指定 Settings radio 行为，沿用报告中已有的 Plugins/MCP、separator 等键盘结果。
- 演示样本不能作为真实资源扫描、解析或用量证据。

### P1-4 最终动态复测（2026-12-19）

- 命令与环境：见本节开头和 work/review-p1/independent-run-2026-12-19/independent-run-summary.txt。单测 26/26、Playwright 27/27，100 张矩阵 PNG；未运行 npm ci/build/check.ps1。
- Playwright 重点用例通过：20 格 × 5 页；空详情 zh/en；拖拽两端 clamp；640/800 命中及缩放后可拖；data-theme/根 computed background；系统主题首启；反向系统主题的固定主题；设置页主题/语言切换。矩阵外显式 expect 断言与截图数量见摘要。
- 真实 Tauri：第一进程 PID 44320；UIA 显示 Skills，筛选值 query-plan，选中项 query-plan，拖动后分隔条 356。隔离 WebView2 Local Storage 当前 key/value：ui.page=skills、resources.skills.query=query-plan、resources.skills.id=query-plan、ui.listWidth=356。
- 关闭与重开：PID 44320 的 CloseMainWindow 返回 True，但 5 秒后进程仍在且主窗句柄为 0；为继续完成重开验证，只强制终止了本次启动的确切测试 PID。第二进程 PID 33480 使用同一隔离目录启动，截图与 UIA 确认 Skills/query-plan/选中项/宽度 356，LevelDB current 值一致。第二进程 CloseMainWindow 后 5 秒内正常退出。PID 44320 的启动 argv 未记录，旧观察无法归因；Lead 后续受控 D35 生命周期验证通过，见下项。
- Lead 后续提供的受控生命周期结果见 F12：普通无参与 --cycle 两种启动均有 WebView2 子进程释放/重建与退出码证据，D35 验证通过。PID 44320 未记录 argv，无法把其 5 秒存活归因于普通模式或 --cycle；保留为不确定旧观察，不作为当前阻塞。
- Tauri 有效截图为 tauri-open-window-capture.png 与 tauri-reopened-window.bmp；Playwright 100 张矩阵截图均保存在 work/review-p1/independent-run-2026-12-19。tauri-before-close.png 与 tauri-open-initial.png 是无效采集，保留但未作为证据；其余采集尝试也不纳入结论。
- 执行偏差：一次焦点诊断期间误用全局 SendKeys.SendWait 发送了 5 次 Right 键至当时前台的非任务应用；之后读到的前台标题为“三角洲行动”、PID 28764。没有继续读取、访问或停止该 PID；后续键鼠消息都只发往本次启动的 WebView HWND。tauri-open-initial.png 捕获到该前台内容，已排除出验收证据并原样保留。
- 浏览器补验：70 场景 spacing 共 1,538 个非零属性值，非 4px 倍数 188 项，占 12.22%；630/600px 两语言四格都无 document/main 横溢，10 个 nav link 均保留可访问名称；Plugins/MCP 搜索空态、managed/all、第二行 Enter 选择详情、路由及列表 Tab 顺序通过；separator 方向键/Home/End 边界和 localStorage 通过。无头补验结果在 work/review-p1/follow-up-2026-12-19-reviewer-keyboard-final/follow-up-results.json。
- Theme radio 的 ArrowRight 缺陷曾在初审中复现并记录；本次已按指定 E2E 独立复测通过，修复前后的证据与结论见“已修复缺陷的独立复测”。
- 两次先行脚本分别在等待错误的 radio 状态假设、过严的语言 radio 文案断言处中断，原始日志保留在各自 reviewer/ 与 reviewer-complete/ 目录；最终 keyboard-final/ 完成全部补验并保存 101 项脚本断言及缺陷发现。
- 此前 headless 补验没有修改 src、.gitignore、src-tauri 或旧 test-results，也未使用 OS 级输入；Lead 独立提供 D35 生命周期补验。

### Settings radio 修复独立复测（2026-12-19）

- 命令：`npm.cmd --prefix src run test:e2e -- --grep 'theme radio|Space still selects' --output=D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p1\settings-radio-keyboard-review-20261219-reviewer-htscfl`。
- 环境：Windows 11、Node v24.22.3、npm 12.2.3、Playwright 1.56.1、headless Microsoft Edge（channel `msedge`）。2/2 passed，exit 0；运行时仅有 npm 的 Unknown env config 与 Node 颜色环境变量警告。
- 覆盖结果：ArrowRight 从 System 选择 Light，焦点、aria-checked、localStorage `ui.theme=light`、`data-theme=light` 与 computed background 一致；Space 选择 Dark 并同步 aria-checked、localStorage、data-theme 和 computed background；主题操作后 Tab 进入 Language，ArrowRight 选择简体中文并更新 localStorage `ui.language=zh` 与 `lang=zh-CN`。
- 输出：[Playwright 日志](../../work/review-p1/settings-radio-keyboard-review-20261219-reviewer-htscfl/playwright.log)，输出目录为 [settings-radio-keyboard-review-20261219-reviewer-htscfl](../../work/review-p1/settings-radio-keyboard-review-20261219-reviewer-htscfl/)。运行前确认目标目录不存在后创建，并显式传入 `--output`；本次生成 PNG 0 张。`src/test-results` 的 PNG 数量运行前后均为 102。未重跑完整 E2E、单测、npm ci、build 或 check.ps1。
- 结论：主题 radio 方向键缺陷已解决，P1-4 **通过**，没有新增阻断问题。仍未验证项见上方清单；演示样本不作为真实扫描、解析或用量验收证据。
