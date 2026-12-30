# AgentDeck 通用插件接口与扩展中心提案

> 产品评审稿 · 2026-12-29 · 基于 main / 68aef77 的工作树。替代上一版按桌宠、新闻划分扩展包的提议。尚未批准、排期或实施，不改变[正式方案](design.md)及 P7 验收范围。

## 1. 先定一个验收标准

**冻结 AgentDeck 安装包后，第三方开发者仍能独立写出一个此前没人想到的功能，在用户已有的 AgentDeck 上安装、运行、更新和卸载。** 作者可以写逻辑、设计界面、选择依赖和发布版本。主程序提供通用入口、运行环境和受权限约束的能力。

例如用户给同一版 AgentDeck 装了以下四个插件。表中的业务均由插件实现。

| 插件 | 如何进入 | 作者自己实现 | 复用宿主能力 |
| --- | --- | --- | --- |
| 桌宠 | 命令打开透明浮窗 | Canvas 动画、状态机、点击互动、换装 | 浮窗、私有存储 |
| 资讯阅读器 | 命令打开面板 | 收录哪些站点、解析 RSS 或 JSON、去重、摘要布局 | 面板、授权联网、私有存储 |
| 专注计时 | 命令启动，时间到达时唤醒 | 时长、轮次、统计、提醒文案 | 定时唤醒、通知，可选浮窗 |
| 离线文本工具 | 命令打开面板 | 用户粘贴文本后，执行自定义的解析、去重和转换 | 面板，无需联网或文件权限 |

**什么时候需要改主程序？** 现有能力覆盖的算法、数据格式、页面、动画、公开 HTTPS 数据源和插件命令都可以在包内演进。若要读剪贴板、注册系统全局快捷键或取得尚未公开的 AgentDeck 数据，才需要新增或扩展宿主能力。例如为翻译工具增加用户授权的剪贴板读取后，其他插件也可以申请这项能力。翻译规则和词库仍归作者维护。

## 2. 三个接口各管一件事

| 接口 | 由谁定义 | 稳定边界 |
| --- | --- | --- |
| 清单 `manifest.json` | AgentDeck 定义格式，作者填写 | 有哪些命令、哪些视图、需要哪些权限。宿主只读清单即可完成注册 |
| 插件 SDK | AgentDeck 定义版本化方法，作者按需调用 | 存储、时间、通知、网络、视图，以及明确开放的只读数据。宿主实现可替换 |
| 插件私有消息 | 每个插件的作者自行定义 | 自己的 UI 和逻辑交换 JSON。新增「换装」「切换订阅源」等操作，主程序完全不解读业务字段 |

```text
用户点击命令 / 定时到达 / 插件页面发出请求
                  ↓
AgentDeck 按安装记录找到插件和入口，按需启动
                  ↓
插件 main.js  ←── 私有消息 ──→  插件自己的 HTML / CSS / JS
       ↓ SDK 调用
Rust 校验调用者、权限和参数 → 窗口、存储、网络、通知、只读数据
```

允许一个插件贡献多个命令和多个视图，也允许无界面的命令。面板与浮窗是宿主放置界面的方式。作者自己选择 Vue、React 或原生 HTML，在包内带齐依赖。市场分类只用于搜索，增加「效率」「开发工具」等标签不影响宿主调度。

## 3. 开发者怎么写

以专注计时为例。发布包只有清单、打包后的单个逻辑入口 `main.js`，以及作者自己的 `ui/` 静态资源。开发者在本地用 TypeScript 或 JavaScript 编写，用户端无需安装 Node.js 或运行 npm 安装脚本。

### 3.1 清单声明入口

```json
{
  "id": "lin.focus",
  "name": "专注计时",
  "version": "1.0.0",
  "apiVersion": "1.0",
  "main": "main.js",
  "contributes": {
    "commands": {
      "start": { "title": "开始专注 25 分钟" }
    },
    "views": {
      "clock": { "surface": "overlay", "entry": "ui/clock.html" }
    }
  },
  "permissions": { "alarms": true, "notifications": true }
}
```

