# P0 独立复核 · 第二步（实测复核）

复核人：审查（DeepSeek Flash） · 日期：2026-12-19（复核时段 01:26–01:40 与 10:17–10:26，本次会话被上游 503 中断后继续）
范围：`src-tauri/`（含 P0-11 修正后的 `desktop`/`storage`/`library` 与 `verify-ui.ps1`、`rust-toolchain.toml`）、`src/`（最小壳 + 生成绑定）、`.github/workflows/p0-checks.yml`、`docs/refactor/*`（只读）
依据：`docs/refactor/design.md` §7、§8.2 P0 行、§10；D1–D49 中 D2/D5/D19/D26/D34/D35/D37/D39/D42；`docs/refactor/review-p0-checklist.md`（我的清单）。

**取证方式**：全部由我在本机独立执行，未采信 Lead/架构的日志。命令 + 原始输出 + 退出码 + 环境路径见文末「证据文件索引」。
**重要环境事实（影响复现，非产品缺陷）**：在 `workspace-write` 沙箱内 `cargo` 无法经管道启动（`Access to path '\\.\pipe\LOCAL\dotnet_*' is denied`），且 `cargo test` 的 `library::tests::denied_creation` 会失败——因为沙箱给 `src-tauri/target` 挂了 `Everyone:(CI)(DENY)(DC)` 且令牌是 Low 完整性级别，`icacls /deny` 直接回 `Access is denied`（我单独验证过：`icacls <dir> /deny *S-1-1-0:(AD)` → `EXIT=5`）。**离开沙箱（danger-full-access，仍是同一个非提权用户令牌，Admin=False）后 5/5 全过。** 因此本轮所有构建/测试都在完全访问下执行；这不是放宽验证，而是把沙箱加的限制拿掉。

---

## 1. 结论

**技术项：全部实测通过（我在自己的一次执行里复现了每一条）。**
**P0 建议：暂不签「通过」——还剩 2 项不是技术缺陷的未决事项：**

1. **「正式性能门槛确定」仍空**（§8.2 P0 通过条件第 3 条）：实测数据已齐，但 Q1–Q3（内存口径与门槛、冷启动 3.0 s 是否可接受、空闲 CPU 按单核还是整机）仍在产品负责人手里，`decisions.md` Q1–Q3 状态未变。→ **需产品负责人裁决**。
2. **CI 没有真实 GitHub Actions 运行记录**（D42 / §7 末条）：workflow 与 `ci.md` 都已落盘、本机对等 `check.ps1` exit 0，但**一次都没在 GitHub 上跑过**。关于「这算不算阻断」，我的判断见 §6。

除此之外：**没有发现阻断级实现问题**；P0-11 的 D-1..D-5 修正我逐条验过，**已改到位**（§5）；E-1..E-5/E-8 的文档缺口也已补齐（§5）。

---

## 2. 逐项实测结果

环境（每个命令都在这套环境下）：`rustc 1.100.1` / `cargo 1.100.1`、工具链由 `src-tauri/rust-toolchain.toml` 钉到 `1.100.1-x86_64-pc-windows-msvc`（`rustup show active-toolchain` = `1.100.1-x86_64-pc-windows-msvc (overridden by 'D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\src-tauri\rust-toolchain.toml')`，`rustfmt 1.11.0-stable`、`clippy 0.1.100` 就位）；MSVC 14.44.35207 + SDK 10.0.26100.0；`$env:TMP=$env:TEMP=src-tauri\target`；`RUSTFLAGS=-C target-feature=+crt-static -C linker=rust-lld`；Windows 11 家庭版 10.0.26300 / Ryzen 7 8845H / 16 逻辑 CPU / 33,618,251,776 B / WebView2 159.0.4402.55。

