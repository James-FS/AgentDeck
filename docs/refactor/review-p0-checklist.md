# P0 技术验证 · 独立复核检查清单（review-p0-checklist.md）

维护：审查（DeepSeek Flash）。编写日期：2026-12-19。用途：P0 交付后的独立复核对照表，逐项打勾取证。

依据：`docs/refactor/design.md` §8.2（P0 通过条件）、§7（性能与验证 · 必测行为与证据）、§10（标注 P0 的待验证事项）、§6（数据安全协议）；D5 / D19 / D26 / D34 / D35 / D37 / D41 / D42；`AGENTS.md`；`.agents/skills/agentdeck-review/SKILL.md`。

本文件只用于复核，不改变验收标准；判定口径以 design.md 原文为准，本文件只把它翻译成可检查的动作。

---

## 0. 通用规则（每一项复核都先看这一段）

1. **复核只看证据，不看结论**。开发者说"通过"不算证据；要拿命令、原始输出、可复现条件。
2. **四态必须写清**：通过 / 失败 / 未运行 / 受阻。未运行不能写成通过；受阻要说明缺什么。
3. **不能拿旧工程测试当新工程验证**。`apps/`、`packages/`、`tests/`、`fixtures/` 是基准提交 `fd4679c` 的旧实现，它的 43 个 vitest 文件和 playwright 用例只作参考，不构成任何 P0 证据。
4. **不得放宽断言**。复核时对比测试用例的断言强度与验收条件；发现 `assert Ok` 这类只看"不报错"的断言，按缺陷记录。
5. **隔离环境**：写入类验证只允许在 `tempfile` 临时目录或明确的探针目录；不得触碰真实客户端目录（`%USERPROFILE%\.codex`、`~/.claude` 等）、不得触碰旧版数据库。复核时先确认被审测试的路径来源。
6. **取证记录格式**（每条至少写这五项）：环境（OS build / 令牌是否提权 / 构建 profile）、命令、原始输出（贴关键片段，不是转述）、判定（四态）、文件与行号。
7. **reviewer 不修代码**：发现问题只出报告，不提交改动；不复测自己改的东西。
8. 结论模板见文末 §10。

### 0.1 本机环境事实（我自己实测，2026-12-19 凌晨；后续复核以最新实测为准）