宿主从清单生成 Ctrl+K 的「开始专注 25 分钟」入口和权限说明。浮窗权限从 `surface: "overlay"` 直接生成。联网时另声明 `permissions.network`，列出具体 HTTPS 来源。仅有命令和普通面板的离线工具可用空权限对象。

### 3.2 插件代码实现业务

下列类型是拟议的 `@agentdeck/sdk` 接口节选，供讨论和校验示例，尚未发布。SDK 由运行环境注入，插件无需引入 AgentDeck 的内部代码。

```ts
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json }

export interface Context {
  views: { open(viewId: string, initial: Json): Promise<void> }
  storage: { read(key: string): Promise<Json | undefined>, write(key: string, value: Json): Promise<void> }
  alarms: { set(key: string, atMs: number): Promise<void>, cancel(key: string): Promise<void> }
  notifications: { show(text: string): Promise<void> }
  net: { getText(url: string): Promise<string> }
}

export interface Extension {
  commands: Record<string, (ctx: Context) => Promise<void>>
  onAlarm?(ctx: Context, key: string): Promise<void>
  onRequest?(ctx: Context, viewId: string, request: Json): Promise<Json>
}
```

```ts
import type { Extension } from "@agentdeck/sdk"

export default {
  commands: {
    async start(ctx) {
      const endsAt = Date.now() + 25 * 60_000
      await ctx.alarms.set("finish", endsAt)
      await ctx.views.open("clock", { endsAt })
    }
  },
  async onAlarm(ctx, key) {
    if (key === "finish") {
      await ctx.notifications.show("本轮专注结束，休息一下")
    }
  }
} satisfies Extension
```

时长、文案、界面布局都在插件里。浮窗拿到结束时间后自行绘制倒计时，无需每秒调用 Rust。关闭浮窗后，宿主仍持有定时任务，到时再唤醒插件。两次调用独立生效，如果浮窗创建失败，已设置的提醒仍有效，错误应如实显示。需要不同语义时由插件决定是否取消提醒。

### 3.3 插件自行定义页面操作

例如文本工具的作者提供一个面板 `editor`，按钮发送 `view.request({ op: "uniqueLines", text })`。宿主将消息交给同一个包的 `onRequest`。下面的代码对输入去重，之后改成 CSV 对比或日志格式化，只更新这个包即可。

```json
{
  "id": "mei.text",
  "name": "离线文本工具",
  "version": "1.0.0",
  "apiVersion": "1.0",
  "main": "main.js",
  "contributes": {
    "commands": { "open": { "title": "打开文本工具" } },
    "views": { "editor": { "surface": "panel", "entry": "ui/editor.html" } }
  },
  "permissions": {}
}
```

```ts
import type { Extension } from "@agentdeck/sdk"

export default {
  commands: {
    async open(ctx) {
      await ctx.views.open("editor", null)
    }
  },
  async onRequest(_ctx, _viewId, request) {
    if (typeof request !== "object" || request === null || Array.isArray(request)
        || request.op !== "uniqueLines" || typeof request.text !== "string") {
      throw new Error("需要一段可去重的文本")
    }
    return [...new Set(request.text.split(/\r?\n/))].join("\n")
  }
} satisfies Extension
```

视图只拿到 `view.initial` 和 `view.request(payload)`。消息中的 `op` 由作者解释，不能拼接成宿主方法名。即使两个作者都叫自己的命令 `open`、页面 `editor`、存储键 `settings`，宿主仍按安装身份隔离。

### 3.4 第三个功能不需要界面

版本变化提醒插件注册一个「检查版本」命令，局部 ID 同样可用 `open`。声明 `"permissions": { "network": ["https://releases.example.org"], "notifications": true }`。用户运行命令时，它从约定的纯文本源读取版本，首次只记住版本，此后有变化才通知。

