# AgentDeck 重构 · P0 工具链与构建环境（toolchain.md）

维护：开发（P0-1）。最后更新：2026-12-19。第 1–9 节基于 Lead 的实测，已由开发独立复核（见 §7.2），并补入 §10 一次性脚本、§11 环境变量必要性矩阵。

适用：design.md §4（D19 核心栈）、§7（性能与验证）、§8.2 P0 行、§10（P0 待验证事项）。

## 1. 结论（一句话）

本机**原本没有 Rust、没有 MSVC C++ 工具集**；2026-12-18 当时还观测到 crates.io / github.com / aka.ms 网络不可达（**该现象现已不能复现，见 §3 与 decisions.md R8**）。
现已通过 **微软官方下载域的官方组件 + rust-lld 链接 + 静态 CRT** 打通 `src-tauri` 的真实构建，
**全程不需要管理员权限（未提权、未改系统设置）**。

`cargo build` / `cargo test` / `cargo clippy` / `cargo fmt` / `--export` / release 构建 / `check.ps1`
现在都能在 `src-tauri/` 里跑通并链接出可执行文件（2026-12-19 已独立复核，见 §7.2）。

> 另有第二条**同样完全可行**的路径：GNU Rust + 完整 MSYS2 mingw-w64 gcc 16.2.0（见 §8.1）。
> 团队标准用本节的 MSVC 路径（Tauri 2 官方 Windows 目标、与 CI runner 一致）；GNU 路径作为备用保留。

## 2. 机器与版本

| 项 | 值 |
|---|---|
| 机器 | AMD Ryzen 7 8845H / 31.3 GB / Windows 11 家庭版中文版 10.0.26300 |
| 非管理员令牌 | `Administrators` 组为 deny-only（`whoami /groups`） |
| Node / pnpm | v24.22.3 / 11.22.0；npm registry = npmmirror；`src/` 用 npm（`src/package-lock.json`），仓库根是旧 pnpm 工程，P0 不用 |
| Rust | rustup 1.29.4；stable 1.100.1；工具链 `stable-x86_64-pc-windows-msvc`（**默认**）与 `stable-x86_64-pc-windows-gnu` |
| cargo 源 | rsproxy 稀疏源（`%USERPROFILE%\.cargo\config.toml`，含 `[http] check-revoke = false`） |
| Windows SDK | 10.0.26100.0（`C:\Program Files (x86)\Windows Kits\10`，含 um/ucrt 的 Lib 与 bin 工具） |
| MSVC 工具集 | 14.44.35207 装在 `%USERPROFILE%\.msvc-toolchain`（用户目录，见 §5）；`cl.exe` 19.44.35230，`link.exe` 14.44.35230.0 |
| WebView2 Runtime | 159.0.4402.55 |
| LongPathsEnabled | 1 |

## 3. 网络事实（决定方案选择）

> **⚠️ 时效更正（2026-12-19，Lead 复查，decisions.md R8）**：下面这段是 **2026-12-18 当时的观测**，
> **现在不能复现**。Lead 复查当日：`aka.ms`、`static.rust-lang.org`、`github.com`、`crates.io`
> 均返回 200（带/不带 `--noproxy`、带/不带 `--ssl-no-revoke` 都通）。
> 推测 12-18 的失败来自当时 `HTTPS_PROXY` 仍指向一个已退出的代理进程。
> **已选方案不依赖任何网络假设**：官方组件已落盘到 `%USERPROFILE%\.msvc-toolchain`，构建不再需要联网。
> 保留本段原文是为了留下真实经过的排障记录，**不要**把它当作当前事实。

2026-12-18 观测：直连 TLS 握手失败（`schannel: failed to receive handshake`）：`crates.io`、`registry.npmjs.org`、`github.com`、`static.rust-lang.org`、`nuget.org`、`pypi.org`、`aka.ms`、`go.microsoft.com`。
当时可用：`rsproxy.cn`、`registry.npmmirror.com`、`mirrors.tuna.tsinghua.edu.cn`、`download.visualstudio.microsoft.com`。
当时 `curl.exe` 访问后两类站点需加 `--noproxy "*" --ssl-no-revoke`（本机证书吊销检查离线）；并且当时**本机 `curl.exe` 的 HTTPS 常直接失败**
（`schannel: AcquireCredentialsHandle failed: SEC_E_NO_CREDENTIALS`），需要下载时改用系统 Python 3.13 的
`urllib`（`%LOCALAPPDATA%\Programs\Python\Python313\python.exe`，其 ssl 正常）。

