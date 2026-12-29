# AgentDeck · 总览、用量分析与多客户端 Token 统计提案

2026-12-28 已按用户指示实施，详见[当前实现、支持范围与验收证据](p7-token-ui-implementation.md)。本文保留提案当时的现状、建议顺序与核账算例。沿用[正式方案](design.md) F28–F36、[前轮 UI 计划](p7-ui-review-plan.md)和[用量调研](p5-usage-research.md)。新增客户端单列后续范围。

**建议先让现有三端的每个数字可追溯。** 首页回答今天用了多少、变化发生在哪一天、主要由哪个模型或客户端产生。分析页解释构成、缓存和速度。会话页核对贡献。先解决统计覆盖与归属，再按来源逐个增加客户端。

[交互草图](../../work/token-plan-1798385281348/concept.html) · [总览构成图](../../work/token-plan-1798385281348/parts.png) · [缓存](../../work/token-plan-1798385281348/cache.png) · [性能](../../work/token-plan-1798385281348/speed.png)。仅本机 work 目录可用。草图用固定 UTC+0 合成数据展示主要路径，每场一条记录，顶部导航仅用于切页。实际产品保留侧栏、原有筛选和全部功能。图中命中率、样本数、未知模型下钻均为目标状态。

## 一、页面怎么改

| 位置 | 现状 | 推荐布局与操作 |
|---|---|---|
| 总览首行 | 今日 Token、请求、资源数、托管数 | 保持本地今日。展示已记录 Token、请求、缓存命中率与覆盖、总输出。资源数和托管数移回资源摘要，保留入口。命中率契约完成前保留旧指标，不放假读数 |
| 总览中部 | 七日柱图和今日客户端条形图 | 左侧约 2/3 放近 7 个本地日，切换总量与构成。右侧「模型 / 客户端」切换，默认模型，前三名、其余已知、未知模型单列。各条旁显示准确值和百分比。无已知模型时直接展示客户端并说明原因 |
| 总览下部 | 资源、订阅和异常 | 保留资源入口、额度来源、时间、重置和异常定位。只在有异常时显示关注区。订阅使用率与缓存命中率分区，避免混淆 |
| 用量分析 | UTC 快捷周期、六项汇总、趋势、模型、Agent、项目、热力图及明细 | 保留现有维度。突出总量与请求，输入、缓存读写、输出放在构成区。趋势视图可切总量或四段构成。模型视图内切用量、缓存、性能，共用同一范围和模型行，避免新增侧栏入口。现有日历、热力图和维护确认保留 |
| 会话 | 左列表取筛选结果，右详情取完整会话 | 列表突出范围内 Token、结束时间、客户端、项目、模型或多模型标记。详情并列「范围内」和「整场」，范围不同才突出差额。展开可看构成和速度。用来源与会话 ID 联合定位，不读取聊天正文 |

**趋势。** 总览固定七日，分析保留今日、近 7 天、近 30 天、全部和自定义。首版使用日桶。7/30 天按日历对齐，缺日期留空标「无记录」，实测零画基线，未提供计数标不可用，未来不外推。长范围按连续日期窗口浏览并明确图表起止和汇总范围，避免现有「最近 30 个有记录日」压缩空档。全部时间从实际数据边界取窗口，不按最小时间戳展开。后续按需增加单日小时桶和长范围月桶。现有 7×24 热力图跨周合并，不能代替逐小时序列。按模型堆叠需要时间 × 模型联合聚合，不能从每日模型名列表分摊。

**模型占比。** 横条按该模型已记录 Token ÷ 当前范围全部已记录 Token 定长，替换分析页现有的相对峰值条。未知模型计入分母，零分母显示「—」。完整表可排序，Top N 只截展示行。「其他」打开明细，不作为模型 ID。模型标识先按来源原值，保留客户端筛选，无证据不合并别名或相似名称。模型未知不等于客户端未知。多模型会话仅按各条记录归属。

