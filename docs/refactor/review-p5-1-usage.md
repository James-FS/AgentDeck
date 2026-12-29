# P5-1 usage/quota core independent review

**结论：通过。** 冻结实现与绑定未变；核心采集事务、统计口径、清理排除和授权门控通过静态审查与本轮验证。

## 冻结与隐私边界

- `work/p5-1-astra-20261224-1/frozen.csv`：验证前后 10/10 SHA-256 一致。
- `src/generated/bindings.ts`：`5E1C73AD2D3A0A9F3D2E0EF74B18B95A561B2DAD1D11EB71763607D53239CF73`，与任务指定值一致；`src-tauri/target` 不存在。
- `SourceRecord` 和 `usage/schema.sql` 只持久化记录/会话 ID、时间、模型、可靠归属、token 计数和性能元数据，没有正文、工具结果或凭据字段。`resources/tests.rs` 与 `resources/inventory/tests.rs` 中的 v7 表清理属于旧版本迁移夹具降级；生产迁移冲突/原子逻辑未放宽。
- 本轮日志对 6 组由合成测试提取的敏感标记原文及 UTF-8 SHA-256 均为 0 命中。

## 核心核验

- **游标与去重**：`ingest_batch` 在单一 Immediate transaction 内更新游标、基线、记录；校验/插入失败会回滚游标。`scan` 只解码 LF 完整行，未完成行保留在下次读取范围。FileId、大小、mtime 与前缀尾部 checkpoint 用于识别轮换/截断/变更；revision 乐观检查拒绝过期游标。`(source_key, record_key)` 主键阻止多入口重复记录。Codex snapshot 做差并更新基线；计数回退时记录当前 snapshot、清基线并增加 generation，不做负数补偿；同时存在 delta 时只入账 delta。
- **计量与聚合**：缺字段保持 SQL NULL。聚合查询范围是 `occurred_at_ms >= start AND occurred_at_ms < end`；Measured/Estimated 分开以 `sum(output_total)/sum(effective_ms)` 聚合，无匹配正有效时长的请求归 Unavailable。账户/项目仅在归属字段完整且唯一时给出，项目仅映射到登记 root。测试覆盖 cache/reasoning 独立字段、未知值、速率分组与半条记录。
- **清理排除**：`clear` 在同一事务中写 `usage_exclusions` 并删除已入库范围；后续 ingest 在 INSERT 条件中再次应用相同左闭右开、source/session 条件，因此重扫旧数据仍排除，新范围数据仍可入库。
- **额度授权**：默认不存在授权行即拒绝，`refresh` 在 transport 调用前和保存前都检查授权；默认 `Offline` transport 直接返回 ProviderUnavailable。失败不调用 store，保留原快照与 fetched_at。实现只保存窗口快照，无价格、费用估算或告警引擎。
- **SQLite v7/兼容**：迁移在事务中从旧版本逐步升级，v7 创建 usage/quota 对象；迁移冲突测试验证失败回滚和重试。绑定包含既有 P2/P3/P4-1 API，本轮未发现已存在命令签名被删除或改写（静态核对，未另跑 IPC 专项测试）。

## 独立验证

复用 `work/p3-1-astra-repair-1/target`，fmt、test、clippy 均退出码 0：

- `cargo fmt --check` — `work/review-p5-1-luna-20261224-1/cargo-fmt.log`
- `cargo test --offline --locked` — 94 passed / 0 failed — `.../cargo-test.log`
- `cargo clippy --offline --locked --all-targets -- -D warnings` — `.../cargo-clippy.log`

## 未覆盖限制

本轮审的是 P5-1 通用采集/聚合核心，没有客户端真实数据、客户端配置或真实会话接入；Codex/Claude/DeepSeek 的解析器与字段映射由 P5-2 提供，不能据此宣称三客户端端到端计量已验收。未执行任何网络传输；额度授权使用离线/mock 验证。
