# P1 复核基线 · §3 视觉验收与 F9–F13 / F51 的可打勾清单（review-p1-checklist.md）

维护：审查（DeepSeek Flash） · 编写日期：2026-12-19 · 用途：P1 交付后做独立复核与视觉验收取证时直接拿来打勾
依据：`docs/refactor/design.md` §3（用户流程与界面验收，含视觉约束与禁用清单）、§8.2 P1 行、§2 的 F9 / F10 / F11 / F12 / F13 / F51、§4（模块边界与依赖方向）、§5.2（Tauri 边界）、§6（数据安全）、D39 / D41；`AGENTS.md`；`.agents/skills/agentdeck-review/SKILL.md`。
配套：P0 的 `docs/refactor/review-p0-checklist.md`（通用复核规则 §0 与取证格式**继续沿用**，本文不重复，只写 P1 特有部分）。

> 判定口径以 design.md 原文为准。本文只把「§3 的定性描述」翻译成能对着截图和 DOM 判的检查项。

---

## 0. 通用规则（沿用 P0，P1 特有三条加粗）

1. 只看证据，不看结论；**四态**：通过 / 失败 / 未运行 / 受阻。未运行不能写成通过。
2. **不得用旧工程（`apps/`、`packages/`）的界面或测试当 P1 证据**（§8.2：旧工程按 D45 待 P7 后移除）。
3. **界面模拟数据不得当集成证据**（§7 原话）。P1 的演示样本**只能**用于交互演示；真实扫描/索引证据属于 P2/P5。
4. **截图必须能对上号**：每张图要有可复现的步骤（URL/路由、viewport、主题、语言、交互动作）+ 一个可核对的断言（值或文本），不能只有一张"好看的图"。
5. 写入类验证只在临时目录；**P1 不改任何客户端文件**（P1 只做界面与骨架，不接真实扫描）。
6. 复核不改实现；发现问题只出报告。
7. **证据要涵盖矩阵而不是抽样**（见 §3）：单格截图 → 结论「通过」一律记「证据不足」。
8. **视觉项要区分"我看到"与"我量到"**：凡能量化的（对比度、圆角、阴影数、字号档位、动效时长、禁用词命中）都要给出测量命令与数值，不接受"看起来挺克制的"。

### 0.1 本机取证能力（我自己实测过的，2026-12-19）

| 手段 | 状态 | 用途 |
|---|---|---|
| `cindy_browser` 的 `action:"render"`（离屏截图，支持 `htmlPath`/`url`/`viewport`/`deviceScaleFactor`/`fullPage`/`selector`/`colorScheme`） | 可用 | **主手段**：逐格截图 + `colorScheme` 模拟亮/暗；不依赖真机窗口 |
| Playwright 1.56.1（`@playwright/test` 在主仓 `D:\Code\AgentDeck\node_modules`，但 **worktree 根 `node_modules` 未安装**；浏览器缓存 `%LOCALAPPDATA%\ms-playwright\chromium-1248` 已存在；本机 Edge/Chrome 也在） | 可用但**需要先装依赖**（`pnpm i` 会动旧 pnpm 工程，不要为 P1 去动；可另开临时脚本用 `node` + `playwright`） | 交互记录（拖拽、点击、locale/colorScheme 模拟）、DOM 断言、`storageState` 持久化验证 |
| Tauri 真实窗口 + `System.Windows.Automation`（P0 用过，`verify-ui.ps1` 已验证可行） | 可用 | **真机证据**：真实 IPC、窗口缩放、重启后状态恢复（localStorage 落在 WebView2 数据目录） |
| `node`（v24.22.3）直接算对比度 | 可用 | WCAG 对比度、颜色饱和度、字号档位等量化项（我在起草时已跑过一次，见 §1.6 锚点） |

**输出放哪**：截图与原始输出放 `work/review-p1/`（已在 `.gitignore`，不进版本库）。
若 Lead 希望证据随文档留档，请授权一个新目录 `docs/refactor/review-p1-evidence/`（我现在只有 `review-p1.md` 与本文两个文件边界，**不会自己新建目录**）。无论放哪，`review-p1.md` 里要给出**文件名 → 场景 → 断言 → 结果**的对照表。

---

## 1. §3 视觉约束的「可测量」版本（F9 的硬判据）

原文：「参考 Linear 的克制与 VS Code 的信息密度。用中性色、低饱和强调色、字体层级、留白和细分隔线组织信息。统一线性图标，常用操作直接可见。禁止卡片堆叠、大面积渐变、饱和背景、装饰光效、无必要动效、Emoji 功能图标、过度圆角阴影、宣传文案和重复统计区。」

下面每项都是**必查**，写法：怎么量 → 通过标准 → 不过的样子。**任一「禁止项」命中即整体不通过**（不是扣分项）。

### 1.1 中性色与低饱和强调色