| 项目 | 我的实测结果 | 备注 / 与 Lead 记录不一致处 |
|---|---|---|
| Node / pnpm | `node v24.22.3`、`pnpm 11.22.0`；`.nvmrc` 写 `24.7.0` | 版本与仓库 `.nvmrc` 不一致，`engine-strict=true` |
| Rust | `rustup 1.29.4`；`rustc 1.100.1 (20ddd0171)`；`cargo 1.100.1` | 二进制在 `%USERPROFILE%\.cargo\bin`，**不在系统 PATH**，调命令前须自行前置 PATH |
| 工具链 | `stable-x86_64-pc-windows-msvc`（默认，含 clippy/rustfmt/rust-docs）、`stable-x86_64-pc-windows-gnu`（**只有 cargo/rustc/rust-std/rust-mingw，没有 clippy/rustfmt**） | CI 里 `cargo clippy`、`cargo fmt --check` 只能在 msvc 工具链下跑 |
| cargo 源 | `~/.cargo/config.toml`：`crates-io` → `sparse+https://rsproxy.cn/index/`；`[http] check-revoke=false`；`[net] git-fetch-with-cli=true` | 已缓存 336 个 crate / 63.4 MB |
| MSVC C++ 工具集 | **缺失**。`vswhere -all -products * -format json` 返回 `[]`；`C:\Program Files\Microsoft Visual Studio\{18,2022}` 存在但**目录完全为空**（`dir /a` 只有 `.`/`..`）；全盘无 `cl.exe`/`link.exe`；无 clang/LLVM | 与 Lead 一致。VS Installer 本身在：`C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe`（版本 4.13.39） |
| Windows SDK | `10.0.26100.0`：`Include` 存在，`Lib\10.0.26100.0\{um,ucrt}\x64` 有 `.lib` | 与 Lead 一致 |
| WebView2 Runtime | `159.0.4402.55`，`C:\Program Files (x86)\Microsoft\EdgeWebView\Application\159.0.4402.55\msedgewebview2.exe` | 与 Lead 一致 |
| 构建判定（我自己跑） | 最小 crate `cargo build`（msvc）→ `error: linker link.exe not found`；`cargo +stable-x86_64-pc-windows-gnu build` → 成功，产物能运行打印 `ok` | 确认：msvc 路径被链接器卡住，gnu 可跑但不是受支持路径（decisions R4） |
| 新增工具（开发侧进行中） | `%USERPROFILE%\agentdeck-toolchain\msys\mingw64\bin\gcc.exe`（msys2 mingw 工具链，00:27 落地）；`src-tauri/target/zig/node_modules/@ryoppippi/zig-win32-x64/zig.exe` | 属备选路径排查产物，不是正式工具链 |
| 目录链接 | `mklink /J` 成功（`LinkType=Junction`，可读写）；`mklink /D` **失败**「You do not have sufficient privilege」；`rmdir <junction>` 退出码 0，源文件仍在 | 与 acceptance.md 一致 |
| 令牌权限 | `BUILTIN\Administrators` 为 *deny only*；`whoami /priv` 只有 SeShutdown/SeChangeNotify/SeUndock/SeIncreaseWorkingSet/SeTimeZone，**无 SeCreateSymbolicLinkPrivilege**；`AppModelUnlock\AllowDevelopmentWithoutDevLicense` 为空 | 我**离开沙箱**（danger-full-access，非提权）重测：`mklink /D` 仍然失败，junction 仍成功 → 结论是令牌本身限制，不是沙箱造成的 |
| 网络 · 沙箱内（Node fetch，OpenSSL） | `github.com` 200、`static.rust-lang.org` 200、`index.crates.io` 200、`crates.io` 403（可达，仅 UA 限制）、`aka.ms` 200、`nuget.org` 200、`pypi.org` 200、`mirrors.tuna.tsinghua.edu.cn` 200、`rsproxy.cn` 200、`registry.npmmirror.com` 200、`download.visualstudio.microsoft.com` 404（可达） | 沙箱内 Node 的 HTTPS 正常 |
| 网络 · curl / Schannel | 沙箱内：`curl.exe 8.23.0` 访问任意 HTTPS 均失败 `curl: (35) schannel: AcquireCredentialsHandle failed: SEC_E_NO_CREDENTIALS`，`--ssl-no-revoke`/`-k` 无效；`cargo fetch` 在沙箱内同样报该错。**离开沙箱（danger-full-access，仍非提权）后全部恢复**：`curl` 对 `github.com`/`rsproxy.cn`/`registry.npmmirror.com`/`static.rust-lang.org` 返回 200、`aka.ms/vs/17/release/channel` 301、`crates.io` 403、`download.visualstudio.microsoft.com` 404；`cargo fetch` 成功（`Locking 7 packages`） | **与 Lead 记录的"crates.io / static.rust-lang.org / aka.ms / github.com 直连 TLS 握手失败"不一致**：该现象只在沙箱内复现，沙箱外可达。请其他成员报 TLS 错误时先标注"沙箱内 / 沙箱外" |
| VS 引导器可下载性 | `https://aka.ms/vs/17/release/channel` 301 → `.chman`；`https://aka.ms/vs/17/release/vs_BuildTools.exe` 200，`content-length 4472384`，实测真的读到 64 KB 以上数据流 | **与 decisions.md R3 的"aka.ms 被网络阻断"不一致**：下载链路当前可用；MSVC 安装的卡点更可能是 **UAC / 管理员确认**，而不是网络 |
| 系统 | 注册表 `ProductName=Windows 10 Home China`、`EditionID=CoreCountrySpecific`、`DisplayVersion=26H2`、`Build 26300.10251` | progress.md 写"Windows 11 家庭版"：build 号一致，建议性能报告统一以 build 号表述 |
| 硬件 | AMD Ryzen 7 8845H（16 逻辑 CPU）；物理内存 31.3 GB（空闲约 7.9 GB `Available MBytes`）；C: 129.7 GB / D: 125.7 GB 可用 | 与 Lead 一致 |
| Git / CI | `git 2.51.0.windows.1`；`LongPathsEnabled=1`；仓库**无 `.github/` 目录**（`Test-Path .github` = False） | P0-9 CI 尚未落地 |
| 沙箱事实（非缺陷） | `workspace-write` 下通过管道调 `git`/`pnpm`/`whoami`/`vswhere`/`fsutil` 被拒（`Access to path '\\.\pipe\LOCAL\dotnet_*' is denied`）；改用 `cmd.exe /c … > file` 或 `Start-Process -RedirectStandardOutput` 可正常执行。`node` 可正常联网；`curl.exe`/`cargo` 在沙箱内 TLS 失败（见上两行），沙箱外正常 | 复核取证统一用"cmd 重定向到文件再读"；需要网络的验证要注明是否在沙箱内核过 |

