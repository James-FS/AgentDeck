# AgentDeck

AgentDeck 是面向 Windows 的本地桌面工具，用于整理 AI 编程客户端的 Skills、Plugins 和 MCP，并查看本机日志中的 Token 用量、缓存命中率和会话统计。

桌面版已发布 Windows 预发行版。生产版启动、内存门槛和部分 Windows 集成项仍待验收。 [验证范围](docs/desktop-development.md#验证范围)

[下载 v0.1.0 预发行版](https://github.com/James-FS/AgentDeck/releases/tag/v0.1.0) · [发布说明](docs/releases/v0.1.0.md) · [MIT 许可证](LICENSE)

## 桌面版

- [Windows 用户指南](docs/refactor/p7-user-guide.md)介绍 Windows x64 和 WebView2 要求、安装与免安装形式，以及独立的数据目录。
- Codex、Claude Code 和 DeepSeek Harness 使用已登记实例。Kimi Code、Gemini CLI 和 OpenCode 可以手动导入受支持的本地日志或数据库。
- 前端位于 `src/`，使用 npm。桌面后端位于 `src-tauri/`，使用 Rust 和 Tauri。 [开发指南](docs/desktop-development.md) · [Windows 打包](src-tauri/packaging/README.md)

[旧版源码位置和暂缓事项](docs/refactor/legacy-retirement.md)
