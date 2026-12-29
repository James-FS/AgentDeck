# P2-6 F18 Skills compare UI 独立增量复审

## 结论

**通过，范围限用户 Skills snapshot 的 compare UI。** 同名 Group 的真实 Resource IDs 跨分页收集后以实际 path 供选择，比较命令收到当前选择的 left/right IDs。版本/差异显示与所选副本对应；打开左右详情会按对应 ID 读取并退出 compare。CompareError、源版本变化或选择/筛选变化都会清除旧差异。同内容副本按钮仍在，且能得到空差异。本轮没有发现客户端源写入或正文持久化问题。

这不覆盖 Project Skills inventory 视图、Plugin/Catalog/MCP compare，也不将此前 Skills compare 核心结论扩展到其他资源类型。

## 基线与冻结状态

- worktree：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始时 `.gitignore` 修改和既有未跟踪成果均保留；`src-tauri/target` 开始、结束时均不存在。
- Sol `work/p2-6-f18-sol-20261222-1/frozen.csv` 的五项 SHA-256 在审查前后均匹配。证据：`work/review-p2-6-f18-ui-luna-20261222-1/frozen-hash-check.json`。未修改实现、测试、矩阵或其它既有文件。

## 独立结果

| 项目 | 判定 | 证据 |
|---|---|---|
| Group IDs 与分页 | **通过** | `openComparison` 从当前过滤条件出发按 `next` 遍历所有页，仅收集名称与当前 Skill 相同的 `group.ids`，再按每个 ID 调 `getResource` 取真实摘要/path。左侧优先当前实际 summary ID，右侧选择另一个实际 ID。英文单测包含同名第一组 IDs `skill:one/skill:copy` 与下一页 ID `skill:two`，断言 compare wrapper 收到 `leftId=skill:one`、`rightId=skill:two`；原生 E2E 通过真实路径选择 `compare-first` 与 `compare-right`。 |
| 差异、版本与路径 | **通过** | Compare UI 展示返回的两侧 indexed/current SHA-256 和每个变更的左/右行号；CRLF/LF 使用可见符号。两侧路径和“打开详情”按钮都绑定到各自所选 ID。原生 E2E 检查两个 fixture 路径、左右正文差异和版本字段；打开右侧详情后断言 compare panel 消失，并仍看到右侧真实 path。 |
| 同内容聚合与副本按钮 | **通过** | snapshot 既有同内容聚合仍用 group ID 列表打开副本；compare 下拉列出 3 个真实资源路径。原生 E2E 比较第三份同内容副本时显示空差异。 |
| 错误与旧差异清理 | **通过** | 每次 compare 先 `resetDifference()`；左右 ID 变化、筛选/列表刷新、发现/重建和退出 compare 均重置旧响应或差异。定向单测先取得差异，再模拟 Changed 与 Source/NotFound，断言旧 Differences 不再渲染。原生 E2E 修改 fixture 后观察 Changed 告警，且 Differences 区域为空。 |
| 客户端写入与正文 | **通过，限本轮证据** | compare UI 只调用生成的 `compareResources(leftId,rightId)`；回详情只调用 `getResource(id)`。原生 E2E 比较后以只读方式检查 SQLite 原始文件，LEFT/RIGHT 正文哨兵均不存在；运行前后 26 项 SHA-256/size/mtime 清单相同。compare UI/代码无客户端写入 API 或正文日志调用。E2E 日志中也没有正文哨兵；测试没有对应用子进程 stdout 单独做正文哨兵断言，因此这部分同时依据静态无日志路径判断。 |
| 资源类型范围 | **通过，范围受限** | Compare UI 挂在旧 Skills snapshot 详情；Project/Plugin Skills inventory 分支没有此 compare 面板。Plugin/Catalog/MCP compare 不在本轮接线或验收内。 |

## 独立命令、退出码与证据

新输出位于 `work/review-p2-6-f18-ui-luna-20261222-1/`。Windows MSVC 用户工具链 14.44.35207、Windows SDK 10.0.26100.0、Node `v24.22.3`；Cargo target、`TEMP/TMP`、npm cache、fixture、WebView2 profile 和 SQLite 均隔离在该目录下。

| 命令 | 退出码 | 日志/证据 |
|---|---:|---|
| `cargo build --offline --locked`（`src-tauri/`，隔离 `CARGO_TARGET_DIR`，为原生 E2E 准备二进制） | 0 | `cargo-build.log` |
| `npm.cmd test -- --config <review>/vitest.config.mts --configLoader runner tests/unit/skills.spec.ts tests/unit/translations.spec.ts`（`src/`） | 0 | `vitest-targeted.log`；2 files、9/9 tests passed |
| `npm.cmd exec -- vue-tsc --noEmit`（`src/`） | 0 | `vue-tsc.log` |
| `node --check tests/e2e/inventory-native.mjs`（`src/`） | 0 | `node-check.log` |
| `node tests/e2e/inventory-native.mjs --compare-skills`（`src/`，独立单次运行） | 0 | `native-compare-skills.log`；样本 `cargo-target/native-inventory-vIQKKa/`。UI compare、对应详情、同内容空差异、版本变化错误与 SQLite 哨兵断言通过；前后 26 项源清单相同。 |

原生构建日志有缺少 MSVC PDB 的 LNK4099 诊断，不影响 exit 0。本轮只运行了一次原生 E2E，没有失败后重跑。

Sol 的开发证据中保留了首次原生运行失败：`work/p2-6-f18-sol-20261222-1/native-result.txt` 记录 native exit 1；`native.log` 显示第二次打开 compare 后立即选择副本，selector option 尚未出现。Sol 增加等待后，`native-result-verified.txt` 与 `native-result-final.txt` 均记录后续通过；旧失败日志仍保留。该首次失败是测试同步问题，本次独立单次运行通过。

## 未覆盖和后续边界

- 没有运行全量前端、Rust、Clippy、P2 测试、视觉矩阵或其它原生流程；没有修改/验证 Project Skills compare。
- Plugin/Catalog/MCP 当前不提供这个 Skills-only compare UI。Plugin 需要定义实际 package/component 副本与 Binding 的比较对象；Catalog 需先确定未安装 catalog 条目是否存在可比较的两个真实副本；MCP 要先定义经过脱敏的比较视图，并证明密钥/命令/URL/环境变量不会进入差异、错误、日志或持久化。
- 原生样本为合成 Codex Skills，不代表真实客户端行为，也不覆盖 Release/Unix。原生 E2E 会为制造 stale-version 条件暂时改写 fixture Skill 并在 `finally` 恢复原字节/时间；本次前后清单验证恢复成功。
