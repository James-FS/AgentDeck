---
name: agentdeck-ui-design
description: 设计、实现或审查 AgentDeck 客户端界面时使用。覆盖 Vue 页面、导航、分栏、用量图表、液态玻璃、弹窗与托盘浮窗，要求对照实图和 Windows 三档缩放验收。
---

# AgentDeck 桌面工作台

先读 [项目约定](../../../AGENTS.md)、[正式方案第 3 节](../../../docs/refactor/design.md) 和要改的实际页面。以 [路由](../../../src/app/router.ts)、[导航](../../../src/app/navigation.ts)、[公共样式](../../../src/shared/style.css) 为准。浏览器默认 Skills 是演示版，不能据此判断桌面库存与写入流程。

## 开始和收尾

- 每次改界面先用合成数据留同场景基线。写清用户在找什么、选择什么、下一步能做什么。优先处理多余层级、读数顺序、操作距离和可用宽度，再调颜色和圆角。
- 改后必须截图并打开核对。按任务路径看首屏，随后检查局部对齐，最后操作悬停、选中、焦点、空态、异常、长文本和窄栏。对齐记录数据、选中项、语言、材质、视口与缩放，避免把状态差异当作改进。
- 下方的 Windows 三档验证适用于每次 UI 修改。报告已查看的图、命令、问题修复与仍未覆盖的证据。只生成文件或只跑构建不算视觉验收。

## 外壳和视觉语言

- 保留窗口内容区，使用共享的 200px 侧栏，手动收起或宽度 ≤960px 时为 56px。沿用 `--bar-height` 52px、`--gutter` 16–28px 和 24px 状态栏。标题、筛选、正文沿同一条线对齐。窄窗放下图标后仍保留名称、提示与键盘入口。
- 画布、侧栏、面板、浮层分别用 `--surface`、`--rail`、`--panel`、`--elevated`。保留 `light-dark()` 和浅深底色契约。层级靠字重、留白和必要的 1px 分隔。禁止重复卡片、嵌套边框、大面积装饰渐变、发光、宣传文案和成排无意义徽章。
- 绿色用于当前选择、键盘焦点、主操作、关键状态和数据重点。客户端色只标识归属，图表系列沿用公共映射。状态同时给文字。一个操作区只突出一个主动作，普通偏好用中性样式，危险操作保留影响说明和确认。
- 使用 Segoe UI Variable Text、Segoe UI、微软雅黑 UI，路径和源码用等宽字体。数字使用等宽数字。文字层级沿用 12/13/14/18px，次指标 22px、主指标 32px。禁止小于 12px 掩盖拥挤。Lucide 功能图标优先 14/16/20px，图标按钮命中区至少 24×24。保留 [品牌图形](../../../src/shared/deck.svg)。
- 间距沿用 4/8/12/16/24/32/48px。微控件、普通控件、菜单、对话框圆角依次为 4/6/8/12px。阴影限浮层。只给真正的开关使用胶囊轨道。

## 页面约定

| 工作区 | 交付时应能直接验证 |
|---|---|
| 总览 | 今日 Token 是主读数，趋势图可选日，下方分布跟随选中日期。右侧放额度、资源和需关注项，窄窗下移。1280×800 常规数据首屏完整。核对十位数、零、无记录、缺列和过期额度，区分异常资源数与需关注数。 |
| Skills、Plugins、MCP、托管库、操作历史 | 使用 [SplitView](../../../src/shared/SplitView.vue) 的固定导航、密集列表、常驻详情。保留 292px 默认列表、184px 下限、8px 分隔区和 220px 详情下限。首行可搜索，常用筛选靠前。列表用两行表达名称和来源或摘要，详情展示证据、动作、关联和可展开路径。对比与恢复显示两端、变更和准确版本。 |
| 指令、模板、项目文档 | 分开静态推断、磁盘快照、配置启用和运行时加载。预览仅使用受控本地内容。保留外部只读、字节上限、版本核对、编辑草稿和保存前差异。窄窗允许列表与预览上下排列。 |
| 客户端、项目 | 实例、来源、额度和项目操作按列对齐。已有记录时折叠登记表单。项目名进入工作空间，关联导航保留项目 ID 与用量根路径各自的语义。 |
| 用量、会话 | 日期范围、UTC 边界和生效筛选可查。趋势图按钮透明无边框，网格线可见。表头与分组列在滚动中保持可辨认，名称左对齐、数字右对齐。会话列表和详情独立滚动。指标切换留在内容之前，区分完整会话、筛选范围、实测、估算与不可用。 |
| 设置、搜索、托盘 | 设置正文上限 760px，目录定位时检查最后一项和反向 Tab。Ctrl+K 空输入可跳页，输入文字查资源；Esc 回到原控件，取消离开保留草稿。380×480 浮窗固定标题、今日用量及底部操作，额度区域独立滚动。 |