| 检查 | 怎么量（证据形态） | 通过标准 |
|---|---|---|
| V1.1 用到的颜色**全部来自主题 token**（`src/shared/style.css` 的 `--surface/--panel/--line/--ink/--quiet/--accent/--active/--hover`），没有散落硬编码色值 | `grep -nE '#[0-9a-fA-F]{3,8}\|rgba?\(\|hsla?\(' src --include=*.css --include=*.vue`；例外只允许在 `style.css` 的 `:root` | 组件/页面里 **0 处**硬编码颜色（允许 `transparent`、`currentColor`、`inherit`） |
| V1.2 强调色是**低饱和**的 | 取 `--accent`，算 HSL 饱和度 S（我自己起草时对当前 token 算过：light `#31665f` → S≈36%，dark `#95cdc0` → S≈31%） | **S ≤ 45%**；且不作为大面积底色（见 V1.9） |
| V1.3 面/线/墨是**中性**（几乎无彩） | 对 `--surface / --panel / --line / --quiet --ink` 算 HSL 饱和度 | **S ≤ 20%**（当前：`#f6f7f8` S≈9%、`#e3e5e8` S≈10%、`#32353a` S≈13%） |
| V1.4 正文对比度够（可读性，属 F9 的一部分） | 用 WCAG 公式算 `--ink` on `--surface`/`--panel`，`--quiet` on `--surface`/`--panel`，`--accent` on `--active`（我起草时实测：light ink/surface 15.59、quiet/surface 5.54、accent/active 5.54；dark 13.90 / 7.24 / 6.61） | 正文 **≥ 7:1**（AAA 舒适）或至少 **≥ 4.5:1**；`quiet` 次级文字 **≥ 4.5:1**；**低于 4.5 的一律记缺陷** |
| V1.5 不只靠颜色表达状态（无障碍） | 检查选中/激活项是否同时有字重、图标、`aria-*` | 选中态**同时**有 ≥1 个非颜色信号（如 `aria-pressed` / `aria-current` / 字重） |

### 1.2 字体层级

| 检查 | 怎么量 | 通过标准 |
|---|---|---|
| V1.6 字号档位**有限**，不是每处一个字号 | 收集全站 `font-size` 实测值（`getComputedStyle` 或 grep CSS）：统计 distinct 数量与极值比 | distinct **≤ 5** 档；最大/最小 **≤ 2.0**（当前 token：12 / 13 / 14 / 17 / 21 / 26 —— 注意这里已经 6 档，**要如实记录**，见 §6 疑点 N-a） |
| V1.7 用字重/字号/颜色**区分层级**，不靠边框盒子 | 看 h1/h2/正文/元信息四级的样式差异 | 每级至少在字号或字重上不同；**不得**为每段内容加边框/底色的"卡片"来分层 |
| V1.8 数字用等宽或 `tabular-nums`（密度感） | grep `tabular-nums`；看 KPI 数字 | KPI 数字启用 `font-variant-numeric: tabular-nums` 或等宽字体 |
| V1.9 行高与密度：参考 VS Code 的信息密度 | 量列表行高、`padding`、一屏可见条目数（1440×900 下） | 列表行高 **28–44 px**（不得 > 56px 的"大卡片"）；一屏可见 **≥ 10 条**资源行（空样本时按列表容器计） |

### 1.3 留白与细分隔线

| 检查 | 怎么量 | 通过标准 |
|---|---|---|
| V1.10 间距有**网格**（4/8 的倍数），不是随手值 | 收集 `padding/margin/gap` 实测值，看是否存在大量 5/7/11/13 之类零散值 | 主结构（nav/main/section/header/article）间距是 **4 或 8 的倍数**；零星值不超过总量的 20% |
| V1.11 分隔线是**1px** 且只用 `--line` | grep `border*` 与 `1px`；量 `border-right-width` 等 | 所有结构性分隔 = `1px solid var(--line)`；**不叠加** 边框 + 阴影双重分隔 |
| V1.12 不靠"卡片盒子"组织信息 | 数「圆角 + 背景 + 边框/阴影」三件套的容器数量 | **每页 ≤ 0 个**"卡片"容器（浮层/菜单除外）；分区用**分隔线 + 留白** |
| V1.13 版面有稳定栅格（三栏常量） | 量 `grid-template-columns` 在 1440/1280/1024/800 下的实际值 | 侧栏为定宽（当前 184px，≤800 时 148px），列表列宽来自拖拽状态（可 clamp），详情列 `minmax(220px,1fr)`；**任何宽度下不出现横向滚动条** |

### 1.4 统一线性图标

| 检查 | 怎么量 | 通过标准 |
|---|---|---|
| V1.14 图标**全部**来自一个线性图标库（`lucide-vue-next`），且 `stroke-width` 一致 | grep `lucide-vue-next`；看 `svg { stroke-width }`；统计 `<img>` / `background-image` 图标 | 页面图标全为 `lucide-vue-next`；**统一 stroke-width**（当前 1.65）；无位图图标、无混用多套图标族 |
| V1.15 图标尺寸有限档位 | 统计 `:size` 属性 / computed `width` | **≤ 3 档**（常见 14/16/20）；不得出现 24+ 的"装饰大图标" |
| V1.16 常用操作**直接可见**（不是藏进菜单） | 逐页列出可见的全局操作（搜索、筛选、主题、语言、列表/详情切换） | 侧栏导航常驻；列表搜索/筛选在列表列内可见；主题/语言在设置页可达且**一次点击**可切换；**没有"最重要操作只在 kebab 菜单里"** 的情况 |
| V1.17 每个图标按钮都有可读标签 | 查 `aria-label` / `title` | **100%** 图标按钮有 `aria-label`（可带 i18n 文案） |

