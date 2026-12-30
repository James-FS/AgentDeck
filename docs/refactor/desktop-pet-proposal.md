# 第一个 AgentDeck 插件 · 桌宠「栗子」

> 方案评审稿 · 基于 AgentDeck main / 3ed3bf8。延续[通用插件方案](extension-center-proposal.md)，本次只提议一个可独立开发的本地插件。角色、名称、尺寸和时长均为建议值。

**Codex 开始一轮任务，栗子低头敲键盘。收到完成事件，它跳一下，随后安静坐回去。鼠标移上去能读到今天的 Token，移开后桌面只剩一只小熊猫。** 第一版先把这段体验做好。

![小熊猫栗子的五个动作概念，从左到右为待机、工作、庆祝、打盹和招手](assets/chestnut-poses.png)

上图为原创静态概念稿，仅用于确定形象与动作。正式制作时统一尾巴朝向、脚底锚点和像素网格，逐帧绘制透明素材。

## 1. 看过 TokenTracker 后，哪些值得做

参考 [xiufengsun/TokenTracker v1.5.75](https://github.com/xiufengsun/TokenTracker/commit/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4) 的 Windows 实现及[官方预览图](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/docs/screenshots/pet.png)。下表来自源码和截图，未安装或运行其客户端。

| 观察到的功能 | 它怎么实现 | 栗子第一版 |
| --- | --- | --- |
| 桌面只有角色，能拖走，不抢当前窗口焦点 | [Windows 窗口](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/TokenTrackerWin/PetWindow.cs#L114-L165)采用透明置顶的 WPF + WebView2，原生层[用角色附近的矩形区判断点击](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/TokenTrackerWin/PetWindow.cs#L188-L224)，隐藏时[释放 WebView2](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/TokenTrackerWin/PetWindow.cs#L490-L521) | 独立透明小窗，记住位置。角色可点，气泡和外围留白允许点击下层应用。隐藏即释放 |
| 单击、拖动和悬停各有反馈 | [页面交互](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/dashboard/src/pet.jsx#L875-L941)按移动距离区分点击与拖动，点击轮换动作和短句。[悬停气泡](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/dashboard/src/pet.jsx#L943-L997)展示用量、费用与额度 | 单击招手，拖动不触发招手，悬停只读今日 Token 和任务状态 |
| 角色跟随活动变化 | [用量和连接由宿主提供](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/dashboard/src/pet.jsx#L604-L625)，另有[每两秒读取的 Claude Code 活动](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/dashboard/src/pet.jsx#L687-L718)。结合[状态优先级](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/dashboard/src/pet.jsx#L818-L873)切换忙碌、等待、休息等姿态 | 复用本机采集。只依据明确的任务事件做工作和庆祝动作 |
| 小动作让角色有个性 | [空闲动作](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/dashboard/src/lib/pet-personality.js#L31-L65)参考当天用量、模型数和连续天数。[图集播放器](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/dashboard/src/ui/foundation/PetAtlasAnimated.jsx#L60-L113)按动作和帧切换，并考虑减少动效 | 一只原创角色、五个动作。用插件自己的透明像素图集，减少动效时显示对应静态姿态 |
| 个性化与桌面管理 | [右键菜单](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/TokenTrackerWin/TrayApplicationContext.cs#L137-L175)可打开仪表盘、同步、换角色、改大小、关闭。另有[靠边收起](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/TokenTrackerWin/PetWindow.cs#L1293-L1335)、[社区导入与 16 向转头](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/README.md#L220-L222) | 右键只留隐藏和重置位置。靠边收起、大小档位、换肤、导入、全局跟随以后再评估 |

另外，TokenTracker Windows 端会[检测全局打字活动](https://github.com/xiufengsun/TokenTracker/blob/a556ab3fd61ed6d1790d388d1c918d5fa1e364f4/TokenTrackerWin/PetWindow.cs#L715-L760)来驱动动画。第一版不需要全局键鼠监听、客户端 Hook、独立 HTTP 服务、联网、对话内容或新的用量采集。

## 2. 用户怎样和栗子相处

- **叫出来**　启用本地插件后，用 Ctrl+K 搜「显示栗子」。首次出现在当前屏幕工作区右下角，角色宽约 80 个逻辑像素，避让任务栏。重复执行只显示同一个窗口，静默自启动不弹出桌宠。
- **看一眼**　悬停约 250 毫秒，角色上方显示两行小气泡，例如「今日 94,600 Token」和「执行中」。移开收起。气泡贴近屏幕上沿时放在下方，不能挤压角色或挡住鼠标。无记录、已记录的 0 和读取失败分别呈现。
- **摸一下**　单击招手约 1 秒。按住拖过 6 个逻辑像素后改为原生拖动，松手记位置。副屏移除或缩放改变时由宿主将窗口放回可见工作区。
- **收起来**　右键可隐藏或重置位置，也能从宿主的扩展管理入口直接关闭。关闭主窗口后，用户已打开的桌宠可以继续显示。隐藏、停用或退出时释放相应视图与订阅。保留托盘左键的用量浮窗和右键菜单。

### 动作如何切换

| 场景 | 画面 | 何时结束 |
| --- | --- | --- |
| 平时 | 坐着，偶尔眨眼、摆尾 | 连续 5 分钟没有任务活动或本地互动后打盹 |
| 有执行依据 | 低头敲小键盘 | 最后一个有执行依据的会话结束、中止或超过活动时限 |
| 新收到明确的完成事件 | 开心跳一次，约 1.2 秒 | 播完回到当前状态。仍有其他任务执行时保持工作，不排队补播 |
| 空闲或采集暂停 | 蜷起尾巴睡觉 | 交互或新活动唤醒。暂停期间气泡标明「采集已暂停」 |
| 用户单击 | 举爪回应 | 播完按最新状态恢复。拖动不触发 |

只收到 Token 记录的客户端会更新数字，不据此判断任务开始或结束。中止时不庆祝。完成只代表一轮结束，不声称任务成功。采集失败时停止工作动画，悬停明确显示「状态不可用」。不为错误另做一套角色素材。

例如，两个任务同时执行时，栗子一直敲键盘。第一个任务完成，第二个还在执行，栗子继续工作。如果第二个任务中止，栗子直接坐下。如果第二个任务正常结束，栗子只跳一次。

## 3. 它怎样成为第一个独立插件

当前工程已有用量统计、实时监控和托盘窗口。[插件 SDK 和加载器](extension-center-proposal.md)仍是提案。第一版只打通本地加载、命令、浮窗和一个只读数据接口，不等在线市场。建议把作者项目放在仓库根目录的 `extensions/chestnut/`，可独立构建。

```text
extensions/chestnut/
  manifest.json       声明命令、浮窗与权限
  src/main.ts         处理显示命令和页面的摘要请求
  src/state.ts        根据活动和交互选择动作
  ui/index.html       角色与气泡
  ui/poses.png        插件私有的透明图集
  preview/            开发者用合成事件预览，发布时排除
```

构建后 `src/main.ts` 输出为 `main.js`。建议的清单如下。沿用通用提案的草案版本 1.0，以下新增能力随首个 SDK 一并评审。

```json
{
  "id": "agentdeck.chestnut",
  "name": "栗子",
  "version": "0.1.0",
  "apiVersion": "1.0",
  "main": "main.js",
  "contributes": {
    "commands": { "show": { "title": "显示栗子" } },
    "views": {
      "buddy": { "surface": "overlay", "entry": "ui/index.html" }
    }
  },
  "permissions": { "activity.summary": true }
}
```

**宿主负责窗口和授权。** 每个浮窗按「插件 ID、视图 ID」管理。提供独立显示、透明置顶、可交互矩形、拖动、位置记忆和关闭。用户能看到「显示桌面浮窗」「读取今日用量与任务活动摘要」两项能力。使用已验证的本地包，隔离页面和主窗口，不向插件暴露 Tauri 命令。托盘与实时监控现已共用[快捷面板](../../src-tauri/src/desktop/tray.rs)。桌宠另开通用浮窗，保留快捷面板的置顶、自动收起和失焦关闭规则。

**插件负责角色和体验。** `show` 调用 `ctx.views.open("buddy", null)`。插件决定角色、动作、文案、时长和布局。宿主没有宠物类型、角色枚举、动画行号或专用命令。新增一个悬浮时钟时，沿用相同窗口能力。

### 只公开一份活动摘要

建议补充 `ctx.activity.summary()` 和视图可订阅的 `activity.summaryChanged` 变化通知。前者返回以下数据，后者不带会话内容。两者都检查同一项授权。

```ts
type ActivitySummary = {
  asOfMs: number
  localDay: string
  today: { state: "known", tokens: number } | { state: "empty" | "unavailable" }
  collection: "ready" | "paused" | "unavailable"
  task: "active" | "unconfirmed" | "quiet"
  lastCompletedAtMs: number | null
}
```

1. 视图打开时先订阅变化，再向自己的 `main.js` 请求快照。收到通知后重新读取，关闭视图时取消订阅。角色只在本地播放动画，无需按帧调用 Rust。宿主在活动过期、跨本地日、采集状态或用量变化时通知，避免每秒查询数据库。
2. 今日数字沿用[总览与托盘的本地日汇总](../../src-tauri/src/desktop/summary.rs)和[四项 Token 口径](../../src/features/overview/useSummary.ts)。仅提供汇总，屏蔽项目、路径、模型、账户、会话 ID 和原始日志。自动采集暂停时不沿用「执行中」。
3. [Codex 适配器](../../src-tauri/src/agents/codex/usage.rs)可识别开始、完成和中止。[实时监控](../../src/features/usage/useMonitor.ts)对有开始记录的会话按最近活动判断，满 60 秒未再更新且未见结束时，显示「未见结束」。宿主复用相同判断。有任一活跃会话即用 `active`，否则有未见结束的会话用 `unconfirmed`，其余为 `quiet`。未见结束时停止敲键盘。
4. [实时监控快照](../../src-tauri/src/usage/live.rs)也可能从已保存的完整轮次推得完成状态，不能直接拿来播放庆祝。只从[采集到的明确完成事件](../../src-tauri/src/desktop/mod.rs)取时间。首次打开、恢复采集和故障恢复时只建立基线。仅在连续正常观察期间，完成时间落在「上一份快照之后、本次快照时刻及以前」且没有其他活跃任务时播放一次。重复通知、补录、用量增加、跨日或超时都不触发庆祝。这个规则可能略过延迟写入的完成事件，不能把动画用作任务完成通知。

## 4. 推荐开发顺序

| 顺序 | 交付 | 验收重点 |
| --- | --- | --- |
| 1 · 先做角色预览 | 独立浏览器预览页，按钮模拟待机、开始、完成、中止、暂停和点击 | 不安装 AgentDeck 也能调五个动作、帧间隔和气泡。预览明确使用合成数据 |
| 2 · 打通本地插件 | 在隔离开发环境加载包，注册命令，打开通用浮窗 | 重复打开只有一个实例，拖动后不误触，透明区域点穿，不抢焦点，隐藏后释放。换成无关的时钟测试包时宿主零改动 |
| 3 · 接入真实契约 | 用合成客户端记录走现有采集、摘要、授权和变化通知 | 与总览数字相同。并发、重复事件、暂停、跨日和断流都符合上表。停用后不再收到更新 |
| 4 · 验证桌面表现 | Windows 100%、125%、150% 检查单屏与副屏，区分 Edge 预览、WebView2 进程和系统缩放证据 | 比较未启用、可见、打盹、隐藏四种状态的内存、空闲 CPU 和 WebView2 进程数。关主窗后可隐藏，退出后无残留 |

最先验证的风险是 **Windows 透明区域能否点击到背后的编辑器，以及隐藏后能否释放渲染资源**。这两点通过后再精修动画。第一版不增加在线市场、换肤平台或模型服务。

**提案校验**　清单示例通过 JSON 解析，活动摘要通过 TypeScript 5.9.3 严格检查。用 16 组合成快照在内存中推演了动作选择，覆盖并发、中止、重复、补录、暂停、异常和重新打开。尚未构建插件、制作逐帧图集或在 Windows 实测桌面交互。

本稿对应[正式方案](design.md) F30、F32、F49、F50、F52，沿用 D2、D15–D17、D35、D37。D29 的市场建设单独决策。按 D39、D49，本地动态插件、只读摘要和用户主动开启的独立浮窗进入实现前需确认范围，关键契约须独立审查。本文不变更正式方案或验收状态。

<details>
<summary>概念图生成记录</summary>

使用内置 imagegen 生成[五个动作的概念稿](assets/chestnut-poses.png)。最终提示词如下。

> 原创像素角色设计稿。超宽横向画幅，约 3:1。浅暖白纯色底，一横排五个等宽位置，每个位置各画同一只小熊猫的一种姿态，角色完整、等比例、有留白，不要文字、边框或分割线。它叫栗子，圆耳朵、栗红色毛、奶油白眉斑和脸颊、深棕短爪、蓬松环纹尾巴，围一条松绿色小三角巾。统一的正面略转四分之三视角。轮廓结实，有限色阶，清晰方形像素簇，适合缩到 80 像素。五个动作从左到右依次为：安静坐着睁眼，低头用两爪敲小键盘，开心闭眼跃起旁边有两颗金色小星星，蜷着尾巴熟睡，微笑举起一只爪子向人招手。角色下方仅有很小的像素落影。只画这五个姿态，避免场景、商标和任何现成角色。

</details>