| 项 | 我执行的命令 | 结果（原始摘录） | 判定 |
|---|---|---|---|
| **C1 构建/类型** | `cargo fmt --check` | `FMT_EXIT=0` | 通过 |
| | `cargo clippy --locked --all-targets -- -D warnings` | `CLIPPY_EXIT=0`（仅 1 条 build-script `linker_messages` 警告：`#[warn(linker_messages)]` 不受 `-D warnings` 控制） | 通过 |
| | `cargo test --locked` | `running 5 tests` → `test result: ok. 5 passed; 0 failed; 0 ignored`，`TEST_EXIT=0` | 通过 5/5 |
| | `cargo build --locked --release --features custom-protocol` | `Finished release profile [optimized] target(s) in 38.64s`，`BUILD_EXIT=0`；产物 `target\release\agentdeck-p0.exe` 11,172,864 B | 通过 |
| | LNK4099 性质 | 296 条 `rust-lld: Cannot use debug info for ... [LNK4099]`，引用 `D:\a\_work\1\s\binaries\amd64ret\lib\amd64\*.pdb` —— 官方静态 CRT `.lib` 里的调试信息指向构建机 PDB，本机没有这些 PDB。**是缺 PDB 的告警，不是代码问题，且不影响退出码/产物**（与 `P0.md` 说法一致） | 已核实 |
| | `pwsh -NoProfile -File src-tauri/check.ps1` | **`CHECK_EXIT=0`**（完整七步：fmt → test 5/5 → clippy → 生成哈希比对 → `npm ci` → `npm run build` → release 构建） | 通过 |
| | `npm --prefix ../src run build` | `vue-tsc --noEmit && vite build` → `vite v7.1.12 building for production... ✓ 14 modules transformed ... ✓ built in 531ms`，exit 0 | 通过（**`vue-tsc` 确实在 `build` 脚本里**） |
| **C1 打假（D37）** | ① 手改：把 `bindings.ts` 里 `export type Status` 改成 `StatusX` | 原 SHA `D9B31844…62740` → 篡改后 `4F18EB31…`；跑 `check.ps1` → **`CHECK_EXIT=1`**，报 `Bindings changed. Review and commit regenerated output.`（check.ps1:14）；文件被 `--export` 重生成回 `D9B31844…`（5134 B） | **抓到手改** ✓ |
| | ② 改 Rust 字段：`Status.name` → `label`（`commands/mod.rs`），`cargo run --locked -- --export` | 与备份的逐行 diff **恰为 2 行**：`<= name: string,` / `=> label: string,`；SHA `D9B31844…` → `92CF4AB6…`。随后把 `commands/mod.rs` 与 `bindings.ts` 都从备份还原，整树哈希回到基线 | **字段级差异精确** ✓ |
| | ③ 复验（当前树，10:24）：往 `bindings.ts` 末尾追加 `// review tamper probe` | 篡改后 `E1DF9A60…`；`check.ps1` → `CHECK_EXIT=1`（同上 throw）；`AFTER=D9B31844…` | ✓（哈希已回原值） |
| **C3 链接** | `cargo test --locked <name> -- --exact` 逐个（5 个用例） | 每个 `running 1 test ... ok`，`MIGRATION_EXIT=0` / `JUNCTION_EXIT=0` / `DENIED_EXIT=0` / `INCREMENTAL_EXIT=0` / `EVENT_EXIT=0` | 通过 |
| | 稳定性：测试二进制直跑 `desktop::directory_event --exact` ×30、`library::tests::denied_creation --exact` ×5（`TMP/TEMP` 指到 target） | `dir_event: 30 runs, failures=0`；`denied_creation: 5 runs, failures=0` | 稳定 ✓ |
| | **我自己的磁盘终态探针**（PowerShell，非测试代码） | `token: Admin=False SymlinkPrivilege=False DevMode=[]`；`mklink /J exit=0`；`entry LinkType=Junction Target=…\source`；`through link sentinel=keep`；`source dir listing count=1`；`[IO.Directory]::Delete(entry,$false)` → `entryExists=False sourceSentinel=keep sourceCount=1`；`mklink /D exit=1 exists=False`；换成普通目录后删除 → `sourceStillThere=True` | **测试之外的终态一致** ✓ |
| **C5 增量** | 自建独立探针 crate（`target\review\c5-probe`，`same-file` + `tempfile`）：固定总量 **8 个唯一 ID / 14 行**，含**非单调**（7,3,90,12,4,5,8,30）与**重复**（7、90、12、8），5 次追加、其中多次以**半条记录**结尾 | `step 0 -> [7,3]`、`step 1 -> [90]`、`step 2 -> [12]`、`step 3 -> [4,5]`、`step 4 -> [8,30]`；`incremental order = [7,3,90,12,4,5,8,30]`；`full scan = [7,3,90,12,4,5,8,30]`；`incremental set == full set : true`；`incremental covers every id exactly once: true`；`seen.len()=8`；`PROBE OK`，`PROBE_EXIT=0` | **完整扫描 == 逐次增量（集合一致、无重无漏、顺序一致）** ✓ |
| **C6 重建/释放** | `measure.ps1` ×3（`AGENTDECK_P0_WEBVIEW` 隔离；直接 `pwsh -File` 调用） | 轮1 PID 5308：`6 / 0 / 6`；WS `352.23 / 25.08 / 355.44` MiB；Private `161.70 / 5.13 / 172.29` MiB<br>轮2 PID 34244：`6 / 0 / 6`；WS `351.62 / 24.98 / 351.97`；Private `171.15 / 5.09 / 170.90`<br>轮3 PID 14964：`6 / 0 / 6`；WS `354.37 / 24.96 / 356.66`；Private `175.09 / 5.07 / 176.75`<br>三轮**同一个 App PID**贯穿 open/resident/reopened；`Runtime` 空值只在 resident（0 个 webview） | 通过 ✓ |
| | **中间态采样**（我自己写，50 ms 步长） | `open WebViews=6` → `close+79ms WebViews=2 WorkingSet=166.18` → `+648ms 2` → `+1154ms 2` → `+1615ms WebViews=0 WorkingSet=27.8` → 其后稳定 27.8 → `reopened 6 / 397.53`；`FINAL EXIT OK`。另一次（200ms 步长）看到 `after-close+217ms WebViews=0` —— **释放是异步的，实测在 ~0.1–1.6 s 内完成，能采到 6→2→0 的中间态** | 采到中间态 ✓ |
| **C1 端到端（UIA）** | `verify-ui.ps1`（我用当前构建复跑） | open：`AgentDeck P0` / `收到目录变化通知 0 次` → 写入合成文件后 `收到目录变化通知 2 次`；reopened：同样 `0 → 2`；`VERIFY_UI_EXIT=0` | 通过 ✓（重建后 IPC 与事件都活） |
| | **文件变化 → 界面更新延迟**（我自己写，25 ms 轮询 UIA Text） | `write #1 -> count=2 after 156 ms`；`write #2 -> count=4 after 24 ms`；`write #3 -> count=6 after 22 ms` | **与 Lead 的 173 ms 同一量级** ✓（见 §4 的「~1 秒 vs 173 ms」核对） |
| **C8 CI（静态）** | 读 `.github/workflows/p0-checks.yml`（1945 B）+ `docs/refactor/ci.md`（7197 B） | 1 job / 4 steps：`actions/checkout@v7.0.1` → rustup 步骤（`rustup toolchain install` 无参，读 `src-tauri/rust-toolchain.toml`，并断言 `rustc --version` 匹配 `^rustc 1\.100\.1 `）→ `actions/setup-node@v7.2.0`（node 24.22.3，cache npm，key `src/package-lock.json`）→ `pwsh -NoProfile -File src-tauri/check.ps1`。`runs-on: windows-latest`、`shell: pwsh`、`permissions: contents: read`、concurrency 取消旧跑。**grep 无 `msvc-toolchain`/`RUSTFLAGS`/绝对本机路径** | 结构等价于 check.ps1 ✓ |
| | 我验证 workflow 的两个具体假设 | ① `rustup toolchain install`（无参）确实读 `rust-toolchain.toml`：`info: using existing install for 1.100.1-x86_64-pc-windows-msvc` / `it's active because: overridden by '…\src-tauri\rust-toolchain.toml'`，`INSTALL_EXIT=0`；② 两个 Action 的 tag 真实存在（GitHub API）：`actions/checkout v7.0.1 → 200 sha 3d3c42e5aac5`、`actions/setup-node v7.2.0 → 200 sha 8fccf151e3ba` | 假设成立 ✓ |
| | **真实 CI 运行记录** | **没有**：本会话未 push、未触发 Actions | **未运行** |