### 1.5 禁止清单（**命中任一即不通过**，逐条给判定证据）

| # | 禁止项 | 怎么量 | 通过标准 |
|---|---|---|---|
| B1 | **卡片堆叠** | 数"有背景/边框/圆角/shadow 的容器块"；看页面结构 | 每页卡片容器 **0 个**（浮层、对话框、下拉除外）；分区靠分隔线+留白（见 V1.12） |
| B2 | **大面积渐变** | `grep -nE 'gradient' src` | **0 命中**；如命中，量其覆盖面积 → **0%**（装饰色块也不接受） |
| B3 | **饱和背景** | 对每一处有背景色的元素算 HSL S 与亮度面积比 | 任何面积 > 5% 视口的背景 **S ≤ 20%**；全站无高饱和底色（`--active` 是浅底低饱和，可） |
| B4 | **装饰光效** | grep `blur(`、`drop-shadow(`、`box-shadow:.*rgba`、`backdrop-filter`、`opacity` 的装饰用法 | 全站**无**装饰性模糊/发光/玻璃拟态；`box-shadow` 非 0 时只允许出现在浮层 1 处且无彩色阴影 |
| B5 | **无必要动效** | grep `transition`、`animation`、`@keyframes`、`requestAnimationFrame`；读每条时长与触发 | 只允许**状态反馈**（hover/focus/选中），时长 **≤ 150 ms**；**无** `animation:`/`@keyframes` 装饰动画；无弹跳/缩放/旋转类趣味动效 |
| B6 | **Emoji 功能图标** | 对渲染文本 + `aria-label` + `title` 跑 Emoji 正则 `\p{Extended_Pictographic}` | **0 命中**；图标位全部是 SVG（`<svg>`） |
| B7 | **过度圆角阴影** | 统计 `border-radius` 值分布与最大值；统计 `box-shadow` 出现次数 | 圆角最大 **≤ 8 px**（小控件 ≤ 6px，如当前 `5px`）；`box-shadow` 出现 **≤ 2 处**（浮层），且**无**带模糊的阴影（`0 2px 8px` 之类要给出理由） |
| B8 | **宣传文案** | 读全部 UI 文案（`translations.ts` 的 zh/en 两份）+ 空状态/错误态文本 | **无**营销词（"强大/一站式/极速/轻松/全新体验/立即体验"）、无感叹号式鼓动、无"欢迎/感谢使用"之类寒暄；文案是**名词短语或动词短语**的界面语言；空状态说事实（"没有匹配的资源"） |
| B9 | **重复统计区** | 对照总览页：统计区出现次数 | 每类指标（额度 / 今日 Token / 趋势 / 资源摘要）**只出现 1 次**；不得同一数字在两个区块重复展示 |
| B10 | **无必要装饰**（衍生项，来自"克制"） | 看是否有未使用的插图、大 hero、长段说明文字 | 页面无大段营销式说明；插图/logo 不作装饰 |

> 说明：B1–B10 是**否决项**；V1.1–V1.17 是**评分项**，其中 V1.1 / V1.4 / V1.14 / V1.17 也应按"不通过"处理（属可读性/无障碍硬伤）。

### 1.6 测量锚点（我起草时对当前 token 的实测，供对照，**不是**通过标准）

跑的是纯算术（`node` 脚本，见 §6.4）：`ink/surface` light 15.59 / dark 13.90；`quiet/surface` light 5.54 / dark 7.24；`accent/active` light 5.54 / dark 6.61；`line/surface` light 1.26 / dark 1.37。当前 `style.css` 的 `font-size` 用了 12/13/14/17/21/26（6 档）——**超过 V1.6 的 5 档上限**，这是我在基线阶段就看到的疑点，正式复核要如实记（要么解释 26 属 KPI 数字特例并计入，要么收敛）。

---

## 2. F9–F13、F51 逐项验收表

通用前提：以下都要求**先确认运行方式**（真 Tauri 窗口 / 浏览器 dev server），并写明是在哪一种下取证；**界面模拟数据只能出现在 P1 的演示样本里**（见 §4）。

### F9 · 中性低饱和界面，通过 §3 视觉验收

- **验收对象**：整套视觉（token、层级、间距、图标、动效）+ 禁用清单。
- **通过判定**：§1 的 V1.1–V1.17 全过；B1–B10 **全部 0 命中**；且**在 §3 的演示矩阵全部格**里成立（不能只在浅色中文 1440 下成立）。
- **证据**：§1 每项的测量命令 + 数值；矩阵截图；`grep` 结果原始输出。
- **特别要看的**：亮/暗两套 token 是否**成对存在**（`light-dark()` 或两处定义），有没有只做了一套；`color-scheme` 是否跟随（`color-scheme: light dark` + `[data-theme]` 覆盖）。

