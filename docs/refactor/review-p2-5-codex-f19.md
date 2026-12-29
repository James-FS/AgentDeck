# P2-5 Codex 项目 Skills 核心样板独立复审

## 结论

**通过，限 Codex F19 项目 Skills 核心样板。** 实现只从 inventory 已登记的 Project roots 读取 `<root>/.agents/skills/<直接子目录>/SKILL.md`，没有根据 Agent CWD 向上找仓库，也没有递归项目子目录。Project scope、Resource identity 与 Binding 分开表达；针对范围、同文件/副本身份、刷新、重开、失败回滚和路径重定向的定向测试独立复跑通过。可解锁 Sol 扩展其它客户端中已有权威依据的项目 Skills 路径；这不表示 Claude/Harness 或整个 P2 已通过。

## 基线与冻结状态

- worktree：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始时 `.gitignore` 已修改且已有大量未跟踪 P1/P2 成果；均保留。`src-tauri/target` 开始和结束时均不存在。
- Astra 报告 `tl5ux2fu0smfx38pldsh8mja` 列出四个实现/测试文件。`work/p2-5-codex-astra1/frozen.csv` 记录的四项 SHA-256 与当前实际值全部匹配；结果保存于 `work/review-p2-5-codex-f19-luna-20261222-1/frozen-hash-check.json`。本次未修改被审文件。

## 独立检查结果

| 检查项 | 判定 | 证据 |
|---|---|---|
| 项目发现来源与扫描域 | **通过** | `resources::write_snapshot` 在事务中调用 `inventory::projects(tx)`，再将该登记项目列表传给 `agents::local_inventory`。Codex `project_skills`（`src-tauri/src/agents/codex/mod.rs:71–108`）只迭代该列表，构造每个 root 的 `.agents/skills`，只取直接子目录的 `SKILL.md`。代码不检查 CWD、不向父目录遍历，也不递归 nested project。项目目录中其它受支持性未声明的根不会被当作已登记项目来源。 |
| 根外/链接路径边界 | **通过** | 项目 root 由登记入口 canonicalize 后保存（`resources/inventory.rs:156–172`）。项目 Skills 扫描要求 `.agents/skills` canonical path 与登记 root 下的字面路径一致；每个 `SKILL.md` 也执行相同检查。`children` 还要求扫描路径留在 root 内。Windows redirected-root 专项测试验证经 junction 重定向的 `.agents` 使 refresh 失败，旧快照为空而不写入外部目标。 |
| 未登记、上级、兄弟、嵌套及隐藏项 | **通过** | `codex_project_skills_only_registered_roots_share_identity_and_refresh_atomically` 先确认未登记时只出现既有 User Skill；之后在 fixture 中加入上级、兄弟、nested、`.codex/skills` 和隐藏目录 sentinel，登记 repo 后仅出现 repo `.agents/skills` 的两个直接 Skill。 |
| Scope 与身份 | **通过** | 项目条目通过 `Entry::project_skill` 设置 `Scope::Project`、`Origin::Project`、`Proof::SkillDirectory`、`Storage::Native`、状态 Unknown。Skill Resource ID 取物理文件 ID；Binding ID 另含 instance、scope、resource 和 target。测试用 User Skill 的硬链接作为 Project Skill，断言 Resource ID 相同但 Binding 不同；同内容独立副本 Resource ID 不同。User 查询仍返回原 User Binding，Project 查询只返回登记项目的两条绑定。 |
| 刷新、重开、快照原子性 | **通过** | 定向测试重复刷新后 `total_changes()` 不变；关闭并重开 SQLite 后 Project Binding 与 preference 保留。测试再加入、修改和移除样本，触发失败扫描时确认 Project/User 旧快照及旧版本仍在；修复失败 fixture 后刷新才提交新内容、Invalid 状态和移除结果。单独的 migration/reopen 用例检查 v3 升级保留既有项目登记行为且仍要求显式操作。 |
| 样本只读与身份不串 scope | **通过，限测试证据** | 所有 fixture 位于测试 `tempdir`，无真实配置路径。无变化扫描前后原 Skill 内容一致；后续源文件变化是测试显式写入，用于验证下一次刷新。硬链接、独立副本与 User/Project Binding 断言覆盖身份边界。未宣称本轮有独立真实客户端文件访问或完整源清单审计。 |

## 独立命令、退出码与证据

输出全部位于 `work/review-p2-5-codex-f19-luna-20261222-1/`。使用 Windows MSVC 用户工具链 14.44.35207、Windows SDK 10.0.26100.0、`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`；Cargo target 与 `TEMP/TMP` 均为该 reviewer 目录下的独立路径。没有使用默认或既有 `src-tauri/target`。

| 命令（在 `src-tauri/`） | 退出码 | reviewer 日志 |
|---|---:|---|
| `cargo test --locked --offline codex_project_skills -- --nocapture` | 0 | `codex-project-skills.log`；2 passed，包括 Windows redirected-root junction 用例。 |
| `cargo test --locked --offline registration_survives_v3_upgrade_reopen_and_requires_explicit_action -- --nocapture` | 0 | `project-registration-upgrade.log`；1 passed。 |
| `rustfmt --edition 2024 --config skip_children=true --check src/agents/mod.rs src/agents/codex/mod.rs src/resources/inventory.rs src/resources/inventory/tests.rs` | 0 | `rustfmt.log`。 |

MSVC/rust-lld 输出包含缺少工具链 PDB 的 LNK4099 诊断，但两个测试命令均成功链接并退出 0。环境记录为 `environment.json`。

## 未覆盖范围

- 未运行全量 Rust suite、Clippy、build、UI/native E2E 或视觉矩阵；这次仅复跑本 slice 两个过滤测试和相关文件格式检查。
- 结论只覆盖 Codex 登记项目 `.agents/skills` 路径；不覆盖 Claude/Harness 项目根发现、Codex client-record 项目证明、用户/系统其它 Skills roots、项目用量、真实客户端版本或 Unix 行为。
- 不把非 F19 项目目录、上级/嵌套仓库发现或项目信任/有效启用状态纳入已支持范围。