---

## 3. C6 数字口径的发现（值得上报）

1. **两种口径的量级差 2 倍**，而且**这次我的私有提交量级落到了 180 MB 预算以内**：
   - 我 01:33 那次（同一台机、前一个构建）：WS 395–404 / Private 187–194 MiB。
   - 我 10:22 三轮：WS 351–357 / **Private 161.7–176.8 MiB**。
   - 架构 `P0.md` 三轮：WS 402–406 / Private 189–194 MiB。
   **结论：口径选「工作集之和」永远超 180 MB（含共享页重复计）；选「私有提交」则在 162–194 MiB 之间横跨 180 MB 这条线，取决于机器当时的页面状态。** 所以 Q1 不只是「定口径」，还得接受「同一口径在不同次测量间有 ~30 MiB 波动」——门槛判断要留余量或改为看分位数。这条建议写进 `decisions.md` Q1 的补充说明。
2. **工作集之和会重复计共享页**这一点已被 `P0.md:28` 披露，我用进程树 7 个进程（1 app + 6 `msedgewebview2`）复现了这个形态（`Pids` 列）。**不要用工作集数字去和 180 MB 直接比**。
3. **`measure.ps1` 在 PowerShell 后台作业里【有时】关不掉窗口**：我用 `Start-Job` 跑的第一轮（10:19，PID 11336）出现 `resident` 阶段 `WebViews=6`（没降到 0），随后 `measure.ps1` 抛 `Cannot exit`；同一脚本直接 `pwsh -NoProfile -File ./measure.ps1` 连跑 3 轮全部正常 `6→0→6`。而同一天 01:33 我用 `Start-Job` 跑的那一轮又是正常的。
   **这属于测量载体（`Start-Job`）的不稳定，不是产品缺陷**——产品行为在直接调用下 3/3 复现正确。**建议**：CI/文档里的复测命令改用直接调用（`pwsh -NoProfile -File ./measure.ps1`），别用 `Start-Job`；`measure.ps1` 本身可以再加一条 `CloseMainWindow()` 失败后的明确报错（它现在抛的是 `Cannot exit`，看不出是「关窗没生效」还是「进程没退」）。另外它 **`$after.WebViews` 断言只要求 `>0`，不要求「等于 before」**，所以「重建成功但只起了 1 个 webview」也能过——建议后期收紧。