### F10 · 资源页常驻导航、列表、详情三栏，切换资源不跳页

- **验收对象**：Skills/Plugins/MCP 三个资源页的**三栏结构**（侧栏导航 + 列表列 + 详情列），以及「切换资源不跳页」。
- **通过判定（逐条）**：
  - [ ] 三栏在 **1440 与 1024 同时可见**（不是响应式折叠成两栏）；侧栏（导航）在资源页常驻（不随资源切换消失）。
  - [ ] 点列表里第 1 条 → 详情列显示该条；点第 2 条 → 详情列换内容；**`window.location`（`localStorage` 的 `ui.page`）不变**，`document.scrollingElement.scrollTop` 回到 0 或保持合理值（不出现整页滚动重置 + 白屏）。
  - [ ] **不跳页**的可判定形式：切换前后 **`location.hash` 的 path 部分不变**（同一路由 name），**页面标题/导航高亮不变**，**列表滚动位置保留**（滚动列表后切换，`list.scrollTop` 不回 0）；若实现把选中项编码进路由（`?id=`/`#/skills/x`），**必须说明这是设计选择并给出离开再回来的行为**，不能靠"路由变了但看起来像没跳"。
  - [ ] 切换资源时**不重新拉全量**（P1 是演示数据，但要看组件是否 `key` 重挂整页：`<RouterView :key="$route.path">` 这种每个路由重建的写法在"同页切换资源"时不应触发整页重建）。
  - [ ] 键盘可达：`Tab` 能进列表、`Enter/Space` 选中；有 `aria-pressed` 或 `aria-current`。
  - [ ] 详情列**常驻右侧**（即使在列表为空 / 无选中时也应给出占位或首条默认，而不是整页空白）。
- **证据**：矩阵里 Skills/Plugins/MCP 各一张；切换动作的录屏或两次截图 + `hash`/`scrollTop` 数值；DOM 快照（选中项 `aria-pressed=true` 的 node）。
- **易假通过**：截图是"静态三栏"，但点第二条时其实整页重挂（详情闪一下/滚动跳 0）→ 必须用**交互前后状态比对**，不能只看静态图。

### F11 · 拖动调整列表与详情宽度，窗口缩放后仍可操作

- **验收对象**：列表↔详情分隔条的拖拽、宽度持久化、窗口缩放（含极端）后仍可操作。
- **通过判定（逐条）**：
  - [ ] **能拖**：`pointerdown` 在分隔条上 → `pointermove` 移动 100px → 列表列宽**实际变化**（量 `getBoundingClientRect().width`，不是看样式变量）。
  - [ ] **有边界**：拖到最左/最右都被 clamp；给出实测 min/max（当前实现 `min=184`、`max = 可用宽 - 228`）。**不能拖成 0 或负**，也不能把详情列挤到不可用。
  - [ ] **拖完还在**（持久化）：刷新（或重启进程，见 F12 的持久化要求）后列宽**与拖后一致**（`localStorage['ui.listWidth']` 值 + 实测宽度）。
  - [ ] **窗口缩到 1024 / 800 后仍可操作**：三栏可见且都可滚动；分隔条仍在可命中区域（`elementFromPoint` 命中分隔条；可用 `getBoundingClientRect` 命中测试）；拖拽仍生效；**无横向滚动条**（`document.documentElement.scrollWidth <= clientWidth`）。
  - [ ] **极端缩放**：`1280 / 1024 / 800` 都测（P1 要求"不同窗口宽度"）；另测**最小窗口**（如 640 或 Tauri 的 minWidth 设定值）：不得出现内容溢出遮挡、按钮不可点。当前 CSS 有 `@media (max-width: 800px)` 与 `(max-width: 630px)` 两档 → 两侧都要截图。
  - [ ] **键盘可达**（无障碍加成，当前实现有 `role="separator"` + 方向键）：`←/→` 每次 16px、`Home/End` 到边界；`aria-valuenow` 跟着变。
  - [ ] 缩放后**列宽不会"回弹"**：从 1440 缩到 800 再放回 1440，用户拖过的宽应保留（若 clamp 过，回来时不应超出 max）。
- **证据**：拖拽前后两张截图 + 宽度数值表（1440/1280/1024/800 四档）+ `scrollWidth` 数值；一次"刷新/重启后仍生效"的证明。
- **易假通过**：只测了 1440 能拖；只测了"能拖"没测"拖完边界"；拖完后**重开窗口回到默认**（因为只写内存/只在组件内 `ref`）；只比 `style.gridTemplateColumns` 不比 `getBoundingClientRect().width`（样式写了但布局被 `minmax` 覆盖）。

### F12 · 首次进入总览，再次打开恢复上次页面