> 复核纪律：上表是**我实测**的快照。正式复核当天要重跑一遍关键项（Rust 版本、MSVC、WebView2、链接权限），并在复核报告里写"复核时刻的实测值"，不要引用本文。

---

## 1. P0-C1 Rust ↔ Vue 通信与生成绑定可构建（D37 / D19 / §8.2 P0 第 1 项）

**验收对象**
- 一个真实的 Tauri 2 应用：Rust 端定义命令 + 事件 + 错误类型；前端 Vue 通过生成绑定调用；Rust 端 `Result<T, E>` 的错误能传到前端并被类型化。
- 绑定由 Rust 侧生成（specta / tauri-specta），生成文件禁止手改。

**通过判定（逐项打勾）**
- [ ] 存在一条**单一构建命令**能把「生成绑定 → 前端类型检查 → 前端构建 → Rust 构建」串起来，且这条命令我从干净状态能跑通。
- [ ] 绑定文件头部有机器生成标记，且仓库对该文件声明了换行规范（`.gitattributes`）。
- [ ] **生成可复现**：重跑生成命令后 `git diff --exit-code <绑定文件>` 为空（无差异）。这是 D37 的核心判据。
- [ ] **生成会覆盖手改**：人工把绑定文件改一个字符后再跑生成，改动必须被覆盖回去（或命令直接失败并报错）；把这次实验结果连命令一起记进证据。
- [ ] **反向一致**：在 Rust 侧改一个字段名再生成，绑定文件的差异精确落在该字段上，前端不手改也能通过 `vue-tsc`。（做完记得还原。）
- [ ] 类型检查真的跑：命令里含 `vue-tsc --noEmit`（或等价），**不能只有 `vite build`**（vite 不做类型检查）。
- [ ] 错误传播**有实证**：调用一个会返回 `Err` 的分支（如协议版本不匹配），前端拿到带标签的错误并显示，不是"永不失败"的成功路径。
- [ ] 事件契约存在并可收到：事件名与负载（`resources-changed` + 来源标识）由 Rust 定义、由生成文件导出；前端 `listen` 后能实际收到一次。
- [ ] 生成命令失败时**不会静默继续**（构建脚本里没有 `|| true`、没有忽略错误码）。
- [ ] 记录生成链路的版本：tauri / tauri-specta / specta / specta-typescript 版本全部锁定（`=` 精确版本），并写进证据（§10 要"类型生成版本"）。

**需要的证据形式**
- 命令 + 原始输出（含退出码）：先 `rm` 生成文件 → 跑构建命令 → 生成文件内容 + `git diff --stat`。
- 手改/还原实验的完整记录（改什么、跑什么、输出是什么、如何还原）。
- 一次实际运行的证据：`cargo run` 起窗口、前端显示通信结果、事件计数增长（截图或日志；截图须带窗口标题与时间）。