**这些网络限制对最终方案已无影响**：组件已安装、构建不联网。若将来换机器重装，按 §5/§6 重新解包即可。

## 4. 关键发现：VS 安装器为何装不上，以及如何不装也拿到工具链

1. VS 生成工具安装器两次失败：
   - 以当前用户启动 → UAC 未通过（0x80070642）；
   - `Start-Process -Verb RunAs` → 用户在弹窗中取消。
2. 更根本的原因（**2026-12-18 当时**）：安装器要先取频道清单（`https://aka.ms/vs/17/release/channel`），当时 `aka.ms` 不可达。**该阻断现已不能复现（见 §3 的时效更正）；但 `R5` 的最终方案本来就不走安装器，所以不受影响。**
3. 当时的绕过方式：从 Microsoft 官方下载域取得
   `VisualStudio.17.Release.chman`（17.14.47+38010.16）与
   `VisualStudio.vsman`（该频道目录清单，19350 个包，含每个组件的**官方直链与 SHA256**）。
4. 由此可**不装 VS**，直接从官方下载域取需要的组件（见第 5 节）。

> 临时本机静态服务（`python -m http.server 8731`，目录 `%TEMP%\vschannel`）曾用于给安装器喂频道清单，
> 那条路仍需管理员确认，**最终方案不依赖它**。

## 5. 实际安装到用户目录的官方组件

来源均为 `download.visualstudio.microsoft.com` 官方下载直链（取自 `VisualStudio.vsman`），**逐个校验 SHA256 一致**。

| 官方组件包 | 提供的文件 | 大小 |
|---|---|---|
| `Microsoft.VC.14.44.17.14.Tools.HostX64.TargetX64.base.vsix` | `cl.exe`、`link.exe`、`lib.exe` 及 `c1.dll`/`c2.dll`/`c1xx.dll` 等 | 26.6 MB |
| `Microsoft.VC.14.44.17.14.Tools.HostX64.TargetX64.Res.base.enu.vsix` | `clui.dll`（cl 的语言资源，缺它 `cl` 报 C1510） | 0.23 MB |
| `Microsoft.VC.14.44.17.14.CRT.Headers.base.vsix` | MSVC CRT 头文件（269 个） | 2.1 MB |
| `Microsoft.VC.14.44.17.14.CRT.x64.Desktop.base.vsix` | `libcmt.lib`、`libvcruntime.lib`、`libcpmt.lib` 等静态 CRT | 51.5 MB |
| `Microsoft.VC.14.44.17.14.CRT.x64.Store.base.vsix` | `oldnames.lib`、`legacy_stdio_definitions.lib`、`msvcrt.lib`、`vcruntime.lib` 等 | 28.0 MB |

安装位置（用户目录，不动系统）：

```
%USERPROFILE%\.msvc-toolchain\MSVC\14.44.35207\
  bin\Hostx64\x64\    (cl.exe, link.exe, lib.exe, dumpbin.exe, dll, 1033\clui.dll ...)
  include\            (CRT/MSVC 头，269 个)
  lib\x64\            (25 个 lib)
```
总体积 **约 252 MB**（bin 60.4 / include 14.1 / lib 177.4；Lead 初记 243 MB，按实际磁盘统计更新）。

## 6. 构建环境（可复制）

构建的 C 代码由 `cl.exe` 编译（`cc` crate 需要它），最终链接由 rust-lld 完成，CRT 采用静态链接
（`+crt-static`），因此不依赖本机安装的 MSVC 运行时。

