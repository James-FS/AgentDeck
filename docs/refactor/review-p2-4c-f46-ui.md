# P2-4c F46 UI/E2E 独立复审

## 结论

**通过，结论限于 P2-4c F46 的库存 UI 与本轮原生集成。** Plugin 详情的组件列表、Skill/MCP 到 owner 的反向导航均按后端返回的 Binding ID 工作；单测验证了双语标签、按钮语义和导航焦点，单次隐藏 WebView2 原生 E2E 验证了 Vue → Tauri IPC → SQLite、五条组件边、重启读回、合成源文件完整性和敏感哨兵检查。未发现本范围阻断。

本结论不表示其它 P2 阶段、完整视觉矩阵或真实客户端配置均已验证。

## 基线与范围

- 开始核对：仓库根 `D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`；分支 `cindy/proud-ritchie`；HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。
- 开始时已有 `.gitignore` 修改和大量未跟踪 P1/P2 交付文件；审查期间保留。`src-tauri/target` 开始和结束时均不存在。
- Sol 冻结清单 `work/p2-4c-20261222-sol-f46-ui-1/frozen.csv` 的六项 SHA-256 与当前文件逐项相同。审查记录位于 `work/review-p2-4c-20261222-luna-ui-1/frozen-hash-check.json`。
- 检查范围为 `Inventory.vue`、`Skills.vue`、`translations.ts`、`inventory.spec.ts`、`inventory-native.mjs` 和 capability matrix。未编辑这些文件。

## 逐项结果

| 项目 | 判定 | 证据 |
|---|---|---|
| Binding 与双向 owner/component 导航 | **通过** | `Inventory.vue` 的详情只读 `getInventoryEntry(binding_id)` 返回的 `owner` 与 `components`。Plugin 的组件按钮使用组件 `binding_id` 打开详情；Skill/MCP 的 owner 按钮使用 owner `binding_id`。没有按名称推断归属。定向单测覆盖 Plugin → component → 返回所选条目，以及 Skill/MCP → owner；原生 E2E 对 Codex、Claude、Harness 的五条声明边逐条打开组件并回到 Plugin。 |
| 普通 Skill / 无边资源 | **通过** | `Skills.vue` 保留旧 Skills snapshot 页面，并单独提供来自 inventory 的插件 Skills 视图。普通快照仍显示 owner unknown；单测和原生 E2E 检查未声明/独立 Skill、MCP 不伪造 owner。Plugin 和 Catalog 仍分别查询、展示。 |
| 键盘与焦点 | **通过，限已验证行为** | owner/component 控件是原生 `<button>`，可使用标准键盘激活。英文与中文定向单测检查组件/owner 的按钮标签；导航后断言焦点移到详情标题，返回后保持列表项选中。原生 E2E 使用 Playwright 按钮交互；没有单独发送键盘按键的 E2E。 |
| 双语、Unknown、空与错误状态 | **通过** | F46 的 en/zh 两个定向用例验证 Components、owner 和返回文案。`translations.ts` 为 Unknown owner、Unknown 配置状态、无组件和空列表提供中英文内容；现有单测覆盖 loading、错误、空结果。原生 E2E 中无 owner 的 MCP 保持 unknown。 |
| 项目/路径边界 | **通过，说明搜索范围** | Project scope 选择器只使用 `listProjects()` 返回的已登记 Project ID；原生 E2E 登记合成 root 后按 Project scope 过滤，只读回该 root 的两条项目 Binding，重开后仍可选并显示。详情展示 entry target 路径。当前 `keyword` 搜索匹配定义名称/key，不是任意路径文本搜索；设计 §3.1 要求项目筛选和详情展示路径，没有要求任意路径搜索，因此这不是本次 F46 退回项。 |
| 隐藏原生链路与重启 | **通过** | 单次独立运行启动隐藏 `agentdeck-p0.exe` 和隔离 WebView2 profile；页面通过生成 bindings 调用真实命令，应用关闭后独立读 SQLite，再重开验证 UI/IPC 快照等于提交快照、SQLite 等于首次关闭快照。测试摘要：3 Plugin、5 component edge、1 Catalog、8 MCP Binding、已登记 Project。证据在 `work/review-p2-4c-20261222-luna-ui-1/cargo-target/native-inventory-bP8aLN/`。 |
| 源文件完整性与敏感数据 | **通过，按测试可观测范围** | E2E 的 23 项源清单逐项记录 SHA-256、size、mtimeNs；`source-before.json` 与 `source-after.json` 完全相同。IPC 证据写入前、进程日志、页面错误和 SQLite 原始文件均检查合成 secret sentinel；没有命中。WebView request listener 没有观察到非 localhost HTTP(S) 请求。该网络结论限 WebView 请求监听，不是操作系统级抓包。 |
| 冻结差异 | **通过** | Sol `frozen.csv` 中六个文件的期望与独立计算 SHA-256 全部匹配，见 reviewer `frozen-hash-check.json`。 |

## 独立命令与结果

所有输出在 `work/review-p2-4c-20261222-luna-ui-1/`；没有使用或创建 `src-tauri/target`。环境为 Windows 隔离合成 home、独立 WebView2 profile/SQLite；Node `v24.22.3`、npm `12.2.3`。原生构建使用 MSVC 用户工具链和 `rust-lld`，`CARGO_TARGET_DIR`、`TEMP/TMP`、`CODEX_HOME`、客户端 fixture 与 WebView profile 均指向 reviewer 输出目录。

| 命令 | 退出码 | 日志/证据 |
|---|---:|---|
| `npm.cmd test -- --config <review>/vitest.config.mts --configLoader runner tests/unit/inventory.spec.ts -t F46`（`src/`） | 0 | `logs/vitest-f46-targeted-rerun.log`；1 file passed，2 tests passed，6 skipped。 |
| `cargo build --offline --locked`（`src-tauri/`，隔离 `CARGO_TARGET_DIR`） | 0 | `logs/cargo-build.log`；产生物仅在 reviewer `cargo-target/`。存在非致命 MSVC/rust-lld 缺 PDB 的 LNK4099 诊断，build 完成。 |
| `node --check tests/e2e/inventory-native.mjs`（`src/`） | 0 | `logs/node-check.log`。 |
| `node tests/e2e/inventory-native.mjs`（`src/`，单次原生 E2E） | 0 | `logs/inventory-native-e2e.log`；完整 UI/IPC/SQLite 与重启断言通过，fixture 见 `cargo-target/native-inventory-bP8aLN/`。 |

首次 Vitest 命令尝试用 `-t 'F46|ownership'`，`npm.cmd`/Windows 命令解释器把 `|` 当管道，退出 255，日志为 `logs/vitest-f46-targeted.log`；改为不含管道字符的 `-t F46` 后按上表通过。该失败是 reviewer 命令引用问题，不是测试失败。

## 未运行与限制

- 按 Lead 收窄要求，没有重跑全量 Rust tests、Clippy、无关 P2-4b 测试或完整视觉矩阵。
- 未单独复跑 typecheck/Vite build；生成类型未变，定向 Vitest 已编译并执行这两个 F46 用例，原生 E2E 也运行了当前 Vue 页面。
- 未用物理键盘驱动 WebView；键盘可用性依据原生 button 语义，焦点依据定向单测断言。
- 未验证真实客户端、非 Windows、Release、OS 级网络流量或其它 P2 工作范围。