**常见「看着通过其实没通过」**
- 绑定文件是**手写**的（只有那句"generated"注释，实际生成命令从未跑过）→ 用"重跑生成后 diff 为空"来打假。
- 只有 `vite build` 通过就称"类型一致"；`vue-tsc` 一次都没跑。
- 只验证了 `cargo test` 里的普通函数，**没有真的起过一次窗口**；或前端用 mock invoke 的截图当集成证据。
- 骗过生成一致性：把生成结果 commit 了、但生成命令在别人机器上根本跑不了（依赖未安装/命令不存在）。
- 事件只在单元测试里手工调闭包触发，没验证真实 IPC。
- 报"版本固定"，实际 Cargo.toml 用的是宽松范围或未写进证据。

---

## 2. P0-C2 SQLite 结构与升级（D26 / §8.2 P0 第 2 项 / §6）

**验收对象**
- 新版独立的 SQLite 库：初次建库 + 从旧版本（低 `user_version`）升级 + 失败路径。
- 新版数据目录与旧数据隔离（`%LOCALAPPDATA%/AgentDeck/`），**不迁移、不写、不删旧库**（D25 / D26）。

**通过判定**
- [ ] 升级测试**先构造真实的旧版本数据库文件**（用 SQL 字面量或旧版 schema 脚本建库并写 `PRAGMA user_version=1`/更早），再跑新版迁移；不是"先跑新迁移再改 user_version"。
- [ ] 迁移在**单个事务**内；断言升级后的 `user_version` 与数据同时正确（只断言 user_version 不算）。
- [ ] **幂等**：对已是最新版本的库再跑一次不报错、不改数据（必须放开旧代码路径重跑，而不是注释掉）。
- [ ] **未知/更高版本 fail fast**：`user_version` 高于程序支持值时给出明确错误，不静默当"已最新"跳过。
- [ ] **外键真的开着**（`PRAGMA foreign_keys=ON` 有断言；`rusqlite` 默认不开）。
- [ ] **失败路径有验证**：迁移中途失败要能回滚到原版本（可用只读/锁表/注入失败构造），失败后磁盘状态被检查（库文件仍可用、无半迁移结构）。
- [ ] 数据库路径来自真正的数据目录解析，测试断言"写进的是临时隔离目录"，不会落到仓库或用户目录。
- [ ] 没有"拿旧工程数据库试跑"的痕迹（旧库在旧路径，不能被新版打开）。

**需要的证据形式**：`cargo test -- --nocapture` 原始输出（含测试名 + 断言失败/成功）；落盘文件路径；必要时贴迁移后的 `sqlite3 .schema` / `PRAGMA user_version` / `PRAGMA foreign_key_list` 输出；写清测试用的是 `tempfile` 还是固定路径。

**常见假通过**
- 只能在 `:memory:` 里过，磁盘文件路径未验证。
- 断言只查 `user_version`，不查旧数据还在。
- "幂等"测试其实是"同版本第二次 migrate 什么都不做"，没覆盖**中途失败后重试**。
- 把 `PRAGMA foreign_keys` 的开启写在注释/文档里，代码没开。
- 用旧工程（TypeScript `packages/storage`）的测试来证明新库升级。
- 迁移把表删了重建，数据看起来对，但旧字段丢了没有断言。

---

## 3. P0-C3 Windows 目录链接创建与安全解除（D5 / §10 P0–P4 行）

**验收对象**
- 普通用户令牌下创建目录链接（本机确认：只有 **junction** 可用，符号链接需要管理员或开发者模式）。
- 解除链接只删链接、不删源、不穿透；目标异常时拒绝。
- 权限受限时给出**显式失败**，**绝不静默降级为复制**（§10 原文：未验证前不得自动改为复制）。

