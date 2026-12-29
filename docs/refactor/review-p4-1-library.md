# P4-1 Library core independent security review

**结论：退回**。增量冻结内容与绑定哈希完整匹配，三项 Rust 检查通过；但发现两项阻断问题：回收站查询结构与 Windows ABI 不匹配，以及解除分发存在校验后目标漂移竞态。

## 冻结与边界

- 验证前后复核 `work/p4-1-astra-20261224-1/frozen.csv`：10/10 SHA-256 匹配；绑定 `src/generated/bindings.ts` 为 `7D7FCF1507270F37070DFC36F0C01C0239CB537C8E9675F2DEF1872832554EEB`。
- 目标分支/HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。`src-tauri/target` 不存在。审查未修改冻结实现或绑定。
- 独立输出位于 `work/review-p4-1-luna-20261224-1/`；该目录保存 fmt、test、clippy 日志。

## 阻断发现

1. **`SHQUERYRBINFO` 使用 packed 布局，Windows ABI 应为自然 C 布局。** `src-tauri/src/library/recycle.rs:39-44` 将 `Info` 标为 `#[repr(C, packed)]`，因此字段偏移为 0/4/12、结构大小 20；Windows SDK 的 `SHQUERYRBINFO` 是 DWORD 后接两个 `__int64`，自然对齐下偏移为 0/8/16、大小 24。`SHQueryRecycleBinW` 收到 `cbSize=20` 与结构体指针，可能拒绝查询；若实现写入标准布局，也可能越过 20 字节对象边界。该调用在执行 `IFileOperation` 前，导致回收站路径可靠性/内存安全要求不成立。依据：Microsoft SDK API 文档 `SHQUERYRBINFO` 字段定义（`shellapi.h`）及 Windows Rust SDK 绑定 `SHQUERYRBINFO #[repr(C)]`；报告审查时确认。
   - **最小修复**：移除 `packed`，使用与 Windows SDK 完全相同的 `#[repr(C)]` 布局并以 ABI 大小初始化；增加大小/偏移断言或等价 ABI 测试。修复后在 Windows 上验证成功回收与不可用时原文件保留。

2. **`unlink` 对 junction 的目标验证与句柄锁定分离，存在同一 FileId 下重定向竞态。** `src-tauri/src/library/mod.rs:885-897` 先按路径取 FileId 并调用 `points(entry, src)`；之后才以 `FILE_FLAG_OPEN_REPARSE_POINT` 打开句柄。句柄阶段仅复核 FileId（同一 reparse object 修改目标时 FileId 不变）及 `IO_REPARSE_TAG_MOUNT_POINT`，没有在被锁定句柄上重新校验目标。攻击者/并发进程可在 `points` 返回后、句柄打开前把该 junction 改指其他目标；代码仍会用 `FileDispositionInfo` 删除这个已漂移入口，未满足“目标必须仍等于预期托管源，否则 Fail Fast”。删除是针对 junction 句柄的非递归处置，因此此竞态本身不会递归删除目标内容，但会误删用户改向后的链接并破坏漂移保护契约。
   - **最小修复**：先打开并持有 reparse-point 句柄，再从该受控对象读取并校验 tag、FileId 和 mount-point substitute/print target；校验必须绑定到随后 `FileDispositionInfo` 处置的同一对象。增加可确定触发“路径预检后、句柄处置前改向”的并发测试，确认拒绝且链接/两端哨兵均保留。

## 已验证项目与限制

- 执行于 `src-tauri/`，隔离 `CARGO_TARGET_DIR=work/p3-1-astra-repair-1/target`、`CARGO_PROFILE_DEV_DEBUG=0`、`CARGO_INCREMENTAL=0`：
  - `cargo fmt --check`：退出码 0，日志 `work/review-p4-1-luna-20261224-1/cargo-fmt.log`。
  - `cargo test --offline --locked`：退出码 0，84 passed / 0 failed，日志 `.../cargo-test.log`。
  - `cargo clippy --offline --locked --all-targets -- -D warnings`：退出码 0，日志 `.../cargo-clippy.log`。链接器输出缺少 MSVC PDB 的 LNK4099 提示，但检查退出码为 0。
- 代码与测试覆盖了冲突矩阵、导入复制/越界拒绝、普通目录与改向 junction 的漂移拒绝、独立分发、`StillDistributed`、转换备份/失败保留、健康检查/显式修复和只读/未登记回收拒绝。迁移代码包含 v5→v6 原子事务，现有存储测试覆盖旧版本迁移与冲突回滚；本轮全量测试通过。未重新导出 bindings。
- 日志扫描：从合成测试样本提取到的哨兵原文及其 UTF-8 SHA-256 在本轮三份日志中均为 0 命中。未操作真实用户目录、客户端数据或系统前台进程。
- 未验证：本轮没有单独执行真实 Windows Shell 回收站动作；现有测试结果不能解除上述 ABI 缺陷。并发改向 race 也未由现有测试直接捕获。P2/P3 的 23 个 IPC 命令在本轮仅按冻结源代码/绑定静态核对，没有另跑接口专门测试。
