# P5-0 三客户端用量、会话与额度数据源调研

调研日期：2026-12-24。此文只记录仓库证据、公开文档事实和明确标出的待验证假设；未读取本机客户端配置、真实会话、凭据或旧版用户数据。

## 结论摘要

| 客户端 | 本地会话/用量来源 | 可安全计量的核心口径 | 本地额度可靠性 | 主要阻塞 |
| --- | --- | --- | --- | --- |
| Codex CLI | `$CODEX_HOME/sessions/YYYY/MM/DD/rollout-*.jsonl`，默认 `~/.codex`；JSONL 含对话正文 | 优先逐响应 `token_usage_record`；`token_count` 是累计快照，不能逐条相加。input/cache/reasoning 的目标版本字段需用固定合成样本确认 | rollout `rate_limits` 不可依赖；官方 `/status` 与 Usage dashboard 是可见渠道，未找到受支持只读额度 API | 不同 CLI/桌面版本和 JSONL 事件演进；历史文件有正文和超大文件风险 |
| Claude Code | 默认 `~/.claude/projects/<project-slug>/<session-id>.jsonl`；支持配置目录覆盖（`CLAUDE_CONFIG_DIR`），含完整对话/工具记录 | API/OTel 明确分开 uncached input、cache read、cache creation、output；三项 input 相加才是总 input | `/usage` 展示会话 token 与订阅用量条；官方 OTel 可导出团队遥测，但不是本地免授权额度 API | JSONL 内部结构未作为稳定公开解析接口；跨版本 subagent/retry 语义要固定样本确认 |
| DeepSeek Harness | 官方当前主分支文档说明 append-only Session 事件；JSONL（默认 Zstandard 帧，也支持 raw）或可选 SQLite provider，目录/版本依配置 | API usage 有 prompt/completion、cache hit/miss；`prompt_tokens = hit + miss`；reasoning 子集 completion | API `/user/balance` 需 API 凭据，可读余额；无公开套餐限额窗口/重置时间字段 | DSH developer preview 快速变更；session 路径、模型调用投影、版本稳定性需锁定发布版 |

所有三者的持久化记录都可能携带提示词、回复、工具输入/输出或项目路径。采集器只能在内存中解析必要元数据，持久化不得保存正文、工具结果、原始 JSONL 行或凭据。**禁止用整段 Agent 任务时间推算生成速度**；只有匹配同一模型请求的 start/end 或 token 时间戳才可称实际指标。

## Codex

### 数据源和隐私