```powershell
$root = "$env:USERPROFILE\.msvc-toolchain\MSVC\14.44.35207"
$sdk  = "C:\Program Files (x86)\Windows Kits\10"
$env:PATH      = "$env:USERPROFILE\.cargo\bin;$root\bin\Hostx64\x64;" + $env:PATH
$env:INCLUDE   = "$root\include;$sdk\Include\10.0.26100.0\ucrt;$sdk\Include\10.0.26100.0\um;$sdk\Include\10.0.26100.0\shared"
$env:LIB       = "$root\lib\x64;$sdk\Lib\10.0.26100.0\ucrt\x64;$sdk\Lib\10.0.26100.0\um\x64"
$env:CC        = "cl.exe"
$env:RUSTFLAGS = "-C target-feature=+crt-static -C linker=rust-lld"

cd src-tauri
$env:TMP = "$PWD\target"; $env:TEMP = $env:TMP     # 见下方「临时目录」说明
cargo build
cargo test
cargo run --locked -- --export   # 重新生成 ../src/generated/bindings.ts
```

**临时目录（建议显式设置）**：`cargo test` 的 `tempfile` 与 `cc-rs` 都要在 `TEMP/TMP` 下建目录。
2026-12-19 在受控（沙箱）上下文里观测到一次 `cargo test` 5 个测试全部失败：
`Custom { kind: PermissionDenied, ... path: "C:\\Users\\<username>\\AppData\\Local\\Temp\\.tmpXXXX" }`；
而同一时刻 `cargo build` 正常。普通用户终端（默认 `TEMP=%LOCALAPPDATA%\Temp`）下复核 `cargo test` 5/5 通过。
结论：默认 `TEMP` 的权限随上下文变化，**脚本里显式把 `TMP`/`TEMP` 指到本工程 `target`** 才确定可复现
（`src-tauri/P0.md` 也是这么要求的）；只跑 `cargo build` 时不需要。

## 7. 已验证的真实结果

### 7.1 Lead 执行（2026-12-19）

| 检查 | 命令 | 结果 |
|---|---|---|
| `cl.exe` 可编译 C | `cl /nologo /c /Z7 a.c` | 通过（生成 .obj） |
| rusqlite bundled 构建并运行 | probe crate（rusqlite 0.37 bundled + serde + notify）`cargo build` 后运行 | 通过，输出 `sqlite ok` |
| `src-tauri` 真实工程构建 | 上述环境变量下 `cargo build` | **通过**，`Finished dev profile in 1m26s`，产出 `agentdeck-p0.exe` (16.4 MB) |
| 生成绑定 | `agentdeck-p0.exe --export` | 通过，产出 `src/generated/bindings.ts`（5134 B，含 `commands.probe` 与事件 `resources-changed`），首行注明由 Tauri Specta 生成 |
| 生成文件防手改 | `src/generated/.gitattributes`（`bindings.ts text eol=lf`）+ 生成文件首行声明 | 已由架构设置（`check.ps1` 比对生成前后 SHA256，不符即失败） |
| 窗口/进程生命周期 | `measure.ps1`（`--cycle`）三轮 | 6 → 0 → 6 个 WebView2，常驻工作集 27.8 MiB，开窗 392–404 MiB（超 §7 初步预算，见 P0.md） |
| 目录监听与 IPC 手测 | UI Automation 读页面文本 | 首次打开与重建后都读到 probe 返回与通知计数 0 → 2 |

### 7.2 开发独立复核（2026-12-19，第二份独立构建目录与输出）

为不复用 Lead 的 target，本复核用独立 `CARGO_TARGET_DIR`；`src-tauri` 与 `src/` 源码一字未改。