## 材质、键盘和可访问性

- 液态玻璃默认关闭。材质只影响绘制，使用 `style.css` 中受降低透明度和强制颜色媒体条件保护的 `[data-material=glass]` 规则。底板轻染色，工具栏和弹窗可模糊，阅读区与表格保持清晰。不要覆盖尺寸、间距、布局、吸顶位置、滚动与裁切。不要在 scoped 样式中用 `:global(html[data-material=glass]) .xxx`。切换后核对布局坐标、文字对比和可滚动高度。
- 复用 [菜单焦点处理](../../../src/shared/menu.ts)。Tab 和 Shift+Tab 移出菜单即收起，Esc 返回触发器。拖动分栏后用 Home、End 和方向键检查两个极限。操作栏换行时避免吸顶挡住焦点，检查聚焦控件中心实际命中的元素。
- 图标按钮有可访问名称，输入有标签，焦点可见，状态和错误可读。水平滚动仅留给需要它的表格、代码等局部区域。检查普通文本对比度、强制颜色、减少动效和透明度设置。

## 截图与复验

在仓库 `work/<本轮>/` 中放入当前 `src` 和 `src-tauri` 的隔离副本。按 [工程工具链](../../../docs/refactor/toolchain.md) 准备环境，生成物只写隔离目录。先在副本 `src` 运行以下命令，前一步失败先处理失败。

```powershell
npm.cmd ci
npm.cmd run build
npm.cmd run test
$env:NO_PROXY = '127.0.0.1,localhost'
npm.cmd run test:e2e -- --workers=2
```

- 在 `test-results/playwright` 查看 [工作台用例](../../../src/tests/e2e/workbench.spec.ts)、[P1 基线](../../../src/tests/e2e/p1.spec.ts) 和 [项目文档](../../../src/tests/e2e/project-documents.spec.ts)。Edge 合成 IPC 验证三档 DPR、页面几何、键盘与材质。保留浏览器演示页字号 ≤5 档、最大最小比 ≤2、图标 ≤3 档的约束。
- Windows 每轮核对 100%、125%、150%。在副本 `src-tauri` 设置 `$env:CARGO_TARGET_DIR = Join-Path (Resolve-Path ..) 'target'`，运行 `cargo.exe build --offline --locked`。回副本 `src` 运行 `node ../../../.agents/skills/agentdeck-ui-design/scripts/webview.mjs`。该[脚本](scripts/webview.mjs)在新建的 `ui-webview-*` 下使用隔离调试程序与合成配置，记录实际 DPR、CSS 视口和 11 页截图。不要传入正式程序、现有配置或用户资料。
- 改动相关页覆盖中文和英文、浅色和深色、普通和玻璃。核对 1280×800、1440×900、1920×1080、960/961px 断点、800×600。对照改前改后，检查最窄详情栏、长路径、错误和选中状态。涉及浮窗时单独核对浮窗。
- 区分 Edge 模拟 IPC、Windows WebView2 进程级缩放、系统显示缩放和实际托盘点击。缺少哪一层就明确写出，不自行更改用户全局显示设置。

## 设计参考

按问题查阅即可，无需安装第三方钩子。[Linear](https://linear.app/now/how-we-redesigned-the-linear-ui) 用于导航密度与对齐，[Raycast](https://developers.raycast.com/api-reference/user-interface/list) 用于列表筛选和键盘操作，[GitHub Desktop](https://docs.github.com/en/desktop/overview/getting-started-with-github-desktop) 用于选择与差异，[Windows 材质](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/materials) 用于层次。[CC Switch](https://github.com/farion1231/cc-switch) 和 [CodexBar](https://github.com/steipete/CodexBar) 是多客户端管理和额度摘要的同类参考。评审、减法、验收可分别借鉴 [Impeccable](https://github.com/pbakaus/impeccable)、[minimalist-ui](https://github.com/Leonxlnx/taste-skill-classics/blob/main/skills/minimalist-skill/SKILL.md) 和 [Vercel Guidelines](https://github.com/vercel-labs/agent-skills/tree/main/skills/web-design-guidelines)，以项目契约和实际截图裁决。