- **验收对象**：首次启动的落地页 + 再次启动的恢复。
- **通过判定（逐条）**：
  - [ ] **首次**（无任何持久化状态：全新 localStorage / 全新 WebView2 数据目录）→ 落在 **总览（overview）**；不是"上次那页"，也不是空路由。
  - [ ] 导航到某页（如 `settings`）→ **正常关闭应用** → **再次打开** → 仍是 `settings`。
  - [ ] **状态持久化不在内存**：明确说明存在哪（当前实现是 `localStorage` 的 `ui.page`；另一可能是 Tauri 侧存储或配置文件）。要求：**重启进程后仍生效**，且能在磁盘上指出这个文件/键（WebView2 的 `Local Storage` 目录，或 Tauri 的配置文件）。
  - [ ] **不是路由兜底假象**：当前实现用 `createWebHashHistory` + 通配路由 `:pathMatch(.*)*` 重定向到 `last`。要验：**直接访问带 hash 的地址**、**清掉 localStorage 后再访问**、**非法 `ui.page` 值**（把它改成 `'nonsense'`）→ 必须落总览，不报错、不空白。
  - [ ] **非法/失效状态有兜底**：`ui.page` 指向不存在的页面 → 落总览（当前实现有 `Object.hasOwn(pages, last)` 检查 ✓，复核时确认）。
  - [ ] 说明**首次判定**：是实现里"没有 `ui.page` 键 → overview"，还是"默认值"？两种情况都行，但要能一句话说清。
  - [ ] §3.1 第 5 条还提到「重新打开恢复页面、**筛选和有效选择**」——P1 阶段至少要看**页面**与**筛选/列表宽度**是否恢复；筛选与选中在 P1 是否为硬要求按 Lead 的 P1 范围说明（**若未纳入 P1，记「未覆盖（P1 范围外）」而不是「通过」**）。
- **证据**：两次启动（中间真正结束进程）的截图 + 本地存储键值 dump；`localStorage.clear()` 后落总览的截图；`ui.page` 改非法值后的截图。
- **易假通过**：**热重载/HMR** 下"恢复成功"（其实是同一次页面会话）；只在同一个 WebView 会话里切路由，没真重开；用同一 `AGENTDECK_P0_WEBVIEW` 目录但没真正退出进程；或者"恢复了"其实是因为 URL hash 还在（浏览器刷新保 hash，不是应用自己的持久化）→ **必须用"关进程再开"或"新开进程指向同一数据目录"来证**，并同时验"清掉 localStorage 就落总览"来证明是持久化而非巧合。

### F13 · 浅色、深色及跟随系统均可切换

- **验收对象**：三档主题（`system` / `light` / `dark`）的切换与生效。
- **通过判定（逐条）**：
  - [ ] 三档都能选到（设置页里三个选项可见、可选）；设了之后**立刻生效**（不用重启）。
  - [ ] **`system` 真的跟随系统**：用 Playwright `colorScheme: 'dark'` / `'light'` 两次上下文，或真机改系统主题；`data-theme="system"` 时实际渲染色随之变（量 `getComputedStyle(document.body).backgroundColor` 或 `color-scheme`）。
  - [ ] **选 `light` 时，系统为 dark 也要显示浅色**（不被系统覆盖）；反之亦然 —— 这条最容易漏。
  - [ ] 持久化：重启后仍是所选档（`localStorage['ui.theme']`）。
  - [ ] **无闪烁**（可选但建议）：启动时首帧的主题与最终一致（可看 `index.html` 是否有 pre-hydration 设置，或用首帧截图佐证）。
  - [ ] 两主题下都过 V1.4 对比度（见 §1）。
  - [ ] 说明实现方式（`light-dark()` + `color-scheme` 覆盖？class 切换？），并确认**不靠 JS 逐元素改色**（可维护性/性能）。
- **证据**：3 档 × 2 系统主题的截图/数值表；`data-theme` 值；`localStorage` dump；对比度复算。

### F51 · 简体中文、英文，默认跟随系统，可手动切换

- **验收对象**：i18n（`zh` / `en` + `system`），默认跟随系统，可手动切换并持久化。
- **通过判定（逐条）**：
  - [ ] `system` 档在 **`navigator.language = zh-CN` 与 `en-US`** 下分别落 `zh` / `en`（Playwright 用 `locale:` 建两个上下文；真机改系统语言）。当前实现规则：`startsWith('zh') ? 'zh' : 'en'` ✓。
  - [ ] **手动切换**：三档（简体中文 / English / 跟随系统）都可达；切完**立刻**整页换语言（不是只换一处）。
  - [ ] **切换后仍保持**（重启或刷新）。
  - [ ] **无漏翻**：把 `zh`/`en` 的 key 集合做差集（`translations.ts` 是同结构对象 → 用 `vue-tsc` 的类型约束 + 脚本比对），**差集为 0**；再扫页面文本：**无任何 `key` 名泄露**（如看到 `ui.t.settings` 原文）、无空字符串、无中英混排残留（例如英文界面里出现中文硬编码）。
  - [ ] **`document.documentElement.lang`** 随语言变（`zh-CN` / `en`）；`lang` 与界面一致。
  - [ ] 日期/数字/单位格式：P1 有空样本区（额度、Token）→ 这些占位文本两语言都要有且合理；**不得英文界面出现中文单位**。
  - [ ] 长文本：英文比中文长 30–60% → 在 800 宽下不得溢出/换行崩版（截图佐证）。
