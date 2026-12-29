# P2-4b 隐藏原生库存 E2E 独立复核

## 结论

**通过（仅限本轮隐藏原生 UI/IPC/SQLite 集成）。** 我独立构建并运行了 `inventory-native.mjs`。两次完整运行通过；第一次运行在等待 WebView2 CDP 地址时超时退出，后两次重跑未复现。该一次启动失败的根因无法从现有证据确定，故作为启动稳定性观察保留，不把它写成已定位的实现缺陷。

本结论不验收其他 P2-4 parser/UI 范围、未登记客户端发现、Harness 项目扫描、Claude/Harness Catalog、真实客户端配置、真实客户端或插件/MCP 执行、Release/Unix，也不代表整个 P2 通过。

## 基线与隔离

- 目标根：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`；分支 `cindy/proud-ritchie`；HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。开始时目标报告不存在。状态中已有未提交/未跟踪工作；复核未修改实现、测试、Lead 文档或既有证据。
- 依据：`AGENTS.md`、`docs/refactor/design.md` 中 F3/F14/F19/F20/F21/F22/F46、§3/§5/§6/§7/§8.2，`docs/refactor/p2-4-research.md`、`docs/refactor/review-p2-prototype-checklist.md`，前序 P2-4b backend/UI 复核，以及 Sol 的交付报告 `xf01ovcopbwgm3vp68a0naul`。
- 唯一复核输出根：`src-tauri/target/p2-4b-20261220-reviewer-inventory-e2e-1/`。独立 Cargo target/home、TEMP/TMP、APPDATA/LOCALAPPDATA、CODEX_HOME、Claude/Harness 配置目录、Vite cache、合成 home/SQLite、WebView2 profile 和日志均在此根下；各 E2E 调用在 `cargo-target/native-inventory-*` 下新建独立样本和 profile。未访问真实客户端配置，未操作桌面前台或发送系统级输入。
- 环境：Windows/MSVC 用户工具链；`rustc 1.100.1`、`cargo 1.100.1`、`node v24.22.3`、`CC=cl.exe`、`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`。

## 独立命令及结果

| 状态 | 命令（工作目录） | 退出码与证据 |
|---|---|---|
| **通过** | `cargo build --locked`（`src-tauri/`） | `0`；`src-tauri/target/p2-4b-20261220-reviewer-inventory-e2e-1/logs/cargo-build.log` |
| **通过** | `node --check tests/e2e/inventory-native.mjs`（`src/`） | `0`；`.../logs/node-check.log` |
| **失败，未复现** | `node tests/e2e/inventory-native.mjs`（`src/`） | `1`；`.../logs/native-e2e.log`。第 104 行等待 WebView2 `/json/list` 中的 `localhost:5173` 页面 20 秒超时。测试没有在该失败路径打印被捕获的应用输出，不能据此定位根因。该次在 `native-inventory-jDWmxJ/` 仅留下前后源清单。 |
| **通过** | `node --require <隔离目录>/instrument-spawn.cjs tests/e2e/inventory-native.mjs`（`src/`；仅给子进程输出增加日志镜像，未改仓库测试） | `0`；`.../logs/native-e2e-diagnostic.log`，样本 `.../cargo-target/native-inventory-5DJmuk/`。全流程及最终安全/源完整性断言通过。 |
| **通过** | `node tests/e2e/inventory-native.mjs`（`src/`，普通命令复跑） | `0`；`.../logs/native-e2e-retry.log`，样本 `.../cargo-target/native-inventory-zlaAoS/`。末行：`Three Plugins, one Catalog, five MCP Bindings, registered project and restart assertions passed`。 |

省略号均指本节给出的唯一复核输出根；原始完整日志保留在该目录。开发证据 `src-tauri/target/p2-4b-20261220-sol-inventory-e2e-1/` 未复用或改写。

## 逐项复核

| 审查项 | 判定 | 证据与范围 |
|---|---|---|
| Vue → Tauri 原生链路 | **通过** | 测试启动构建出的隐藏 `agentdeck-p0.exe`，由调试端口连接其真实 WebView2，再通过可见的 Plugins/MCP 页面、Refresh、项目表单及 scope 控件操作。快照通过页面上下文调用生成的 `commands.listInventory`、`getInventoryEntry`、`listProjects` wrappers；不是 mock IPC。SQLite 在应用关闭后以只读 `node:sqlite` 打开。构建产物、UI 行为、Tauri IPC 和数据库读回同一合成 fixture 串联。 |
| client、资源类型、实例及 Binding | **通过** | 三客户端自动发现的 Agent 客户端为 `ClaudeCode`、`Codex`、`DeepSeekHarness`。UI/IPC 有 3 个 Plugin、1 个 Codex Catalog、3 个用户 MCP；项目登记后 MCP 共 5 个 Binding。IPC 和 SQLite 断言 Binding ID、Resource ID、Agent/instance ID、entry data 互相对应；Catalog 与 Plugin Resource ID 分开。详情显示来源、配置路径、transport、Unknown 状态和未知 owner；不把 demo/演示条目冒充真实库存。 |
| 项目登记与过滤边界 | **通过** | UI 显式提交 `registered-fixture` 后，`listProjects` 返回一条 `Registered` 记录。切换其 scope 并刷新，UI 仅出现 `codex-project` 与 `claude-project` 两条；Harness project、未登记 `unregistered-fixture` 中的 Codex/Claude sentinel 均不进入结果。关闭后 DB 保留唯一登记 root，重开后同 scope 仍可见同两条。只覆盖一个显式登记 root。 |
| 快照、SQLite 与重启 | **通过** | 页面/IPC 快照在注册前、注册后和重开后写入 `ipc-before-registration.json`、`ipc-after-registration.json`、`ipc-reopened.json`；关闭前后 DB 快照为 `sqlite-first-close.json`、`sqlite-reopened.json`。测试断言重开 IPC 与提交后快照一致、DB 相同，9 个 `local_entries` 的 Binding/Resource/Agent 关联完整；客户端和项目记录与 fixture 一致。独立读取证据汇总也确认两组前后快照相等。 |
| 源文件只读与完整性 | **通过** | 三个运行的 `source-before.json` 与 `source-after.json` 都各记录 16 个合成源文件的 SHA-256、size、mtimeNs，逐项相等；测试 `finally` 也执行相同断言。源清单位于上述各 `native-inventory-*` 目录。失败的启动尝试也执行并通过源清单一致性断言。 |
| 敏感 sentinel | **通过** | 每个 fixture 用随机 `NON_EXECUTABLE_FIXTURE_*` sentinel；测试在 IPC 证据写入、UI 详情、page error、子进程日志及 SQLite 原始文件上执行泄漏断言。独立抽取各次 sentinel 后扫描 IPC JSON、快照 SQLite 文件和 reviewer 日志，未发现命中。值仅存于合成配置文件。 |
| 外部访问与不执行资源 | **通过，按测试可观测范围** | page request listener 对 `http/https` 请求收集非 `localhost`、`127.0.0.1`、`ipc.localhost` 主机，完整成功运行断言集合为空。fixture 里的远端地址为 `example.invalid`；命令值是不可执行 sentinel，E2E 不启动客户端、插件或 MCP server。未进行 OS 级全进程网络抓包，故只报告 WebView 请求观测及代码路径未执行外部资源，不声称系统层面的绝对网络审计。 |
| 失败路径可诊断性 | **观察项** | 第一次干净运行的 20 秒 CDP 等待失败后，测试日志只显示 Playwright 超时，不包含 `childOutput`；本轮用隔离 preload 镜像子进程输出后完整运行通过，随后普通命令也通过。失败根因未证实，重跑成功不能反推第一次一定是环境因素。当前记录为一次未复现的启动失败，不作为本轮库存行为退回项；若之后复现，应先改善失败诊断并查明启动原因。 |

### 未验证或未覆盖

- 只验证此 Windows 隐藏 WebView2/native debug 场景；没有验证真实 Codex/Claude/DeepSeek 安装、Release、Unix 或已登记多个项目。
- 不验证共享物理文件跨 client/多个 instance 的多 Binding 去重；此 E2E 的跨客户端 fixture 是各自文件。该身份专项由先前 backend/parser 独立复核覆盖，不能由本 E2E 结果替代。
- 未覆盖 Harness 项目来源、Claude/Harness Catalog locator、Catalog 远端浏览、包内组件及 Plugin owner 关联；当前合成测试明确检查组件列表为空、owner unknown。
- 没有重跑 Rust 全量测试、Clippy、Vitest 或前端 build；对本轮已通过的原生库存 E2E 没有必要重复相关已完成范围。
- 没有测试产品范围外的完整 Vue 视觉/无障碍矩阵、真实 HTTP 客户端/插件/MCP 行为。

## 结论边界

隐藏原生端到端样板的主要断言全部独立复现通过，登记项目约束、源文件不变、IPC/SQLite 稳定性与敏感值隔离均有本轮隔离证据。记录一次启动 CDP 等待超时及其未定位限制后，本轮限定范围可通过；不得将此结论外推为完整 P2-4b 或整个 P2 验收。
