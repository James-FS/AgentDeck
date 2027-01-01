# P7 · Token 统计与桌面体验实施记录

2026-12-28 · cindy/proud-ritchie · 基准 ac7c4e06488a0f30efcd01a88adc2e34f8838e13。产品负责人要求按[设计提案](p7-token-dashboard-plan.md)执行并增加液态玻璃开关。单 Agent 实施和自测。涉及 F9–13、F28–36。下文只记录工作树实际改动与观察范围，不改变[正式方案](design.md)、R25、D44、D49 或 Q1。

[本机截图对照](../../work/token-ui-1798387753/gallery.html) · [浅色玻璃](../../work/token-ui-1798387753/compare-light-glass.png) · [深色玻璃](../../work/token-ui-1798387753/compare-dark-glass.png) · [缓存分析](../../work/token-ui-1798387753/finalcache.png) · [模型性能](../../work/token-ui-1798387753/finalspeed-table.png) · [会话范围](../../work/token-ui-1798387753/finalscope.png) · [来源](../../work/token-ui-1798387753/finalsources.png)。链接需要保留本地 work 目录。

重新开机后可在本工作树用 PowerShell 运行 [Preview.ps1](../../work/token-ui-1798387753/Preview.ps1)，查看绑定合成数据的 Debug 预览。不要直接双击内部 EXE。启动脚本指定隔离应用数据、客户端根、临时目录及独立 WebView2 配置，不开启调试端口。样本日期固定，跨日后可选择全部时间。演示数字只用于核对界面。

## 界面路径

### 总览历史日期与柱子明细

2026-12-28，单 Agent 增量。默认使用总览已有的七日汇总。趋势日期控件可前后各翻七天、按结束日跳转、回到今天。历史窗口按两个本地午夜发起一次 `LocalDay` 查询，按模型时另外获取窗口内时间与模型联合分组。柱下读数、右侧占比和会话筛选按所选日更新。趋势进入用量分析时带入当前七日窗口，通过会话页头返回会恢复历史窗口、日期和焦点。构成明细显示四个计数，缺失保留横线。模型明细与柱子的颜色和分组对应，保留其他已知模型、未知模型和明确零值。

隔离目录的 [Vite 构建](../../work/p7-overview-history-1798429261034/build.log)与 [Vitest](../../work/p7-overview-history-1798429261034/unit.log) 23/23 通过。[Edge 前端验证脚本](../../work/p7-overview-history-1798429261034/preview.mjs)使用模拟 Tauri IPC，核对翻页、跳日、过期响应、历史查询错误后继续浏览、UTC 请求边界、明细及会话返回。普通与玻璃模式查看 640、800、1280 宽度。[浏览器验证输出](../../work/p7-overview-history-1798429261034/preview.log)

[历史日期与构成](../../work/p7-overview-history-1798429261034/historical-parts.png) · [模型明细浅色](../../work/p7-overview-history-1798429261034/overview-light.png) · [模型明细深色](../../work/p7-overview-history-1798429261034/overview-dark.png) · [模型明细玻璃](../../work/p7-overview-history-1798429261034/overview-glass.png)。本轮未重建原生 Debug，也未复测 WebView2、Q1 或生产 Release。

### 总览日期选择与会话入口

2026-12-28，单 Agent 增量。近七天默认选中本地今天，点击柱子或日期、按左右键或 Home / End 可切换。悬停显示日期和当前图表指标，固定读数显示选中日的 Token、记录数和有效缓存命中率。无记录日期仍可选择，读取显示无记录。明确零用量的记录仍可进入会话。占比按选中日重算，显示 Token 和百分比，并保留未知模型与其他已知模型的分组。整日会话、模型和客户端行使用选中日的两个本地午夜生成 UTC 筛选范围。通过页头返回后恢复所选日期及入口焦点。