- **证据**：两语言 × 三档的判定表（`locale` 值 → 实际语言）；key 差集脚本输出；`documentElement.lang`；四个宽度下的长文本截图。

---

## 3. 演示条件矩阵（§3：「两种语言、明暗主题和不同窗口宽度下演示真实操作」）

**最低覆盖**：2 语言 × 2 主题 × 3 宽度 = 12 格；建议加第 4 个宽度（最小窗口档）。

| 维度 | 取值 | 说明 |
|---|---|---|
| 语言 | `zh` / `en` | 用 `system` 档时，用 Playwright `locale: 'zh-CN' / 'en-US'` 各跑一格作为"默认跟随系统"的证明 |
| 主题 | `light` / `dark` | 外加 `system` × {系统浅, 系统暗} 各 1 格（证明跟随） |
| 窗口宽度 | **1440 / 1280 / 1024 / 800** | 800 是 CSS 第一断点（`max-width:800px` → 侧栏 148px）；另测 640（第二断点 630 附近）作为极限 |
| 页面 | 资源页（三栏）至少 3 个：Skills / Plugins / MCP；总览 1 个；设置（含主题/语言控件）1 个 | 不同页面的三栏结构一致性 |

**每格怎么取证**（固定流程，写进 review-p1.md）：
1. 命令：`(见 §6.1 / §6.2) --locale zh-CN --color-scheme light --viewport 1440x900 --route '#/skills' --shot work/review-p1/skills-zh-light-1440.png --assert ...`
2. 断言（机器可判）：页面存在三个栏位（`document.querySelectorAll('[data-pane]').length===3` 或等价的 `main`/列表/详情的 DOM 查询）；`document.documentElement.dataset.theme === 'light'`；`lang === 'zh-CN'`；无横向滚动；无 Emoji 命中。
3. 记录：文件 → 断言结果 → 是否通过。

**抽样审查 → 我的判定规则**：12 格里我**必须每格都有截图 + 断言**；只给 3 格 → 记「证据不足」，不签通过。

推荐命名：`{route}-{lang}-{theme}-{width}.png`（例：`skills-zh-dark-1024.png`）。

---

## 4. 「固定样本仅用于交互演示」怎么写进证据

§3 原文把这条写进 P1 通过条件，所以它本身就是一个要满足的检查项。要求：