```ts
import type { Extension } from "@agentdeck/sdk"
export default {
  commands: {
    async open(ctx) {
      const tag = (await ctx.net.getText("https://releases.example.org/stable.txt")).trim()
      const previous = await ctx.storage.read("tag")
      if (previous !== undefined && tag !== previous) {
        await ctx.notifications.show("新版本 " + tag)
      }
      await ctx.storage.write("tag", tag)
    }
  }
} satisfies Extension
```

这里的示例地址仅作占位。把版本号换成构建状态，改为只在构建失败时通知，也只涉及插件代码。

## 4. 宿主承诺什么

### 4.1 动态注册和生命周期

1. **安装时只校验包和读取清单。** ID 由发布者与包名组成，注册项以「插件 ID、局部 ID」定位。清单中的入口指向已校验的包内文件。预览、安装、搜索命令时不执行插件代码。
2. **启用时注册，触发时加载。** Ctrl+K 读取已启用命令的标题，选中后才启动对应逻辑。运行时按清单的命令 ID 找导出函数，缺少处理函数就明确报错。已有定时任务到期、已打开的页面发请求也可以唤醒逻辑。无需每个插件都随应用启动。
3. **任务完成后可以释放逻辑进程。** 持久状态写入插件私有存储。打开的视图持有自身页面状态。定时任务由 Rust 保存，按插件和键设置一次性提醒，同键覆盖，仅在 AgentDeck 运行期间有效。系统休眠时不承诺准点，恢复后对过期任务触发一次。
4. **停用、更新或卸载时回收宿主资源。** 先阻止新调用并使旧会话失效，再取消其任务、关闭视图、停止运行环境。迟到的结果不能写入新版本。停用保留私有数据，卸载前说明将清理的内容。不把清理寄托于插件自觉退出。

### 4.2 能力和数据边界

| 能力 | 授权范围 | 宿主能验证的规则 |
| --- | --- | --- |
| `views.open` | 本包声明的 `panel` 或 `overlay` | 只按视图 ID 打开包内页面。浮窗另行提示，用户始终可以从宿主关闭 |
| `storage.read/write` | 本包私有空间 | 身份由宿主绑定，插件不传目录、数据库名或其他插件 ID。有容量上限 |
| `alarms.set/cancel`、`notifications.show` | 清单声明并获得对应授权 | 定时任务有归属和上限，通知显示真实发送插件 |
| `net.getText` | 例如 `"network": ["https://news.example.org"]` | 按来源授权，仅 HTTPS GET。限制目标公网地址、重定向、响应大小和超时，不携带用户凭据 |
| AgentDeck 只读数据 | 单独评审，按业务需要新增 | 例如 `usage.today()` 仅给本地日期、今日汇总和更新时间。沿用现有统计口径，不暴露数据库、项目路径或完整会话 |

上表前四项覆盖本稿示例。最后一项说明将来如何开放业务能力，不提前发布整套内部 API。若同一插件同时请求读取用量和联网，需明确展示数据可能发往哪些站点。禁用网络无法靠删掉 SDK 方法实现，还需限制插件页面自身的网络通道。

**插件如何与 AgentDeck 联动？** 以用量看板为例。需要联动时，可公开一条只表示「汇总已变」的通知，已授权的面板首次打开时主动查询快照，后续收到通知再读取。宿主在内部把现有的 [UsageUpdated](../../src-tauri/src/desktop/mod.rs) 转成公开通知，不把包含来源标识的内部事件直接广播给插件。这样更换采集方式无需作者重写看板。

### 4.3 通信与版本

