# P2-4b backend inventory wiring 独立复审

日期：2026-12-20\
目标工作树：D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie\
分支 / HEAD：`cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`\
开发交付：Astra 报告 `fxcnjp2t075hu8f5er23vgem`

## 结论

**通过（限本轮 backend inventory wiring）。** 独立静态检查与隔离 Rust 复跑未发现本轮范围内的事务、身份、项目登记来源或 Plugin/Catalog 混淆问题。全量测试、格式、all-target Clippy、debug build 通过；新增 reviewer-only probe 实际触发一次晚阶段客户端业务解析失败，确认早先客户端的批次写入已回滚，并验证重复刷新零写。

这不代表 Vue、WebView/IPC E2E 或整个 P2 已通过。

## 复核结果

| 项目 | 判定 | 实现与证据 |
| --- | --- | --- |
| 单一事务内写入跨客户端快照 | **通过** | `resources/mod.rs:332–362, 371–440`：首次 `initialize`、`refresh`、`rebuild` 都在各自 SQLite transaction 中调用 `write_snapshot`。该函数为每个 agent 扫描 Skills、读取 `agents::local_inventory`，再调用 `inventory::replace`。任何后续 adapter 错误在提交前返回，外层 transaction drop 回滚前面的 agent/skill/binding/local-entry 写入。 |
| 完整批次清陈旧项 | **通过** | `write_snapshot` 在所有 agent 完成后按本批次 ID 集合删除陈旧 Binding、无关联 Skill、缺失 Agent 和失效 Agent local entries（`resources/mod.rs:471–484`）。`replace` 只替换一个完整 agent 批次，并拒绝未登记 Project scope（`inventory.rs:321–373`）。 |
| Skill snapshot/Binding 兼容 | **通过** | INVENTORY 查询把既有 Skills snapshot/Binding 投影进库存，并仅在相同资源、agent、User scope 和 target 有 local Skill 时遮蔽对应旧 Binding（`inventory.rs:401–416`）。`owned_skill_shadows_only_matching_snapshot_binding` 验证匹配项遮蔽、owner/components 关联、重复 replace 零写、刷新移除手工关联后旧 Binding 恢复（`src-tauri/src/resources/inventory/tests.rs:329–410`）。 |
| 项目范围只来自登记根 | **通过** | `write_snapshot` 在事务中读取 `inventory::projects(tx)` 并传给适配器；Codex/Claude 项目读取只遍历此列表，`replace` 还检查 ProjectProof 仍对应 `registered_projects` 中的规范 root。`inventory_refresh_is_atomic_across_clients` 验证登记前后 Project MCP 项目数变化，并且只对登记后的 `.codex/config.toml`/`.mcp.json` 形成条目。Harness project discovery 未实现，未被暗示为已支持。 |
| 插件、Catalog 与 MCP 来源 | **通过** | Codex marketplace 通过 `Definition::Catalog` 和 Marketplace proof 入库，安装缓存通过 Plugin manifest 入库，查询不会把 Catalog 作为 Plugin 混入。Claude 仅由 user install record 加缓存 manifest 形成 Plugin；Claude/Harness catalog parser 没有 `local_inventory` production 调用点，因此无显式 production locator 时不会自动接入。Codex/Claude/Harness MCP 使用各自本地配置扫描，并未展开命令、URL、env 或启动服务。 |
| owner/components 不猜测 | **通过** | owner 仅来自本批次中明确 `owned_by` 的 plugin Binding；`replace` 校验 owner 在同一 agent/scope 批次内存在且是 Plugin。普通已安装 Plugin/MCP 不自动推断 owner。批次集成断言所有未声明关系的 detail.owner 为 null；明确合成 owner 的独立测试只显示该明确关联。 |
| 事务失败回滚、零写与源文件只读 | **通过** | 原有 `inventory_refresh_is_atomic_across_clients` 覆盖 Codex→Claude→Harness 的 16 个合成文件清单、跨 client 类型/登记范围、重复刷新 `total_changes()` 不变、损坏 Harness patch 解析失败回滚、SQLite DELETE trigger 失败回滚，以及源文件内容摘要/长度/mtime 前后相同（`resources/tests.rs:845–1000`）。修复文件后能看到更新 Skill。 |
| DefaultHome 外部清单路径推断 | **通过但有限定** | Codex 外部 marketplace 和 Claude 用户 MCP 文件只在 `DefaultHome` 且规范 root 末段分别为 `.codex`/`.claude` 时定位（`agents/mod.rs:139–174`）。这是当前实现边界；根目录被 home 链接/junction 重定向后末段变化的情况本轮未专项验证，不能声称覆盖。 |

