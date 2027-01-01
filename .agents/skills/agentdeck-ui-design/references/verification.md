# 界面验证

日常迭代按[测试与验收](../../../../docs/development/测试与验收.md)选测。仅在需要完整回归或正式验收时执行对应的隔离构建流程。

## 静态检查

运行静态 Token 与规则检查，仓库根目录用：

```powershell
node .\.agents\skills\agentdeck-ui-design\scripts\check-ui-tokens.mjs --root .
```

检查隔离副本时传入该副本根目录的 `--root`，确认实际扫描的是目标文件。该脚本的发现与例外须核对，零 findings 只是当前规则的扫描结果，不代表全部 Token、无障碍或视觉验收通过。

## 完整回归与原生验收

在仓库 `work/<本轮>/` 中放入当前 `src` 和 `src-tauri` 的隔离副本。按 [工程工具链](../../../../docs/refactor/toolchain.md) 准备环境，生成物只写隔离目录。先在副本 `src` 运行以下命令，前一步失败先处理失败。

```powershell
npm.cmd ci
npm.cmd run build
npm.cmd run test
$env:NO_PROXY = '127.0.0.1,localhost'
npm.cmd run test:e2e -- --workers=2
```

- 在 `test-results/playwright` 查看 [工作台用例](../../../../src/tests/e2e/workbench.spec.ts)、[P1 基线](../../../../src/tests/e2e/p1.spec.ts) 和 [项目文档](../../../../src/tests/e2e/project-documents.spec.ts)。Edge 合成 IPC 验证三档 DPR、页面几何、键盘与材质。保留浏览器演示页字号 ≤5 档、最大最小比 ≤2、图标 ≤3 档的约束。
- 正式 UI 验收按项目约定核对 Windows 100%、125%、150%。日常迭代按受影响页面和风险先做定向检查，不能将局部验证记作三档验收通过。在副本 `src-tauri` 设置 `$env:CARGO_TARGET_DIR = Join-Path (Resolve-Path ..) 'target'`，运行 `cargo.exe build --offline --locked`。回副本 `src` 运行 `node ../../../.agents/skills/agentdeck-ui-design/scripts/webview.mjs`。该[脚本](../scripts/webview.mjs)在新建的 `ui-webview-*` 下使用隔离调试程序与合成配置，记录实际 DPR、CSS 视口和 11 页截图。不要传入正式程序、现有配置或用户资料。
- 改动相关页覆盖中文和英文、浅色和深色、普通和玻璃。核对 1280×800、1440×900、1920×1080、960/961px 断点、800×600。对照改前改后，检查最窄详情栏、长路径、错误和选中状态。涉及浮窗时单独核对浮窗。
- 区分 Edge 模拟 IPC、Windows WebView2 进程级缩放、系统显示缩放和实际托盘点击。缺少哪一层就明确写出，不自行更改用户全局显示设置。
