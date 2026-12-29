# AgentDeck GitHub 发布准备

桌面版已发布 [v0.1.0 Windows x64 预发行版](https://github.com/James-FS/AgentDeck/releases/tag/v0.1.0)。正式版仍待产品签收。用户入口在[仓库 README](../../README.md)与 [Windows 用户指南](p7-user-guide.md)。

## 工作树与提交边界

目标仓库由本地 `origin` 指向 `James-FS/AgentDeck`。工作分支为 `cindy/proud-ritchie`，重构基准为 `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`。提交 `2aa126364d7b0af6a3a25be4618d0f06ad0802af` 包含桌面源码、必要文档与 CI 共 152 个文件。旧版和本机验证材料保留。后续提交 `b5b1505112dbd34fa2d4e297b36c83d661c9142c` 补齐许可证和预发行说明，已推送当前分支并向 `main` 开启[草稿 PR #2](https://github.com/James-FS/AgentDeck/pull/2)。

| 范围 | 整理结论 |
| --- | --- |
| 桌面源码 | `src/`、`src-tauri/` 中的构建输入、锁文件、生成的 IPC 类型和合成测试。CI 入口为 `.github/workflows/p0-checks.yml` |
| 用户与维护入口 | 根 README、Windows 用户指南、开发与打包入口。维护文档引用的本机证据需要在公开提交前另行处理 |
| 旧版工具 | `apps/`、`packages/`、根 pnpm 工作区和既有文档继续保留。根 README 将旧说明折叠 |
| 本机资料 | `work/` 中的 SQLite、真实用量复验、临时目录、WebView2 配置、日志和安装验证目录继续隔离。历史审查材料和未跟踪技能逐项决定是否进入公开提交 |

[本地文件盘点](../../work/p7-release-prep-1798433681431/source-inventory.json)列出文件分组、内容摘要、疑似本机路径和证据引用。该清单用于本机核对。工作树扫描未匹配所检查的常见凭据格式，结果仅覆盖此次扫描。用户已选择 MIT 许可证，以 `v0.1.0` 准备预发行版，候选不签名并关闭自动更新。 [许可证](../../LICENSE) · [预发行说明](../releases/v0.1.0.md)

[本地提交文件清单](../../work/p7-local-commit-1798434298290/include.txt)为实际纳入范围。根 README 和桌面指南仅链接提交树内的资料。由生成器输出的 IPC 绑定保持原始字节，保留其中一处行尾空格以维持绑定摘要一致。

## 本地候选与公开发布

2026-12-28 的候选产物由现有[打包脚本](../../src-tauri/packaging/README.md)在隔离副本生成。安装版和免安装版解出的程序与 Release 二进制 SHA-256 一致，两个包都低于 30 MB。候选为未签名构建，生产更新源关闭。 [打包记录](../../work/p7-release-prep-1798433681431/windows-package.log)

- [Windows 安装版](../../work/p7-release-prep-1798433681431/work/windows-package/build-20261228-125455-5066/AgentDeck-Setup.exe) · [免安装版](../../work/p7-release-prep-1798433681431/work/windows-package/build-20261228-125455-5066/AgentDeck-Portable.zip) · [SHA-256 清单](../../work/p7-release-prep-1798433681431/work/windows-package/build-20261228-125455-5066/SHA256SUMS.txt)
- [GitHub 发布说明草稿](../../work/p7-release-prep-1798433681431/release-notes-draft.md)包含能力、运行环境与预览限制。附件清单只列安装包和免安装包，打包内部文件和安装验证目录留在本机。

### 当前快照验证

- Rust 格式、169 项测试和严格 Clippy 通过。重新导出的 IPC 绑定摘要与源码一致。 [测试输出](../../work/p7-release-prep-1798433681431/rust-test.log) · [Clippy 输出](../../work/p7-release-prep-1798433681431/rust-clippy.log) · [绑定摘要](../../work/p7-release-prep-1798433681431/bindings.sha256)
- 前端类型与构建通过，Vitest 130/130，Playwright 30/30。前端沿用本机已安装的锁定依赖副本。首轮 Vitest 路由测试在并行构建时超时，限制测试 worker 后原断言通过。Playwright 首轮的回环地址被进程代理误判为已有服务器，对回环地址直连重跑通过。 [前端构建](../../work/p7-release-prep-1798433681431/frontend-build.log) · [Vitest 复跑](../../work/p7-release-prep-1798433681431/frontend-test-recheck.log) · [Playwright 复跑](../../work/p7-release-prep-1798433681431/playwright-final.log)

### 发布前仍需确认

- **GitHub Actions**需要在实际候选提交上运行。现有工作流只负责检查，发布资产需在版本和范围确认后单独处理。 [CI 说明](ci.md)
- **D44 签收与 D49 缺项**仍待确认。Q1 沿用完整进程树 420 MiB 门槛，最近同口径隔离复验未通过。生产 Release 动态启动、真实托盘和登录自启动仍缺验证。 [签收材料](acceptance.md#p7-23-产品签收材料) · [当前交接](handoff-current.md)
- Codex 与 Claude Code 的真实日志复验已经按限定日期、客户端和样本记录。Windows 候选的构建、载荷一致性与本机用量核对属于各自的证据。 [实测记录](p7-developer-guide.md#p7-本机实测准备)

上述发布包是提交前候选快照的产物。已从 PR 的 `b5b1505` 提交树重新生成本地候选，安装版与免安装版载荷一致，Windows 签名状态为未签名。后续 `52b5174` 只调整 CI 的临时与构建目录。 [本机重打包记录](../../work/p7-v0.1.0-pr2-1798435170130/windows-package.log) · [附件 SHA-256](../../work/p7-v0.1.0-pr2-1798435170130/work/windows-package/build-20261228-132008-8136/SHA256SUMS.txt)

PR 与推送触发的首轮 Windows 检查均在 Rust 测试阶段失败。失败集中在临时文件的路径与权限检查。后续提交将测试临时目录和 Cargo 产物放在 GitHub 工作区的独立目录，保持产品文件检查和测试断言。 [首轮 PR 检查](https://github.com/James-FS/AgentDeck/actions/runs/52230545742)

隔离目录修改后，PR 和 push 两轮均已结束，Rust 均为 116 项通过、53 项失败。Windows 项目路径归属用例已通过，但备份目录和版本密钥等文件保护仍出现权限错误，后续 Clippy、绑定、前端与 Release 编译步骤未执行。下一轮需要进一步定位 runner 上的 ACL 所有者与访问规则复核结果。 [PR 复跑](https://github.com/James-FS/AgentDeck/actions/runs/52231064747) · [push 复跑](https://github.com/James-FS/AgentDeck/actions/runs/52231059723)

诊断运行确认，Windows runner 新建的合成目录归令牌的默认所有者，而该所有者与进程用户不同。后续提交 `c8f2100` 仅接受当前用户或该令牌的默认所有者，再设置当前用户为最终所有者并复核原有的单用户 ACL。长路径测试用父路径补足总长度，保留 353 字符与路径别名断言。 [诊断运行](https://github.com/James-FS/AgentDeck/actions/runs/52245571673)

本机 Rust 169 项与严格 Clippy 通过，已从 `c8f2100` 重建未签名、关闭自动更新的 v0.1.0 Windows 候选包，安装版和 ZIP 的载荷一致。 [本机 Rust 测试](../../work/p7-ci-owner-1798441950485/rust-test.log) · [打包输出](../../work/p7-v0.1.0-acl-1798442127577/windows-package.log) · [附件校验清单](../../work/p7-v0.1.0-acl-1798442127577/work/windows-package/build-20261228-151545-1411/SHA256SUMS.txt)

提交 `c8f2100` 的 PR 与 push 两条 Windows 运行均通过，覆盖 Rust 格式、169 项测试、严格 Clippy、IPC 绑定一致性、前端构建与 Windows Release 编译。Q1、生产启动和真实托盘等产品验收缺项继续见[预发行说明](../releases/v0.1.0.md)。 [PR 检查](https://github.com/James-FS/AgentDeck/actions/runs/52246198432) · [push 检查](https://github.com/James-FS/AgentDeck/actions/runs/52246190848)

## v0.1.0 预发行记录

2026-12-28 15:42:39（UTC+8），按用户指示合并 [PR #2](https://github.com/James-FS/AgentDeck/pull/2) 并发布 [v0.1.0 预发行版](https://github.com/James-FS/AgentDeck/releases/tag/v0.1.0)。合并提交与标签均指向 `25898d0d009d8e44aa107c146e36cf9cd246f211`，该提交的树与通过 PR CI 的 `c8f2100` 一致。旧版 `apps/`、`packages/`、pnpm 工作区与启动脚本保留。

安装版与免安装版从合并提交独立重建，Windows 签名检查确认未签名，生产更新源关闭。公开附件为 `AgentDeck-Setup.exe`、`AgentDeck-Portable.zip` 和 `SHA256SUMS.txt`，已对照 GitHub 公共 Release API 核对三件附件的大小与 SHA-256。公开说明保留 Q1、生产动态验证、托盘、自启动和正式签收等未决项目。 [打包记录](../../work/p7-release-v0.1.0-1798443481840/windows-package.log) · [上传核验](../../work/p7-release-v0.1.0-1798443481840/publish.log)
