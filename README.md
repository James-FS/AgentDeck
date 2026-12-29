<p align="center">
  <img src="src/shared/deck.svg" width="64" height="64" alt="">
</p>

<h1 align="center">AgentDeck</h1>

<p align="center"><strong>在 Windows 上管理 AI 编程客户端的 Skills、Plugins 和 MCP，按项目追踪 Token 用量。</strong></p>

<p align="center">
  <a href="https://github.com/James-FS/AgentDeck/releases">下载桌面版</a> ·
  <a href="docs/refactor/p7-user-guide.md">用户指南</a> ·
  <a href="docs/desktop-development.md">从源码构建</a> ·
  <a href="https://github.com/James-FS/AgentDeck/issues">反馈问题</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/overview-dark.png">
  <img alt="AgentDeck 总览，展示今日 Token、七天用量趋势、各模型占比、订阅额度和需要处理的资源" src="docs/screenshots/overview.png" width="100%">
</picture>

> 截图来自 `main` 分支，使用合成数据。[v0.1.0 预发行版](docs/releases/v0.1.0.md) 的界面较早。要体验项目工作空间、Skill 正文搜索、新标题栏和侧栏采集面板，请[从源码构建](docs/desktop-development.md#windows-构建)。

## 快速开始

需要 **Windows x64** 和 **Microsoft Edge WebView2 Runtime**。想先试用，可以下载免安装版。

| 下载 v0.1.0 | 启动方式 |
| --- | --- |
| [免安装版 ZIP](https://github.com/James-FS/AgentDeck/releases/download/v0.1.0/AgentDeck-Portable.zip) | 解压到可写目录，打开 `AgentDeck.exe`。 |
| [安装版 EXE](https://github.com/James-FS/AgentDeck/releases/download/v0.1.0/AgentDeck-Setup.exe) | 运行安装器，再从 `%LOCALAPPDATA%\Programs\AgentDeck\` 打开 `AgentDeck.exe`。 |

预发行包未签名，自动更新关闭。可在[发布页](https://github.com/James-FS/AgentDeck/releases/tag/v0.1.0)下载 `SHA256SUMS.txt` 核对文件。两种版本都把数据保存在 `%LOCALAPPDATA%\AgentDeck-v2\`。[安装、切换版本与卸载](docs/refactor/p7-user-guide.md#安装启动与卸载)

1. **确认客户端。** 打开「客户端」，检查自动发现的实例。缺少某个实例时，手动登记它的配置根目录。
2. **检查资源。** 按 `Ctrl + K` 搜索常用 Skill，核对来源和实际路径。只浏览现有资源时，无需先导入托管库。
3. **查看用量。** 在「总览」选择一天，点击「查看当天会话」追踪用量来源。使用 Kimi Code、Gemini CLI 或 OpenCode 时，先[手动导入本地用量](docs/refactor/p7-user-guide.md#手动导入其他客户端)。

## 能做什么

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

在总览切换总量、构成、模型和缓存命中率。发现某天用量陡增时，先看哪个模型占比最高，再按客户端或项目筛选，打开会话核对请求和输出。用量分析还提供小时趋势、活动日历和历史性能统计。

![深色主题下的用量分析，按输入、缓存和输出查看选定日期范围的趋势与明细](docs/screenshots/analytics.png)

- **总量** = 未缓存输入 + 缓存读取 + 缓存写入 + 总输出。推理 Token 已计入总输出。
- **时间**按页面区分。总览使用本地日期，用量分析使用 UTC。从总览跳转时保留选中的实际时间段。
- **订阅额度**按实例显示来源、采集时间和重置窗口。没有可靠数据时显示未知，不根据 Token 用量推算余额。

[查看统计口径与会话明细](docs/refactor/p7-user-guide.md#用量额度与后台采集) · [配置额度来源](docs/refactor/p7-user-guide.md#清理与额度)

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

按 `Ctrl + K` 全局搜索，使用方向键选择结果，按 `Enter` 打开。拖动列表和详情之间的分隔条调整宽度。在「设置 → 外观」切换浅色、深色或跟随系统，也可以单独打开液态玻璃效果。

托盘可用时，关闭窗口后仍会继续运行。要停止后台进程，请从设置或托盘退出。[托盘、采集状态与快捷键](docs/refactor/p7-user-guide.md#设置托盘与快捷键)

## 本机数据与隐私

- 用量索引保存统计和会话元数据，不保存对话正文。可从侧栏底部查看最近扫描和刷新时间，在设置中暂停后台采集。
- 托管、分发和编辑可能改动本机文件，确认前请检查目标路径和影响范围。免安装版的程序目录不包含你的数据。
- [导出的 JSON 数据包](docs/refactor/p7-user-guide.md#导出和导入本地数据包)是明文，只包含部分设置、偏好和符合条件的文档。请单独备份托管库，反馈问题时请隐去账户、密钥、路径和会话标识。

## 开发与贡献

桌面前端使用 Vue 和 TypeScript，位于 [`src/`](src/)。桌面后端使用 Rust 和 Tauri，位于 [`src-tauri/`](src-tauri/)。提交问题时请附版本、复现步骤、预期和实际结果，以及脱敏后的截图。

[文档中心](docs/README.md) · [开发与验证范围](docs/desktop-development.md#验证范围) · [Windows 打包](src-tauri/packaging/README.md) · [旧版归档](docs/refactor/legacy-retirement.md) · [MIT 许可证](LICENSE)