- 默认家目录为 `~/.codex`，`CODEX_HOME` 可迁移数据根；rollout 文件按日期分层，常见路径为 `sessions/YYYY/MM/DD/rollout-<time>-<thread-id>.jsonl`。OpenAI Codex 仓库的 rollout recorder 明确说明记录 JSONL 以供重放/检查；记录是追加式会话流，部分工具也会把会话转为归档/新 rollout，不能假定文件永不截断或永远一文件一会话。[Codex rollout recorder](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs)
- 本地 rollout 包含 `session_meta`、`turn_context`、`event_msg/token_count`、响应/工具事件；格式同时含用户/助手内容、命令和工具输出。采集只允许解析后丢弃正文。官方 CLI 文档确认配置根和 `CODEX_HOME` 行为；实际 session 文件路径及字段仍要按锁定目标版本做合成样本确认。[Codex CLI reference](https://developers.openai.com/codex/cli/reference/)
- `token_usage_record` 类逐响应记录可用 `response_id`、`turn_id` 和 thread/session ID 去重。同一响应不能同时与 `token_count.last_token_usage` 重复计入；`total_token_usage`/thread total 是累计快照，只用于校验或算差，不可累加。跨轮复用上下文意味着每个响应的 input 计数不是“新用户文本长度”。`reasoning_tokens` 若出现在 output details，是 output 子集，不可再加到 output 总量。OpenAI API 文档说明 reasoning tokens 计入 output token usage。[Reasoning token accounting](https://developers.openai.com/api/docs/guides/reasoning)
- `cache_read` 和 `cache_write` 在目标本地 rollout 版本的稳定映射尚待合成记录验证；不要用 total input 与 cached input重复相加。rate_limits 可能为空，社区 issue 只作为风险佐证，不当作规范。[Codex rate_limits issue](https://github.com/openai/codex/issues/14880)
- Session/thread ID 和记录中的 cwd/repo 根可作为会话与项目映射候选；多工作树、目录重命名、远程任务、无 repo、同一物理数据被多个入口看到时不得猜归属。API key vs ChatGPT 登录也不能从路径推导账户。D23 下账户未有明确可靠 ID 时记 unknown。

### 性能和额度

- 没有固定请求 start/end 与首 token 事件的一般保证，故请求耗时和 TTFT 默认 `unavailable`。如果某版本事件有同一 response ID 的请求开始与首增量/结束时间，可按实际样本验证后分别报实际指标；否则 output / 任意 Agent 任务总秒数不可叫生成速率。没有匹配生成区间时最多标为估算或不可用。
- Codex rollout 的 rate limit 字段不能作为可靠本地额度：公开 issue 报告其为 null；即使非空也需字段版本与服务语义验证。OpenAI 文档提供 CLI `/status`、账户 Usage dashboard；没有查到受支持的只读 quota API。授权状态、套餐窗口、重置时间和账户归属应标“不可用/待验证”，不解析私有接口。[Codex plan usage](https://help.openai.com/en/articles/11369540-using-codex-with-your-chatgpt-plan)

## Claude Code

### 数据源和隐私

- 项目会话保存在 `~/.claude/projects/` 下按项目编码的 JSONL 文件；`CLAUDE_CONFIG_DIR` 可改变配置与数据根。官方文档确认每条消息、工具调用和结果会写入 plaintext JSONL。因此即便只计 usage，也必须确保正文和工具结果不进入 AgentDeck 存储。[How Claude Code works](https://code.claude.com/docs/en/how-claude-code-works) · [Application data](https://code.claude.com/docs/en/data-usage)
- 官方 `/usage`、成本监控与 OpenTelemetry 文档提供更明确的 token 指标。OTel `api_request` 有 `request_id`、`session.id`、model、时间和 usage；版本 2.1.349 起 retry attempts 的事件计数语义有变化，必须按请求 attempt 去重/合并，不可简单把 event 和 span 都加总。[Monitoring](https://code.claude.com/docs/en/monitoring-usage)
- API usage 口径：`input_tokens` 是 cache breakpoint 后的非缓存输入；`cache_read_input_tokens` 与 `cache_creation_input_tokens` 分列；总输入 = 三者相加。`output_tokens` 是输出总量；extended thinking 是否作为独立分类及其与 output 子集关系，应按模型/版本实际 response 字段验证，不能再叠加计数。官方 Prompt Caching 文档明确上述求和关系。[Prompt caching](https://platform.claude.com/docs/en/build-with-claude/prompt-caching)
- 本地 JSONL 中 message ID / request ID 在各版本结构中是否完整、是否对每个 API attempt 一一对应，未被稳定外部 schema 保证。建议用 API request ID 优先去重；无 ID 记录标记不确定，不使用正文 hash 作为身份键。模型随请求可变。cwd/project slug 是项目证据，但 symlink、worktree、重命名需映射为 uncertain。
- 官方 OTel `api_request` 有 duration/耗时字段，可针对同 request span/event 得到请求耗时；公开文档没有保证本地 transcript 存首 token 时间，TTFT 不可用。Token/sec 需要有效生成时间区间，不能使用 Agent wall time。

### 额度

- `/usage` 同时显示 API session token 和订阅用户的 usage bars；官方文档注明某些 cost 是估算，不等于账单。管理组织可使用官方成本与遥测渠道，但该遥测需管理员明确配置导出，不应由本地采集器自动启用。[Manage costs](https://code.claude.com/docs/en/costs)
- 未找到普通本地客户端可调用的、公开文档化且只读的订阅额度 API；重置时间/窗口应以官方 `/usage` 或获批管理渠道显示为准。OTel `quota_check` 事件是遥测事件，不等于可用额度快照，也不应被推导为剩余配额。

## DeepSeek Harness

### 数据源、记录与精确口径

- DeepSeek 官方 Harness 仓库当前 `master` 文档把 Session 定义为 append-only typed event log；持久化提供 JSONL backend（默认 checksummed Zstandard frames，也可 raw lines）和可选 SQLite event backend。append 后事件顺序稳定，`flush` 是持久化屏障；损坏物理尾部有恢复行为。当前文档没有给出可跨 release 固定的 Windows 默认完整目录，因此暂按 `~/.dsh/sessions`、`DSH_HOME` 候选，必须针对锁定的 DSH 发布版与设置确认目录，不得扫描任意用户目录。[Persistence](https://github.com/DeepSeek-ai/deepseek-harness/blob/master/docs/subsystems/persistence.md) · [Session event model](https://github.com/DeepSeek-ai/deepseek-harness/blob/master/docs/subsystems/session.md)
- Session event log 会包含 message/tool event 内容，仍属于敏感正文；usage parse 后只保留计量字段。SQLite provider 的物理实现是可选 provider，不能假设每台机器一定存在它。
- DeepSeek Chat Completions `usage` 明确给出 `prompt_tokens`、`completion_tokens`、`total_tokens`、`prompt_cache_hit_tokens`、`prompt_cache_miss_tokens`，并写明 prompt = hit + miss。completion details 可给 `reasoning_tokens`，它属于 completion/output 子集；不得将 reasoning 再加到 completion。API 时间戳/model 可提供记录时间与模型；请求 ID 字段是否稳定存在需确认，优先以 provider response ID + session event seq/request attempt 去重。[Chat Completions](https://api-docs.deepseek.com/api/create-chat-completion/)
- 本地事件的模型调用 usage projection 是否恰好保存所有 API usage fields、重试最终/中间 attempts 如何计入、是否复用累计值，当前官方稳定契约不足；需要固定版本的合成 session 事件验证。第三方用量文章不作为事实来源。
- API `created` 时间不是请求结束时间，当前公开 schema未承诺 TTFT；请求耗时可用本地调用 span/event 起止（若该版本提供）验证，TTFT 和真实生成速度默认 unavailable。不能从任务总时长推算速度。

### 额度

- 官方 DeepSeek API 公开 `GET /user/balance`，返回是否有足够余额以及货币/总余额/赠送/充值余额。该端点读取 API account balance，不是订阅 token quota；需明确 API key 授权且用户 opt-in 后才可查询，响应带采集时间，不能伪装成小时/周 reset window。[Get User Balance](https://api-docs.deepseek.com/api/get-user-balance/)
- Chat API usage 是单次 API 的 token 统计，不携带计划周期窗口/重置时间。额度窗口与重置未找到官方字段，标记 unavailable。

## 三客户端对照：可确认的分类关系

| 客户端 | `input` | cache read/write | `output` / reasoning | 去重与累计语义 | 性能 |
| --- | --- | --- | --- | --- | --- |
| Codex | 目标 rollout 版本需确认 `last_token_usage` 与逐响应 usage 映射 | 字段/是否含于 input 要用合成 fixture 验证 | OpenAI 口径 reasoning 属 output 子集 | response ID + turn ID；cumulative `token_count` 只取增量/快照 | 无匹配事件时 unavailable |
| Claude | API `input_tokens` 只含未缓存部分 | read/create 与 input 分开，总 input 为三者和 | output 总量；reasoning 不重复累加 | API request ID、session ID、attempt；重试依 version rule | OTel 有请求 duration；TTFT 未证实 |
| DSH | `prompt_tokens` 为 input 总量 | cache hit/miss 是 input 子集且两者之和为 prompt | completion 为 output；reasoning 是 completion 子集 | response/request id + event seq；重复 attempts 需版本验证 | 时间戳有但 TTFT/有效生成窗口未证实 |

## P5-1 / P5-2 最小接口建议

### P5-1 Astra：usage 游标、存储和 quota 边界

1. **Adapter 输出只含 metadata**：`SourceRecord { client, source_instance, source_file_key, source_revision, record_key?, session_id?, parent_session_id?, occurred_at?, request_started_at?, request_first_token_at?, request_ended_at?, model?, cwd?, repo_root?, usage: { input_uncached?, output?, cache_read?, cache_write?, reasoning?, source_semantics }, completeness }`。不含 transcript、prompt、response、tool content、env 或 token 字符串。
2. `record_key` 用官方 response/request ID + attempt/sequence；无稳定 ID 时用文件身份 + byte range/record seq 作本地去重键，不用正文 hash。保存每文件 byte offset/record sequence/size+mtime/file ID，检测 truncate/replace/rotation；累计快照用 `(session, model, cumulative counters)` 差分，若累计回退则建立新 generation/reset marker，不做负值补偿。重复入口由 canonical file identity 去重，保留 source/binding 关联而不重复计费（F17）。
3. 保存最小 usage facts 和聚合索引，正文永不落库；F36 清理维护 tombstone/high-watermark，使已清理范围不会自动全量重导。迁移至 SQLite v7 应覆盖 crash/rollback、offset truncate、rotation、same-size rewrite、重置和重复索引。
4. `project_id` 仅由 cwd/repo 根映射到已登记项目；无唯一匹配即 null/unknown。账户只在 adapter 可取得明确、稳定且非秘密的 account identifier 时记录；否则 null，不用邮箱猜测。
5. quota API 与用量解析分离：`QuotaProvider { source, authorization_kind, read_only, fetched_at, expires_at?, windows[] }`。没有已批准官方接口就返回 unavailable；不得放入隐式网络抓取或凭据读取。DeepSeek balance 需要用户明确授权 API key；Codex/Claude 本地来源不宣称有外部额度 API。缓存过期规则需由返回数据/官方规范支持，不能自行猜。

### P5-2 Sol：解析器和脱敏合成 fixtures

1. 三客户端分别按**锁定版本**提供纯函数 parser，从合成 JSONL/压缩帧/SQLite fixture 生成相同的 metadata-only record 契约；fixture 覆盖正文 sentinel、tool output、跨模型 session、retry、partial/torn tail、rotate、cumulative reset、重复入口、未知 schema 和 missing fields。断言正文 sentinel 不出现在 parser output、序列化库记录或日志。
2. 计量测试对每客户端固定总量和分项：Codex 验证 response 与 cumulative 快照不双计；Claude 验证 input + cache_read + cache_creation；DSH 验证 prompt = cache_hit + cache_miss、reasoning ⊆ completion。缺字段必须保存 unknown 而非补零；不可加总的重叠字段不可同时进入 total。
3. 性能样本必须有同请求 request ID 关联的 start/first-token/end 三点；没有的样本明确 expected unavailable。禁止以 session/task elapsed 代替生成时间。
4. 额度只使用静态合成响应 fixture 和授权 stub；禁止在 parser tests 中访问官方服务或读取用户 token。真实额度授权 E2E 单独列出明确用户同意、服务身份、只读范围、过期与撤销路径。

## 未验证限制与来源

- Codex rollout 为随版本演进的内部 JSONL 事件流；官方目前没有承诺全版本稳定本地 usage schema。仓库本地只存在 `src-tauri/src/usage/mod.rs` 的增量游标探针和空 `quota` 模块，没有三客户端解析器、quota provider 或会话统计契约。该证据不等于 P5 已实现。
- Claude 官方本地 JSONL 说明记录正文，但对本地 transcript 结构和 retention/version migration 没有稳定机器解析契约；推荐优先用官方 OTel 或将本地 parser 标作版本适配并 fail closed。
- DSH 官方 `master` 是滚动分支且自述 developer preview；引用的 session/persistence 事实必须在 P5 开发时锁到实际发行 tag/commit，并做合成 fixture。社区插件/讨论仅作发现线索，本报告未把它们当作事实依据。
- 未使用抓包、私有端点、真实会话样本、真实配置或凭据；所有未被公开规范承诺的速率、配额和 ID 关系均标待验证/不可用。

关键来源：仓库 `docs/refactor/design.md` §2/§5.3/§7/§10、`src-tauri/src/usage/mod.rs`、`src-tauri/src/quota/mod.rs`、`fixtures/native/codex-0.159.2/README.md`；OpenAI Codex recorder 和 usage 文档；Anthropic Claude Code Monitoring/Costs/Prompt Caching；DeepSeek Harness persistence/session 源码文档与 DeepSeek API usage/balance 文档（以上链接见各节）。
