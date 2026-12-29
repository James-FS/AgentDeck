# P2-3d 多客户端手工登记界面独立审查

日期：2026-12-20\
结论：**通过（限本轮 Vue/i18n/unit 与原生 UI 登记集成）**

本轮没有发现阻断问题。登记表单将明确选择的 Client 与根目录传给 `registerAgent(client, root)`；成功清空路径，失败保留选择和路径并显示本地化错误；实例过滤继续使用稳定 Agent ID。更新后的原生 E2E 实际操作 Vue 表单，经过 Tauri IPC 和 SQLite 验证同根登记及重启快照。

此结论仅覆盖本轮 UI 改动与它使用的后端契约，不代表 P2-4 或整个 P2 通过。

## 基线与审查范围

- 仓库根：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始时目标报告与输出目录均不存在。保留了开始前的 `.gitignore` 修改及既有未跟踪文件。本轮未修改实现、测试、能力矩阵、Lead 文档或旧报告；唯一仓库新增文件为本报告。
- 审查 Astra/Sol 交付报告 `r6gkx3ctk1w6jl2uxp1o8v0s` 及 `src/features/resources/Skills.vue`、`src/app/translations.ts`、`src/tests/unit/skills.spec.ts`、`src/tests/e2e/codex-native.mjs`。P2-3c 后端沿用已通过的独立结论；仅核实本 UI 调用路径与其契约相符。

## 检查结论

| 项目 | 判定 | 证据 |
|---|---|---|
| 三种 Client 可显式选择，默认 Codex | **通过** | `Skills.vue:34-36,106-113` 通过生成绑定的 `Client` 类型限定 `Codex`、`ClaudeCode`、`DeepSeekHarness`，初始值为 `Codex`；下拉项显示由翻译表提供的名称。 |
| Client 与 root 身份传递 | **通过** | `Skills.vue:80-87` 登记分支实际调用 `commands.registerAgent(client.value, root.value)`，错误结果在成功处理前返回。单测 `skills.spec.ts:101-107,116-124` 验证三种 wire Client 值及同根参数；原生 E2E `codex-native.mjs:345-369` 经 UI 表单逐个选择三客户端并登记同一隔离根，后端返回的 Manual Agent 类型正确、根一致且 ID 各异。 |
| 成功与失败的表单状态 | **通过** | `Skills.vue:82-85` 仅在登记成功后清空路径；失败结果先保存为页面错误并返回，因此不重置路径或 Client。双语单测 `skills.spec.ts:65-125` 覆盖成功后路径清空、失败后仍保留 DeepSeek Harness 选择和输入路径，并分别断言中文“配置根目录无效”和英文“Invalid config root”。原生 Codex UI 失败用例 `codex-native.mjs:127-136` 验证表单实际显示错误。 |
| 实例筛选使用稳定 ID | **通过** | `Skills.vue:29,85,114-117` 将 `filter.instance` 绑定到 `Agent.id`；筛选值不使用显示名或根路径。单测 `skills.spec.ts:109-114` 断言 `list_resources` 收到每个登记实例的 ID；原生 E2E `codex-native.mjs:371-384` 对三个 Manual Agent 的 ID 分别筛选，列表仅显示共享资源且详情保留对应 Unknown 状态。 |
| Unknown 与配置启停状态区分 | **通过** | `Skills.vue:15,23,160-162` 为 `Unknown` 使用独立的“配置状态未知 / Configuration unknown”标签。单测验证 Claude/Harness 的 UI 详情状态；原生 E2E `codex-native.mjs:377-384` 同时核对 SQLite Binding 状态为 `Unknown` 并看到英文 Unknown 文案，Codex 状态为 `Unconfigured`，没有误显示 Enabled/Disabled。 |
| 标签、错误与空状态可访问 | **通过** | Client 下拉框及实例下拉框有本地化 `aria-label`，根目录输入有本地化 `aria-label` 和 placeholder（`Skills.vue:107-118`）。错误使用 `role="alert"`（第 128 行），空列表显示本地化 empty 文案（第 129 行）。E2E 通过可访问角色和名称定位表单控件；单测同时检查两个语言版本。 |
| 列表、详情及 Codex 回归 | **通过** | 搜索无匹配时的空状态、偏好操作和既有 Codex 注册错误仍由单测/E2E 覆盖。E2E 在 Codex 流程保留 Disabled 配置展示、硬链接副本、错误提示及偏好重启持久化；三客户端流程在独立 DB 中执行，没有改变原 Codex 回归计数。 |
| 原生 E2E 是否真实经过 UI、IPC 和 SQLite | **通过** | `codex-native.mjs:341-360` 在隐藏原生 WebView 页面中用可访问角色定位 `<select>` 和输入框，再点击 Register；此处不是调用 mock。`371-409` 从真实命令读取详情、按 Agent ID 筛选；关闭应用后只读查询 SQLite 的 Agent/Binding，随后重启进程并比对完整快照。样本扫描前后清单比较在第 410 行执行。 |

