# AgentDeck UI/UX Skills 体系与 Token 收口交接

**2026-12-30（UTC+8） · 分支 `main` · 基准提交 `4ce65c1`（含 PR #7） · P7-UI 桌面工作台**

本轮完成了开源 UI/UX Skills 调研结论的项目级落地：**0 新增独立 Skill** 分层整理、零依赖静态 Token 检查脚本归零收口、液态玻璃中断手势清理补齐，以及 Edge 合成 IPC 下改前/改后三档 DPR 截图核对。未改动 `src-tauri/` 后端、未新增依赖、未修改 `docs/refactor/design.md` 正文。

## 新对话可直接使用

> 请在 `D:\Code\AgentDeck` 接手。先读 `AGENTS.md` 和 `docs/refactor/handoff-ui-skills-and-tokens.md`，核对 `git status --short --branch` 与 `HEAD`。本轮已完成 UI Skills 分层、`check-ui-tokens.mjs`（0 findings）、液态玻璃 `.control` 收口与 `glassLens.ts` 的 `lostpointercapture`/`blur` 清理。如需继续，按「后续可选工作」与用户确认范围后再动手，涉及视觉变更保留基线与前后截图对比。

## 接手现场

- 工作目录：`D:\Code\AgentDeck`（唯一工作树）
- 分支与基准：`main`（在 `origin/main` 的 `4ce65c1`（PR #7 `perf/agentdeck-incremental-queries`）之上无冲突 rebase）
- 关联规范与记录：`docs/refactor/design.md`（F9–F13、F28–F34、F49、F51–F52；D8、D16、D19、D37、D49），未改 `design.md` 正文，未新增需要产品负责人签收的范围变更。
- 既有未决项保持不变：Q1 进程树 420 MiB 门槛与 P7 产品签收状态沿用 `docs/refactor/handoff-desktop-optimization.md`。

## 本轮已完成内容

### 1. Skills 体系分层（保持 8 个项目级 Skill，0 新增）

- `.agents/skills/agentdeck-ui-design/SKILL.md`（121 行）：保留原有外壳、控件速查、页面约定与 Windows 三档缩放验证；融入 `Operate` 桌面优先原则、先减后建、原型先行、用结构固守规则、`polish` 四类漂移与 5 级修复优先级、筛选后总量可核对及 `check-ui-tokens.mjs` 入口。
- `.agents/skills/agentdeck-ui-design/references/ui-critique.md`（64 行，按需读取）：双轨隔离评估（Assessment A/B）、8 项认知负荷清单、Nielsen 10 条启发式、P0–P3 分级与桌面技术检查项。
- `.agents/skills/agentdeck-ui-design/references/ui-craft.md`（54 行，按需读取）：眯眼测试、深色字体三轴补偿、`text-box` 光学居中、Dashboard 5 条铁律、文案全程同名、错误三要素、空态五分法与 AI 默认味自检。
- `.agents/skills/agentdeck-ui-design/references/visual-parity-and-arena.md`（47 行，按需读取）：`sharpen` 四问、简化 `arena` 竞争性原型步骤、`visual-parity` 像素等价迁移与反作弊条款。
- `.agents/skills/agentdeck-review/SKILL.md`（21 行）：新增 1 行路由，涉及界面/交互/样式变更时按需读取 `ui-critique.md`。

**外部调研取舍摘要**：重点吸收了 Impeccable（`v4.13.22`）与 pstack（`cursor/plugins/pstack`）的方法论，少量借鉴 Vercel Web Design Guidelines、Anthropic Frontend Design 与 Taste Skill Dashboard 段落；明确**未引入** Minimalist UI（图标/胶囊/字体/留白/动效严重冲突）、UI UX Pro Max（建站 CSV 库与 `vue.csv` 偏基础）、任何第三方 hook（如 Taste Skill `Stop` hook）或模型路由绑定。Lauren Tan 提及的 `design-principles` / `project-goals` / `empirical-research` 已核实不在 `cursor/plugins/pstack/skills` 官方目录中，仅作理念映射至既有文档体系。

### 2. 结构化守卫与 Token 归零收口（38 → 0 findings）

- 新增零依赖脚本 `.agents/skills/agentdeck-ui-design/scripts/check-ui-tokens.mjs`：
  - 检查 `glass-private-selector`、`raw-hex`、`raw-font-size`、`raw-radius`、`transition-all`、`click-on-non-interactive`。
  - 支持 `--root <path>`、`--report` 与带原因的行内豁免 `/* ui-token-ignore: <原因> */`；支持同心圆角公式 `calc(var(--r-*) ± Npx)`。
  - 收口前实测检出 38 条历史漂移（`glass-private-selector: 10`、`raw-font-size: 4`、`raw-hex: 6`、`raw-radius: 18`），收口后归零通过。
- `src/shared/style.css`：
  - 新增语义 Token：`--meter-fill: light-dark(#515156, #c5c5ca)`、`--r-bar: 3px`、`--kpi-lg: 32px`。
  - 3 处 `border-radius: 6px` 改为同心圆角 `calc(var(--r-sm) - 2px)` 与 `calc(var(--r-md) - 4px)`。
  - 清空 `[data-material=glass]` 中的 10 个页面私有选择器：删除 3 个无匹配 DOM 的死选择器（`.settings-page .setting > button:not([role])`、`.quota .controls > button:not(.ghost)`、`.library-actions > button:not(.ghost)`），其余 7 处统一迁移为 `.control`。