**操作路径。** 悬停或键盘焦点提供确切日期、数值、请求和覆盖。点击柱子进入对应日期的会话，点击单模型进入同条件会话，查看全部进入分析对应维度。保留时间、客户端实例、模型、项目、当前维度和返回焦点。明确总览「本地日」与分析「UTC」，跨页传递同一半开区间 [起点, 终点)，与当前过滤区间取交集。不得把本地今天换成 UTC 今天。总览目前用当前 UTC 偏移和固定 24 小时切日，前端按本地日历算边界，跨夏令时会不一致。建议由同一处生成逐日本地边界并供主窗、托盘和跳转复用，测试 23/25 小时日。

**密度。** 沿用现有中性底色、绿色重点、Lucide 图标和等宽数字。总量单色，构成按未缓存输入、缓存读、缓存写、输出固定顺序，颜色搭配文字。1280×820 首屏可见关键数字、主图和分布。800/640 窄窗成两列指标、单列图表，明细表局部滚动，长模型名可聚焦查看。轻量 CSS 或 SVG 即可。

## 二、TokenTracker 中值得借鉴的实现

固定参考 [TokenTracker 727e455](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/README.md#L239-L305)。该版本自述支持 49 款工具，涵盖本地日志、SQLite、Hook、插件和依赖授权的 API，支持深度不同。此数量不代表都能离线取得会话、模型、缓存或速度。

| 上游实现 | AgentDeck 取舍 |
|---|---|
| [趋势图](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/dashboard/components/TrendMonitor.jsx#L170-L212)、[放大查看](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/dashboard/components/TrendMonitorZoomModal.jsx)、[会话范围与排序](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/lib/sessions-insights.js#L150-L218) | 借鉴按周期调粒度、读数、日期和模型带入会话。保留缺失，不插值。全范围按用量排列须在 SQL 分页前排序，不能只排当前 50 条 |
| [模型分布](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/dashboard/components/UsageOverview.jsx#L975-L1099)、[模型汇总](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/lib/model-breakdown.ts#L541-L576) | 借鉴带数值的占比条和展开明细。服务档位标签与实测速率分开，当前无依据不显示档位 |
| [分析表](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/dashboard/components/UsageAnalysisTable.jsx#L14-L106)、[缓存计算](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/lib/model-breakdown.ts#L414-L432) | 借鉴排序、按需展示和无样本提示。上游表中缓存读写都为零时可隐藏比例。这里区分明确零命中与未报告 |
| [会话洞察](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/ui/dashboard/components/SessionInsightsCard.jsx#L94-L145)、[会话性能](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/dashboard/src/lib/sessions-insights.js#L97-L132) | 展示样本量和范围。没有编辑事件依据，不做每次编辑成本、效率或对话分析 |
| [多安装解析](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/multi-install-parser.js#L8-L72)、[增量调度](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/commands/sync.js#L1842-L1919)、[变化桶](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L3948-L4000)、[UTC 半小时桶](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L5087-L5099) | 借鉴每个来源独立进度、集中规范化、仅更新受影响范围。保留 Rust + SQLite 请求明细和范围查询。没有性能证据前不引入队列、预聚合表或常驻服务 |

## 三、指标契约与需要补的数据

依据 [Usage.vue](../../src/features/usage/Usage.vue)、[总览](../../src/features/overview/Overview.vue)、[汇总口径](../../src/features/overview/useSummary.ts)、[查询 SQL](../../src-tauri/src/usage/query.rs)、[入库](../../src-tauri/src/usage/mod.rs) 与 [本地日汇总](../../src-tauri/src/desktop/summary.rs)。

1. **Token 总量**沿用未缓存输入 + 缓存读取 + 缓存写入 + 总输出。推理属于总输出，不再加一次。按适配器区分不适用与未知。展示可证明的已记录分量，部分缺失说明覆盖，不把缺项写成 0。全未知保留不可用。请求数沿用已收录用量记录数，快照差量未必代表独立 API 调用，不推导真实调用次数。
2. **缓存命中率**标注「按输入 Token 加权」。先逐记录判定可计算，再用同一组记录的 Σ缓存读 ÷ Σ有效总输入。Codex 和当前 Harness 的包含式 prompt 只加未缓存输入与读取，Claude 分列格式另加写入。明确正输入且零命中显示 0%，无有效分母显示「—」。缺必需项的记录不参与比率，仍保留其他可用统计。显示「可计算记录 / 范围记录」和分子分母。禁止直接拿独立 SUM 相除或平均各组百分比。
3. **模型性能**以历史请求为据，不发测试请求。保留实测输出 tok/s、估算 tok/s、平均首 Token 延迟、平均请求耗时四项。实测取同组总输出 ÷ 总生成秒数，估算取另一组总输出 ÷ 总请求秒数，分别排序，无样本置后。缺时间不拿会话墙钟补。实测、估算、不可用分别列数，TTFT 和耗时各有独立样本数。不从客户端名或快慢推断模型能力。
4. **最小数据改动**。现有明细有 semantics、时间、speed_quality、缓存和模型字段，可先扩展 UsageGroup 查询结果，返回同组缓存命中量、有效输入、有效记录数及各性能样本数。通过后端导出绑定，补类型与夹具。首先用原表条件聚合验证，不预设迁移。未知模型现以 null 分组，但空模型过滤等于全部。新增明确的「仅未知」过滤语义前禁用该行跳转，避免跳到全部会话。汇总与列表使用一致条件。
5. **查询成本**。总览按需查当前选中的模型或 Agent 分布，避免同时常驻两套查询。分析页复用维度结果，不逐日逐模型调用 IPC。切筛选后旧响应不能覆盖新结果。按会话取整场明细仅在选中时触发。对大量记录先量耗时、内存和返回量再决定是否优化。

## 四、多客户端统计怎么扩展

推荐路径为「已登记实例 → 发现指定用量文件 → 按客户端和格式读取 → 规范化请求或累计快照 → 同事务去重、更新游标、写明细 → 按需汇总 → 共用界面」。沿用 [实例解析入口](../../src-tauri/src/agents/mod.rs)、[采集器](../../src-tauri/src/usage/collect.rs) 与 [现有表](../../src-tauri/src/usage/schema.sql)。避免为每个客户端各写一套统计页。

| 来源 | 参考依据与差异 | 建议 |
|---|---|---|
| Codex | [上游计数和差量](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/codex-rollout-parser.js#L427-L500)、[重扫去重](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L522-L540)、[当前适配](../../src-tauri/src/agents/codex/usage.rs) | 现有输入含缓存，先扣读取。优先可信逐请求值，累计按已证明的计数器范围做差。核对响应与镜像、模型切换、同一快照重放、计数重置和文件替换 |
| Claude Code | [上游消息去重](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L3451-L3492)、[分类转换](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L5883-L5900)、[当前适配](../../src-tauri/src/agents/claude/usage.rs) | 保留未缓存输入、读、写分列。核对流式重复结算、真实重试、分叉复制和子代理归属。上游可把推理拆出输出，本项目仍保留总输出含推理 |
| DeepSeek Harness | [当前适配](../../src-tauri/src/agents/harness/usage.rs)仅处理合成 response 型 JSONL。[上游读取](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L27965-L27993)处理会话事件、多帧压缩、序号和替换 | **现有三端内优先核验**。先锁定实际目标版本和事件头，再对照官方持久化及用量投影。先验证原始事件，再评估有界流式 Zstd。SQLite 与日志重叠时只选已证实的权威来源 |
| Kimi Code | [wire 记录](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L11230-L11368)中，同一步可能有两处相同用量，版本间输入包含关系不同 | 建议作为首个新增统计来源试点，复用 JSONL 读取。按版本选唯一结算事件，验证模型切换与缓存语义。没有可信模型时记未知 |
| Gemini CLI | [会话读取](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L3509-L3654)、[差量处理](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L5743-L5765) | 验证改写型会话文件、消息索引、工具及 thoughts 的包含关系。不得假定所有版本都是累计值 |
| OpenCode 及衍生客户端 | [多根、文件与数据库](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/commands/sync.js#L1842-L1919)、[分叉与归属](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L4600-L4750) | 先验证 OpenCode 只读库与旧镜像同一条消息仅计一次，再分别验证衍生格式。数据库锁、WAL、替换、跨实例副本和权限失败须有独立样本 |
| Cursor 等 | [来源清单](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/README.md#L239-L305)包含依赖账户及远端接口的路径 | 单独评估授权与可用字段，不读取登录凭据、不自动安装 Hook、不把账户级合计叠加到本地请求 |

**Harness 的关键核验。** 对照官方 [TokenUsage](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/llm/llm/src/types.ts#L184-L205)、[结算投影](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/llm/token-meter/src/usage-projection.ts#L81-L111)、[存储格式](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/docs/subsystems/persistence.md#L330-L337) 和 [SQLite 派生记录](https://github.com/deepseek-ai/deepseek-harness/blob/a27af8b2726eccfcbdbffc1c79b5100248bb81bc/packages/session/session-persistence-sqlite/src/derivations.ts#L34-L48)。会话事件把未缓存输入与缓存读写分列，不能再扣一次。上游 TokenTracker [转换函数](https://github.com/xiufengsun/TokenTracker/blob/727e455baf79e5de651930ae73d9f9be035b3493/src/lib/rollout.js#L28596-L28614)将推理单独加总，不能照搬到现有输出含推理的契约。须逐版本核对原始 totalTokens、输出与推理关系、attempt 替换、重试、压缩摘要和分叉前缀。未证实前不承诺真实版本覆盖。

**去重与隐私。** 文件物理标识解决同一文件的重复发现，稳定请求标识解决同一来源的重放，两者不能互相替代。当前唯一键为 source_key + record_key，跨实例镜像不会天然去重。新增来源先定义计量所有者、原生 ID 的作用域和对镜像的处理。只有同源证据确凿才合并，无法判定的疑似镜像单列诊断，不凭相同模型、时间、数值合并独立请求。文件偏移不能证明跨文件身份。每个来源保存自己的进度，半行或不完整帧不越界提交，重建保留主动清理的排除记录。不保存对话、工具内容、原始行和凭据。能读统计不代表支持资源管理、额度或登录。

## 五、实施顺序与验收

| 顺序 | 交付范围 | 进入下一步的证据 |
|---|---|---|
| 1 现有三端核账 | 固定三端版本、匿名合成夹具与逐条预期，先查 Harness 格式差异。明确时间边界、已知与未知及来源覆盖 | 同一批记录在增量、重复扫描、截断重放、全量重建后结果一致。多实例、重试、计数重置、镜像与主动清理各有样本 |
| 2 先交付可见改进 | 总览七日趋势与模型/客户端切换、分析占比、会话范围对照、现有性能分列、返回定位。同步修正日期边界与未知模型跳转 | 趋势 → 当天会话、模型 → 对应会话、返回筛选不变。总览与托盘同范围一致。无数据、真实零、未知模型可区分 |
| 3 补齐缓存与性能证据 | 条件聚合、绑定、覆盖提示、速度排序。再决定是否增加小时桶与按模型堆叠 | 下面的算例通过，查询次数不随模型数线性增长。中英文、明暗、键盘、640/800/1280 窗口检查 |
| 4 扩大来源覆盖 | 首期三端和新增来源分开验收。若扩围，先 Kimi Code，随后按实际使用需求选择 Gemini CLI 或 OpenCode | 每个新增来源单独说明 Windows 版本、文件范围、字段支持、缺失项、去重和失败边界。无证据不标支持 |

**核账算例**

- Codex 输入 1,000 含缓存读 800，输出 100 含推理 30。总量 1,100，命中率 80%。Claude 未缓存 100、读 200、写 200、输出 50。总量 550，命中率 40%。合并后总量 1,650，命中率 1,000 / 1,500 = 66.7%，不是 60%。再加入一条缓存信息缺失的记录，比率不变，覆盖变为 2/3。
- 模型 A、B、未知分别记录 600、300、100，展示 60%、30%、10%。筛选 A 后会话记录只含 A 的贡献，点开混合模型会话时明确整场范围。
- 实测 100 Token / 2 秒、900 Token / 10 秒，汇总为 83.3 tok/s。另有估算 200 / 5 秒，独立显示 40 tok/s。无有效时长的一条仅增加不可用数。
- 性能验证仍按 [Q1 交接](handoff-q1.md) 的 R25 与 420 MiB 完整进程树门槛。草图、浏览器截图和带 CDP 的调试结果均不用于正式验收。

**本轮边界**。以上是候选设计和验证计划。没有实施采集、接入新客户端、修改数据库或运行产品回归。扩围前最值得确认的是实际使用最多的第四个客户端。
