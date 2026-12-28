# AgentDeck 桌面开发

桌面前端位于 `src/`，使用 npm。桌面后端位于 `src-tauri/`，使用 Rust 和 Tauri。旧版源码和开发命令可从历史快照查阅。 [旧版归档与暂缓事项](refactor/legacy-retirement.md)

## Windows 构建

使用 Windows x64、Node.js 24.22.3、PowerShell 7、MSVC C++ 工具集、Windows SDK 和 Microsoft Edge WebView2 Runtime。用 Rustup 在 `src-tauri/` 安装[仓库指定的 Rust 工具链](../src-tauri/rust-toolchain.toml)。

在仓库根目录执行。

```powershell
$buildDir = New-Item -ItemType Directory -Path "work/desktop-build-$([guid]::NewGuid().ToString('N'))"
$env:CARGO_TARGET_DIR = Join-Path $buildDir.FullName 'target'
$env:TEMP = (New-Item -ItemType Directory -Path (Join-Path $buildDir.FullName 'tmp')).FullName
$env:TMP = $env:TEMP
npm.cmd --prefix src ci
npm.cmd --prefix src run build
Push-Location src-tauri
try {
  rustup toolchain install
  cargo build --locked --features custom-protocol
} finally {
  Pop-Location
}
```

开发和验收使用独立的构建目录、临时目录和合成样本。Debug 启动时可将 `AGENTDECK_TEST_ROOT` 指向独立应用数据目录，将 `AGENTDECK_P0_WEBVIEW` 指向独立 WebView2 配置目录。隔离模式从指定数据目录发现客户端，系统自启动不可用。发行包使用自己的应用数据目录。 [Windows 打包说明](../src-tauri/packaging/README.md)

## 检查

- [GitHub Actions 工作流](../.github/workflows/p0-checks.yml)在 Windows 上调用[检查脚本](../src-tauri/check.ps1)，执行 Rust 格式、测试、Clippy、IPC 绑定一致性、前端构建和 Release 编译。该脚本会安装前端依赖并重新导出绑定，本机复验请在独立项目副本执行。
- 前端可从根目录运行 `npm.cmd --prefix src test`。浏览器回归使用项目内的 [Playwright 配置](../src/playwright.config.ts)和 Microsoft Edge。在含网络代理的环境中，本地测试服务器使用回环直连。
- [Windows 打包脚本](../src-tauri/packaging.ps1)使用锁定的离线依赖和指定 MSVC/SDK 布局。在独立输出目录生成安装版、免安装版和载荷校验记录。打包及载荷核对属于构建验证。

## 验证范围

当前用于 Windows 本机预览。Rust、前端、生成绑定和发行包载荷已在隔离环境核验。Codex 与 Claude Code 的本地用量已按限定样本核对 Token、缓存、模型归属、会话和复扫去重。覆盖范围随客户端版本和日志格式而异。

完整进程树 420 MiB 内存门槛仍待通过。生产 Release 启动、真实托盘、登录自启动和在线更新尚待验证。当前 Windows 候选包未做代码签名，生产更新源关闭。 [正式设计](refactor/design.md)
