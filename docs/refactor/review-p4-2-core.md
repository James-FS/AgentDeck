# P4-2 core independent security review

**结论：通过。** 本轮冻结实现、独立静态检查和指定 Rust 验证均未发现阻断问题。

## 冻结与边界

- `work/p4-2-astra-20261224-1/frozen.csv`：验证前后 8/8 SHA-256 全匹配。
- `src/generated/bindings.ts` SHA-256：`E58B685C26E0A276452EB7EBF802ACE4FB7F48CDACCF859724C96BB74CA9CCD5`，与任务指定值一致。
- 分支/HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`；`src-tauri/target` 不存在。未修改冻结文件/绑定、未运行绑定导出；未运行前端命令。

## 重点审查结果

- **批量逐项结果**：`library/batch.rs` 对每个输入分别执行操作并返回 `target_id/status/detail`；冲突/已存在/已链接标为 `Skipped`，其他错误标为 `Failed`，成功项保留成功结果。没有跨文件“全成功”汇总或伪回滚路径。每项 mutate 独立提交，失败不会抹掉先前成功项。
- **GitHub 导入/更新**：输入要求 GitHub HTTPS 前缀、owner/repo、40 位 commit；子路径逐段校验并禁止 `..`/非法组件，解析后检查目标位于 snapshot 根下。树遍历拒绝 symlink/reparse 非文件类型；实现只消费显式本地 snapshot，缺失时返回 `UnsupportedNetworkTransport`，不发网络请求、不执行导入脚本。更新预览比较逐文件添加/删除/修改并列出关联 distribution IDs；应用前重新比对 preview，先备份原树再 stage/校验/替换，失败恢复旧源或返回 `RecoveryRequired`。
- **MCP 模板**：模板 schema 不含凭据值字段；允许的 command/args/cwd 受静态模板约束，URL 禁止认证信息/query/fragment，变量仅保留变量名引用。跨端预览报告 `unsupported_fields`，有损字段在 distribute 中以 `LossyConversionBlocked` 阻断。写入以版本和目标 token 校验预览新鲜度，走受控 MCP 写入；没有执行命令或网络调用。模板变化不会主动更新既有目标。
- **插件能力**：能力统计分别依据 Catalog Marketplace proof 与已安装 Plugin evidence；install/update/uninstall 均返回 `UnsupportedOperation` 能力状态，代码没有外部 CLI 调用。
- **兼容性**：新增命令/类型加入绑定；现有 P2/P3/P4-1 命令在冻结绑定中仍存在，静态核对未见签名移除或改写。本轮没有单独跑 IPC 专项兼容测试。

## 独立验证

使用 MSVC 隔离环境，Cargo target 复用 `work/p3-1-astra-repair-1/target`，所有退出码为 0：

- `cargo fmt --check` — `work/review-p4-2-luna-20261224-1/cargo-fmt.log`
- `cargo test --offline --locked` — 90 passed / 0 failed — `.../cargo-test.log`
- `cargo clippy --offline --locked --all-targets -- -D warnings` — `.../cargo-clippy.log`

从合成测试中提取的 6 组哨兵原文及各自 UTF-8 SHA-256，在本轮日志中均为 0 命中。

## 限制

未执行真实 GitHub 网络传输（实现当前明确离线），未运行外部插件 CLI，也未操作真实客户端配置或用户数据；验证基于静态审查与冻结测试。
