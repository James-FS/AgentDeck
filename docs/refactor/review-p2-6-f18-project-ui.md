# P2-6 Project Skills inventory compare UI 独立复核

## 结论

**通过，范围限选定登记项目内的 Skills inventory compare UI。** 该视图按选中的 Project ID 查同名 Project Skill，比较调用使用两个实际 Resource ID，详情导航使用各自 Binding ID。相同物理资源的多个 Binding 会提示并阻止比较。实现、定向单测及一次隐藏原生 E2E 结果一致；未发现本 slice 阻断。

此结论不覆盖 Plugin 提供的 Skills、Plugin/Catalog/MCP 比较，也不代表整个 F18 或 P2 已通过。

## 基线与冻结哈希

- 工作树：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始状态含已有 `.gitignore` 修改及多个既存未跟踪成果；均保留。实现审查期间冻结。
- Sol `work/p2-6-f18-project-sol-20261222-1/frozen.csv` 的六项哈希逐项与当前文件匹配；测试后再次匹配。详见 `work/review-p2-6-f18-project-ui-luna-20261222-1/frozen-hash-check.json`。六项为 `Inventory.vue`、`Skills.vue`、`SkillComparison.vue`、`inventory.spec.ts`、`inventory-native.mjs` 和能力矩阵。
- 复核期间 `src-tauri/target` 始终不存在，所有新 target、缓存、日志、fixture、SQLite 和 WebView2 profile 均在本轮 review 目录。

## 审查结果

| 检查项 | 判定 | 证据 |
| --- | --- | --- |
| Project 选择及完全同名候选 | 通过 | `Skills.vue` 在 Project 入口挂载 `Inventory`；`Inventory.vue:55-56,66-87` 仅在已登记 project 被选中时允许比较，并分页查询 `kind=Skill`、`origin=Project`、`scope={Project: projectId}`，再以 Skill `name` 做完全相等筛选。定向单测验证 Project scope 和第二页候选。 |
| Resource ID 与 Binding ID 分工 | 通过 | `Inventory.vue:47-53` 以 `binding_id` 作为候选 key、以 `resource_id` 作为比较对象、以 `target` 作为路径。`SkillComparison.vue:41-52,97-102` 将选择的两项 Resource ID 传给 `compareResources`，左右详情事件返回对应候选 key。Unit 和原生 E2E 都验证右侧实际 Binding 详情。 |
| 同一物理 Resource 的多个 Binding | 通过 | `SkillComparison.vue:20,44,92-93` 按 Resource ID 判同一资源，显示状态并禁用 Compare。定向单测把 alias Binding 选为右侧，确认没有发出比较 IPC。 |
| 路径、版本及 diff 行跨度 | 通过（实现与集成行为核对） | 左右路径来自对应候选 `target`；版本来自 compare API 左右结果；`SkillComparison.vue:113-129` 使用返回的 `left_line`/`right_line` 渲染删除/新增跨度和正文。原生 E2E 选取 Claude 与 Harness 的两个不同路径，显示各自路径、索引/当前版本及不同正文；目标 Binding 详情也匹配。E2E/Project 单测没有单独断言具体行号文本，数值映射由组件代码直接核对。 |
| Changed、缺失及其它错误与旧 diff 清理 | 通过 | 每次比较先 `reset()`，因此后续错误不会保留旧差异；`errorText` 映射 Changed、Replaced、InvalidText、UnsupportedKind、Source、Index 等错误。Project 单测和原生 E2E 验证 Changed 后旧 diff 消失；本轮同跑的 `skills.spec.ts` 定向用例验证 Source/NotFound 错误也会清差异。 |
| 筛选/选项变化清理旧 diff | 通过 | `Inventory.vue:125-140` 的 `load()` 先关闭比较；scope、关键词、来源、view 变化均进入 `firstPage/load`。比较左右选项变化由 `SkillComparison.vue:33` 同步调用 `reset()`。代码路径已核对；Project 单测未单独在成功 diff 后更改 project scope。 |
| 能力矩阵边界 | 通过 | `docs/refactor/p2-client-capability-matrix.md:65-67` 说明 Project Skills 只在选定登记项目内比较、同文件多 Binding 不可互比，并明确未接入 Plugin 提供的 Skills 以及 Plugin/Catalog/MCP compare；未把本轮范围外推。 |

## 独立验证

环境为 Windows，Node `v24.22.3`、npm `12.2.3`、Cargo `1.100.1`、Rust `1.100.1`、MSVC `19.44.35230`。使用 `docs/refactor/toolchain.md §6` 的 MSVC 用户工具链；`CARGO_TARGET_DIR=work/review-p2-6-f18-project-ui-luna-20261222-1/cargo-target`，`TEMP/TMP` 指向 review 下 `temp`，npm cache 和 Vitest cache 均隔离。

| 命令 | 结果 | 日志/证据 |
| --- | --- | --- |
| `cargo build --offline --locked`（`src-tauri`） | 通过，exit 0 | `work/review-p2-6-f18-project-ui-luna-20261222-1/cargo-build.log`；唯一构建产物在隔离 `cargo-target`。 |
| `npm.cmd test -- --config <review>/vitest.config.mts --configLoader runner tests/unit/inventory.spec.ts tests/unit/skills.spec.ts`（`src`） | 通过，exit 0，2 files / 13 tests | `work/review-p2-6-f18-project-ui-luna-20261222-1/vitest.log`。 |
| `npm.cmd exec -- vue-tsc --noEmit`（`src`） | 通过，exit 0 | `work/review-p2-6-f18-project-ui-luna-20261222-1/vue-tsc.log`。 |
| `node --check tests/e2e/inventory-native.mjs`（`src`） | 通过，exit 0 | `work/review-p2-6-f18-project-ui-luna-20261222-1/node-check.log`。 |
| `node tests/e2e/inventory-native.mjs --compare-project-skills`（`src`，唯一一次原生 E2E） | 通过，exit 0 | `work/review-p2-6-f18-project-ui-luna-20261222-1/native-e2e.log`；测试样本及 WebView2 profile 在 `cargo-target/native-inventory-C7Jzxb/`。 |

原生测试实际启动隔离的 Tauri/WebView2，并从 Skills UI 登记合成项目、刷新后比较同名 Claude/Harness Project Skills，核对左右文件路径、不同正文、版本标签、打开右侧 Binding、相同内容副本空 diff，以及外部变化后错误出现且旧 diff 消失。合成源清单为 26 项，前后 SHA-256、size、mtime 清单完全一致；SQLite 中不含左右正文哨兵。E2E 内含断言，敏感 sentinel 未进入应用 stdout/stderr 或 JavaScript page error，且未发生外部 HTTP 请求；运行通过。

命令及退出码汇总：`work/review-p2-6-f18-project-ui-luna-20261222-1/commands.txt`。`src-tauri/target` 未创建或使用。

## 未覆盖范围

没有运行全量 Rust、Clippy、完整前端套件、全套 P2 或视觉矩阵；没有访问真实客户端配置或启动客户端。原生样本是 Windows 合成 fixture，不覆盖 Release/Unix。Plugin 来源 Skills 与 Plugin、Catalog、MCP 的 compare 仍需各自明确样本和独立验收。