4. **释放轨迹**：能采到 `6 → 2 → 0`（约 1.2 s 内完成）与 `close+79ms` 已为 2；`close+217ms` 那次已直接为 0。→ **释放确实发生，不是「进程还在只是数不到」**（`Pids` 也只剩 `App`）。

---

## 4. 「~1 秒 vs 173 ms」的核对（回应 Lead 的提问）

**是方法差异，不是真差异。** 我独立测到的是 **156 ms（首次）/ 24 ms / 22 ms（后续两次）**，25 ms 轮询粒度，与 Lead 的 173 ms 一致。`P0.md` 里的「约 1 秒」来自 `verify-ui.ps1` 里写死的 `Start-Sleep -Seconds 1`（那是等待上限，不是测量）。**当前 `P0.md:288` 已经自己写明「脚本固定等待 1 秒才读取结果，这个等待时间无法衡量事件延迟，与另行计时得到的 173 ms 不矛盾」**——说法与我的实测一致。以上 3 个数字是我自己的证据（`review\latency.txt`）。

---

## 5. P0-11 / P0-12 修正的复核（逐条）

| 项 | 我核对的内容 | 结果 |
|---|---|---|
| **D-1** 监听失败被吞 | 读 `desktop/mod.rs`：改为 `changed(Ok(...))` / `changed(Err(e))`，`report_failure()` 用 `OnceLock<String>` 保留首个失败状态并 `set_title` 到原生窗口；重建时（`open()`）重新套用 | 已改 ✓ |
| | **我自己的实测**：把 `AGENTDECK_P0_FIXTURE` 指向不存在的目录，起 `--cycle` 读窗口标题 | `open title=[AgentDeck P0 — 目录监听失败：文件系统通知异常]`；重建后 `after reopen title=[AgentDeck P0 — 目录监听失败：文件系统通知异常]` | **失败可见** ✓（不再是 stderr 静默） |
| **D-2** notify 线程 `expect` | 读代码：`if let Err(e) = event.emit(&handle) { eprintln!; report_failure(...) }`，无 `expect`；`setup` 里 `match watch(...)` 失败也 `report_failure` | 已改 ✓（grep 全仓无 `expect("emit change")`） |
| **D-3** 未知版本 | 读 `storage/mod.rs`：`_ => return Err(format!("unsupported schema version: {version}").into())`；测试新增 `assert_eq!(migrate(&mut db).unwrap_err().to_string(), "unsupported schema version: 3")` + 断言 `user_version==3` 与旧行 `count==0` 不变 | 已改 ✓（语义与断言都对） |
| **D-4** 探针说明 | `P0.md` 新增一行：「storage 与 usage 目前只有 `#[cfg(test)]` 探针，尚无产品代码……未验证跨进程恢复」 | 已加 ✓ |
| **D-5** create 前先解析 | 读 `library/mod.rs:16-21`：`let expected = source.canonicalize()?; junction::create(source, &entry)?;` —— 先解析再建；新增断言 `assert!(junction::exists(&entry)?)`、解除后 `fs::read_dir(&src).len()==1`、重复解除 `is_err()` | 已改 ✓（我 `--exact` 跑这两条用例 exit 0） |
| **E-1** 「默认 WebView 目录被拒绝」无佐证 | grep `P0.md`：该断言已删除 | 已处理 ✓ |
| **E-2/E-3/E-4** 文档口径 | `P0.md:40`「本节为 GNU + Zig 环境历史记录，最终口径见下文「MSVC 补测」」；`:3` 已改「按 R7 统一使用 MSVC 和 Windows SDK……GNU Rust 与 MinGW-w64 仅为历史备选」；`:59` 末尾改为「后续 MSVC 与 Clippy 结果见下文」 | 已改 ✓ |
| **E-5** 网络事实 | `toolchain.md:9`、`:35-36`、`:55`、`:186-189` 都加了「时效更正（2026-12-19，Lead 复查，decisions.md R8）」；`decisions.md` 新增 R8 | 已改 ✓ |
| **E-8** UIA 脚本落盘 | 新增 `src-tauri/verify-ui.ps1`（1160 B，带断言：`if ($before -notcontains "AgentDeck P0" ...) throw "Initial IPC failed"`、`if (!($after -match "^收到目录变化通知 [1-9][0-9]* 次$")) throw "Event missing"`）与 `verify-ui.stdout.txt`（384 B） | 已落盘 ✓；**比我预想的好——script 现在自己带断言，不只是打印** |
| **P0-12** 工具链钉版本 | 新增 `src-tauri/rust-toolchain.toml`（channel 1.100.1 / minimal / rustfmt+clippy / target msvc）；实测 `rustup show active-toolchain` 被其覆盖 | 已加 ✓ |

