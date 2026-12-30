# EXN-06 打包、安装和实机检查交接（未签收）

本轮只验证独立分支和隔离候选产物。不得切换用户当前运行版本、真实数据目录或发布 Release。零权限 `extensions/news/news.adext` 是供评审的独立包，当前没有接入产品 Registry、生产网络、外部打开或原子磁盘接口。发行版仍仅加载原有内置栗子。本文件不是对 EXN01 的放行。

## 已具备证据

- 源码分支以 UI PR #10 合并后的 main 为集成基线。164 项前端单测、91 项 Chromium E2E、14 项合成资讯状态单测、两套阅读流程及 UI token 检查通过。新生命周期修改另有两个限时进程测试、单独 Chromium Worker 回归通过；具体 Windows 编译与原生结果以 PR 对应 SHA 的 checks 为准。
- 可重复构建的 `news.adext`；`node extensions/news/build.mjs --check` 比较字节，不下载安装任何外部依赖。三个官方榜单解析器有原站观测记录，不代表生产抓取。
- 已有 `src-tauri/check.ps1` 验证 Rust/绑定/前端/Release 编译，**不能**代替 Setup 和 Portable 的实际封装验收。
- 当前独立云执行机是 Linux，Windows 打包工具链不可用；未生成或验收 EXN-06 Setup/Portable，未启动或部署安装产物。

## Windows 隔离打包

使用产品已有的 `src-tauri/packaging.ps1`，不是新的安装器。此脚本依赖项目约定的 MSVC 14.44.35207 / Windows SDK 10.0.26100.0、锁定 Rust 1.100.1 和 Node。若 hosted Windows 镜像没有这些路径，先在独立机器确认工具链；不假设其存在、不改变用户机器工具链。首先确认命令中的工作目录为独立分支副本。

```powershell
git rev-parse HEAD
node.exe extensions/news/build.mjs --check
if ($LASTEXITCODE) { throw 'News candidate package is stale' }
node.exe --test extensions/news/test/*.test.mjs
if ($LASTEXITCODE) { throw 'News offline tests failed' }
pwsh -NoProfile -File src-tauri/check.ps1
if ($LASTEXITCODE) { throw 'Project checks failed' }
$out = Join-Path (Get-Location).Path 'work/exn-package-proof'
# 需要项目既有、已验证的 MSVC/SDK 路径；离线锁定依赖缓存先就绪。
pwsh -NoProfile -File src-tauri/packaging.ps1 -OutputDirectory $out -SnapshotInputs
if ($LASTEXITCODE) { throw 'Isolated packaging failed' }
```

已有脚本保存前端、后端和打包工具输入哈希，编译 Release，生成 Setup/Portable，在本次 `work/exn-package-proof/build-.../verify` 目录解出并比对两份 AgentDeck.exe 与同次 Release 的 SHA-256；每个安装器/ZIP 上限 30,000,000 字节。不得执行无参数安装器，或调用更新、默认安装目录、现有应用数据迁移。保留 `artifacts.csv` 和三份输入哈希作为证据；不发布安装文件。

## 下一阶段签收表

| 关卡 | 当前状态 | 必需证据 |
|---|---|---|
| EXN01 原生隔离 | 受阻 / 挂起独立复核 | 具体 SHA 的实际 WebView2 受限上下文和原生关闭/撤权证明；任何缺失或失败不能转为通过 |
| EXN02 生产目录注册 | 合成验证通过，生产未接 | 同一生产注册表准确授权，面板尺寸/路由、两独立包、启停恢复与旧栗子回归 |
| EXN03 来源 | 逐源核验，三个解析器通过实测 | 通过 EXN01 后再实现受限宿主；七源按真实可用性，不替换/规避受限站点 |
| EXN04/05 | 离线包已验证 | 生产真实授权、磁盘原子提交、系统原文打开和可见时请求控制 |
| EXN06 | 未运行生产安装/便携验证 | 两种包同次构建哈希、内置包清单/运行验证、默认停用零请求、七源分别实证及撤权，实际 Windows 系统 DPI/托盘和性能对照 |

没有门禁放行前，允许验证隔离发行版确实不加载未获准的资讯/测试包；这不叫作资讯交付。放行后再次进行完整封装验证。系统 DPI 100/125/150% 与真实托盘事件只能使用具备独立交互桌面的测试环境，不更改用户系统设置；分别保存截图及已授权的合成性能对照，记录首屏、请求数、内存、CPU、WebView2 子进程、安装体积增量，并和同条件基线比较。
