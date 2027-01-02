<p align="center">
  <img src="src/shared/deck.svg" width="64" height="64" alt="">
</p>

<h1 align="center">AgentDeck</h1>

<p align="center"><strong>面向 AI 编程的 Windows 工作台。集中管理 Skills、Plugins 和 MCP，按项目整理文档，查看本机 Token 用量、订阅额度和任务性能。</strong></p>

<p align="center">
  <a href="https://github.com/James-FS/AgentDeck/releases">下载桌面版</a> ·
  <a href="docs/refactor/p7-user-guide.md">用户指南</a> ·
  <a href="docs/desktop-development.md">从源码构建</a> ·
  <a href="https://github.com/James-FS/AgentDeck/issues">反馈问题</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png">
  <img alt="AgentDeck 工作台总览，展示今日 Token、七天折线趋势、各模型占比、订阅额度和待处理资源" src="docs/screenshots/overview.png" width="100%">
</picture>

> 本文按 `main` 分支编写，截图使用合成数据。新版工作台、项目工作空间、Skill 正文搜索、Codex 任务计时、实时监控、统一托盘面板和内置扩展「栗子」均在 v0.1.0 预发行版之后加入。体验当前功能请从源码构建。[v0.1.0 发布说明](docs/releases/v0.1.0.md) · [Windows 源码构建](docs/desktop-development.md#windows-构建)

## 快速开始

需要 **Windows x64** 和 **Microsoft Edge WebView2 Runtime**。可下载 v0.1.0 预发行版试用基础功能，或从 `main` 构建当前桌面版。

| 下载 v0.1.0 | 启动方式 |
| --- | --- |
| [免安装版 ZIP](https://github.com/James-FS/AgentDeck/releases/download/v0.1.0/AgentDeck-Portable.zip) | 解压到可写目录，打开 `AgentDeck.exe`。 |
| [安装版 EXE](https://github.com/James-FS/AgentDeck/releases/download/v0.1.0/AgentDeck-Setup.exe) | 运行安装器，再从 `%LOCALAPPDATA%\Programs\AgentDeck\` 打开 `AgentDeck.exe`。 |

预发行包未签名，自动更新关闭。可在[发布页](https://github.com/James-FS/AgentDeck/releases/tag/v0.1.0)下载 `SHA256SUMS.txt` 核对文件。两种版本都把数据保存在 `%LOCALAPPDATA%\AgentDeck-v2\`。[安装、切换版本与卸载](docs/refactor/p7-user-guide.md#安装启动与卸载)

1. **确认客户端。** 打开「客户端」，检查自动发现的实例。缺少某个实例时，手动登记它的配置根目录。
2. **检查资源。** 按 `Ctrl + K` 搜索常用 Skill，核对来源和实际路径。只浏览现有资源时，无需先导入托管库。
3. **查看用量。** 在「总览」选择一天，点击「查看当天会话」追踪用量来源。使用 Kimi Code、Gemini CLI 或 OpenCode 时，先[手动导入本地用量](docs/refactor/p7-user-guide.md#手动导入其他客户端)。

## 能做什么

[资源管理](#查找和对比同名-skill) · [项目工作空间](#按项目整理指令文档和资源) · [用量分析](#从用量峰值查到具体会话) · [性能指标](#性能指标) · [实时监控](#实时监控) · [统一托盘面板](#统一托盘面板) · [本地扩展「栗子」](#本地扩展栗子)

### 查找和对比同名 Skill

同名 Skill 可能来自多个客户端，也可能指向同一个目录。在列表中按客户端、项目、来源或收藏筛选，展开条目对比副本，直接在详情面板预览 `SKILL.md`。忘记名字时，可以搜索正文中的一句话，再从命中片段打开对应资源。

![Skills 列表中展开同名副本，右侧预览代码审查 Skill 的操作步骤](docs/screenshots/skills.png)

| 任务 | 操作 |
| --- | --- |
| 管理 Plugins | 查看来源、安装范围和所属实例。按客户端支持的能力预览安装、更新或卸载。 |
| 检查 MCP | 查看服务配置、定位可编辑字段并做静态校验。静态校验不会启动服务。 |
| 让多个实例共用一份 Skill | 将目录复制到托管库，预览目标和冲突，再分发给选定实例。修改共享源会影响所有关联。 |
| 排查资源异常 | 从总览进入异常条目，检查源文件缺失、链接损坏或目标变化。到操作历史核对差异与可用备份。 |

[原地登记与复制导入](docs/refactor/p7-user-guide.md#第一次整理资源) · [分发、转换与修复](docs/refactor/p7-user-guide.md#分发转换与修复)

### 按项目整理指令、文档和资源

登记项目根目录后，从工作空间查看关联的 Skills、MCP、用量和会话。切到「指令」检查 Codex 和 Claude Code 可能读取的规则文件，再到「文档」绑定仓库里的设计、进度和交接记录。可编辑的文档支持先看差异再保存。

![Atlas 项目文档页，左侧列出已绑定的文档，右侧阅读 Markdown 内容](docs/screenshots/documents.png)

[登记项目、核对指令和编辑文档](docs/refactor/p7-user-guide.md#项目工作空间)

### 从用量峰值查到具体会话

总览将今日 Token、请求数、缓存命中率和输出量放在顶部，右侧集中显示订阅额度、资源概览和待处理项。七日趋势支持折线与柱图，也可以切换总量、构成、模型和缓存命中率。选择日期后，可按模型或客户端查看当日占比，再进入会话核对请求和输出。

相关后台通知会合并查询，刷新期间保留当前占比。手动刷新或切换日期、维度时会立即查询。从侧栏首次打开用量分析时，默认按客户端汇总，可展开同一客户端的多个实例，并进入相应的会话。用量分析还提供小时趋势、活动日历和历史性能统计。

![深色主题下按客户端比较 Token 用量，展开 Codex 的三个实例（合成数据）](docs/screenshots/analytics.png)

*上图使用合成数据。*

- **总量** = 未缓存输入 + 缓存读取 + 缓存写入 + 总输出。推理 Token 已计入总输出。
- **时间**按页面区分。总览使用本地日期，用量分析使用 UTC。从总览跳转时保留选中的实际时间段。
- **订阅额度**按实例显示来源、采集时间和重置窗口。没有可靠数据时显示未知，不根据 Token 用量推算余额。

[查看统计口径与会话明细](docs/refactor/p7-user-guide.md#用量额度与后台采集) · [配置额度来源](docs/refactor/p7-user-guide.md#清理与额度)

### 性能指标

在「用量分析」的「用量明细」中切换到「性能指标」。按首 Token 延迟排序，可以找出等待首次响应最久的时段。按平均耗时排序，再点「查看会话」，可以追踪哪些任务耗时较长。

![性能指标按日列出完整轮次、首 Token 延迟、平均耗时和整轮吞吐量，行末可查看会话](docs/screenshots/performance.png)

| 视图 | 如何读数 |
| --- | --- |
| 任务轮次 | 一轮 Codex 任务可能包含多次请求。首 Token 延迟和耗时按轮取平均，整轮吞吐量用完整轮次的总输出除以总耗时，包含工具执行和等待时间。 |
| 单次请求 | 有生成区间时显示实测速度，只有请求总耗时时显示估算速度。缺少请求计时的记录会标为不可用。 |

**历史数据会自动补录。** 升级后首次采集会从仍在本机的 Codex 日志中匹配已完成的轮次，无需清空索引。按日期、项目或模型筛选后，只有完整落在同一分组且累计输出核对一致的轮次才参与性能统计。[了解样本范围与补录条件](docs/refactor/p7-user-guide.md#读懂统计与采集范围)

### 实时监控

在侧栏打开「实时监控」，可切换 **1 分钟、5 分钟、15 分钟、1 小时**，查看 Token 总量或输出量。悬停在柱子上查看该时段的读数，点击下方的会话名称可打开详情。

![实时监控的输出视图，展示近 60 秒输出均速、最近完整轮次和三个近期会话的活动状态](docs/screenshots/monitor.png)

同一时刻，两种速率可能不同，因为统计范围不同。

- **近 60 秒输出均速**反映所有会话最近的输出量。图中一分钟记录了 1,840 个输出 Token，平均为 **30.67 Token/秒**。切换图表时段不会改变这个窗口。
- **整轮吞吐量**反映最近一次完整任务的执行效率。图中「Docs Portal」这一轮输出 752 个 Token，耗时 28 秒，平均为 **26.86 Token/秒**。

监控只读取本机用量记录，不发起额外的模型请求。有些客户端在请求结束时才写入日志，图表可能集中跳升，无法据此判断模型逐 Token 的瞬时速度。没有输出样本时显示横线。

### 统一托盘面板

左键点击 Windows 系统托盘中的 AgentDeck 图标，就能在屏幕右下角查看今日用量、近 60 秒输出趋势和订阅额度。点击用量数字、趋势图或额度名称，可分别进入用量分析、实时监控和额度详情。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/tray-panel-dark.png">
    <img src="docs/screenshots/tray-panel.png" width="380" alt="置顶后的统一托盘面板，集中展示今日 Token、请求数、输出趋势、计时和订阅额度">
  </picture>
</p>

临时查看时，点击其他窗口即可收起。想在编程时持续查看，点面板上的**图钉**，或从「实时监控 → 置顶监控」打开同一个面板。置顶后可拖动顶部，也可点折叠按钮切换成一行迷你条。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/tray-mini-dark.png">
    <img src="docs/screenshots/tray-mini.png" width="380" alt="迷你条显示近 60 秒输出均速、今日 Token 和首个可用额度窗口的周期及已用比例">
  </picture>
</p>

在「设置 → 外观 → 快捷面板」调节背景不透明度或开启自动收起。开启后，鼠标移开 3 秒会收成迷你条，移回即可展开。[查看面板操作说明](docs/refactor/p7-user-guide.md#实时监控与桌面悬浮窗)

### 本地扩展「栗子」

「栗子」是一只随桌面版构建交付的像素小熊猫。打开「扩展中心 → 栗子」，查看权限后点「启用并显示」。也可以按 `Ctrl + K` 搜索「显示栗子」。

栗子会根据本机采集到的任务活动切换动作。悬停可查看今日 Token 和采集或任务状态，拖动可调整位置，右键可隐藏或重置位置。隐藏后可再次通过全局搜索打开。要撤销授权，在扩展中心的详情中停用。

栗子只读取用户授权的本机活动摘要，摘要不含会话标识或对话正文。当前桌面版随程序交付内置扩展。[栗子操作、浏览器预览和扩展开发](extensions/chestnut/README.md)

## 支持哪些客户端

| 客户端 | 资源管理 | 用量来源 |
| --- | --- | --- |
| Codex | Skills、Plugins、MCP | 已登记实例的本地日志 |
| Claude Code | Skills、Plugins、MCP | 已登记实例的本地日志 |
| DeepSeek Harness | Skills、Plugins、MCP，部分操作受限 | 部分 JSONL 和 Zstandard 会话文件，暂不支持 SQLite |
| Kimi Code | 仅导入用量 | 手动选择包含 `sessions` 的 `.kimi-code` 目录 |
| Gemini CLI | 仅导入用量 | 手动选择包含 `tmp` 的 `.gemini` 目录，支持逐消息 JSONL |
| OpenCode | 仅导入用量 | 退出客户端后，手动选择包含 `opencode.db` 的目录 |

资源页区分磁盘发现和配置启用。客户端是否实际加载了资源，还需在对应客户端确认。手动导入的目录不会被持续监视，有新记录时需再次导入。

## 桌面操作

按 `Ctrl + K` 全局搜索，使用方向键选择结果，按 `Enter` 打开。拖动列表和详情之间的分隔条调整宽度。在「设置 → 外观」切换浅色、深色或跟随系统。液态玻璃默认关闭，开启后应用于独立按钮、选中导航、分段控件和托盘操作。

托盘可用时，关闭窗口后仍会继续运行。要停止后台进程，请从设置或托盘退出。[托盘、采集状态与快捷键](docs/refactor/p7-user-guide.md#设置托盘与快捷键)

## 本机数据与隐私

- 用量索引保存统计和会话元数据，不保存对话正文。可从侧栏底部查看最近扫描和刷新时间，在设置中暂停后台采集。
- 托管、分发和编辑可能改动本机文件，确认前请检查目标路径和影响范围。免安装版的程序目录不包含你的数据。
- [导出的 JSON 数据包](docs/refactor/p7-user-guide.md#导出和导入本地数据包)是明文，只包含部分设置、偏好和符合条件的文档。请单独备份托管库，反馈问题时请隐去账户、密钥、路径和会话标识。

## 开发与贡献

桌面前端使用 Vue 和 TypeScript，位于 [`src/`](src/)。桌面后端使用 Rust 和 Tauri，位于 [`src-tauri/`](src-tauri/)。内置扩展源码位于 [`extensions/chestnut/`](extensions/chestnut/)。Windows 源码构建需要 Node.js 24.22.3、PowerShell 7、MSVC C++ 工具集、Windows SDK 和仓库指定的 Rust 工具链。提交问题时请附版本、复现步骤、预期和实际结果，以及脱敏后的截图。

[文档中心](docs/README.md) · [开发与验证范围](docs/desktop-development.md#验证范围) · [Windows 打包](src-tauri/packaging/README.md) · [旧版归档](docs/refactor/legacy-retirement.md) · [MIT 许可证](LICENSE)
