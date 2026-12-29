# P4-1 R1 增量复审

**结论：通过。** 前置报告中的两项阻断已修复；本轮只复核 ABI 与句柄级 junction 目标重验。

## 冻结与边界

- `work/p4-1-astra-repair-1/frozen.csv`：3/3 项 SHA-256 在验证前后均匹配。
- `src/generated/bindings.ts`：`7D7FCF1507270F37070DFC36F0C01C0239CB537C8E9675F2DEF1872832554EEB`，符合任务指定值。
- `src-tauri/target` 不存在。Cargo target 复用 `work/p3-1-astra-repair-1/target`；本轮日志和 TEMP 位于 `work/review-p4-1-r1-luna-20261224-1/`。

## 修复核验

- `src-tauri/src/library/recycle.rs` 的 `Info` 现在是 `#[repr(C)]`，并有 Windows 64 位测试断言大小 24、字段偏移 0/8/16。实现仍无永久删除兜底；回收站不可用时返回 `RecycleBinUnavailable`。本轮未实际执行真实 `IFileOperation`，也未触碰用户回收站。
- `src-tauri/src/library/mod.rs::unlink_checked` 先持有以 `FILE_FLAG_OPEN_REPARSE_POINT` 打开的对象句柄，然后在该句柄上复核 FileId、mount-point tag，并从 `FSCTL_GET_REPARSE_POINT` 取 SubstituteName、做长度/边界/UTF-16 校验及规范目标比较，之后才调用 `FileDispositionInfo` 非递归删除。解析切片使用边界检查，没有观察到越界读或 UB。
- `managed_tests.rs::unlink_rejects_same_id_retarget_after_precheck` 用同一 junction 原位改向（FileId 保持不变），确认 `unlink_checked` 返回 `TargetDrift`、入口仍指向新目标，且源端和目标端哨兵都保留。该测试针对前轮竞态有确定性覆盖。

## 独立验证

在 `src-tauri/` 执行，均退出码 0：

- `cargo fmt --check` — `work/review-p4-1-r1-luna-20261224-1/cargo-fmt.log`
- `cargo test --offline --locked` — 86 passed / 0 failed — `.../cargo-test.log`
- `cargo clippy --offline --locked --all-targets -- -D warnings` — `.../cargo-clippy.log`

日志哨兵扫描：从本轮相关合成测试源码提取的候选标记及其 UTF-8 SHA-256，在本轮日志中均 0 命中。

## 未覆盖限制

真实 Windows Shell `IFileOperation` 的端到端回收动作未运行；本轮验证覆盖结构 ABI 断言与拒绝永久删除的代码路径，不能替代针对隔离测试回收目录的真实 Shell 集成验证。