同一份合成数据的 [浅色](../../work/p7-overview-1798426470635/overview-light.png)、[深色](../../work/p7-overview-1798426470635/overview-dark.png)、[浅色液态玻璃](../../work/p7-overview-1798426470635/overview-glass.png)。隔离目录内 `src` 执行 `npm.cmd run build`，类型检查与 Vite 构建[通过](../../work/p7-overview-1798426470635/build.log)。用 `npm.cmd test -- --cache=false tests/unit/usage.spec.ts tests/unit/insights.spec.ts tests/unit/translations.spec.ts` 跑 3 个相关套件，23/23 通过。隔离目录执行 [`node preview.mjs`](../../work/p7-overview-1798426470635/preview.mjs)，Edge 使用模拟 Tauri IPC，校验悬停、键盘、空白与零值、UTC 边界、已知及未知模型筛选和返回焦点，英文普通与玻璃模式检查 640、800、1280 宽度。[验证输出](../../work/p7-overview-1798426470635/preview.log)

这批截图和交互验证基于浏览器前端。隔离副本启动 Vite 开发服务器时，依赖目录的目录联接使 Vite 更新了上轮副本的 `node_modules/.vite` 缓存。最终截图改用本轮构建产物和临时回环服务器。

应用户要求，另建 [Windows 原生 Debug 预览](../../work/p7-overview-debug-1798426928347/Preview.ps1)。隔离副本的 [前端编译](../../work/p7-overview-debug-1798426928347/frontend-build.log)及 [`cargo build --locked --offline --features custom-protocol`](../../work/p7-overview-debug-1798426928347/debug-build.log)通过，MSVC 静态库仍有缺调试符号的 LNK4099 告警。窗口可见且响应。首次生成的 Harness 样本时间类型修正后，SQLite [只读核对](../../work/p7-overview-debug-1798426928347/verify-data.log)通过，包含三个合成来源的 26 条记录、四个已知模型和五条未知模型记录。原生预览供用户交互测试。本次未跑生产 Release、Q1 或独立 Windows 验收。

- 设置 → 外观 → 液态玻璃。默认关闭，独立于浅色、深色、跟随系统和语言。仅保存本机显示偏好 ui.material，跨窗口同步。遵循减少动态效果、减少透明度与强制颜色偏好。开启后导航和分段控件使用静态渐变、细边缘高光，吸顶栏和搜索弹窗才取样背景。没有全屏着色器、常驻绘制循环或新前端依赖。
- 总览以本地日展示已记录 Token、请求、缓存命中率及总输出，摘要与托盘共用一次七日分组。开始和结束分别取本地午夜，避免用当前 UTC 偏移反推整周。模型与客户端按需切换，前三个已知模型单列，其余合并，未知模型独立显示。没有模型证据时直接显示客户端。资源、托管库、额度来源和异常定位保留。
- 用量分析保留 UTC 起点包含、终点不含的筛选。选择不超过七天的明确区间可以按小时查看。单屏最多 24 小时、30 个日历日或 12 个月，左右翻页只切图表窗口。无记录留空位，零与缺失分开。总量、构成、按模型和命中率使用相同日期。按模型时只对当前窗口发起一次时间与模型的联合查询。图例按窗口内前三个已知模型分配颜色，未知和其他单列。按日保留活动日历，按星期和小时的热力图可把选中时段带到会话。跨日边界按实际毫秒范围裁切。
- 模型、客户端、项目的排行随 Token 构成、缓存、性能视图切换。模型行的趋势图标可将指定模型带回趋势，点行可看会话。实测、估算可分别对比。表头支持排序，缺值放在已知值之后。样本数在对应速率和延迟下方。不会主动发起模型请求。
- 会话支持最近活动和 Token 降序，数据库排序后每页 50 条。筛选记录少于整场时并列两种总量。会话标识与来源一起定位，列表可用方向键选择。详情只呈现统计元数据。使用页头返回可恢复被点击的柱子、占比行、排行或明细链接的焦点。图表、时间粒度及性能视图在本次窗口内保留。筛选建议来自当前结果，无额外逐模型查询。

## 数字如何得到

| 项目 | 口径 |
|---|---|
| 已记录总量 | 未缓存输入 + 缓存读取 + 缓存写入 + 总输出。推理已包含在总输出中。已知项可以汇总，全未知显示不可用。分类不全时提示覆盖限制 |
| 缓存 | 仅使用同一批分类完整且总输入为正的记录。Σ命中 Token ÷ Σ有效输入，另报有效记录数 / 记录总数。明确 0 与缺失分开。含缓存的 prompt 不重复相加 |
| 归属 | 分母为当前范围内所有已记录 Token，包括未知模型。无模型的过滤条件与所有模型分开。不同来源没有可靠映射时不合并会话 |
| 性能 | Σ输出 ÷ Σ同类有效秒数。首输出到响应结束为实测，只有请求起止为估算，其余标不可用。平均首 Token 延迟和请求耗时各自计样本。整场时长不能当作生成时段 |
| 请求 | 当前数值表示入库用量记录条数。一个累计快照的增量可能涵盖多次调用。不能当作服务端精确 API 计费单据 |

