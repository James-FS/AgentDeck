# P5-2 parser/refresh_usage independent review

**结论：通过。** 三客户端合成 JSONL v1 解析、只读采集与隐私边界通过静态审查及独立验证；未发现阻断问题。

## 冻结与边界

- `work/p5-2-astra-20261224-1/frozen.csv`：验证前后 12/12 SHA-256 一致。
- `src/generated/bindings.ts` SHA-256：`EADF7A6764DC62A2C9DBF658C77AC91F20C391269C15ED5B1954F1966106F50E`，与指定值一致。
- `src-tauri/target` 不存在。未修改冻结文件/绑定，也未运行绑定导出。既有 P2/P3/P4/P5-1 命令在绑定中保持；本轮静态核对未发现既有签名移除/变更。

## 口径、只读与隐私

- **Codex**：`token_usage_record` 的 delta 入账，`total_token_usage` 和 `token_count` 只用于 cumulative baseline；`last_token_usage` 不重复计量。相同 response/turn key 冲突去重。快照下降会重置为当前快照并增加 generation；reasoning 大于 output 的记录拒绝。固定样本聚合为 output 17、reasoning 6，Measured 速率 10 TPS。
- **Claude**：input uncached、cache read、cache creation 分栏累加；retry/request key 加 attempt 构成去重键。固定样本汇总为 4/6/10 input 三栏、output 8。
- **Harness**：prompt cache hit/miss 同时存在时验证二者之和等于 prompt；reasoning 不得超过 completion。固定样本 hit 6/miss 11/output 7/reasoning 2。非 JSON/raw 二进制头和 `.zst`/`.zstd`/SQLite 扩展明确跳过；没有新增 zstd 依赖。
- `SourceRecord` 只输出会话/响应标识、时间、模型、可靠归属和 token/性能元数据；正文及工具内容只在解析时存在内存里。采集通过只读文件句柄读取，测试扫描前后 digest/size/mtime 不变。三组正文、工具输出和 API key 哨兵原文及 SHA-256 在本轮日志均 0 命中；合成测试也检查 SQLite 整库和 IPC 序列化返回。
- **增量与排除**：只交给解析器 LF 完整行；FileId、大小、mtime、checkpoint 支持新文件轮换/截断及常见同长度改写探测；记录与游标在同一事务内提交，解码/插入错误不推进游标。重扫由 `(source_key, record_key)` 去重。`usage_exclusions` 和删除记录同一事务，重扫旧范围仍排除，范围外新记录正常入库。
- **性能与归属**：只有请求级 generation duration 才标 Measured；仅有 request duration 标 Estimated；无正有效时长或缺 output 则 Unavailable/NULL。聚合对同质量记录分别计算 `sum(output)/sum(effective_ms)`。任务级耗时不参与速率。项目只映射到登记 root，账户/项目不确定时未归属。
- 版本边界有明确说明：仅合成 JSONL v1；Harness 不支持 Zstandard/SQLite provider；缺稳定请求 ID 时 file+offset 是近似去重身份，不承诺跨文件稳定。

## 独立验证

复用隔离 Cargo target `work/p3-1-astra-repair-1/target`，均退出码 0：

- `cargo fmt --check` — `work/review-p5-2-luna-20261224-1/cargo-fmt.log`
- `cargo test --offline --locked` — 96 passed / 0 failed — `.../cargo-test.log`
- `cargo clippy --offline --locked --all-targets -- -D warnings` — `.../cargo-clippy.log`

## 限制

未读取或连接真实客户端配置/会话/凭据；未验证真实发布版的日志 schema。常见大小变化、换文件和正常 mtime 更新有检测路径；未单独构造同一物理文件、同长度、内容改写且人为保留完全相同 mtime/checkpoint 尾部的极端情况。该 parser 仅覆盖合成 JSONL v1，不代表所有客户端版本或 Harness Zstandard/SQLite 数据源已支持。
