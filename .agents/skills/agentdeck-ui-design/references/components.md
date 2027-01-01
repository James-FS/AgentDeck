# 桌面外壳与控件

## 外壳和视觉语言

- 保留窗口内容区，使用共享的 200px 侧栏，手动收起或宽度 ≤960px 时为 56px。沿用 `--bar-height` 52px 和 `--gutter` 16–28px。标题、筛选、正文沿同一条线对齐。主内容区延伸到窗口底边。
- 主窗口采用一体化标题栏。品牌只出现一次，应用图标、托盘和侧栏沿用同一叠片图形。外层工具栏右侧给 [WindowActions](../../../../src/app/WindowActions.vue) 预留 `--caption-width` 和间隔。分栏缩至 220px 时实测插件对比、MCP 编辑、历史详情标题，不允许文字或图标进入窗口按钮区域。托盘浮窗不显示主窗口控件。
- 标题空白和品牌区可拖动及双击还原。点击按钮、表单或可选路径时不拖动，关闭通过原生请求触发草稿保护。桌面验证覆盖最小化、还原、双击、取消关闭保留草稿。实际拖动、贴靠和系统悬停菜单分别记录验证范围。
- 采集状态固定在侧栏底部，常规状态下不加通栏页脚。通过点击或 Enter 查看扫描时间、用量刷新时间和进度，Esc 收起并保留焦点。异常直接提示。测试暂停、读取失败、恢复、折叠侧栏和窄窗，状态失效时不可沿用旧的运行中提示。
- 画布、侧栏、面板、浮层分别用 `--surface`、`--rail`、`--panel`、`--elevated`。保留 `light-dark()` 和浅深底色契约。层级优先用字重、留白和必要的 1px 分隔。重复卡片、嵌套边框、大面积装饰渐变、发光、宣传文案和成排无意义徽章通常会妨碍扫描，按正式设计第 3.1 节与已批准材质决策处理，不以这些外观特征单独判定界面好坏。
- 窗口用黑白灰建立层级。选中项用中性底、字重或下划线，键盘焦点用高对比轮廓，主按钮深底浅字，深色主题反转。绿色主要用于图表、在线状态和增量差异。状态同时给文字。不同客户端和多系列图保留必要的分类色。每个任务区通常突出当前最有价值的动作；多个同级操作合理时保持其清晰可辨。危险操作仍按既有契约保留影响说明和确认。
- 使用 Segoe UI Variable Text、Segoe UI、微软雅黑 UI，路径和源码用等宽字体，数据用等宽数字。正文和说明参考 12/13/14/18px，次指标约 22px，总览与用量分析主读数可放大至 48px。长数字优先调整布局，不截断精确值。图标参考 14/16/20px，命中区至少 24×24。沿用黑白[叠片图标](../../../../src/shared/deck.svg)。
- 间距参考 4/8/12/16/24/32/48px，控件和浮层圆角参考 4/8/10/12px，柱图等小元素沿用对应语义 Token。优先参考同场景实图，允许为操作层级和可用宽度调整。普通模式采用平面控件，液态玻璃可用圆形、胶囊和轻投影表达交互。

### 公共控件速查

新增页面优先复用下列样式类与组件；普通按钮通常无需另包 Vue 组件，玻璃状态优先共享控件类和语义状态，确有特殊平台或交互行为时说明差异：

| 场景 | 用法 | 说明 |
|---|---|---|
| 主操作按钮 | `button.primary` | 深底浅字（深色反转），通常突出最重要的动作 |
| 次级/默认按钮 | 原生 `button` 或 `.toolbar-button` | 1px `--line-strong` 边框，30px 最小高 |
| 低强调/图标按钮 | `.ghost` | 透明底边框，悬停显 `--hover` |
| 危险操作按钮 | `button.destructive` | `--danger` 文字与确认提示 |
| 独立玻璃控件 | `.control` | 给新增的独立按钮或 `<summary>` 启用玻璃圆角（`--r-md`）与轻投影 |
| 互斥切换 | `.segmented`（双项加 `.pair`） | 使用 `aria-pressed="true"`，玻璃模式使用 `--r-pill` |
| 搜索框 | [SearchField](../../../../src/shared/SearchField.vue)（`.search-field`） | 统一图标、清空按钮、`aria-label`、焦点和玻璃圆角（`--r-md`） |
| 离散值选择 | [DeckSelect](../../../../src/shared/DeckSelect.vue) | 复用键盘与主题控件；保留 `null`、空字符串等业务值区别。长列表/可输入搜索时评估合适的交互，日期等原生专用控件按用途保留 |

## 材质、键盘和可访问性

- 液态玻璃默认关闭。在设置的「外观」区切换材质和主题，偏好应用于总览等页面。用 `style.css` 中受降低透明度和强制颜色媒体条件保护的 `[data-material=glass]` 规则，给独立按钮、导航选中项和分段选择器加亮边、轻阴影和按压反馈。列表行、趋势图命中区、阅读区和窗口系统按钮保持清晰平整。仅改变绘制，切换后核对布局坐标、文字对比和滚动高度。避免在 scoped 样式中用 `:global(html[data-material=glass]) .xxx`。参见[外观回归](../../../../src/tests/e2e/appearance.spec.ts)。
- 复用 [菜单焦点处理](../../../../src/shared/menu.ts)。Tab 和 Shift+Tab 移出菜单即收起，Esc 返回触发器。拖动分栏后用 Home、End 和方向键检查两个极限。操作栏换行时避免吸顶挡住焦点，检查聚焦控件中心实际命中的元素。
- 图标按钮有可访问名称，输入有标签，焦点可见，状态和错误可读。水平滚动仅留给需要它的表格、代码等局部区域。检查普通文本对比度、强制颜色、减少动效和透明度设置。

## 设计参考

按问题查阅即可，无需安装第三方钩子。[Linear](https://linear.app/now/how-we-redesigned-the-linear-ui) 用于导航密度与对齐，[Raycast](https://developers.raycast.com/api-reference/user-interface/list) 用于列表筛选和键盘操作，[GitHub Desktop](https://docs.github.com/en/desktop/overview/getting-started-with-github-desktop) 用于选择与差异，[Windows 材质](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/materials) 用于层次。[CC Switch](https://github.com/farion1231/cc-switch) 和 [CodexBar](https://github.com/steipete/CodexBar) 是多客户端管理和额度摘要的同类参考。方法论来源：[Impeccable](https://github.com/pbakaus/impeccable)（Operate/Critique/Polish）、[pstack](https://github.com/cursor/plugins/tree/main/pstack)（原型/减法/结构化约束）、[Vercel Guidelines](https://github.com/vercel-labs/agent-skills/tree/main/skills/web-design-guidelines) 与 [Anthropic Frontend Design](https://github.com/anthropics/skills/tree/main/skills/frontend-design)，以 AgentDeck 契约和实际截图裁决。