入口为[查询](../../src-tauri/src/usage/query.rs)、[采集与事务](../../src-tauri/src/usage/mod.rs)、[趋势图](../../src/features/usage/TrendChart.vue)、[分析明细](../../src/features/usage/UsageTable.vue)与[排行](../../src/features/usage/UsageRanking.vue)。继续使用 SQLite v9，后端导出绑定，不手改接口。未新增预聚合表。

## 数据来源

内置三端仍沿用已登记实例与原有后台机制。新增三个来源在「用量分析 → 数据维护 → 导入本地用量」由用户选择，核对完整路径后确认，仅做一次本地统计。手动来源不加入资源管理、托盘额度或目录监视，更新时重新选择。增量刷新、索引重建不会主动访问手动目录。导入按文件提交，已保存部分不因另一文件失败而撤销。清理范围仍跨来源生效，已清理时段不会重新导入。

| 来源 | 可用范围 | 边界 |
|---|---|---|
| Codex | 请求和线程累计快照共用基线，切换模型仍按线程做差。增量读取恢复 turn_context 和 model_reroute。缓存读写从含缓存输入拆出，新增写入字段时仅比较两侧都可证明的合计 | 旧观察键沿用写入未拆分的形式，重建不重复。缺少模型时保留未知。原始历史分类不会因重扫而强行改写 |
| Claude Code | assistant 消息，按请求或消息和 attempt 区分，未缓存输入、读、写分列 | 缺写入或读取分类时不猜缓存命中率 |
| DeepSeek Harness | 原有 response 样本及 [session 事件](../../src-tauri/src/agents/harness/session.rs)。会话目录按最高代选择 session[.vN].jsonl 或其 .zstd，支持独立多帧，有界解压。按消息 ID 或序号区分，排除继承前缀 | 只计有 usage 的 assistant/message。未涵盖全部 attempt、摘要或 SQLite 后端。相同代双编码标为歧义。解码窗口 16 MiB、明文 128 MiB、单行 8 MiB，异常或尾行不全时不推进本批游标 |
| [Kimi Code](../../src-tauri/src/usage/kimi.rs) | 选择 .kimi-code 主目录，读取 sessions/工作区/会话/agents/代理/wire.jsonl 的 usage.record，主代理与子代理按所属会话合计。跳过 forked 继承前缀 | 支持当前分列计数。step.end 不再相加。历史 Python CLI、缺时间和无边界的分叉不推测。以追加式结算次序标识记录 |
| [Gemini CLI](../../src-tauri/src/usage/gemini.rs) | 选择 .gemini 主目录，读取 tmp/项目/chats 下 JSONL 和下一层子代理。以会话 ID 与消息 ID 去重，缓存是输入子集，工具提示归输入，思考归总输出 | 仅支持能核对总量的逐消息格式，旧 JSON 不合并。没有请求时间依据时没有速度 |
| [OpenCode](../../src-tauri/src/usage/opencode.rs) | 选择包含 opencode.db 的目录。仅打开关闭后的只读快照，检查同名日志与迁移状态。已完成 assistant 消息，分列输出与推理相加。v2 用 firstToken、streamed 计算生成速度 | 有 WAL、SHM 或 journal 时先退出客户端，切勿手工删除日志。不会复制库、附加到应用库或回放日志。不读旧镜像文件，不计无可靠归属的 v2 分叉。没有供应方响应结束时间时不拿工具完成时间补值 |

手动来源按客户端分组。采集前检查路径与链接，保留每个文件的物理标识和进度。变更后的会话文件可能重新读取以确定完整边界，记录通过稳定键去重。未保留正文、工具输出、密钥或账户配置。针对合成格式核验，不推定任意版本、外部镜像或多个独立安装目录之间均可自动去重。

## 参考与取舍

