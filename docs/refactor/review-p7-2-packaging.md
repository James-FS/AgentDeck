# P7-2 F53 Windows 打包与 Release 验证独立审查报告

日期：2026-12-26\
审查：独立 reviewer（worker `y83mgfmws98qxh4f4syf14dl`）\
工作树：`D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie`（分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`）\
审查对象：P7-2（F53 Windows x64 安装版/免安装包与 Release 构建），开发者报告 `e1b8ajejdl0ueqgwb2xmwbta`、证据 `work/p7-2-pack-20261226/results.txt` 及 `build-20261226-182144-6585/`。\
结论：**PASS WITH NOTES（通过，附交付时效与未验证限制）**

- 打包脚本、安装器源码、README、三件交付产物、PE/ZIP 结构、离线快照重建、安装/覆盖/解压沙箱验证均已完成；**未发现安装器越权写入、网络/HKCU Run 触碰、执行载荷、路径穿越或包体超限**。
- **1 项 Major（交付时效/集成）**：交付产物来自 18:23 的冻结快照，审查期间（约 18:30 后）工作树因并行任务继续变化（`update.rs`、`datapackage.rs`、`library/mod.rs`、新增 `library/portable.rs`，`bindings.ts` 也由 `6DA51361…` 变为 `8CC474ED…`）；当前产物不再代表最新工作树，**最终交付/P7-5 前必须用最终源码重新打包并复核**。
- **2 项 Minor**：隔离动态测试用 `AGENTDECK_TEST_ROOT` 短路，未真正动态验证 `appDirectoriesOverride.localData=$LOCALDATA/AgentDeck` 或生产 WebView2 profile 路径；`packaging.ps1` 自身缺少快照漂移/载荷一致/包体预算校验，依赖外部 `verify-packages.ps1` 与人工 CSV，且对并发源码变动无保护（本轮复跑观察到一次 `mod portable` 竞态失败）。
- 其余为 Note（非逐字节可复现、无卸载登记/无 Authenticode、旧验证日志指向早一轮构建）。生产 Release 二进制/真实 `%LOCALAPPDATA%\AgentDeck` 数据目录未动态验证，`results.txt` 已如实披露；本轮遵守约束未运行最终 Release 二进制。

## 1. 基线、产物与独立证据

| 项目 | 实测 |
| --- | --- |
| 审查开始时状态 | `git status --short` **72 条**（原 71 条 + 本次会话早先新增的 `review-p7-1-core.md`）；审查前实现/证据未被清理、提交或切换 |
| 分支/HEAD | `cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13` |
| `src-tauri/target` | **不存在**（P7-2 证据构建在其 `work/.../target`；本轮快照重建也在 `work/p7-4-review-20261226/` 后清理） |
| `docs/refactor/design.md` | mtime 仍为 `2026-12-18 23:39:22`，未改 |
| packaging 源码哈希 | `packaging.ps1=6F654066…9C66`、`setup.cpp=C477E362…4F59`、`README.md=367DD20F…B289`，与 `packaging-source.sha256` 一致；`build-.../setup.cpp` 与当前源码一致 |
| 当前产物目录 | `work/p7-2-pack-20261226/build-20261226-182144-6585/`（`package-build.txt` 指向） |
| 5173 端口 | 无监听 |
| 当前状态漂移（审查中观测） | 18:30 后并行任务修改 `src-tauri/src/{update.rs,datapackage.rs,library/mod.rs}`、新增 `src-tauri/src/library/portable.rs`；`bindings.ts` 从 `6DA513611E2767BCC85FC326403389D23B7C8D8B2E2E558CF517052F1AB08D70` 变为 `8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F`。`frozen-check.txt` 记录审查结束时状态 72、`src-tauri/target` 不存在 |

### 交付产物独立核对（`work/p7-4-review-20261226/artifact-check.txt`）

| 文件 | 大小 | SHA-256 | 核对 |
| --- | ---: | --- | --- |
| `AgentDeck.exe` | 18,011,648 B | `1D080C9A4B9DA17939BD6BBE5913C0EAD80515FE93FC21B2B115EC0177A140B1` | 与 `artifacts.csv`、`verify-integrated.log` 一致；≤30,000,000 B |
| `AgentDeck-Setup.exe` | 18,256,384 B | `2E51431853BF4FF5678EBD40FDC4F545C52CB201EBF7D725850F47CBEC06EBBD` | 与 `artifacts.csv` 一致；≤30,000,000 B |
| `AgentDeck-Portable.zip` | 6,389,034 B | `B54D89BA74920563B9D00733F0782CD143686C670245E5BBF7D82879C0F7FF31` | ZIP 仅含根目录 `AgentDeck.exe`（18,011,648 B）；≤30,000,000 B |

- **载荷一致性**：独立解压 ZIP 到 `work/p7-4-review-20261226/sandbox/Portable/`，哈希为 `1D080C9A…40B1`；用 Setup.exe `--install-dir` 安装到含空格路径的 `work/p7-4-review-20261226/sandbox/Install Space/Programs/AgentDeck/`，输出 `AgentDeck.exe` 哈希同为 `1D080C9A…40B1`；覆盖已有占位文件后再次安装哈希仍一致，目录仅一个 `AgentDeck.exe`。
- **安装器失败路径**：`--install-dir relative\dir` 返回 exit 2 并打印 usage、未创建相对目录；父路径为普通文件时返回 exit 1 并输出 `create_directories` 错误；沙箱运行后 `tasklist` 无 AgentDeck 进程（安装器不启动应用）。
- **PE/结构**：`AgentDeck.exe` 与 `AgentDeck-Setup.exe` 均为 PE32+ x86-64；Setup 仅依赖 `SHELL32.dll`/`ole32.dll`/`KERNEL32.dll`，无网络/注册表 API 导入；Release 依赖为 Windows 系统/WebView2 运行库（`verify/*-pe.txt`）。
- 未验证项目（按约束）：默认无参安装到真实 `%LOCALAPPDATA%\Programs\AgentDeck`、真实 Windows 卸载、最终 Release 二进制启动、真实 `%LOCALAPPDATA%\AgentDeck` 数据目录、真实注册表/HKCU Run；均未触碰。

### 独立复跑/复现尝试

1. **对最终产物快照的离线重建**：将 `build-.../backend` 与 `dist` 复制到 `work/p7-4-review-20261226/repro/`，按 `toolchain.md` §6 使用隔离 `CARGO_TARGET_DIR`/`TEMP` 执行 `cargo build --offline --locked --release --features custom-protocol` → **exit 0**（59.43s，`repro-build.log`），产出同大小 **18,011,648 B** 的 exe；哈希 `F80D83EA8B54B0A741C6CB9526790BC1E7CB51170D7A6D106B79FC1AD2021F42`，与交付 exe 不同（见 §4 Note：非逐字节确定性构建，PE 时间戳/PDB 路径等构建元数据差异；功能与体积一致）。
2. **`packaging.ps1` 直接复跑尝试**：执行 `pwsh -NoProfile -File src-tauri/packaging.ps1 -OutputDirectory work/p7-4-review-20261226` → **exit 1**（`packaging-rerun.log`）：并行任务在复制快照期间把 `library/mod.rs` 改为引用 `mod portable`，而 `library/portable.rs` 尚未落盘，`rustc` 报 `E0583 file not found for module portable`。该失败是**当前工作树并发变动竞态**，不是 P7-2 冻结快照的产物缺陷；脚本按 `ErrorActionPreference=Stop` 正确失败、未产出错误产物，`src-tauri/target` 未被创建。随后对冻结快照复制件重建成功（上条）。
3. 未重新运行 `verify-packages.ps1` 直接写入旧 `build-.../verify`（避免覆盖旧证据）；已在 `work/p7-4-review-20261226/sandbox/` 独立复现其安装、覆盖、解压、哈希、预算、配置和 PE 检查的全部关键断言；旧 `verify-integrated.log` 最终哈希与产物一致。

## 2. 打包脚本与生成物审查

### `src-tauri/packaging.ps1`

- **输出边界**：`$OutputDirectory` 经 `GetFullPath` 后必须位于仓库 `work/` 下（`StartsWith(work + separator, OrdinalIgnoreCase)`），否则抛出；运行目录为 `build-yyyyMMdd-HHmmss-ffff`，构建失败中断。设置 `TEMP/TMP` 和 `CARGO_TARGET_DIR` 到输出目录，**不写 `src-tauri/target`**；本轮复跑亦确认 `src-tauri/target` 不存在。
- **前端**：只在 `src/` 执行 `vite build --configLoader runner --outDir <run>/dist`，使用本地 `node_modules`，无网络操作。
- **后端快照**：复制 `src`、`icons`、`Cargo.toml`、`Cargo.lock`、`build.rs`、`rust-toolchain.toml` 到 `<run>/backend`，再复制并改写 `tauri.conf.json`：`productName=AgentDeck`、`identifier=dev.agentdeck.app`、窗口标题、`frontendDist=../dist`、移除 `devUrl`、增加 `app.appDirectoriesOverride.localData="$LOCALDATA/AgentDeck"`；其余窗口能力（`main-events`/`popover-events`）和 `bundle.active=false` 保持不变。`src-tauri/tauri.conf.json` 开发配置未被写入（mtime 仍为 `2026-12-25 22:20:28`，内容仍为 `dev.agentdeck.p0`/`devUrl`）。
- **Release 构建**：`cargo build --offline --locked --release --features custom-protocol`，使用 MSVC `cl.exe`、`rust-lld`、静态 CRT、locked 离线缓存；未调用任何网络、下载、注册表或真实用户目录命令。
- **安装器/包**：`rc.exe` 将 `AgentDeck.exe` 编为 `RCDATA 101`；`cl.exe /MT /O2` 编译 `setup.cpp` 生成 `AgentDeck-Setup.exe`；`Compress-Archive -CompressionLevel Optimal` 生成仅含根 `AgentDeck.exe` 的 ZIP；`artifacts.csv` 记录三件产物路径/字节数/SHA-256。
- **观察（Minor，见 §4）**：脚本自身不校验复制前后源文件一致、不校验安装器载荷/zip 与 Release 哈希一致、不校验 ≤30 MB 预算、不验证共享数据目录配置；这些检查由独立 `verify-packages.ps1` 和外部 `integrated-rust-snapshot.csv` 完成，脚本对并发源码变动无保护（本轮实测竞态）。

### 安装器 `src-tauri/packaging/setup.cpp`

- **安装路径**：默认 `SHGetKnownFolderPath(FOLDERID_LocalAppData)` + `Programs/AgentDeck/AgentDeck.exe`（当前用户目录，无需管理员）；`--install-dir ABSOLUTE_DIRECTORY` 仅在参数数=3 且 `fs::path::is_absolute()` 时接受；相对路径/多余参数返回 usage（exit 2）。
- **覆盖与失败处理**：在目标目录创建随机临时文件 `GetTempFileNameW`，`CreateFileW` 打开、`WriteFile` 写入嵌入资源并校验 `written == size`，关闭后 `MoveFileExW(..., MOVEFILE_REPLACE_EXISTING)` 原子替换；失败或异常时 `DeleteFileW` 清理临时文件并返回错误；不删除其他文件（沙箱覆盖/坏父路径/相对路径均验证）。
- **不启动应用/不注册 Run/不写系统位置**：源码无 `CreateProcess`/`ShellExecute`/注册表/启动项操作；导入仅 SHELL32/ole32/KERNEL32（`SHGetKnownFolderPath` 需 shell32；无网络/注册表 DLL）；运行后无 AgentDeck 进程。默认目录位于当前用户 LocalAppData，`--install-dir` 需用户显式指定。
- **不验证写入后哈希**：仅依赖单次 `WriteFile` 返回值及 `MoveFileEx` 成功；独立测试从安装结果复算 SHA-256 与 Release 一致（见 §1）。非阻断观察。
- **卸载**：不写 Windows 卸载项/快捷方式；README 明确“关闭应用后手动删除已安装的 exe”，`results.txt` 也披露“无系统卸载项”。P7-2 无卸载器。

### 便携 ZIP 与数据目录契约

- ZIP 为 `Compress-Archive` deflate 单文件条目 `AgentDeck.exe`，无目录/额外文件/脚本；解压后与 Release 哈希一致。
- 两个分发物内嵌**同一字节**的 `AgentDeck.exe`（安装哈希和 ZIP 解压哈希均为 `1D080C9A…40B1`）；发布配置写入 `appDirectoriesOverride.localData="$LOCALDATA/AgentDeck"`；生产 `commands::data_dir()` 调用 `app_local_data_dir()`，不依赖可执行文件位置，便携版放在任意目录也应解析到相同 `%LOCALAPPDATA%\AgentDeck`。
- **静态链路核实**（Tauri 2.13.0/tauri-utils 源码，`work/p7-2-pack-20261226/isolation.txt` 亦记录）：`AppDirectoriesOverride::Directories` 的 `local_data` 经 `resolve_override_path` 将 `$LOCALDATA` 交给 `BaseDirectory::LocalData` → `local_data_dir()` → Windows `dirs-sys` 的 `known_folder(FOLDERID_LocalAppData)`，结果为 `%LOCALAPPDATA%\AgentDeck`；该路径已验证为合法变量覆盖（配置被构建/运行解析）。WebView2 默认数据目录在 Windows 亦跟随 `app_local_data_dir`（Tauri 文档说明），但隔离动态测试用环境变量重定向了 WebView2 profile，未动态验证该派生位置。

## 3. 逐项核对摘要

| 审查点 | 结论 |
| --- | --- |
| 产物清单、哈希、大小 | 通过：三件产物与 `artifacts.csv`/`results.txt`/最终验证日志一致；均 <30 MB |
| 离线复现/不写 `src-tauri/target` | 通过（功能级）：脚本 `--offline --locked`；冻结快照独立重建 exit 0；`src-tauri/target` 全程不存在；直接脚本复跑因并行源码竞态失败（见 §4） |
| 网络/真实 HKCU Run/真实用户数据/前台键盘 | 通过：脚本与 setup 源码无网络/注册表/键盘/进程启动；动态操作仅写 `work/p7-4-review-20261226/sandbox/` |
| 安装器行为/路径/权限/失败处理 | 通过（附 Note）：默认当前用户 LocalAppData；测试了空格路径、覆盖、相对路径拒绝、坏父路径失败；不含卸载项/签名，README 披露 |
| 便携 ZIP 结构 | 通过：单文件 `AgentDeck.exe`，与 Release 哈希一致 |
| 发布快照仅改 identifier/localData | 通过：diff 仅显示预期配置差异（`productName/identifier/title/frontendDist/去 devUrl/appDirectoriesOverride` + JSON 格式）；开发 `tauri.conf.json` 未改 |
| 双路径共用数据目录证据 | **静态通过；动态未验证**：静态源码链路正确；隔离 fixture 测试以 `AGENTDECK_TEST_ROOT` 短路并重定向 WebView profile，未证明生产覆盖路径；`results.txt` 已明确生产载荷/真实标准目录未动态验证 |
| Release 生产 binary 未动态验证限制披露 | 已如实披露：未启动最终 Release、未写真实目录/注册表、未测真实默认安装路径/性能/签名 |
| 既有行为/证据保留 | 通过：未改 dev 配置/业务源码/绑定（P7-2 范围内）；旧证据目录保留；当前产物与最新工作树漂移见 §4 |

## 4. 发现清单

### P7-2-M1 — Major（交付时效/集成，不否定冻结快照）：交付产物已落后于当前工作树

- 位置：`work/p7-2-pack-20261226/build-20261226-182144-6585/`（2026-12-26 18:23 构建）及其 `backend/src` 快照。
- 事实：构建时 `integrated-rust-snapshot.csv` 的 53 个源码哈希与当时工作树一致（审查开始核对 0 mismatch）；随后并行任务修改 `src-tauri/src/update.rs`、`src-tauri/src/datapackage.rs`、`src-tauri/src/library/mod.rs` 并新增 `src-tauri/src/library/portable.rs`，`bindings.ts` 由 `6DA51361…8D70` 变为 `8CC474ED…B42F`（审查结束时 `integrated-rust-snapshot.csv` 相对当前为 3 项不匹配且缺少新文件）。因此当前 `AgentDeck.exe`/Setup/ZIP 不包含这些后续修改。
- 影响：若直接以当前三件产物作为最终发布/验收载荷，将缺失后续源码（含 P7-1 相关后续修改/新能力）；P7-2 冻结快照本身可复现、可验证，但不能替代最终集成后的重建。
- 建议：在所有并行源码改动冻结后重新运行 `packaging.ps1`、生成新的快照 CSV/哈希清单、重跑 `verify-packages.ps1` 与本报告所列独立检查，并在 P7-5 记录新建目录与哈希；不要复用旧产物作为最终发布件。

### P7-2-m1 — Minor：`appDirectoriesOverride` 未经动态验证，隔离运行证据不能替代其证明

- 位置：`work/p7-2-pack-20261226/verify-optimized-fixture.mjs`、`optimized-fixture-runtime.log`、`results.txt`；`src-tauri/src/commands/mod.rs:127-135`。
- 事实：该测试启用 `-C debug-assertions=yes` 并设置 `AGENTDECK_TEST_ROOT=home`，`commands::data_dir()` 首先返回 `AGENTDECK_TEST_ROOT`；脚本断言 `state.app_data_dir === home`，两进程共享的是同一环境变量指向的 `fixture-home`。同时脚本设置 `WEBVIEW2_USER_DATA_FOLDER=profile` / `AGENTDECK_P0_WEBVIEW=profile`，WebView2 profile 也被环境变量重定向。因此该动态证据**没有**执行 `$LOCALDATA/AgentDeck` 覆盖解析，也没有验证生产 WebView2 profile 位于 `%LOCALAPPDATA%\AgentDeck`。
- 影响：`results.txt` 已明确“生产载荷启动及真实 Windows 标准数据目录运行验收受阻，未启动最终 Release”，限制披露是诚实的；但“共享同一合成应用数据目录”不能作为 `%LOCALAPPDATA%\AgentDeck` 运行证据，仅静态 Tauri 源码链路支持该结论。无安全缺陷。
- 建议：在验收文档中明确引用静态链路与未动态验证限制；如后续可提供隔离 Windows 用户/沙箱，运行最终 Release 并检查实际 `app_data_dir` 与 `%LOCALAPPDATA%\AgentDeck` 一致（不要在当前用户真实环境直接运行会扫描真实家目录/查询 HKCU 的二进制）。

### P7-2-m2 — Minor：`packaging.ps1` 自身缺少快照稳定性/载荷一致性/预算检验

- 位置：`src-tauri/packaging.ps1:71-100`；`verify-packages.ps1`、`integrated-rust-snapshot.csv` 为外部步骤/证据。
- 事实：脚本复制 backend 源码、构建、编译 setup、压缩 ZIP 并写 `artifacts.csv`；它不校验复制前后源文件一致、不校验 Setup 内嵌载荷与 ZIP 与 Release SHA 一致、不校验 `<30MB`、不校验发布配置是否含目标数据目录（这些由独立脚本/人工 CSV 补足）。本轮直接运行脚本时，并行任务在复制期间修改 `library/mod.rs`/新增 `library/portable.rs`，触发 `E0583` 失败：脚本 fail-fast 正确，但没有快照稳定性检查或自动提示并发漂移。
- 影响：在当前多 Worker 并行工作树中，脚本可能得到竞态失败或混入构建期间改动的快照；依赖人工记得运行 `verify-packages.ps1`。不阻断冻结快照的 P7-2 结论，但削弱可重复的交付保障。
- 建议：在复制前后对 backend 快照做 SHA-256 清单/漂移检查（变化即失败），构建后在同一脚本中强制执行 `verify-packages.ps1` 等价断言（载荷哈希一致、单文件 ZIP、大小预算、配置断言），并写入 `artifacts.csv`/验证日志。

### P7-2-n1 — Note：构建非逐字节可复现

- 使用相同冻结快照与离线环境重建得到同大小 `18,011,648 B` 但 SHA-256 不同（交付 `1D080C9A…40B1`，独立重建 `F80D83EA…1F42`）；差异来自 PE 时间戳/调试目录/PDB 路径等构建元数据，属 Windows/MSVC 链接非确定性。简要说明：`artifacts.csv` 的哈希是每次构建的实际产物哈希（F37 签名应绑定具体构建产物）；不要把“哈希不同”视为产物错误，也不要假设不同构建可复用同一哈希。

### P7-2-n2 — Note：无卸载登记/快捷方式、无 Authenticode 签名、依赖预装 WebView2

- `setup.cpp` 仅复制/替换 `AgentDeck.exe`，不写卸载注册表项/开始菜单/桌面快捷方式，卸载需手动删除（README 已说明）；产物未签 Authenticode；`AgentDeck.exe` 依赖 Windows 已预装 Microsoft Edge WebView2 Runtime，包内不含 WebView2（README/results 已披露）。这些是 F53/P7 范围限制，不是隐藏缺陷；若产品要求标准卸载/签名发布，需后续任务补足。

### P7-2-n3 — Note：旧验证日志与最终构建的对应关系

- `verify-packages.log` 记录的是更早的 `build-20261226-181907-1100` 与哈希 `92AD0DC1…877A`，不是最终交付目录；最终交付验证在 `verify-integrated.log`（哈希 `1D080C9A…40B1`）和 `build-...-182144-6585/verify/`。`results.txt` 已指向最终目录，但 Lead 汇总时不要误引 `verify-packages.log` 的旧哈希。

## 5. 未验证与范围限制

- **最终 Release 生产载荷未运行**：未启动 `build-.../AgentDeck.exe`，因此未动态验证真实 `%LOCALAPPDATA%\AgentDeck` 数据目录、真实 WebView2 profile 路径、真实客户端目录扫描、真实 HKCU Run 查询/开机启动；遵守不触碰真实用户数据/注册表约束。
- 未运行默认无参安装（真实 `%LOCALAPPDATA%\Programs\AgentDeck`）；安装器只在 `work/p7-4-review-20261226/sandbox/` 用 `--install-dir` 验证。
- 未执行 Release 性能指标（内存/启动/CPU/搜索）、未验证安装版/便携版运行中的完整 UI/托盘/WebView2 生命周期；P7-5/最终验收需另行覆盖。
- 未签名发布、未上传/发布、未写真实 GitHub Actions；无真实互联网操作。
- 本轮未改 `design.md`、Lead 文档、业务源码、`tauri.conf.json`、`bindings.ts` 或旧证据；仅在 `docs/refactor/review-p7-2-packaging.md` 新增报告、`work/p7-4-review-20261226/` 新增证据（含沙箱安装/解压副本与日志）。审查前状态 72 条，新增报告后为 73 条（仅新增报告）。

## 6. 本轮写入清单

- `docs/refactor/review-p7-2-packaging.md`
- `work/p7-4-review-20261226/`：`frozen-check.txt`、`artifact-check.txt`、`snapshot-and-drift.txt`、`repro-summary.txt`、`commands.txt`、`packaging-rerun.log/.exit.txt`、`repro-build.log/.exit.txt`、`install1.log`/`install2.log`/`install-invalid.log`/`install-fail.log`、`unzip.log`、`sandbox/`（隔离安装/解压产物）
- 未写 `src-tauri/target`；临时重建 target/repro 目录在记录日志与哈希后已从本证据目录清理。