## 独立复测

复测输出、临时目录、缓存、Cargo target、build、profile 与日志位于新隔离目录：
`work/review-p2-client-registration-ui-20261220-reviewer-9/`。

| 工作目录 | 命令 | 退出码 | 证据 |
|---|---|---:|---|
| `src-tauri/` | `cargo build --locked` | 0 | `logs/cargo-build-confirmed.log` |
| `src/` | `npm.cmd test -- --config D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-client-registration-ui-20261220-reviewer-9\confirmed\vitest.config.mts --configLoader bundle --fsModuleCachePath D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-client-registration-ui-20261220-reviewer-9\confirmed\vitest-fs-cache` | 0 | 5 个测试文件、29 项测试通过；`logs/vitest-isolated-final.log` |
| `src/` | `npm.cmd run build -- --config D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-client-registration-ui-20261220-reviewer-9\confirmed\vite.config.mts --configLoader bundle --outDir D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-client-registration-ui-20261220-reviewer-9\confirmed\ui-build` | 0 | 命令内先执行 `vue-tsc --noEmit`，再构建 Vite；2210 modules transformed；`logs/frontend-build-isolated-final.log` |
| `src/` | `node --check tests/e2e/codex-native.mjs` | 0 | `logs/node-check-final.log` |
| `src/` | `node tests/e2e/codex-native.mjs` | 0 | `logs/native-e2e-confirmed.log` |

Rust 使用本机用户目录 MSVC 工具链与 `rust-lld`，Cargo target、`CARGO_HOME`、TEMP/TMP 均隔离在 reviewer-9 目录。Node 为 v24.22.3，npm 为 12.2.3。Vitest/Vite 使用隔离配置，将 Vite cache、Vitest fs module cache、临时目录及最终 build 输出定向到 `confirmed/`。环境与命令记录见 `logs/environment.log`、`logs/exit-codes-isolated.txt`、`logs/exit-codes-confirmed.txt`。

本轮原生数据、SQLite 和隐藏 WebView profile 位于 `cargo-target/native-c4BF1H/`，其中包括 `multiclient/skills.db`、页面所用三类合成 Skills、`multiclient-before.json` 与 `multiclient-after.json`。最终 E2E 输出断言：三个默认实例及三个同根 Manual 实例均保留；共享物理 Skill 有三条不同 Binding；按三个稳定实例 ID 筛选均只返回该 Skill；Claude/Harness 保持 Unknown；SQLite 重启快照一致，扫描前后合成源清单一致。没有读取真实客户端配置，没有显示桌面窗口或发送系统级键盘输入。

### 复测执行记录说明

首次 PowerShell 包装器调用没有正确转发参数，相关早期记录保留在 `logs/exit-codes.txt` 与 `logs/exit-codes-retry.txt`，不作为测试结果。修正参数转发后，试用 `--configLoader runner` 的隔离配置出现 Vite `module runner has been closed`（退出码 1）；切换到默认的 `bundle` 配置加载方式，Vitest、含 vue-tsc 的前端 build、Node 语法检查和原生 E2E 均重新独立运行并通过。cargo build 的首次参数未转发也导致一次无可执行文件的 E2E 尝试；随后以 `cargo build --locked` 正确生成隔离二进制并重跑 E2E，最终退出码 0。相关原始日志保留，没有覆盖或清理。

## 未验证范围

- 未运行 Claude Code 或 DeepSeek Harness 客户端程序；E2E 验证的是适配器扫描、UI 展示、IPC 和 SQLite 快照。
- 未执行完整视觉/响应式浏览器矩阵，也未验证 P2-4 或整个 P2。
- 没有重新审查已通过的 P2-3c 后端实现；此次只复核表单对登记契约的实际使用。

上述限制不影响本轮 UI 表单与隐藏原生集成的通过结论。