**通过判定**
- [ ] 创建后的链接**确实是重解析点**：`dir /AL` 显示 `<JUNCTION>`，或 Rust 侧 `symlink_metadata().file_type().is_symlink()` 为真；**不能只看 `is_dir()`**。
- [ ] 经链接读到内容与源一致；且**源目录下没有任何新增文件**（证明不是复制的副本）。
- [ ] 解除后：链接不存在（`symlink_metadata` → `NotFound`）、源目录文件内容与数量不变、源目录里没有多出备份/临时文件。
- [ ] **负向用例 1**：链接位置被换成普通目录 → 解除拒绝并报错，该目录仍存在。
- [ ] **负向用例 2**：链接指向了另一个目录（不是预期源）→ 解除拒绝并报错，链接仍在。
- [ ] **权限受限用例**：用 `icacls` 给可丢弃的父目录加拒绝访问后创建失败（`PermissionDenied`），断言 `err.kind()` 是权限错误、**目标位置没有产生任何副本**、源文件完好。（icacls 只允许作用在 `tempfile` 里的一次性目录。）
- [ ] 解除链接走的是**显式删链接的原生调用**（如 `fs::remove_dir` / `RemoveDirectoryW`），代码里没有 `remove_dir_all` / 递归遍历路径（`grep` 确认）。
- [ ] 链接创建失败时错误信息可读，带上失败位置与原因；**不允许** `catch` 后改成复制、改名或静默继续（读一遍所有 `Err` 分支确认）。
- [ ] 复核时记录**运行时令牌**：当前令牌是 Administrators 组 deny-only、无 `SeCreateSymbolicLinkPrivilege`、开发者模式关闭——这条要在证据里写明，否则别人无法复现"为什么能建 junction 不能建 symlink"。
- [ ] 已知边界写进报告：符号链接在本机不能创建（`mklink /D` 明确失败），客户端是否识别 junction 属 §10 待验证项，**未验证不能声称"客户端能识别"**。

**需要的证据形式**：测试原始输出；`cmd /c dir /AL`（或 `fsutil reparsepoint query`）前后对比；链接解除后 `dir` 源目录输出；`icacls` 前后输出；令牌信息（`whoami /priv`、`whoami /groups` 里 Administrators 的 deny-only 行）；说明运行是否提权。

**常见假通过**
- 用复制实现的"分发"被当成链接：断言只查目标能读到文件。
- 只用管理员/提权令牌跑过一次，没记录；换成 deny-only 令牌就失败。
- 解除时依赖 `Remove-Item -Recurse` 的偶然行为（我的实测：它确实不穿透 junction），但代码里用的是递归删除——必须看代码，不看现象。
- 权限受限分支被 `catch` 掉后 fallback 到复制，测试还"通过"。
- 单元测试只在临时目录建链接，**没有验证源目录保持干净**。
- 把"junction 可以创建"吹成"Windows 目录链接问题解决"，跳过"客户端是否识别"。

---

## 4. P0-C4 文件监听（D2 / §8.2 P0 第 2 项 / §7）

**验收对象**：`notify` 监听目标目录，把变化以事件推给前端；只读，不改客户端任何文件。

**通过判定**
- [ ] 触发是**真文件操作**：测试/演示中对文件做 create / modify / delete，事件产生；不是手工调用回调函数。
- [ ] 事件内容是契约里的名字与负载（`resources-changed` + 来源标识），不只是一个计数器。
- [ ] 一条变化**只来一次**（记录事件计数，不是"来了就行"）。
- [ ] **重启/重建后不重复订阅**：窗口销毁再建（或 watcher 重建）后，同一条变化仍只触发一次（次数可数）。
- [ ] watcher 能被释放：停止/关闭后同样的文件变化不再产生事件。
- [ ] 监听**只读**：验证过程中被监听目录内文件的 mtime、大小、内容哈希不变（前后对比）。
- [ ] 监听失败（目录不存在、无权限）→ 明确错误上抛，不允许 `eprintln` 后继续运行（当前实现直接用 `eprintln!("watch failed")` 属可接受的最低限度还是缺陷？按 §4「不得吞异常/静默降级」判为缺陷，除非高层可见状态会改变）。
- [ ] 递归范围与性能：只监听受影响来源（§7「按受影响来源更新」），不做全盘定时轮询。