| 检查 | 命令 | 结果 |
|---|---|---|
| `cl.exe` | `cl.exe /nologo /c /Z7 z.c` | exit 0，生成 `z.obj`；`cl.exe` 版本 19.44.35230 |
| 开发构建 | `cargo build --locked` | **exit 0**，`Finished dev profile [unoptimized + debuginfo] target(s) in 2m 05s`，`agentdeck-p0.exe` 16,406,528 B |
| **测试（含 dev-deps）** | `cargo test --locked`（`TMP` 已指向可写目录） | **exit 0**，`test result: ok. 5 passed; 0 failed; 0 ignored`（`desktop::directory_event`、`usage::tests::incremental`、`library::tests::junction_lifecycle`、`storage::tests::migration`、`library::tests::denied_creation`），`Finished test profile in 14.33s` |
| 格式 | `cargo fmt --check` | exit 0 |
| 静态检查 | `cargo clippy --locked --all-targets -- -D warnings` | **exit 0**（`Finished dev in 1m 54s`；LNK4099 linker 警告不影响退出码） |
| 绑定生成 | `cargo run --locked -- --export` | exit 0；`src/generated/bindings.ts` SHA256 前后同为 `D9B31844D3C5C3E19A1CF0B3C40ED3867580F05B2DA03FD26DBF5A48A5962740`（无 diff、5134 B） |
| 发行构建 | `cargo build --locked --release --features custom-protocol` | **exit 0**，`Finished release profile [optimized] in 2m 36s`，`agentdeck-p0.exe` **11,114,496 B（约 10.6 MB）** |
| 发行产物依赖 | `dumpbin /dependents` | 只依赖系统 DLL + `api-ms-win-crt-*`；**不含 `VCRUNTIME140.dll`／`MSVCP140.dll`**（`+crt-static` 生效），无需安装 VC 运行库 |
| 前端 | `npm.cmd --prefix ../src ci` → `npm.cmd --prefix ../src run build` | `added 46 packages in 2s`；`✓ built in 432ms`（`dist/index.html` + `dist/assets/index-*.js`） |
| 完整检查入口 | `pwsh -NoProfile -File ./check.ps1` | **exit 0**（fmt → test → clippy → export 比对 → npm ci → npm build → release 构建全绿） |
| 一键脚本 | §10 的脚本整段执行 | exit 0（`npm ci` → `--export` → `npm run build` → `cargo test` → release 构建） |

补充（复核发现，已写入 §11）：`CC` 可以省略（cc-rs 会从 PATH 找到 `cl.exe`）；`-C linker=rust-lld` 可以换成默认 `link.exe`
（也能成功链接，只是 LNK4099 警告更多）；`+crt-static` 去掉也能跑（此时 exe 依赖本机 `VCRUNTIME140.dll` 14.51.36247.0），
但保留静态 CRT 更干净。**Lead 给的 6 个变量都保留是对的，它是经过验证的最小可靠集合的超集。**

### 7.3 关于 `desktop::directory_event` 的间歇中止（已修）

P0-1 期间发现该测试间歇中止：`notify` 的 windows 监听线程在同一写入触发多条回调时，
对已 drop 的接收端 `tx.send(event).unwrap()` → 线程内 panic 不能 unwind → 进程 `0xc0000409`，
`cargo test` 报 `error: test failed`（位置 `src-tauri/src/desktop/mod.rs:74`）。
架构已用 `std::sync::Once` 只发首条修复。复核结果：MSVC 环境连跑 5 次 `cargo test directory_event` 全通过；
GNU 环境下 `cargo test --locked` 5/5 也通过。**这是架构代码，非工具链问题。**

## 8. 走过的弯路（不要重复）

### 8.1 开发尝试并**成功**的替代路径：GNU Rust + 完整 MSYS2 mingw-w64（备用，已实测）

在这条路径上走完了，结论：**可用**，但团队标准仍用 §6 的 MSVC（与 Tauri 2 官方 Windows 目标、CI 一致）。

- 背景：gnu 工具链自带 `gcc.exe` 缺 `cc1`（见其 `GCC-WARNING.txt`，只能当链接器），C 代码编不了。
- 做法：从清华 TUNA 镜像 `https://mirrors.tuna.tsinghua.edu.cn/msys2/mingw/mingw64/` 取 `mingw64.db`，
  解析 `mingw-w64-x86_64-gcc` 的完整依赖闭包共 **19 个包**（gcc 16.2.0-7、binutils 2.47-5、
  crt/headers 14.0.0.r777、winpthreads、gmp、mpfr、mpc、isl、zlib、zstd、libiconv、gettext-runtime、
  libgcc、libstdc++、cc-libs、tzdata、windows-default-manifest），逐个按 db 内 `%SHA256SUM%` 校验（19/19 通过），
  解包到 `%USERPROFILE%\agentdeck-toolchain\msys\mingw64\`（513 MB）。**注意包名带点与不带点是不同文件，先列目录确认。**
- 启用：`. "$env:USERPROFILE\agentdeck-toolchain\env.ps1"`（设 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu`、
  把 `mingw64\bin` 加进 PATH、把 `TEMP/TMP` 指到可写目录）；另已用
  `rustup component add --toolchain stable-x86_64-pc-windows-gnu clippy rustfmt`（`RUSTUP_DIST_SERVER=https://rsproxy.cn`）
  补上该工具链原先缺的组件。