| # | 检查 | 通过标准 | 证据 |
|---|---|---|---|
| D1 | 演示数据**集中在一个显式模块**里 | 数据只出现在 `src/features/*/demo.ts`（或等价名），页面不内联业务数据 | `grep -rn "demo"` 给出位置；页面里无字面量资源数组 |
| D2 | **界面有标注** | 界面出现"演示数据 / Demo data"字样（当前实现在页脚 `<footer>{{ ui.t.demo }}</span>`）；且**不是**只有页脚一个小字、无处可辨 | 截图可见标注；文案在 zh/en 都有 |
| D3 | 代码层标注 | 模块顶部有注释（当前 `demo.ts` 首行：`// Synthetic metadata only. No filesystem or client access.`） | 读文件 |
| D4 | 数据是**合成的**、无真实客户端内容 | 不出现真实路径、真实用户名、真实 token/密钥；不读文件系统 | 读 demo 数据；`grep` 无 `C:\Users\`、`~/.codex`、`sk-` 等 |
| D5 | **不得当集成证据** | `acceptance.md`/`review-p1.md` 中：P1 的证据只用于**交互与视觉**；**不得**用演示数据声称「发现/扫描/解析/用量」正确（那是 P2/P5） | 报告里必须有一句显式声明 |
| D6 | **可区分的开关**（不强制，但更好） | 若 P1 的演示数据在 P2 之后会换成真实数据：说明置换路径（或用一个显式开关/模块边界），**不得**把 demo 数据写进 Tauri 命令返回值 | 读代码；说明 |
| D7 | 不含"占位但看起来像真的"数字 | 额度/Token 等数字要么标注为演示，要么明确写"未接入"；**不得**用真实客户端的数值形状误导验收 | 截图 + 代码 |

**我复核时会做的具体动作**：① 读所有 `demo`/`mock`/`fixture` 出现位置；② 在 UI 上找到"演示"标注并截图；③ 把 `demo` 里的名字与 P0 的 `fixtures/`、真实客户端目录名比对，确认没有抄真实数据；④ 在 `review-p1.md` 里写一句「本表全部界面证据基于演示样本，不构成 P2 的发现/解析证据」。

---

## 5. P1 特有的「假通过」形态（逐条给我会怎么打假）

| # | 假通过形态 | 打假做法 |
|---|---|---|
| S1 | **只拍最好看的一格**：只交一张浅色中文 1440 的图 | 要 12+ 格；缺格记「证据不足」。同时要求**每格都有断言**（`data-theme`/`lang`/宽度查询），只看图不算 |
| S2 | **只测一种语言 / 一种主题** | 矩阵固定要 2 语言 × 2 主题；并单独验 `system` 两档（用 Playwright `locale`/`colorScheme`） |
| S3 | **拖拽只试了"能拖"** | 要"边界 clamp 值 + 缩放后仍可拖 + 重开仍生效"三件；量 `getBoundingClientRect().width` 不是看 CSS 变量 |
| S4 | **状态恢复靠热重载** | 必须**真退出进程再开**（或新进程指向同一 WebView2 数据目录）；另加"清空 localStorage 后落总览"来证明是持久化 |
| S5 | **把禁用项换个名字**（"轻微圆角""轻阴影""微动效"） | 用**数值**判：radius ≤ 8px、box-shadow 出现次数、transition 时长 ≤ 150ms、`@keyframes` 数为 0。名字不算 |
| S6 | **动效在静态截图里看不出来** | 不看图看代码：grep `transition`/`animation`/`@keyframes`，逐条判是否"状态反馈"与时长。另可用 Playwright 取 `getComputedStyle` 的 `transitionDuration` |
| S7 | **Emoji 混在文案里**（"✓ 已保存"、"🎉"） | 对渲染文本跑 `\p{Extended_Pictographic}` 正则，命中即 B6 违规；一并扫 `translations.ts` |
| S8 | **用旧工程界面截图** | 确认截图里的窗口/标识来自 P1 的 `src/`（当前 `src/package.json` name `agentdeck-p0`、`data-theme` 属性可作指纹）；旧工程（`apps/web`）的界面**不算** |
| S9 | **把 §3 的"演示数据"当成"扫到了真实资源"** | 见 §4 D5：报告里必须有"演示样本、非集成证据"的声明；且 demo 数据里不得出现真实客户端路径 |
| S10 | **"跟随系统"其实没跟随**（用硬编码默认代替） | 用 Playwright 的 `colorScheme`/`locale` 设成与默认**相反**的值跑一格：若结果仍是默认，就是没跟随 |
| S11 | **对比度没量**（"颜色看着够深"） | 用脚本复算 `--ink`/`--quiet`/`--accent` 三组对比度；<4.5 就记缺陷；亮/暗都要算 |
| S12 | **三栏"常驻"其实是页面切换后布局变了** | 在 Skills/Plugins/MCP 三页各截一张 + 断言三项栏位在；并在"切换资源"前后比 `hash` 的 path 部分 |
| S13 | **键盘/无障碍只在别处有、这里没有** | 分隔条、列表项、主题/语言控件都要有 `role`/`aria-*`/可 Tab；`elementFromPoint` 验命中 |
| S14 | **`.gitignore`/构建产物混进证据** | 截图与 `work/` 不进库；结论里引用的是**可复制命令**，不是某台机器的路径 |

---

## 6. 我打算怎样独立取证（命令 + 输出位置）

### 6.1 离屏截图（**主手段**）—— `cindy_browser` 的 `action:"render"`

理由：不依赖真机窗口、可编程设定 `viewport` / `colorScheme`；`src/dist` 已有 Vite 构建产物（`src/dist/index.html`）。
但要先确认：`render` 走 `htmlPath` 时本地相对资源能否取到（`dist/assets` 用相对路径）；若不行，用 `url` 指向本地 dev server（`npm --prefix src run dev`，listen 5173）。**这一条我留作复核当天第一步要试的**（见 §6.2 的脚本）。

### 6.2 交互与断言 —— 一个独立 Playwright 脚本（不污染旧工程）

- **不**去 `pnpm i`（旧 pnpm workspace，会把整个 monorepo 装起来）；改为在 `work/review-p1/` 下写独立 ESM 脚本，直接 `import('file:///D:/Code/AgentDeck/node_modules/@playwright/test/index.mjs')` 或 `node:createRequire` 载入 `playwright` 的 `chromium`；用本机 Edge/Chrome **或** `%LOCALAPPDATA%\ms-playwright\chromium-1248`（已存在）。
- 脚本做：`chromium.launch({executablePath})` → `browser.newContext({viewport, locale, colorScheme})` → `page.goto('http://localhost:5173/#/skills')` → 断言 → 截图 → 交互（点击列表项、拖拽分隔条、切主题/语言）→ 再断言 → 输出 JSON + PNG。
- **输出**：`work/review-p1/*.png`、`work/review-p1/assertions.json`、`work/review-p1/run.log`。

### 6.3 真机（Tauri 窗口）证据

- 用 P0 已验证的 `System.Windows.Automation` 方式（`verify-ui.ps1` 的 `AutomationElement.FromHandle(MainWindowHandle)` 枚举该窗口的 Text 控件），**不要**从 `RootElement` 全桌面枚举。
- 用途：真实 IPC + 真实窗口的"重启恢复"（localStorage 落 WebView2 数据目录），以及 **UIA 读到的文本**作为"语言/主题真的切了"的佐证。
- 读窗口尺寸变化：窗口 `SetWindowPos` 或 Tauri 的 `inner_size`；最好用 `--` 的脚本和 `Get-Process` 主窗口 `MainWindowHandle` 的 `GetWindowRect` 量。
- 输出：`work/review-p1/tauri-*.txt`（原始 stdout）。

### 6.4 量化脚本（纯算术，随时能跑）

- 对比度 / HSL 饱和度 / 字号档位：`node` 读 `style.css` 解析 `--*` 变量 → 算 → 打印。
- 禁用项扫描：`grep`（gradient / box-shadow / @keyframes / border-radius 极值）+ Emoji 正则扫渲染文本 + `translations.ts` 的 key 差集。
- 输出：`work/review-p1/visual-metrics.txt`。

### 6.5 预览/产物清点

- 除了截图，还要收：`git` diff 的 `src/` 部分（`git status --short` + `git diff --stat`），确认 P1 改动**只在** `src/app`、`src/shared`、`src/features` 与 `src/` 的范围内，**没动 `src-tauri/`**（除非有决策）。

---

## 7. 我打算的复核执行顺序（复核当天）

1. 先确认 `src/` 能跑：读 `src/package.json` 的 scripts、`vite.config.ts`，试 `npm --prefix src run build` / `dev`（或看 `src/dist` 是否最新）。
2. 跑 §6.4 的量化脚本（不依赖运行）。
3. 起 dev server → §6.2 Playwright 脚本跑 §3 矩阵（12+ 格）+ 交互（F10/F11/F13/F51）→ 存截图/断言。
4. 真机窗口：`measure.ps1` 那套思路做"重开恢复"（F12）+ 窗口尺寸变化。
5. 按 §1 的 V/B 逐条打勾，按 §2 的 F 逐条给证据，按 §5 的 S1–S14 逐条判是否命中。
6. 写 `docs/refactor/review-p1.md`（审计结论 + 逐项表 + 缺陷/疑点清单 + 明确"通过 / 退回 / 验证受阻"）。

---

## 8. 我在基线阶段就看到的疑点（复核当日要落实）

这些是**读代码时发现的、尚未定性的**点，不是结论：

- **N-a 字号档位 6 档**（12/13/14/17/21/26）超过我 V1.6 的"≤5 档"；要么把"KPI 数字 26"算特例并说明规则，要么收敛。**复核时要给出结论**（是什么，而不是"看起来可以"）。
- **N-b `light-dark()` 依赖**：`style.css` 用 `light-dark()` + `color-scheme: light dark` + `[data-theme]`。据 caniuse / MDN 数据，`light-dark()` 需要 **Chrome/Edge 123+**（Firefox 120+、Safari 17.5+）。我已核对本机可用运行环境：**WebView2 159.0.4402.55**（P0 实测值）与 **Playwright chromium-1248 = 156.0.8078.4**（`%LOCALAPPDATA%\ms-playwright\chromium-1248\chrome-win64\chrome.exe` 的 FileVersion）—— 两者都 ≥123，**支持**，本机这条路没问题。复核时要确认的是：**Tauri 应用里真实渲染同样生效**（`getComputedStyle(document.body).backgroundColor` 在 light/dark 下真的不同，而非只有变量声明没有解析）。
- **N-c `RouterView :key="$route.path"`**：切路由会重建页面组件（合理），但要确认**切资源（同路由）不重建**（F10 的核心）。
- **N-d `SplitView` 的 `max = available - 228`**：`228` 是"详情列最小可用宽度"的魔数，与 CSS 里 `minmax(220px,1fr)` 的 `220` 不一致（差 8px）。**复核时问一句这是否有意为之**；并且 `min=184` 与 `.split{min-width:412px}` 的组合在 800/640 下会不会让分隔条挤到不可点，要量。
- **N-e `demo.ts` 数据规模**（5 skills / 2 plugins / 2 mcp）：条目太少，V1.9 的"一屏 ≥10 条"在 P1 演示样本下**无法判** → 记「未覆盖（P1 演示样本仅有 5 条）」——不要因为只有 5 条就判 V1.9 不通过，也不要因为 5 条好看看就判通过。
- **N-f 侧栏宽 184/148/50**：`@media (max-width:630px)` 下 `nav :is(h2,span,strong){display:none}` 会把文字藏掉、只剩图标 → 这时 V1.16（常用操作直接可见）要按"图标 + aria-label 是否仍可辨"判，**别把"藏文字"当成"没藏操作"**。

---

## 9. 最终结论模板（写进 `review-p1.md`）

```
## P1 独立复核结论（reviewer）
日期 / 审查范围（commit 或文件清单）/ 取证环境（浏览器或 WebView2 版本、viewport、locale、colorScheme）

一、§1 视觉约束：V1.1–V1.17 逐项（通过/不通过 + 测量值）；B1–B10 逐项（0 命中 / 命中并给出证据）
二、F9–F13、F51：每项（通过/失败/未运行/受阻 + 证据文件）
三、演示矩阵：12+ 格表格（文件 → 断言 → 结果），缺格明确写"缺"
四、演示样本合规（§4 D1–D7）
五、S1–S14「假通过」排查：逐条（命中/未命中 + 依据）
缺陷清单（严重程度 / 文件:行 / 问题 / 复现 / 预期 vs 实际 / 影响 / 建议）
疑点与未覆盖项（N-a..N-f 的处理结论）
结论：通过 / 退回 / 验证受阻
```