## Reviewer-only probe

在隔离 checkout 的 `src-tauri/src/resources/tests.rs` 新增一次性测试 `reviewer_repeat_refresh_is_zero_write_and_late_business_error_rolls_back_batch`，未改目标工作树实现或既有测试文件。Probe 用三份隔离 client roots：

1. 初始化后重复 `refresh`，检查 SQLite `total_changes()` 不变且 Inventory 查询结果相同。
2. 修改 Codex Skill 摘要，再让 Harness MCP YAML 在最后一个 client 阶段返回 `InvalidConfig`；复查整个 Inventory 仍等于此前快照，确认已扫描 Codex 的中间 DB 写入没有提交。
3. 确认扫描没有改写 probe 正在读取的 Skill 与损坏 YAML 输入。

命令 `cargo test --locked reviewer_repeat_refresh_is_zero_write_and_late_business_error_rolls_back_batch -- --nocapture` exit 0，1/1。日志：`logs/reviewer-probe.log`。

## 独立复跑

隔离 checkout、Cargo registry 副本、`CARGO_TARGET_DIR`、`TEMP/TMP`、Codex/Claude/Harness home 与日志均位于：

`work/review-p2-4b-backend-wiring-20261220-reviewer-16/`

环境使用 Rust/Cargo 1.100.1、MSVC 14.44.35207、Windows SDK 10.0.26100.0、`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`。没有读取真实客户端配置或启动客户端、插件、MCP server。链接器输出有静态 CRT PDB 缺失 LNK4099 提示，不影响退出码。

| 命令（工作目录为隔离副本 `checkout/src-tauri`） | 结果 | 日志 |
| --- | --- | --- |
| `cargo fmt` | exit 0 | `logs/cargo-fmt.log` |
| `cargo fmt --check` | exit 0 | `logs/cargo-fmt-check.log` |
| `cargo test --locked reviewer_repeat_refresh_is_zero_write_and_late_business_error_rolls_back_batch -- --nocapture` | exit 0，1/1 | `logs/reviewer-probe.log` |
| `cargo test --locked -- --nocapture` | exit 0，44/44（Astra 原有 43 项 + reviewer-only probe） | `logs/cargo-test-all.log` |
| `cargo clippy --locked --all-targets -- -D warnings` | exit 0 | `logs/cargo-clippy-all-targets.log` |
| `cargo build --locked` | exit 0 | `logs/cargo-build-debug.log` |

Astra 的 `src-tauri/target/p24b-wire-astra1/` 仅作报告对照，没有复用其输出。所有 reviewer 编译、测试、临时文件与日志都在上述新目录。

## 未覆盖 / 范围限制

- DefaultHome 的 home/junction 路径末段变化未独立探测；路径定位目前依赖 `.codex`/`.claude` 后缀。
- ClientRecord issuer、Harness Project、插件包内自动 component/owner 发现未实现或未覆盖。Claude/Harness Catalog 没有显式 production locator，当前保持未接入。
- 未跑桌面 WebView、原生 IPC E2E、真实客户端、真实用户配置、MCP/插件执行、Release 或 Unix；本复审不能替代 Sol 的 UI 审查，也不外推为完整 P2 验收。
- Reviewer probe 仅增补隔离测试代码，不写入目标业务实现。旧 review 报告、P1/P2 证据和既有工作树成果均保留。