- [TokenTracker 的控件分层](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/components/GlassControls.jsx#L7-L37)、[趋势图](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/dashboard/components/TrendMonitor.jsx)、[分析表](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/dashboard/components/UsageAnalysisTable.jsx)和[采集器](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L27965-L27993)。本次自写 Vue、CSS 和 Rust。不引入上游品牌、渲染包、账号、价格或云端服务。
- [Magpie 的 Harness 会话识别](https://github.com/yetone/magpie/blob/5ac6a95b2bd881a6b5041d70cc7ee4bcc273dffe/internal/sessions/dsh.go#L24-L43)、[Kimi 结算记录](https://github.com/yetone/magpie/blob/5ac6a95b2bd881a6b5041d70cc7ee4bcc273dffe/internal/sessions/calls_kimi.go#L15-L48)、[Kimi 分叉标记](https://github.com/yetone/magpie/blob/5ac6a95b2bd881a6b5041d70cc7ee4bcc273dffe/internal/sessions/kimi.go#L43-L48)和[OpenCode 新旧表](https://github.com/yetone/magpie/blob/5ac6a95b2bd881a6b5041d70cc7ee4bcc273dffe/internal/sessions/opencode.go#L19-L43)。[ccusage 输入拆分](https://github.com/ccusage/ccusage/blob/6a9af61cbfb488d8aee5b7d5f591e0565bde8f8b/rust/crates/ccusage-core/src/input.rs)用于对照。未添加网关或登录信息提取。
- [Codex 的计数事件](https://github.com/openai/codex/blob/bce74f8dcd9704c69ed2561071344195ad0f154c/codex-rs/protocol/src/protocol.rs#L2662-L2706)和[当前解析](../../src-tauri/src/agents/codex/usage.rs)。使用稳定请求 ID 或可核对的累计快照去重。初次明确零保留，同一累计状态的镜像跳过。
- [Harness 输出与推理约束](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/llm/token-meter/src/turn-usage.ts#L81-L124)及[存储容器](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/session/session-persistence-jsonl/README.md)。[Kimi 结算事件](https://github.com/MoonshotAI/kimi-code/blob/b506685ad271c87f06a9d42edb4d901675ee0e8b/packages/agent-core-v2/src/features/usage/agent/usageOps.ts)、[计数公式](https://github.com/MoonshotAI/kimi-code/blob/b506685ad271c87f06a9d42edb4d901675ee0e8b/packages/core/src/llm/usage.ts)及[目录结构](https://github.com/MoonshotAI/kimi-code/blob/b506685ad271c87f06a9d42edb4d901675ee0e8b/docs/en/guides/sessions.md)。
- [Gemini CLI 消息更新](https://github.com/google-gemini/gemini-cli/blob/65067659da4db7a7f354379b7aa118b3cf2b749a/packages/core/src/services/chatRecordingService.ts#L1171-L1192)与[官方用量字段](https://ai.google.dev/api/generate-content#UsageMetadata)。[OpenCode 计数](https://github.com/anomalyco/opencode/blob/9161ad38e2d982a393acfc00117d74e246364631/packages/schema/src/token-usage.ts)、[响应时间](https://github.com/anomalyco/opencode/blob/9161ad38e2d982a393acfc00117d74e246364631/packages/schema/src/session-message.ts#L225-L257)和[数据表](https://github.com/anomalyco/opencode/blob/9161ad38e2d982a393acfc00117d74e246364631/packages/core/src/session/sql.ts#L102-L118)。


## 验证记录

以下命令在工作树 work/token-ui-1798387753 的隔离副本中执行，环境见 [env.ps1](../../work/token-ui-1798387753/env.ps1)。Windows x64，既有 MSVC 工具链，使用锁文件和离线缓存。单 Agent 自测，未执行独立审查。

| 范围 | 结果与证据 |
|---|---|
| 前端 src | npm run build 完成 vue-tsc 与 Vite。[构建日志](../../work/token-ui-1798387753/final-build.log)。npm test 的 [130 项](../../work/token-ui-1798387753/final-unit.log)通过。Playwright 独立端口 39657，隐藏 Edge，[30 项](../../work/token-ui-1798387753/final-e2e.log)通过，包括玻璃默认关闭、键盘切换、重载、深色和强制颜色 |
| 后端 src-tauri | cargo fmt --check、[cargo clippy --offline --locked --all-targets -- -D warnings](../../work/token-ui-1798387753/final-clippy.log) 与 [cargo test --offline --locked](../../work/token-ui-1798387753/counters-rs.log) 通过，168 项。沙箱中 Codex 名称过滤的四项文件权限测试被拒绝，授权后使用隔离目录完整复跑通过。首条零用量[修复前失败](../../work/token-ui-1798387753/zero-red.log)，现已纳入回归 |
| 绑定与构建 | cargo run --offline --locked -- --export 在副本中导出，和工作树[绑定摘要](../../work/token-ui-1798387753/bindings.sha256)一致。cargo build --locked --offline --features custom-protocol 的 [Debug](../../work/token-ui-1798387753/final-app.log) 及另一个隔离目录加 --release 的[优化编译](../../work/token-ui-1798387753/release-final.log)成功。Release 程序 SHA-256 为 500888C3D16959F315F15DC436860D99B99EA960653C737993AC80D6E6454F14，未运行或打包。MSVC 部分静态库缺 PDB，链接器有 LNK4099 告警 |
| 原生窗口 | [dashboard.mjs](../../work/token-ui-1798387753/dashboard.mjs) 和 [WebView2 记录](../../work/token-ui-1798387753/final-smoke.log)验证总览、趋势、模型、命中率、性能、热力图到会话、返回焦点、三种手动导入和样本隐私标记。中文、英文、明暗与 640 / 800 / 1280 多种布局，在截取的页面未发现主窗水平溢出。退出仍有 Error removing system tray icon 告警。真实托盘未验 |
| 跨日 | 在 Node 进程内指定 America/New_York，打包实际前端函数，检查春季 23 小时、秋季 25 小时、普通 24 小时及 UTC 往返。[结果](../../work/token-ui-1798387753/dst-days.log)。未修改操作系统时区，未模拟整套 Windows SQLite 时区切换 |
| 独立复算 | 在关闭后的合成索引运行 [crosscheck.py](../../work/token-ui-1798387753/crosscheck.py)，[复算与完整性](../../work/token-ui-1798387753/crosscheck.log)通过。六种来源共 174 条、172 场、2,633,106 Token。三端导入阶段当日 86,078，七日 535,268，命中 252,673 / 438,608 即 57.6%。新增 Kimi 1,123、Gemini 175、OpenCode 320。OpenCode 样本输出 50 Token，生成 1 秒，首 Token 延迟 300 ms，请求 1,300 ms |

同库同路径重复导入已验证。制作外观对照时，直接复制已登记实例的整个索引再换根目录，首次断言得到 11 条而非预期 9 条。旧根和新根拥有不同实例键。已保留[首次失败](../../work/token-ui-1798387753/compare.log)。后续新建空索引，只复制合成输入，分别登记和导入。[同源对照](../../work/token-ui-1798387753/compare-clean.log)四种外观均为 9 条、87,696 Token。不要把复制索引换根当成支持的迁移方式。不得凭相似的时间、数值或模型猜测不同实例为同一次调用。

## 玻璃外观的工作集对照

**Q1 未通过。** 沿用 R25 与 420 MiB 完整进程树工作集。此处是新界面的 Debug 诊断，窗口隐藏、合成数据、同一 WebView2 配置。每轮用带 CDP 的独立进程准备显示偏好并退出，再启动无 CDP 的新进程采样。探针按进程树求和，私有提交另记。没有更换指标、修改 GPU 开关、延迟渲染或推迟验收时间。

- 早期试验复制过带旧根的索引，只用于定位绘制开销，不用于核账。首组存在冷启动计时偏差，原始时间保留。[分进程记录](../../work/token-ui-1798387753/memory-zZuxJa/roles.txt)对应的约 3 秒样本，普通与玻璃的 GPU 进程分别约 226 / 447 MiB，渲染进程约 81 / 82 MiB。单独关闭模糊、背景、阴影或过渡均未解决高占用。
- [绘制组合](../../work/token-ui-1798387753/variants3-idle.log)中，原玻璃、仅将大面板改为直角、保留圆角但移除边框及阴影、轮廓加单色半透明底的约 4.5 秒整树分别为 757.17、597.47、559.82、542.04 MiB。之前一次启动未在 3 秒形成完整树，记录在 [variants3.log](../../work/token-ui-1798387753/variants3.log)，该次无效。最终保留 16 px 圆角，采用单层轮廓、顶边高光、局部渐变和标题栏模糊。同一复制样本的玻璃模式最高采样从 [737.23](../../work/token-ui-1798387753/visual-memory.log) 降至约 [558.63 MiB](../../work/token-ui-1798387753/after-memory.log)。这是样本观察，不能单独断定驱动层根因。
- 最终以[干净索引脚本](../../work/token-ui-1798387753/clean-memory.mjs)和相同 Debug 程序复核。四轮各自校验六种来源、当日 9 条和 87,696 Token。按 3、5、8、12、16、20 秒采样，原始时点相对目标最大偏差 473 ms。[新索引原始日志](../../work/token-ui-1798387753/clean-memory.log)、[逐进程样本](../../work/token-ui-1798387753/memory-75Qxb1/process-tree.jsonl)和[分组复算](../../work/token-ui-1798387753/verified-trees.json)已保留。

| 模式 | 两轮整树最高采样 MiB | 两轮约 20 秒时的整树 MiB |
|---|---:|---:|
| 普通 | 543.03 | 455.96、449.58 |
| 液态玻璃 | 561.46 | 462.58、457.72 |

两种模式都高于门槛。此数据集、构建与窗口条件不同于以前的 Q1 原频率首开和重建，不能代替正式验收。后续在独立 Windows 环境复测普通和玻璃两种外观。正式 Release、真实托盘、真实账户、生产开销、独立审查及签收仍未完成。

本地 [19 张截图对照](../../work/token-ui-1798387753/gallery.html)已经 [Edge 遍历及键盘切换](../../work/token-ui-1798387753/gallery-check.log)。[调试程序和启动脚本摘要](../../work/token-ui-1798387753/preview-hashes.txt)已核对。预览脚本通过 PowerShell 语法检查，预览二进制通过隐藏 WebView2 实测。未额外在前台运行脚本。

## Antigravity 本地用量接入（阶段一、二）

适配 Windows 桌面版 2.43.1 和 CLI 1.6.4 观察到的 SQLite 与 Protobuf 结构。用量来源统一为 `antigravity`，不向资源管理登记写入目标。用户授权的本机核对限于表结构、计量字段与覆盖率。以下为版本观察，未获得 Google 稳定格式承诺。[字段参考](https://github.com/ccusage/ccusage/blob/4b93fdfbc5d416511a4c26d81f2dcd49a9d89037/rust/adapters/antigravity/src/parser/proto.rs) · [分叉归属参考](https://github.com/xiufengsun/TokenTracker/blob/49d5f29e5599f78db2169e6688f9c36f517adecf/src/lib/antigravity-native.js)

| 来源 | 计量规则 |
| --- | --- |
| `steps.metadata` | 字段 8 为时间，9 为计量，20.4 为原会话。仅计原会话自己的调用。28 为尝试列表。 |
| `gen_metadata.data` | 字段 2 引用步骤。关联唯一带计量的步骤，核对计数，取 1.19 的模型及 1.17 的尝试列表。没有对应生成记录的已计量步骤保留用量。无计量步骤可关联的生成记录计入跳过数。 |
| 计量字段 | 2 为未缓存输入，3 为总输出，4 和 5 为缓存写入和读取，9 为推理子集。字段 1 是模型枚举。按字段 11 的响应标识摘要跨端去重。尝试使用所属步骤时间，未推算生成速率。 |
| `trajectory_metadata_blob.data` | 只将唯一的本地工作区与已登记项目根匹配，多工作区保留未归属。 |

采集按会话库增量更新。监听两个会话目录的 `.db` 和 `.db-wal`，把同一会话的变化合并后在只读事务内重读该库的元数据。活动 WAL 可能不改变主文件时间，因此不以主文件状态跳过活动库。关闭的库在 Windows 排除并发写入并确认无日志后按不可变快照读取。复用现有用量索引、清理排除和聚合规则。未接入远程额度、资源管理或后台服务。

隔离合成验证见[会话库用例](../../src-tauri/src/usage/collect/antigravity/tests.rs)与[原生监听用例](../../src-tauri/src/desktop/watch.rs)。真实账号总量、其他版本、独立数据安全复核与正式发布验收不在本次自测结论内。

### Antigravity 官方额度与跨端核账（阶段三至五）

- 官方额度由 [Google CLI](https://antigravity.google/docs/cli/commands/usage/) 自行完成登录和查询。用户单次授权的 CLI 1.6.4 结构核对确认 `command.data.groups[].buckets[]` 提供 5 小时和每周窗口、剩余比例、UTC 重置时间，无模型轮次。没有账户标识或 AI Credits 余额。未保存原始响应。计次数量窗口采用合成用例验证。应用内授权另行启用，查询返回后再次核实授权才入库。
- [额度适配器](../../src-tauri/src/quota/antigravity.rs)固定官方安装位置与参数，限制为 15 秒、1 MiB 标准输出。沿用快照表，窗口新增可选模型组、窗口标签和剩余次数，旧窗口读取契约保留。5 分钟为 AgentDeck 的本地时效上限，遇更早的重置提前过期。刷新失败保留观测时间。真实账号与桌面会话不自动关联。
- Desktop 与 CLI 的计量来源保留在用量记录的分类中，两端共用响应去重键和会话标识。总览合并，分析及会话可分别筛选。按首次收录的客户端归属重复响应。
- Windows 隔离 Debug 验证了历史、WAL 追加、创建会话、重启、暂停及恢复。合成数据有 5 次调用，未缓存输入 50、缓存读取 40、缓存写入 0、总输出 35，共 125 Token，推理 15 已包含。Desktop 2 次，CLI 3 次。空索引重建与增量结果逐列一致，和三款既有客户端同时采集后四个来源各自合计正确。第一次混合测试误将 Harness 旧式响应命名为原生事件流 `session.jsonl`，修正样本文件名后通过。
- [原生界面验证](../../work/agy-1231/view.log)覆盖总览、会话筛选、实时监控、托盘、授权与撤销、隔离环境查询失败和旧快照。配额画面均为合成数据。[总览](../../work/agy-1231/view-xYY0Oz/overview.png) · [托盘](../../work/agy-1231/view-xYY0Oz/tray.png) · [设置](../../work/agy-1231/view-xYY0Oz/settings.png) · [核账](../../work/agy-1231/compare.log)
- Rust 定向测试 62 项、前端单测 171 项通过。Clippy、前端类型检查与构建、相关文件格式、隔离导出的绑定比对通过。全仓格式检查仍有既有 `extensions/mod.rs` 模块顺序差异。未对真实账号消费总量核账，未发布，公共接口与数据安全待独审。

## ZCode 用量与个人套餐额度

2027-01-01，Windows 4.2.1。按先调研、后实施的顺序接入本地账本与个人额度，复用总览、用量分析、会话、监控、托盘和设置。核对本机默认数据库的表结构和字段关系，未读取原始对话、登录配置或密钥。回归使用隔离合成数据。

| 范围 | 口径与边界 |
| --- | --- |
| [本地计量](../../src-tauri/src/agents/zcode.rs) | 只从 `model_usage` 选取请求标识、状态、时间、模型和计数，关联 `session.directory` 匹配已登记项目。只计 `completed`，不叠加 `turn_usage` 或工具行。按 `started_at` 毫秒时间分桶，按调用 ID 摘要去重。 |
| Token | 按[本地账本字段语义](https://ccusage.com/guide/zcode/)从输入中扣除缓存读取与创建，推理包含在输出中。以 `computed_total_tokens` 核对输入与输出之和，分类矛盾进入跳过计数。首 Token 延迟和耗时分别使用计时字段，不推算实测生成速度。 |
| [后台采集](../../src-tauri/src/usage/collect/zcode.rs) | 只监听默认数据目录内的主库与 WAL，忽略共享内存事件。与 Antigravity 共用只读 SQLite 快照。游标与记录同事务提交，保留已结算位置和对应 ID 摘要。未完成请求暂缓推进位置，后续结算可补录。锚点变化时重新读取，继续遵守清理排除规则。 |
| [个人套餐](../../src-tauri/src/quota/zcode.rs) | 采用[官方接口和窗口定义](https://github.com/zai-org/ZCode/blob/main/docs/coding-plan-quota-remaining-api.md)与[官方查询工具的域名](https://github.com/zai-org/zai-coding-plugins/blob/main/plugins/glm-plan-usage/skills/usage-query-skill/scripts/query-usage.mjs)。只读 HTTPS GET，禁用重定向。授权、凭据和快照按域名隔离，5 分钟或更早的重置时间到期。重新授权后丢弃旧授权的在途结果。 |

验证基准为 main 工作树 `a6ed4b9`，包含前轮 Antigravity 修改。Rust 相关用例 70 项和前端 173 项通过。Windows 原生 Debug 下，ZCode 合成 4 条调用共 520 Token，其中未缓存输入 180、缓存读取 160、缓存写入 60、总输出 120，推理 32 已计入总输出。乱序完成、重启、暂停后恢复和空索引重建对账通过，五个客户端共同采集时各自汇总一致。[采集证据](../../work/zcode-0101/native.log) · [原生交互](../../work/zcode-0101/view.log) · [总览](../../work/zcode-0101/view-WAWueF/overview.png) · [托盘](../../work/zcode-0101/view-WAWueF/tray.png)

隔离模式禁止实际访问凭据库或供应商。额度解析、授权、撤销、错误状态与平台切换验证使用合成数据，未验证真实账号、Windows 凭据实际写入或生产发布。IPC 和数据安全待独审。

## WorkBuddy 双版本用量与本地积分

2027-01-01，按用户要求先给方案再实施。Windows 安装记录为 WorkBuddy 5.13.2、WorkBuddy AI 5.12.4。本机只核对安装、目录布局与 SQLite 表结构。计量解析参考[公开记录格式](https://pkg.go.dev/github.com/nerv-base/mytoken@v0.6.1/internal/harness/workbuddy)、[工具调用与消息去重说明](https://github.com/xiufengsun/TokenTracker/issues/403)和[本地积分字段说明](https://github.com/FightZhanAng/wb-token-meter)。未把第三方观察当作官方格式保证。

- [解析器](../../src-tauri/src/agents/workbuddy.rs)仅反序列化所需字段。按 `sessionId`、记录时间、模型和已登记项目归集，优先用 `providerData.messageId` 的摘要在同版内去重。分叉继承行排除；同一响应的工具调用、回复与多组计量字段不重复相加。总输入拆分为非缓存部分与已知缓存读写，总输出包含推理。不能识别的计量行计入跳过数。
- [后台采集](../../src-tauri/src/usage/collect/workbuddy.rs)监听两个版本的项目日志、积分库和 WAL。只提交以换行结束的记录。两版保留独立身份及清理边界，客户端分布合并展示。积分只读取 `session_usage.credit_json`，按计费键去重，冲突或读取失败时标记旧快照过期。上下文占用 `used / size` 不计入用量。只在本地快照中保存消耗合计，不换算账户余额或重置时间。未接入私人登录态、网络查询或资源写入。
- [隔离样本](../../src-tauri/src/usage/collect/workbuddy/tests.rs)覆盖分版、子代理、镜像、异常值、断行、清理和积分更新。Windows 原生 Debug 与另外五个客户端共同采集，国内版 3 次、国际版 2 次合计 625 Token，其中未缓存输入 250、缓存读取 200、写入 50、总输出 125（含推理 40）。仅改变积分 WAL 时消耗从 2.5 更新到 3.25，未增加 Token。暂停恢复、重启和新索引逐列核账一致。[采集记录](../../work/workbuddy-0101/native.log) · [原生界面](../../work/workbuddy-0101/view.log) · [总览](../../work/workbuddy-0101/view-9786Zv/overview.png) · [托盘](../../work/workbuddy-0101/view-9786Zv/tray.png)
- 以上数字来自合成数据。未对真实会话或账户账单核账，公共接口与数据安全待独审。未发布。

## 交付核对

[工作树与构建副本校验](../../work/token-ui-1798387753/verify_delivery.py)对 151 份工程文件逐个比对 SHA-256，当前工作树、测试副本和优化编译副本一致。内存实验专用标记不在打包的前端里。[核对清单](../../work/token-ui-1798387753/verified-delivery.json)还包含文档、预览和构建摘要。核对时，原生演示、全新索引对照和最终内存复验的三个独立合成索引均得到 6 个来源、174 条记录和 2,633,106 Token。截图与脚本为本地材料，打开演示后数据库和界面偏好可能继续变化。