**我发现的、修正后仍存在的小问题（都不阻断）：**

- **N-1（低）`ci.md` 描述的 rustup 步骤与实际 workflow 不一致**：`ci.md` §2 写「`rustup toolchain install 1.100.1 --profile minimal --component rustfmt --component clippy --no-self-update` → `rustup default 1.100.1`」，但实际的 `.github/workflows/p0-checks.yml` 是**无参 `rustup toolchain install`**（依赖 `rust-toolchain.toml`）。实际做法我验过是对的（更干净，单一版本来源），**是 `ci.md` 的表格没同步改**。建议把 `ci.md` 那一行改成实际写法。
- **N-2（低）`measure.ps1:39` 断言偏松**：`!$after.WebViews` 只要求 `> 0`，不要求回到 `6`（或等于 `$before.WebViews`）。建议后续收紧为「重建后 WebView 数 ≥ 起始数或等于起始数」。
- **N-3（低）`verify-ui.ps1` 的失败路径没有断言**：`report_failure` 的标题文案只在 `P0.md` 的手工记录里出现，未进脚本（我用手工方式验过，见 §5 D-1 行）。可以加一条「fixture 指向不存在目录 → 标题含『目录监听失败』」的脚本断言。
- **N-4（低）`measure.ps1` 的 `Stage=resident` 判定依赖 4 秒等待**：我这次遇到的 `Start-Job` 场景下 4 秒后仍在 `6`，`measure.ps1` 没有给出「为什么没关掉」的诊断（只抛 `Cannot exit`）。建议加一句「若 `CloseMainWindow()` 为 true 但 WebViews 仍 >0，输出提示」。

---

## 6. 回答 Lead 的问题：「CI 没有真实 GitHub 运行记录，算不算阻断」

**我的判断：不算「代码质量」阻断，但目前也不能写成「CI 通过」。建议按下面的方式记。**

