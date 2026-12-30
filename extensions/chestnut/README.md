# 栗子 · AgentDeck 本地扩展

栗子是一只住在 Windows 桌面上的像素小熊猫。打开 **设置 → 本地扩展 → 栗子 → 启用并显示**。也可以按 **Ctrl+K** 搜索「显示栗子」。第一次搜索会带你去设置查看权限。

| 操作 | 结果 |
| --- | --- |
| 悬停约 250 毫秒 | 查看本机今日 Token 和采集或任务状态 |
| 单击 | 招手一秒，再回到当前动作 |
| 按住移动至少 6 个逻辑像素 | 拖动浮窗，停下后记住位置 |
| 右键 | 重置位置或隐藏 |
| 隐藏或关闭主界面 | 隐藏会销毁浮窗。只关闭主界面时，已经打开的浮窗继续工作 |
| 停用 | 关窗并撤销当前包的授权。启用状态可以保留到下次启动，浮窗需手动唤出 |

角色根据明确的任务开始、完成和中止记录切换动作。任一会话活跃时继续工作，60 秒未收到后续活动时显示「未见结束」。没有活动或交互满五分钟时打盹。暂停采集后也会打盹。系统开启减少动效时，角色改用对应的单帧。

最新结束事件为明确完成且没有其他活跃任务时，栗子跳一次。中止与完成同一时刻到达时，中止优先。首次打开、恢复采集、补录、仅增加用量或重复刷新都不会补播。延迟送达的完成记录可能被略过，动画不表示任务成功。

## 独立预览

在本目录用 Node.js 24 运行以下命令，无需下载依赖。桌面版运行时不需要 Node.js。

```powershell
node.exe build.mjs
node.exe --test test/state.test.mjs
```

用浏览器打开生成的 `dist/preview.html`。预览页使用合成数据，能模拟任务、暂停和互动，也能切换深浅背景、放大检查像素。桌面拖动和右键菜单由宿主提供，只能在桌面版验证。

- [manifest.json](manifest.json) 定义插件身份、命令、浮窗尺寸、交互矩形和只读权限。
- [src/main.ts](src/main.ts) 是逻辑入口。[types.d.ts](types.d.ts) 列出栗子用到的公开接口。
- [src/state.ts](src/state.ts) 控制动作时长和状态切换。[ui/buddy.ts](ui/buddy.ts) 播放动画、订阅变化并更新气泡。
- [ui/poses.png](ui/poses.png) 为 8 列 × 5 行的透明图集，每格 64 × 64。依次为待机、工作、庆祝、打盹和招手。用 `node.exe ui/make-poses.mjs` 重新生成图集及图标。
- [test/clock.mjs](test/clock.mjs) 是独立时钟包。清单、脚本、文件名、命令、视图和权限均与栗子不同。时钟尝试请求摘要是为了测试拒绝访问。

## 编写同类插件

这一版支持一个异步命令和一个 `overlay` 视图。插件可以决定自己绘制什么、如何交互、怎样解释收到的数据。宿主提供窗口、位置、拖动、右键菜单和授权。添加其他受支持的浮窗无需改 Vue 路由、Rust 命令或角色枚举。

1. 参照 [时钟样例](test/clock.mjs) 创建一个 UTF-8 JSON 文件，扩展名为 `.adext`。顶层包含 `manifest`、`files` 和可选的 PNG 图标 `icon`（Base64）。主脚本和页面内容按文件名存入 `files`，所有资源打入页面。文件名只用作包内的键。
2. 把 `id` 换成独有的 `publisher.name`。两段以及命令和视图的局部 ID 各用 1 至 60 个小写英文字母、数字或短横线。提供中英文名称、简介和命令标题，各不超过 180 个 UTF-8 字节。版本符合 SemVer，`apiVersion` 为 `"1.0"`。窗口宽高各为 1 至 640 个逻辑像素，`hit` 必须完全在窗口内。
3. 逻辑脚本导出默认对象，`commands` 的键和清单一致。调用 `await ctx.views.open(viewId, initial)` 打开视图。页面使用 `const view = await window.agentdeck`，可读取 `view.locale`、`view.initial`，通过 `view.request(payload)` 调用同一包的 `onRequest(ctx, viewId, payload)`，通过 `view.on('placement', below => …)` 调整提示的位置。
4. 使用 `permissions: {}` 即可制作纯本地时钟。仅在确实需要时声明 `"activity.summary": true`。先监听 `activity.summaryChanged`，再通过逻辑入口调用 `ctx.activity.summary()`。通知不带数据，读取返回本地日期、今日总量状态、采集状态、任务状态、快照时间及最近有效完成时间。摘要不包含项目、路径、会话 ID、账号、模型、凭据或对话。
5. 开发时把自己信任的包放到隔离 Debug 配置 `AGENTDECK_TEST_ROOT/extensions/` 中，重启该调试实例。单包最大 4 MiB，ID 冲突、未知权限或无效清单会使加载明确失败。下方的测试脚本演示了完整流程，使用隐藏窗口及合成客户端。

每个视图由独立 WebView2 窗口承载。页面位于沙箱 iframe，逻辑运行在 Web Worker。插件不需要导入 AgentDeck 的内部绑定。当前运行环境仅面向可信代码，未实现第三方分发所需的签名、资源配额和进程级隔离。正式构建只包含随程序交付的内置包，没有公共市场或外部文件安装入口。

## 维护内置包

在仓库根目录运行。第一条命令使用工程已安装的 TypeScript。第二条还会刷新 [内置包](../../src-tauri/src/extensions/builtin.adext)，仅在有意更新内置栗子时使用。Rust 构建直接嵌入这份文件。包字节变化后需要用户重新授权。

```powershell
node.exe src/node_modules/typescript/bin/tsc -p extensions/chestnut
node.exe extensions/chestnut/build.mjs --bundle
```

在 `work/<本次验证>/` 的独立副本准备好前端依赖及 `target/debug/agentdeck-p0.exe` 后，从该副本的 `src/` 运行下列命令。脚本需要本机 WebView2，读取副本配置中的本地开发端口。并行工作时为各副本分配不同端口。

```powershell
node.exe ../extensions/chestnut/test/webview.mjs
```

脚本创建独立数据目录并加载时钟样例，检查两个插件的启停、授权、窗口生命周期、透明像素、并发活动和互动。进程缩放验证不能代替真实多屏拖动和系统缩放实测。
