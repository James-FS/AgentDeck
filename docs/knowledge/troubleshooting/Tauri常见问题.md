# Tauri 常见问题

[问题索引](README.md) · [IPC 通信规范](../../development/IPC通信规范.md)

## 页面可打开，桌面窗口却没有显示预期内容

核对入口是否为新版 src 工程，避免误启主目录旧版服务。当前 tauri.conf.json 的 devUrl 固定 localhost:5173，直接启动 Vite 时可能另选端口。检查现有启动日志、实际端口和窗口地址。不要停止其他任务的服务。浏览器路由中的 BrowserSkills.vue 使用演示路径，不能证明原生 IPC 可用。

独立环境中开发端口应固定并启用 strictPort。生产构建应核对 frontendDist、custom-protocol 和暂存配置。不要用开发服务掩盖生产资源缺失。

## Bindings changed 或调用方找不到命令

依次比对 commands/mod.rs 的函数和注册表、generated/bindings.ts 的生成方法名、调用参数、序列化方向及生成文件换行。check.ps1 会重新导出后比对哈希，失败时保留差异。只读任务不得运行该脚本。若契约有意变化，按 IPC 指南在独占环境统一更新并审核调用方。

## 托盘可调用菜单，真实左键没有浮窗

**真实交互仍受阻。** `docs/refactor/p7-release-gap-audit.md` 的 P7-13 记录了 Shell_NotifyIconGetRect 返回 E_FAIL、低完整性环境注册异常和中完整性对照差异。这些观测不能单独证明 Tauri 内部注册失败的根因。隐藏测试入口能打开浮窗，也无法证明真实图标可点击。

在独立交互式 Windows 账户核实 Explorer 通知区、程序与任务栏完整性级别、WebView2 和候选摘要，分别记录真实左右键、焦点转移、菜单与唤起耗时。不要调整当前账户的安全标签或把 tray 初始化返回成功作为验收结果。

## 关闭窗口后进程仍在，或重新打开收到重复通知

查看 desktop/mod.rs 的 ExitRequested、托盘状态和 --cycle 参数。正常托盘驻留、窗口销毁、显式退出是三种行为。核对前端 App.vue 的订阅与释放，以及后台监听是否被重复配置。用一个合成变化对比首次打开与重开后的处理次数，区分文件系统多次通知和前端重复订阅。旧测量参数不提供数据隔离，见 [A10 清单](../../ai/plans/P0遗留文件与临时产物清单.md)。

## Unexpected locked P4-2 或 P5-2 executable

对应原生脚本检查指定阶段的二进制摘要。先查证据目录和候选身份。若缺少历史程序，应记录旧场景复验受阻。当前版本应使用经审核、匹配新候选的验证入口，不能关闭哈希校验或用其他版本结果代替。