- 实测：`gcc t.c -o t.exe` → 输出 `hello c`；`cargo build --locked` → dev 通过；
  `cargo test --locked` → 5/5 通过；`clippy -D warnings` / `fmt --check` → exit 0；`--export` 哈希不变；
  `cargo build --locked --release --features custom-protocol` → 通过，exe 24,226,195 B（24 MB，比 MSVC 大），
  `objdump -p` 显示**不依赖** libgcc_s_seh / libstdc++ / libwinpthread。
- 代价：多 513 MB 下载与解包、exe 体积大一倍多、需自己维护 MSYS2 包版本。故只作备用。

### 8.2 失败的、不要重试的做法

- `rustc -C linker=rust-lld` 但缺 `msvcrt.lib` → 失败（`could not open 'msvcrt.lib'`）。
- 用 SDK 的 `ucrt.lib` 改名冒充 `msvcrt.lib` → 失败（缺 `mainCRTStartup`、`__CxxFrameHandler3`、`memcpy` 等）。**不要用伪造库绕过**。
- `cargo install cargo-xwin`：用 GNU 工具链编不过（缺 cc1）；用 MSVC 工具链编需要链接器（鸡生蛋）。未继续。
- `zig` 当 C 编译器 / `zig cc` 当 windres 预处理器（架构早期在 `src-tauri/target/zig*` 里的 `zigcc.exe`、`windres.exe` 包装器）：
  `zigcc` 把 `x86_64-pc-windows-gnu` 改写为 `x86_64-windows-gnu` 后仍报 `Unable to parse target query`，且 `pypi` 不可达装不了 `ziglang`；
  `@ryoppippi/zig-win32-x64` 的 zig 0.13 能跑但绕、且已被 MSVC 路径取代。**那些包装器与日志仍在 `src-tauri/target/` 下（非本文件负责，未清理）。**
- VS 安装器：不要再弹 UAC。2026-12-18 那时 `aka.ms` 取不到频道清单是根因；**该阻断现已不能复现（§3 时效更正）**，但**最终方案本来就不走安装器**，所以不重试它。
- `pip download ziglang`：2026-12-18 那时 pypi 不可达。（该观测同样已过期，见 §3。）
- 直接 `curl.exe` 下载：本机 schannel 无凭证，HTTPS 失败；改用 Python `urllib`。
- `rustc +stable-x86_64-pc-windows-msvc`（不带 `-C linker=rust-lld`、且没装 MSVC 时）→ `error: linker 'link.exe' not found`。
  （现在 `link.exe` 已随 §5 装好，默认链接器也能用，见 §11。）

## 9. 未解事项 / 需要注意

1. **CI（D42）在托管 runner 上不受上述限制**：GitHub Actions `windows-latest` 自带 MSVC 与 Rust，不需要这套手工工具链。
   本节环境只解决**这台本机**的构建；CI 里不需要也不应该复制这些 `RUSTFLAGS`/`INCLUDE`/`LIB`。
2. 本机这套环境是**用户目录级手工装配**，不是标准安装：重装系统、换用户或清理 `%USERPROFILE%` 会丢失，
   需要按 §5、§6 重新解包（组件直链与 SHA256 在 `VisualStudio.vsman` 里）。
3. `+crt-static` 是否与最终打包形态（P7 安装包/免安装包）一致，属于 P7 决策；P0 仅验证「能构建、能链接、能跑」。
4. 调试构建会刷 `LNK4099`（`Cannot use debug info for 'libcmt.lib(...)'`，静态 CRT 的 PDB 缺失）。
   属噪声、不影响退出码也不被 `-D warnings` 拦截。**可选**加 `-C link-arg=/ignore:4099`
   （已实测：加上后 dev 构建输出完全干净，exit 0）。团队标准环境变量里不默认加，以免掩盖真实链接告警。