- 组件对齐：
  - `.control` 迁移：`Usage.vue`、`Skills.vue`、`Popover.vue`、`Settings.vue`。
  - Token 复用：`QuotaSummary.vue` 与 `QuotaControls.vue`（`--meter-fill`）；`Agents.vue`（`--shadow-popover`）；`Settings.vue`（`--r-pill`、`--thumb-shadow`、`--r-sm`）；`Popover.vue`（`--r-sm`、`--kpi-lg`、`--kpi`、`--title`、`--r-bar`）；`Overview.vue`、`Skills.vue`、`Monitor.vue`、`TrendChart.vue`、`Usage.vue`、`UsageRanking.vue`、`UsageTable.vue`（`--r-bar` / `--r-xs` / `--r-sm` / `--kpi-lg`）。
  - 原生语义豁免：`WindowActions.vue` Windows 11 关闭键 `#c42b1c` / `#aa261a` 添加 `/* ui-token-ignore: Windows 11 native close caption button color */`。

### 3. 中断手势与文案回归加固

- `src/shared/glassLens.ts`：补充 `lostpointercapture`（`document` 捕获）与 `blur`（`window`）监听，在拖拽中途丢失指针捕获或窗口失焦时立即调用 `cleanup(true)`（不影响 `pointerup` 后 `active` 已置空的正常收尾动画），并在卸载时对称解绑。
- `src/tests/e2e/appearance.spec.ts`：新增 `pointercancel`、`lostpointercapture` 与 `window blur` 回归用例（均先断言触发前为 `{ lensCount: 1, state: 'dragging' }`，再断言清除且后续点击可用）。
- `src/tests/unit/translations.spec.ts`：新增禁止裸 ASCII `...` 省略号断言（统一使用 `…`）。

## 已确认的现状核查（未做无必要改动）

对照本轮最新基线截图与源码核实：
- **用量分析页主读数**在当前代码（`.metrics-head` flex）中**已左对齐**，无居中漂移。
- **快捷面板「重置」时间**在当前 `QuotaSummary.vue` 中使用 `<time>` 且**无多余下划线**。
- 此前方案中的这两处观察源于较旧的 `work/neutral-ui-1230/` 快照。

## 验证证据

| 检查项 | 执行目录 / 命令 | 结果 |
|---|---|---|
| 静态 Token 检查 | 仓库根目录：`node .\.agents\skills\agentdeck-ui-design\scripts\check-ui-tokens.mjs` | PASS（0 findings，exit 0） |
| 类型检查与构建 | `src`：`npm.cmd run build` | PASS（exit 0，5.24s） |
| 单元测试 | `src`：`npm.cmd run test` | PASS（15/15 文件，155/155 用例，exit 0；基于 PR #7 rebase 后复跑） |
| 外观与手势 E2E | `src`：`npx.cmd playwright test tests/e2e/appearance.spec.ts --workers=1` | PASS（13/13 用例，exit 0） |
| 三档 DPR 布局矩阵 | `src`：`npx.cmd playwright test tests/e2e/workbench.spec.ts -g "desktop layout and material stability" --workers=1` | PASS（3/3，100%/125%/150%，exit 0） |
| 改前/改后截图对比 | 本地 gitignored：`work/batch3-ui-parity/{baseline,after}/`（39 张 PNG） | 24/39 字节完全一致；已人工打开核对 `popover.png`、`settings.png`、`library.png`、`instructions.png` |

**像素差异包围盒定位（100% DPR 实测）**：
- `popover.png`：预期视觉统一（主读数 `28→32px`、次读数 `20→22px`、圆角对齐 `--r-sm`/`--r-bar`），玻璃按钮高光/阴影正常。
- `settings.png`：仅 `228 px`、`bbox=(1165,146)-(1187,169)`，即液态玻璃开关滑块阴影切至 `--thumb-shadow`。
- `instructions.png`（`(676,90)-(769,119)`）与 `library.png`（`(1366,340)-(1415,370)`）：均落在禁用主按钮的 `0.12s` 色彩过渡截帧时机差上，无布局或玻璃样式丢失。

## 未覆盖范围与风险

- 未重跑 `src-tauri/` Rust 构建与测试（本轮未修改 Rust 代码）。
- 未运行 `webview.mjs` 原生 WebView2 100%/125%/150% 进程级缩放截图与 Windows 系统级显示缩放/实际托盘点击验证。
- `check-ui-tokens.mjs` 尚未接入 `src-tauri/check.ps1` 或 CI workflow（目前需按 `agentdeck-ui-design` 手动运行）。
- `Skills.vue` 三行筛选栏布局与 `translations.ts` 中的 `A · B` 中圆点取舍未做激进改动。

## 后续可选工作

1. 在隔离副本运行 `.agents/skills/agentdeck-ui-design/scripts/webview.mjs` 完成 Windows WebView2 三档 DPR 复核。
2. 将 `node .\.agents\skills\agentdeck-ui-design\scripts\check-ui-tokens.mjs` 接入 `src-tauri/check.ps1` 与 CI，固化为自动门禁。
3. 若需压缩 `Skills.vue` 列表头 3 行筛选栏或梳理 `translations.ts` 中圆点文案，先在隔离 `work/` 做原型对比与认知负荷评估。
4. 视需要同步更新 `docs/refactor/progress.md` / `acceptance.md` 索引（本轮未改共享记录文件，避免与并行工作冲突）。
