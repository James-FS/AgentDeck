# P5-3 usage UI independent review

**结论：通过。** 本轮冻结 UI 与指定 P5-2 二进制上的单次隐藏原生 E2E 均通过；未发现阻断问题。

## 冻结与边界

- `work/p5-3-sol-20261224-1/frozen.csv`：验证前后 4/4 项 SHA-256 匹配。
- 锁定 P5-2 exe 隔离副本 SHA-256：`D150A48B6A034FBF98DE0C1EA16629FCEFBB5E2429B0694BF9B8E8E4D1A74B22`，与任务值一致。
- `src-tauri/target` 不存在；未运行 Cargo，未修改后端、绑定、冻结文件或依赖清单。Vitest config/cache、build、exe 副本、WebView profile、fixture/SQLite 和日志全部写入 `work/review-p5-3-luna-20261224-1/`。

## UI 核验

- UTC 时间输入按 `[start_ms, end_ms)` 构造，显示明确 inclusive/exclusive 帮助；五个分析维度包含 Trend、Model、Agent、Project、Heatmap，后者为 7×24 表格。未归属项目单列，并提示其不可按未登记路径精确归属。
- Token 五栏独立展示，reasoning 子集说明避免重复相加；空值使用 `Unavailable`，保留与数值 0 的区别。性能值按 Measured/Estimated 分列，缺少有效请求级时长不补造速率。
- Sessions 使用 50 条分页、筛选、详情下钻；分析行可携带筛选范围进入会话页。读、详情、额度请求均有 revision 防止旧响应覆盖当前视图。
- 额度默认未授权；授权前刷新展示 AuthorizationRequired；授权后 Offline provider 显示 ProviderUnavailable。UI 未包含价格、费用估算或告警引擎。主动清理需确认，并明确解释旧记录排除。
- `translations.ts` 覆盖所有 UsageError/QuotaError；样式为表格、边线、按钮和低强调热度，不含渐变、阴影或动效。

## 独立验证

在 `src/` 执行，均退出码 0：

- Vitest `usage.spec.ts translations.spec.ts`：2 files / 11 tests passed；日志 `work/review-p5-3-luna-20261224-1/vitest.log`。
- `npm.cmd exec -- vue-tsc --noEmit`；日志 `.../vue-tsc.log`。
- `npm.cmd run build -- --outDir <隔离 dist>`；日志 `.../build.log`。
- `node --check tests/e2e/p5-native.mjs`；日志 `.../node-check.log`。
- 单次 `node tests/e2e/p5-native.mjs`：退出码 0；数据目录 `work/review-p5-3-luna-20261224-1/native-p5-8DEx1e/`。

E2E 通过 Codex/Claude/Harness 固定样本总量、五维视图、注册项目过滤、168 格热力图、会话筛选和详情、额度授权前后 Offline 边界、清理后增量及全量重扫、范围外新增样本入库。源样本 SHA-256/size/mtimeNs 前后清单相等；脚本扫描 SQLite 整库、IPC、日志和 UI 文本中的三组哨兵原文及 SHA-256，零命中；`external-requests.json` 与 `page-errors.json` 均为空数组。

## 限制

E2E 使用合成固定 JSONL 和指定的 P5-2 锁定二进制；不代表真实客户端日志变体、官方额度网络提供方或所有平台均已端到端验证。