- 插件只依赖公开 SDK。宿主内部采用异步请求与响应，示意为 `{"jsonrpc":"2.0","id":7,"method":"storage.read","params":{"key":"settings"}}`。请求 ID 关联结果，插件身份和版本由宿主从受控通道确定。协议可参考 [JSON-RPC 2.0](https://www.jsonrpc.org/specification)。
- Rust 只分发已发布的 SDK 方法。每次调用都按安装身份、实际授权和参数范围执行。传入任意 Tauri 命令名、文件路径或数据库查询无效。权限不足、参数非法、资源超限和执行超时给出稳定错误类别，便于插件向用户解释失败。
- `version` 标识插件版本，`apiVersion` 指所需的最低 SDK 主次版本，与 AgentDeck 应用版本分开。同一主版本内只做向后兼容的增量。宿主 1.2 可装要求 1.0 的包，不能装要求 1.3 或 2.0 的包。兼容性在安装和更新前判断。
- 按 D37 从 Rust 定义公开通信类型并生成独立 SDK 类型。SDK 包只包含公开接口和必要的消息封装。现有 [bindings.ts](../../src/generated/bindings.ts) 对应应用内部命令，不能直接发布给插件作者。更换 SQLite 表、Vue 组件或 JS 引擎不应影响符合公开协议的插件。

## 5. 在当前技术栈上怎么落地

| 工程位置 | 一次性接入 | 今后新增插件 |
| --- | --- | --- |
| [导航](../../src/app/navigation.ts)、[路由](../../src/app/router.ts)、[全局搜索](../../src/app/GlobalSearch.vue) | 新增扩展中心、一个通用面板容器、从注册表检索插件命令的入口 | 读取新包的清单，无需在 Vue 路由表逐个登记 |
| Rust 应用内新增 `extensions` 模块 | 负责注册、版本、授权、调度和 SDK 方法。复用 [storage](../../src-tauri/src/storage/mod.rs) 与 [desktop](../../src-tauri/src/desktop/mod.rs) | 以插件 ID 和局部 ID 分派，不出现按作品名或市场分类分支的代码 |
| [现有 Commands](../../src-tauri/src/commands/mod.rs) | 给可信主界面提供列出、预览、确认、启停和执行插件命令的操作 | 插件业务留在入口脚本中，无需添加 `refresh_feeds` 或 `set_pet_visible` |
| [原生 Plugins](../../src/features/resources/Inventory.vue) | 保留 F45/F46 的原生市场、客户端和组件关系 | AgentDeck 扩展独立安装，不写 Agent 配置 |

**运行方式建议先验证 TypeScript 编译为 JavaScript、QuickJS 执行逻辑、WebView2 显示界面。** 这让作者使用常见的前端工具，逻辑侧只支持能打包的纯 JS 依赖和公开 SDK。依赖 Node.js 文件系统或原生模块的包不能直接运行。

- **逻辑进程**　每个活跃插件使用独立的受限子进程，按需启动，不常驻 Node 服务。优先验证 Windows [AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) 的权限隔离与 [QuickJS](https://bellard.org/quickjs/quickjs.html) 的内存上限、中断机制。宿主可独立终止失控插件。子进程本身不等于权限沙箱。
- **独立界面**　使用与主窗口隔离的 WebView2，按插件隔离来源和浏览器存储，只加载当前已验证包的资源。界面没有 Tauri 桥，只能向本插件逻辑发消息。限制页面导航、远程资源、直接联网和系统权限，校验消息来源。参见 [WebView2 安全指南](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/security)。
- **现有工程的关键风险**　[Tauri 官方文档](https://v2.tauri.app/security/capabilities/)说明默认注册的应用命令可被应用窗口调用。当前 [build.rs](../../src-tauri/build.rs) 和[窗口配置](../../src-tauri/tauri.conf.json) 不能作为第三方代码隔离的证据。需要原生负向验证，不能把插件 JS 动态导入主窗口或直接放进现有托盘浮窗。
- **常驻开销**　关闭主窗口仍释放主 WebView 与内嵌面板。用户主动开启的独立浮窗单独计算开销，关闭即释放。静默自启不弹插件窗口。定时任务等待期间无需保留 JS 进程。

## 6. 扩展中心只负责分发与管理

用户在「发现」搜索和预览，安装并确认权限后，在「已安装」启停、更新、卸载。各插件自己的阅读器、设置页和工具界面都由插件提供。用户也能直接通过 Ctrl+K 运行命令。

1. **先给作者可独立使用的工具。** 一份版本化 SDK、清单校验规则、可复制的命令和页面示例、仅供开发调试的本地加载入口。作者无需检出 AgentDeck 仓库，也无需先申请上架。
2. **通过公开仓库提交作品。** 参考 [Zed 的审核流程](https://zed.dev/docs/extensions/publishing/publishing-guide)。审查包内容、发布者身份、权限和来源，发布环境与投稿代码隔离。发布静态签名目录，绑定 ID、版本、API 要求、权限和文件摘要。签名证明来源与内容完整，不能替代运行隔离。
3. **更新时再次核对权限。** 例如从离线文本工具升级为联网翻译工具，要在安装前明确列出新增网站。用户拒绝则保留原版本和原授权。复用[现有更新](../../src-tauri/src/update/release.rs)的预览复核思路，校验通过后切换版本。插件不提供安装脚本。

## 7. 验证路线和决策

| 顺序 | 验收动作 | 通过标准 |
| --- | --- | --- |
| 1 · 接口 | 固定同一 SDK 和主程序，用两个独立插件，再让第三位作者选一个未预设的功能 | 只新增插件包和市场条目，主程序、路由、Rust 命令、SDK 均无改动 |
| 2 · 隔离 | 用合成数据测试同名键、跨插件消息、未授权联网、应用内部命令、卡死、停用中的请求 | 插件互不串数据，权限拒绝清晰，单个插件失败不妨碍主程序和其他插件 |
| 3 · 桌面 | 比较未装、装十个未激活、运行面板、运行浮窗、关闭后的进程、内存、CPU 和启动时间 | 未激活插件不启动逻辑进程或打开页面。按 D35 检查释放，在 Windows 100%、125%、150% 分别核对浮窗和面板 |
| 4 · 分发 | 测试安装、更新、撤权、卸载、签名异常、版本冲突及新增权限被拒 | 原生客户端不受影响，失败有明确状态，旧包不被未确认的新包覆盖 |

**本次提案已做的检查**　使用 TypeScript 5.9.3 严格模式检查同一份 SDK 类型和三个逻辑入口，用内存模拟方法调用，检查专注计时的截止时间、通知和开窗失败，文本去重及非法消息，以及版本变化提醒。连续输入合成版本 1.0.1、1.0.1、1.1.0 时只通知一次。未联网请求示例站点。检查范围限于类型和示例逻辑，尚未实现加载器、UI、权限隔离或真实分发。

建议先验证第 1、2 步，再做商店界面。技术选型由 Astra 根据样板裁定，按 D39 独立审查。

按 [正式方案](design.md) D49，实施前需确认三项范围变更。第 1、4 节需允许受限的动态插件与按需运行环境。第 3、6 节需允许用户授权的独立浮窗和插件联网。D29 需允许在线扩展目录。三者可分别决策，本稿不代表批准。

### 参考依据

- [VS Code 扩展宿主](https://code.visualstudio.com/api/advanced-topics/extension-host)和[静态贡献点](https://code.visualstudio.com/api/references/contribution-points)支持把入口注册与代码执行分开。这里把命令和视图作为首批入口。
- [Figma 的运行模型](https://developers.figma.com/docs/plugins/how-plugins-run/)和[界面消息](https://developers.figma.com/docs/plugins/creating-ui/)给出了逻辑与 UI 分开执行、交换消息的范例。这里的页面通信限于本插件。
- [Chrome 扩展生命周期](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle)和[定时唤醒](https://developer.chrome.com/docs/extensions/reference/api/alarms)说明了按事件运行和外置持久状态的做法。这里的定时语义限定在 AgentDeck 运行期间。