5. 本机 `%USERPROFILE%\.cargo\config.toml` 指向 rsproxy 且关闭了 `check-revoke`；后者仅为本机离线证书吊销环境所需，不应写进仓库配置。
6. 覆盖率：P0 阶段**未**验证 `measure.ps1` 的正式性能门槛、托盘/自启动/签名等（属后续阶段）。
7. `%USERPROFILE%\agentdeck-toolchain\`（GNU 备用路径：msys 513 MB + 包 75 MB + meta 13 MB，另加其下 scratch 构建目录
   数 GB）与 `src-tauri\target\` 里的 zig 遗留物都可删；删掉不影响 §6 的 MSVC 路径。

## 10. 一次性脚本（可直接复制）

`src-tauri` 与仓库根都按绝对路径写死，避免相对路径踩空。整段已实测 exit 0（2026-12-19）。

```powershell
# ===== AgentDeck P0 · 本机 MSVC 工具链环境 + 构建 + 生成绑定 =====
$ErrorActionPreference = 'Stop'
$root = "$env:USERPROFILE\.msvc-toolchain\MSVC\14.44.35207"
$sdk  = "C:\Program Files (x86)\Windows Kits\10"
$env:PATH      = "$env:USERPROFILE\.cargo\bin;$root\bin\Hostx64\x64;" + $env:PATH
$env:INCLUDE   = "$root\include;$sdk\Include\10.0.26100.0\ucrt;$sdk\Include\10.0.26100.0\um;$sdk\Include\10.0.26100.0\shared"
$env:LIB       = "$root\lib\x64;$sdk\Lib\10.0.26100.0\ucrt\x64;$sdk\Lib\10.0.26100.0\um\x64"
$env:CC        = "cl.exe"
$env:RUSTFLAGS = "-C target-feature=+crt-static -C linker=rust-lld"

$repo = 'D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie'   # 换工作树时改这里（或改成 $PSScriptRoot）
Set-Location "$repo\src-tauri"
$env:TMP = "$PWD\target"; $env:TEMP = $env:TMP     # 可写隔离临时目录（cargo test 需要）
New-Item -ItemType Directory -Force $env:TMP | Out-Null

npm.cmd --prefix ../src ci
cargo run --locked -- --export
npm.cmd --prefix ../src run build
cargo test --locked
cargo build --locked --release --features custom-protocol
```

只跑完整检查入口（等价于上面再加 fmt/clippy 并比对 bindings 哈希）：

```powershell
# 先执行上面 10 行环境变量 + Set-Location
pwsh -NoProfile -File ./check.ps1
```

> 上面脚本里的 `TMP/TEMP` 设置必须在 `cargo test` 之前生效；`check.ps1` 会自行 `Set-Location $PSScriptRoot`。

## 11. 环境变量必要性矩阵（2026-12-19 实测）

| 变量 / 参数 | 去掉后的结果 | 结论 |
|---|---|---|
| `INCLUDE` | `sqlite3.c(354): fatal error C1034: stdarg.h: no include path set` → libsqlite3-sys 构建失败（exit 101） | **必需** |
| `LIB` | `rust-lld: error: could not open 'kernel32.lib'`、`ntdll.lib`… → 链接失败（exit 101） | **必需** |
| `PATH` 里的 `%USERPROFILE%\.cargo\bin` | `cargo`/`rustc` 找不到 | **必需** |
| `PATH` 里的 `root\bin\Hostx64\x64` | `cc-rs` 找不到 `cl.exe` → libsqlite3-sys 构建失败 | **必需** |
| `-C target-feature=+crt-static` | 能构建能跑，但 exe 依赖本机 `VCRUNTIME140.dll`（本机有，14.51.36247.0） | 建议保留（去掉会把运行库变成部署前提） |
| `-C linker=rust-lld` | 能链接（默认 `link.exe` 已装），LNK4099 警告更多 | 建议保留（与 CI 无关，仅本机） |
| `CC=cl.exe` | 仍能构建（cc-rs 从 PATH 找到 `cl.exe`） | 可省；保持显式以固定编译器 |
| `TMP`/`TEMP` 指到可写目录 | 受控上下文里 `cargo test` 5 个测试全部 `PermissionDenied`（`.tmpXXXX` 建目录失败）；普通终端默认 `TEMP` 下 5/5 通过；`cargo build` 始终不受影响 | 建议在脚本里**显式设置**，避免随上下文变化 |
| `-C link-arg=/ignore:4099` | — | 可选，仅消除 LNK4099 噪声（实测输出变干净） |