**需要的证据形式**：测试输出；实际运行日志；事件时间戳；被监听目录前后哈希；`grep` 确认没有 timer/poll 全盘扫描；记录目录规模与延迟（"本地文件变化至界面更新 ≤ 2 秒"是 P7 阈值，P0 只给实测值）。

**常见假通过**
- 只测"回调被调用"，不验证 IPC 到前端。
- 没有重复订阅检查（重建后事件翻倍，日志看起来"正常"）。
- 用 `--cycle` + `sleep(10)` 自动重建，但真正关心的"关闭期间"有没有事件没采。
- 检查了 `notify::watcher` 存在就断言监听有效。

---

## 5. P0-C5 增量读取不重不漏（§7 必测行为 / D18 / §5.3）

**验收对象**：增量游标 + 去重 + 与 SQLite 同事务提交；固定已知总量的样本。

**通过判定（必须逐条有断言与输出）**
- [ ] **完整 vs 增量一致**：固定样本，一次完整扫描的结果与"逐次增量追加读"的结果，**记录数 + ID 集合**都相同（不是只看条数）。
- [ ] **半条记录**：写一半（无换行）→ 本轮不计；补全后下一轮能拿到，**不丢不重**。
- [ ] **追加**：追加 N 条 → 只拿到新增的 N 条。
- [ ] **重复读取**：无变化时再读一次为空。
- [ ] **轮换**：文件被 rename 走去、新建同名文件 → 按文件身份（同 file id/句柄）识别，针对新文件的游标重置，旧内容不重复计。
- [ ] **截断**：文件长度小于游标位置 → 游标重置，重读；不产生负数偏移。
- [ ] **计数重置 / 累计快照**：如涉及绝对累计计数，必须按差值处理，**不得把每行值相加**（§5.3.1）。
- [ ] **去重落库**：去重记录写在 SQLite（可重启后仍生效），不是进程内 `HashSet`；断言"重启后再读不重复计"。
- [ ] **游标与记录同事务**：模拟在提交前后中断（或检查代码/事务边界），重启后不重不漏。
- [ ] **原日志删除不级联删统计**（D18）：删掉源文件后，已入库统计仍在。
- [ ] 缺失指标标为不可用，不写成 0；未验证字段不要伪造。

**需要的证据形式**：测试名 + 原始输出；样本文件内容（明示总条数）；每一步读到的 ID 列表；库内最终计数；重启/中断模拟过程说明。

**常见假通过**
- 样本 ID 是 `1..N` 单调递增，于是"按偏移读"和"按 ID 去重"看不出区别 → 要求样本含**非单调或重复 ID**。
- 只测"读两遍第二遍为空"，没测轮换/截断/半条。
- 去重只存在内存里，测试在同一个进程内完成 → 重启后重复计。
- 断言写 `assert!(!ids.is_empty())` 就称"不重不漏"。
- 用 `Vec` 模拟库表，从不落盘验证。
- "事务"只在文档里写，SQL 实际是两条独立语句。

---

## 6. P0-C6 窗口销毁重建与 WebView 释放（D35 / §8.2 P0 第 2 项 / §7）

**验收对象**：关闭主窗口释放 WebView2；重建后功能可用；常驻部分（Rust 任务/托盘占位）留活。

**通过判定**
- [ ] 关闭主窗口后，**WebView2 子进程数下降**（`msedgewebview2.exe` 进程数/工作集），且 Rust 主进程仍在。
- [ ] 重建窗口后：IPC 仍能调用、事件仍能收到（不是"窗口出现了就算"）。
- [ ] 重建后监听**没有重复**（见 §4：同一变化只触发一次）。
- [ ] 给出**数字**：进程数、WorkingSet/私有字节、测量时刻、构建 profile（debug 还是 release，必须写明）、重复次数（≥3 次，列每次值）。
- [ ] 数字口径写到子进程：**必须包含 WebView2 子进程**（§7 明确"包含应用相关 WebView2 子进程"），不是只算 Rust 进程。
- [ ] 重建路径可复现：写明触发方式（如 `--cycle` 参数）和等待时间；不要用"我手动点了一下"。
- [ ] 未做或做不了的（如托盘常驻）明确记"未验证"，不补结论。

