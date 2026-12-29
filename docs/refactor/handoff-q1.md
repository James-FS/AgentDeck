# AgentDeck P7 · Q1 内存复验交接

工作树、分支、授权和已知限制以[当前交接](handoff-current.md)为准。按设计 §7、D34、R13、R25，统计应用与 WebView2 完整进程树工作集，门槛为 **420 MiB**。私有提交另记。

## Q1 当前结论

Q1 本机隔离复验未达标。原频率三组配对首开最高 421.74 MiB，重建最高 418.14 MiB。独立密集诊断捕获无 CDP 延迟轮，整树在 8054–8306 ms 从 427.51 降至 389.76 MiB，首次 GPU 共享用量下降已晚约 0.75 s。另两组密集重建最高 427.77 MiB。保持 420 MiB 完整进程树门槛，未为 Q1 改动产品源码。

本机隔离验证已完成，Q1 未通过。用户确认暂无独立 Windows 环境，正式 Release 正常可见窗口、真实托盘仍未验。下次有独立环境时复测首开和重建，区分空闲与主动刷新。没有新的产品侧证据前，不改变默认采集、硬件加速或验收时点。D44/D49 未变。

## 2026-12-28 可选玻璃外观增量

[工作集对照](p7-token-ui-implementation.md#玻璃外观的工作集对照)在隔离 Debug 新索引上检查普通与玻璃模式。无 CDP 整树最高采样各 543.03、561.46 MiB。两种模式都没有达到 420 MiB。历史基线和本轮样本分开保留。大面板绘制已简化，未改变硬件加速或验收时点。正式验证仍按下文流程。

## 证据与复跑

- [延迟轮与重建分析](p7-release-gap-audit.md#q1-延迟轮与主窗重建) · [复算汇总](../../work/p7-q1-local-1798369709103/verified.json) · [GPU 进程年龄](../../work/p7-q1-local-1798369709103/ages.csv)
- 前序对照见[有无 CDP 复验](p7-release-gap-audit.md#q1-无-cdp-完整三轮复测)、[早期超线复现](p7-release-gap-audit.md#q1-无-cdp-早期超线复现)和[分时采样](p7-release-gap-audit.md#q1-无-cdp-的-gpu-工作集回落)。原频率与额外探针分别报告，不能扣除固定调试开销，也不能用稳定期覆盖早期超线。
- 夹具为 Release 优化的隔离构建，1280 × 820 隐藏窗口、默认 GPU、1200 个合成 Skill 和 1 条合成用量。历史宿主为 Ryzen 7 8845H、WebView2 159.0.4402.78。首次启动使用新 profile，重建复用同组 profile。此夹具早于后续功能改动，不能证明最新生产版达标。

仅在需要重现历史实验时执行以下步骤。

1. 从工作树根下的 `work/p7-q1-local-1798369709103/` 复制 `env.ps1`、`fixture.sha256`、`perf-probe.exe`、`close-main.exe`、`tray-message.exe`、下方五个运行脚本、`gpu.py`、`pages.py` 和五个复核脚本到新的 `work/<唯一目录>/`。创建 `tmp/`，按原相对位置复制 `target/release/agentdeck-p0.exe`。保留原目录中的失败轮，重建使用 `paired.mjs`。
2. 核对 EXE 的 SHA-256 为 `4CE5865B1082B6E9BE9AB8172ABCADABA9408AE3B6AEF4B72186CD92A61A3413`，确认 `work/p7-followup-1798362610536/snapshot/src/node_modules/@playwright/test/index.mjs` 可用。
3. 在工作树根将 PowerShell 变量 `$d` 设为新目录的绝对路径，串行运行。各组只运行一次，新一轮另建目录。

```powershell
. "$d/env.ps1"
$env:NO_PROXY = '127.0.0.1,localhost'
foreach ($group in 'ordered','paired','refresh','rebuild','pause') {
    node "$d/$group.mjs"
    if ($LASTEXITCODE) { throw $group }
}
foreach ($check in 'check','cpu','verify') {
    python "$d/$check.py" ordered paired refresh rebuild pause
    if ($LASTEXITCODE) { throw $check }
}
foreach ($check in 'ages','intervals') {
    python "$d/$check.py" ordered rebuild refresh pause
    if ($LASTEXITCODE) { throw $check }
}
```

## 继续调查的条件

有新环境或产品侧可控候选后再试。对照首开与重建时同时报告实际就绪时间、GPU 进程年龄和整树采样点。主动刷新与暂停采集只用于归因。保留默认硬件加速、用户界面行为和 4、8、38 秒原采样点。只有单变量对照可重复改善后才修改产品并回归。结果同步到[进度](progress.md)、[验收](acceptance.md)和[当前交接](handoff-current.md)。