**依据**：
- §8.2 的 P0 **通过条件**（列了 3 条：通信与绑定可构建 / 五项 Windows 实测证据 / 正式性能门槛确定）**没有**把「CI 跑过」写进通过条件；CI 出自 §7 末条与 D42，是**交付物**要求。
- 该交付物**已经存在且内容正确**：`.github/workflows/p0-checks.yml` 覆盖了 §7 末条全部六项（格式、类型、生成契约一致性、Clippy、单测、Windows 构建），且**复用** `check.ps1` 这一条本机实测 exit 0 的路径；版本已 pin（rust 1.100.1 via `rust-toolchain.toml` 单一来源、node 24.22.3、两个 Action 的 tag 存在）；无本机硬编码路径。
- **但**：「workflow 文件正确」+「本机对等 `check.ps1` exit 0」≠「CI 真的跑通了」。真实 runner 上仍可能有本机无法预见的差异（`windows-latest` 自带 MSVC 的版本、`npm ci` 用的 lockfile 里 96 条 `registry.npmmirror.com` 解析地址能否取到、setup-node 的 `cache: npm` 与 `src/package-lock.json`、`check.ps1` 里 `npm.cmd --prefix ../src ci` 在 runner 上的行为）。**我不能替它背书。**

**建议记法（三选一，由 Lead 定）**：

- **推荐**：`acceptance.md` 里 CI 一行记「**部分通过**：workflow 与 `ci.md` 已交付、本机对等 `check.ps1` exit 0；**真实 Actions 运行 = 未运行**（未 push）」。P0 的其他条件满足后**可以签通过**，但同一张表里必须留这一句「未运行」，并且**把「推仓库后跑一次并留运行记录」列为 P0 之后的第一项待办**（`ci.md` §7 已经这么写了）。
- 若产品负责人要求「CI 必须先真跑一次」才认 P0：那就要先 push + 触发（本会话无授权，我做不了），P0 就顺延到那之后。
- 不推荐把这行写成「通过」。

**我的最终结论**：
> **P0 技术验证：通过（我独立实测复现了全部 6 项 + 附加项）。**
> **P0 整体签收：暂缓——等 ① 产品负责人对 Q1–Q3（性能口径与门槛）的裁决；② CI 真实运行（或由 Lead/产品负责人明确接受「本机对等 + 未运行」这一记法）。**
> 若这两条由 Lead 与产品负责人明确接受，**我没有其他异议，可签通过**。

---

## 7. 我本轮改过的文件 / 用于核对的证据

- **改动**：只写了本文件与 `review-p0.md` 末尾的一条指向（你可以决定是否保留）；**未改任何被审代码**。两次打假实验的篡改**已全部还原**：`src-tauri/src/commands/mod.rs` 由备份回写（SHA 前 16 位 `C60C408C60B04026`）、`src/generated/bindings.ts` 回到 `D9B31844D3C5C3E19A1CF0B3C40ED3867580F05B2DA03FD26DBF5A48A5962740`（5134 B）；还原后整树哈希与我的基线**逐文件一致**（`baseline-tree.txt` vs `snapshot-final.txt`：仅 `P0.md`/`rust-toolchain.toml`/`.github/` 三处是架构/Lead 自己的改动，不是我改的）。
- **我构建/测试期间是否被审文件变过**：有。01:26–01:29 我观测到 `src-tauri/src/{desktop,storage,library}/mod.rs`、`P0.md`、`verify-ui.ps1` 被架构改写（P0-11/P0-12），**我在其稳定（连续 15 s 哈希不变）之后重新取了基线并从头开始测**；10:17–10:26 期间整树未再变化（`TREE IDENTICAL to my snapshot at 10:23`）。
- **证据文件**（都在 `src-tauri/target/review/`，已被 gitignore）：`all.log`（fmt/clippy/test/release）、`check-clean.log`（check.ps1 exit 0）、`check-tampered.log` / `check-tamper2.log`（打假）、`export-after-rename.log`（改字段后的 export）、`c5-probe.log` + `c5-probe\`（C5 探针源码）、`c3-probe\c3-out.txt`（C3 PowerShell 探针）、`measure-r1..r3.txt` / `measure-attempt.txt`（C6）、`intermediate.txt` / `intermediate-fine.txt`（中间态）、`uia-run.txt` / `verify-ui-me.txt`（UIA）、`latency.txt`（延迟）、`d1-title-fail.txt`（D-1）、`exact.log`（逐个 `--exact`）、`stress.txt`（30×/5× 稳定性）、`npmbuild2.log`（npm build）、`toolchain-pin.log`、`ci-sim.log`（workflow 步骤模拟）、`baseline-tree.txt` / `snapshot-final.txt`（整树哈希）。
- **一个可复用的环境批处理**：`src-tauri/target/review/env.bat`（设好 MSVC/SDK/`RUSTFLAGS`/`TMP`），下一轮复核可直接 `call` 它。