**需要的证据形式**：可复现脚本（PowerShell `Get-Process` / `Get-CimInstance Win32_Process` 取 `WorkingSetSize` 与 `ParentProcessId`，含 `msedgewebview2` 进程树）+ 原始输出 + 采样时间线；构建 profile 与命令。

**常见假通过**
- 只截图"窗口关掉了"，一个数字都没有。
- 把 debug 构建的数字当性能基线（D34 要 Release）。
- 进程统计漏掉 WebView2 子进程，内存看着很小。
- 重建只验证 `WindowBuilder.build()` 成功，没验证 IPC 可用。
- 用 `sleep(10)` 后自动重建，但**释放峰值/中间态**没采样，无法证明真的释放。
- 拿任务管理器截图代替可复现数据。

---

## 7. P0-C7 正式性能门槛的确定方式（D34 / §7）

**验收对象**：P0 的制度性交付——**用实测数据支撑的阈值提案**，交产品负责人确认（D44：P0 由产品负责人确认）。P0 不能自行把 §7 初步目标宣布为正式阈值，也不能声称"性能已达阈值"。

**通过判定**
- [ ] 测量报告写明全部口径项：硬件（CPU/内存/磁盘）、OS 与 build、WebView2 版本、构建参数（cargo profile、是否 `--release`、`strip`/`lto`/`codegen-units`、tauri build 方式）、样本规模（资源数、会话数、DB 大小）、测量窗口、重复次数与每次原始值。
- [ ] 覆盖 §7 表格里的项目（缺的必须标"未测"）：安装包大小（不含 WebView2）、冷启动至可操作、托盘唤起、后台常驻内存、正常窗口内存、空闲后台 CPU、已索引搜索、常规页面切换、文件变化至界面更新。
- [ ] 数字来自 **Release** 构建；debug 数字只能作参考并显式标注。
- [ ] 多次测量给**每次原始值**（不只平均值），并注明离散度。
- [ ] 阈值写成分离的提案文档（写清"待产品负责人确认"），不是并入 design.md。
- [ ] 内存与 CPU 口径含 WebView2 子进程；CPU 采样窗口足够长（空闲平均，不是瞬时）。
- [ ] 结论措辞与证据一致：未测写未测，不能把"看起来还行"写成"满足 §7"。

**需要的证据形式**：测量脚本 + 原始输出（JSON/CSV/日志）+ 每次采样值 + 阈值提案条目（项目 / 实测值 / 建议阈值 / 依据）。

**常见假通过**
- 把 §7 的初步目标照抄成"已确定的正式阈值"。
- 只有一次测量、只有一个平均数。
- debug 构建的数据、或样本规模极小（几条资源）却不说。
- 内存只算 Rust 进程。
- 报告里"安装包大小"用的是未打包的二进制体积。
- 用"P0 只需验证可行性"跳过测量。

---

## 8. P0-C8 基础 CI（D42）

**验收对象**：`.github/workflows/*.yml`，覆盖 §7 末条要求的门禁。

**通过判定**
- [ ] 存在 workflow 文件，覆盖：格式（`cargo fmt --check` + 前端格式/ESLint）、类型（`tsc`/`vue-tsc`）、**生成契约一致性**（重新生成绑定后 `git diff --exit-code` 必须为空——这是 D37 的自动化把关）、`cargo clippy`（建议 `-D warnings`）、单元测试、Windows 构建。
- [ ] **真实跑过一次**：有可见的 run 记录与日志（贴链接或日志片段）。没有的话只能记"未运行"。
- [ ] 工具链固定：`rust-toolchain.toml` 或 workflow 里锁定 toolchain 版本；node/pnpm 版本固定（注意 `.nvmrc` 写 24.7.0 而本机 24.22.3，需统一）。
- [ ] 没有 `continue-on-error: true`、没有条件跳过的 job 冒充门禁。
- [ ] 不要求私有凭据（公开仓库/无 secret 也能跑）。
- [ ] 注意本机现状：仓库**当前没有 `.github/` 目录**（我 2026-12-19 实测），且本机 curl/Schannel 与沙箱限制会影响验证——CI 是否真的能跑，要在能到达 GitHub Actions 的环境里确认。

**需要的证据形式**：workflow 文件路径与内容；一次运行的日志或运行页；本地能替身验证的就写清哪些项是本地验证、哪些项尚未在 CI 上跑。

**常见假通过**
- 写了 workflow 但从未推上去跑，文档里写"CI 已通过"。
- 门禁里缺"生成一致性"这一条（最容易被省）。
- `cargo clippy` 只在 msvc 工具链可用（本次实测 gnu 工具链无 clippy），写成默认工具链即可但要在证据里说明。
- 用 `npm run test`（旧工程）当新工程的测试门禁。

---

## 9. 横向红线（任一条命中即退回）

- [ ] 用旧工程（`apps/`、`packages/`）测试/构建结果充新工程证据。
- [ ] 用界面模拟数据、mock invoke 当集成证据。
- [ ] 未运行的项被记为通过；或"受阻"被写成"通过"。
- [ ] 删除/跳过/放宽现有测试，或断言被弱化（对比基准提交 `ac7c4e0` 的测试文件）。
- [ ] 写入类测试落到真实客户端目录或用户目录。
- [ ] 生成的绑定被手改，或缺重新生成一致性检查。
- [ ] 权限受限时静默降级（复制/跳过/改名）而不是显式失败。
- [ ] 错误的数字口径（只算 Rust 进程、debug 当 release、平均值代替原始值）。
- [ ] 未经批准的行为变化（范围/选型/决策变更）：按 D49 必须由产品负责人批准并在 decisions.md 记录。
- [ ] 文档结论与实测输出不一致（复现命令与文档描述不符）。

---

## 10. 复核结论模板（写给 Lead）

```
## P0 独立复核结论（reviewer）
日期：YYYY-MM-DD  审查范围：<commit/文件清单>  复核环境：<OS build / 令牌 / 构建 profile>

| 检查项 | 判定（通过/失败/未运行/受阻） | 证据（命令 + 关键输出摘录） |
|---|---|---|
| P0-C1 通信与生成绑定 | | |
| P0-C2 SQLite 升级 | | |
| P0-C3 链接与解除 | | |
| P0-C4 文件监听 | | |
| P0-C5 增量读取 | | |
| P0-C6 窗口重建/WebView 释放 | | |
| P0-C7 性能门槛提案 | | |
| P0-C8 基础 CI | | |

缺陷清单（每条：严重程度 / 文件:行号 / 问题 / 触发步骤 / 预期 vs 实际 / 影响 / 修复方向）：
疑点与未覆盖项：
最终结论：通过 / 退回 / 验证受阻（各检查项不得混写）
```

---

## 附：本次编写时刻的状态说明

- 本清单编写时（2026-12-19 00:30–00:50）新工程仍在写入中：`src/`、`src-tauri/` 有骨架与探针（`src-tauri/src/{commands,storage,library,desktop,usage}/mod.rs` 内为 `#[cfg(test)]` 探针），`docs/refactor/{progress,decisions,acceptance}.md` 由 Lead 维护，`docs/refactor/toolchain.md` 尚未出现。
- 我**未做**任何实现审查，**未**安装工具链、**未**弹 UAC、**未**修改被审代码、**未** commit。
- 已观察到但不在本轮结论内的风险提示：`src-tauri/target/debug/agentdeck-p0.exe`（00:27，249 MB）由 **GNU 工具链**构建（`.rustc_info` 的 host 为 `x86_64-pc-windows-gnu`）。若它被当作 P0 证据，必须标注"非受支持路径（decisions R4）"，并在 MSVC 链路上重做。
