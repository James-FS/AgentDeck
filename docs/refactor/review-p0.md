# P0 独立复核 · 第一步（静态复核）

复核人：审查（DeepSeek Flash） · 日期：2026-12-19（复核时刻 01:00–01:20）
范围：`src-tauri/`（Rust 单 crate + 两个 PowerShell 入口 + `P0.md`）、`src/`（Vite+Vue3+TS 最小壳 + 生成绑定）、`docs/refactor/toolchain.md`、`docs/refactor/{progress,decisions,acceptance}.md`（只读）
依据：`docs/refactor/design.md` §7、§8.2 P0 行、§10 的 P0 行，D5 / D19 / D26 / D34 / D35 / D37 / D39 / D41 / D42；`AGENTS.md`；我自己的 `docs/refactor/review-p0-checklist.md`。

**复核方式**：**只做静态复核**（按 Lead 派工的约束：不跑 `cargo build/test/clippy`，不写 `target/`，避免与架构的统一环境复跑争用构建目录）。唯一执行过的命令是只读的 `cargo fmt --check`（退出码 0，不写 `target/`），以及若干 PowerShell 参数传递语义探针与文件哈希读取。**所有动态验证（构建、测试、窗口测量）留待第二步实测复核**，本报告不作通过结论。

---

## 1. 复核结论摘要

**结论：静态层面基本可信，现在还不能签 P0 验收。**

- 代码里**确实存在**与 P0 每一项对应的实现和断言，断言不是"只跑不判"（详见第 2 节，逐条给出文件:行）。
- 我没有发现用旧工程测试充数、用界面模拟数据当集成证据、删/跳过测试、放宽断言等「假通过」形态（第 4 节逐条给结论）。
- **有 1 个 P0 范围的交付缺口**：D42 的 CI **未落地**（`.github/` 不存在，`docs/refactor/ci.md` 不存在）。
- **有 1 项要产品负责人裁决**：实测开窗内存（含 WebView2 子进程）≈ 400 MiB，**是 §7「正常窗口 ≤ 180 MB」初步预算的 2.2 倍**。架构已在 `P0.md` 如实披露、没有掩盖，但"正式性能门槛确定"这一条 P0 通过条件目前是**未决**状态。
- **有 3 处需要补证据或改口径**（第 3 节）：P0.md 关于"默认 WebView 目录被拒绝"的断言无佐证产物；`P0.md` 首节实测数据仍是已废弃的 GNU+Zig 环境但未标注；`toolchain.md` §3 的网络事实与我实测不符。
- **有 4 个代码级缺陷**（第 3 节），都属探针级、不阻断 P0，但正式实现必须改（最典型是 `desktop/mod.rs:18` 的 `eprintln!` 吞错）。

---

## 2. 逐项对照（我自己的清单 C1–C8）

| 项 | 证据位置 | 静态判断 | 缺口 / 风险 |
|---|---|---|---|
| **C1 通信与生成绑定（D37）** | `src-tauri/src/main.rs:13-20`（`--export` 从 Rust 侧写入 `../src/generated/bindings.ts`）；`src-tauri/src/commands/mod.rs:33-38`（`Builder` + `commands`/`events`）；`src-tauri/check.ps1:11-14`（生成前后 SHA256 比对，不等即 throw）；`src/generated/bindings.ts:1`（生成标记）；`src/generated/.gitattributes`（`bindings.ts text eol=lf`）；`src/package.json`（`build` = `vue-tsc --noEmit && vite build`） | **可信**：生成路径真实（Rust 写出，非手写）；打假闭环成立——**手改绑定必被 check.ps1 抓到**（改后重跑 `--export` 会覆盖 → 哈希变 → throw）。缺失文件也会失败（我实测 `Get-FileHash` 在 `$ErrorActionPreference='Stop'` 下对不存在路径**确实抛错**）。`typescript` 类型检查在 `npm run build` 里（`vue-tsc --noEmit`），不是只跑 vite | ① 只有"生成结果 = 仓库文件"这一条；未验"生成命令在别人机器上能跑通"（依赖 `Cargo.lock` + npm 锁，锁文件都在）。② `check.ps1` 未断言生成标记/文件存在（靠 `Get-FileHash` 抛错间接兜住）。③ **无 `rust-toolchain.toml`**：工具链版本只写在文档里，没进仓库。④ 仓库里**没有 CI**（C8），哈希比对目前只能靠人跑 |
| **C2 SQLite 升级（D26）** | `src-tauri/src/storage/mod.rs:5-16`（`migrate`：事务 + `PRAGMA user_version` + match）；`17-43`（`migration` 测试） | **可信（有真实断言）**：建库版本=2（`assert_eq` L23-26）；v1→v2 升级后 `SELECT count FROM sample WHERE id=7 == 0`（L37-41，证明 ALTER 生效且旧行保留）；**重开再 migrate 幂等**（L31-32 真重新 `Connection::open`）；**重复主键失败 + `tx.rollback()` 后 count 回到 0**（L33-41） | ① **只验证了事务回滚语义，没验证"迁移本身失败"** 的路径（测试里是人为 `tx.rollback()`）。② **未知/更高版本 fail fast 未测**（`_ => InvalidQuery` 分支无测试，且用 `InvalidQuery` 语义不符）。③ **无 `PRAGMA foreign_keys=ON`**，无断言。④ `storage` 目前**只有 `#[cfg(test)]` 探针**，没有任何产品代码（无 WAL / busy_timeout / 迁移注册表）——P0 可以，但要标清"探针，未进产品代码"。⑤ 缺"增量一致 → 库里落盘"的验证（见 C5） |
| **C3 目录链接（D5）** | `src-tauri/src/library/mod.rs:15-21`（`create`）、`22-28`（`unlink`：先 `junction::exists` + `canonicalize` 比对，再 `fs::remove_dir`，注释明确"Never traverse or recurse"）；`31-59`（`junction_lifecycle`）；`61-83`（`denied_creation`） | **可信（断言是最终磁盘状态）**：入口可读哨兵（L41）；解除后 `symlink_metadata` → `NotFound`（L43-46）**且**源哨兵仍为 `keep`（L47）；**换成普通目录**→ 拒绝并断言目录仍在（L48-51）；**改指 `other`**→ 拒绝、`junction::exists` 仍真、`canonicalize` 指向 other（L52-56）；**ACL 拒绝**（`icacls /deny *S-1-1-0:(AD)` 仅作用于 `tempfile` 里的可丢弃父目录）→ `PermissionDenied` + `!entry.try_exists()` + 源仍 `keep`（L70-81）。全仓库 grep：**无 `remove_dir_all`、无递归删除**（`unlink` 用 `fs::remove_dir` = `RemoveDirectoryW`，非递归） | ① 未显式断言"入口是重解析点而不是副本"——目前靠 `unlink()` 内部的 `junction::exists` 间接兜住（若被换成普通目录，L42 会失败），**断言强度够但不够直白**，建议补一句 `assert!(junction::exists(&entry)?)`。② 未断言"源目录内**没有新增文件**"（只查了 sentinel 一个文件）。③ 未断言"重复解除幂等"。④ **并发替换未覆盖**（`P0.md:25` 已自认）。⑤ `denied_creation` 会往 `tempfile` 目录挂一条 deny ACE，**未显式清理**（靠 `root.close()` 通过；实测确实通过，`target` 下无残留 `.tmp*`）。⑥ 未在代码里区分"符号链接特权缺失"这条分支（`P0.md:93` 有手工 PowerShell 实测，但那是脚本证据、不是可重跑测试） |
| **C4 文件监听（D2）** | `src-tauri/src/desktop/mod.rs:6-22`（`watch`：`notify::recommended_watcher` + `RecursiveMode::NonRecursive`）；`70-87`（`directory_event` 测试：写文件 → `recv_timeout(2s)` → 断言 `source == "fixture"`） | **基本可信**：只在 `create/modify/remove` 事件上发事件；测试是**真写文件**驱动，不是手工调闭包；监听是**只读**的（`watch` 内无任何写调用）。watcher 在 `setup` 里建一次、由 `app.manage` 持有 → **重建窗口不会重复订阅**（这一点在 `desktop/mod.rs:41-46` 的结构上成立） | ① **`Err(e) => eprintln!("watch failed: {e}")`（L18）吞掉了错误**，只打 stderr，无状态上抛 → 与 §4「不得吞异常、静默降级」冲突（缺陷 D-1，见第 3 节）。② `event.emit(&handle).expect("emit change")`（L44）在 notify 回调线程里 `expect`，失败即 panic；`P0.md:97-104` 自己就记录了同类 panic 导致整个 `cargo test` abort。③ **`source` 硬编码 `"fixture"`**（L14）——P0 探针可以，但真实来源标注未验证。④ 测试用 `std::sync::Once` 只发首条（L75-78）→ **不再断言"一次写入 = 一次事件"**（`P0.md:26/47` 已说明通知次数≠修改次数，可接受，但要在正式实现里明确**去重/合并策略**）。⑤ 未断言"被监听目录内容/哈希前后不变"（只读）——代码静态看是只读，缺一条断言。⑥ 未测"监听不存在目录/无权限"的失败路径 |
| **C5 增量读取（§7 必测）** | `src-tauri/src/usage/mod.rs:11-44`（`Cursor`：`same_file::Handle` 文件身份 + `offset` + `seen`）；`45-67`（`incremental` 测试） | **部分可信，缺口明确**。逐步核对测试序列与结果：`"1\n2"` → `[1]`（半条不计，L50-51）✓；再读 → 空（L52）✓；追加 `"\n3\n"` → `[2,3]`（补齐 + 新增，L53-59）✓；rename 走后写 `"3\n4\n5\n"`（**与前一版同为 6 字节**）→ `[4,5]`（靠**文件身份**判轮换，且**按 ID 去重**重叠的 3，L60-62）✓；`"6\n"`（2 字节 < offset 6）→ `[6]`（**可见缩短**触发重置，L63-64）✓；再读 → 空（L65）✓；`seen.len() == 6`（L66）✓。**P0.md 说"按序恰得 1 至 6"与代码一致，不是嘴上说** | ① **去重只在内存 `HashSet`**，`P0.md:27` 已自认。§5.3.2 要求"记录去重和游标推进在**同一 SQLite 事务**提交"，§7 要求验证"**中断恢复**、重复扫描不重不漏"——**P0 未覆盖**。② 只验证内存游标，**没有落库**、**没有跨进程/重启恢复**。③ 未覆盖：完整 vs 增量一致（固定总量的双路比对）、共享来源、累计重置（绝对计数不得逐行相加）、原日志删除不级联、清理边界。④ `seen: HashSet<u32>` 无上界（探针 OK，产品化必须换持久去重表）。⑤ `Cursor` 是 `#[cfg(test)]` 探针，非产品代码 |
| **C6 窗口销毁重建（D35）** | `src-tauri/measure.ps1:2-22`（`Measure-Tree`：`Win32_Process` 取进程树，含 `msedgewebview2.exe` 计数、`WorkingSetSize` 求和、`PrivatePageCount` 求和、Runtime 版本）；`26-39`（`--cycle` 启动 → 6s 采 open → `CloseMainWindow` → 4s 采 resident → 10s 重建 → 采 reopened → 退出）；`39`（判据：`!$before.WebViews -or $closed.WebViews -or !$after.WebViews` 抛错）；`src-tauri/src/desktop/mod.rs:34-68`（`--cycle`：`ExitRequested` 里 `prevent_exit` + 10s 后 `open(&handle)`） | **判据成立，口径已披露**。`$before.WebViews` 必须 >0、`$closed.WebViews` 必须 ==0、`$after.WebViews` 必须 >0，三者同时满足；`$app` 是同一个 Process 对象，`Measure-Tree` 在 App 已退出时 `throw`（L5），**等价于断言 PID 不变**。数据与日志**对得上**：`P0.md` MSVC 三轮（52204 / 51992 / 47512）与 `target/ms-window1..3.log` 一致；GNU 三轮（47608 / 43124 / 38848）与 `target/measure1..3.log` 一致——**不是拼凑的数字**。且 `P0.md:28/47` 明确写了"工作集之和（共享页可能重复）"、"私有提交"双口径。 | ① **工作集是所有进程之和，共享页会重复计** → 数百 MB 这个数字**偏高**，`PrivateMiB`（187–194）才是更硬的指标；这一点已披露，但**"180 MB 门槛到底对哪个口径"必须由产品负责人定**。② 采样是单点（6s / 关窗后 4s / 重建后约 4s），**没有时间序列**，看不到释放峰值/中间态。③ `Runtime` 取 `$web[0].ExecutablePath`，0 个 webview 时为空（已如实为空）。④ `Measure-Tree` 的进程树遍历用 `ParentProcessId -in` 递归无上限；实测无环、无重复（`Pids` 7 项 = 1 app + 6 webview）。⑤ 未断言"重建后 PIDs 与之前不同"（不必要）。⑥ 未验证「冷启动至可操作」「托盘唤起」——`P0.md:28` 明确说定时重建**不能**推导托盘唤起，**结论没有越界** ✓ |
| **C7 性能门槛（D34 / §7）** | `src-tauri/P0.md:30-49`（GNU 环境三轮表）、`141-273`（MSVC 环境三轮原始输出）；`measure.ps1` 输出含 Caption/Version/Build/CPU/逻辑处理器/内存总量/Runtime | **不足（信息不完整，但无夸大）**。已给：硬件（Ryzen 7 8845H / 16 逻辑 / 33,618,251,776 B）、系统（10.0.26300）、WebView2（159.0.4402.55）、构建参数（`--release --features custom-protocol`）、样本规模（**空样本**）、重复次数（3 轮，给每次原始值 ✓）。`P0.md:47/273` 主动写明"开窗两种口径**都高于** §7 的 180 MB 初步预算""正式口径和门槛**待产品负责人确认**"——**没有把初步目标说成正式阈值，也没有说"达标"** | ① **§7 表里多数项目未测**：安装包大小（不含 WebView2）、冷启动至可操作、托盘唤起、空闲后台 CPU、已索引搜索、常规页面切换、文件变化至界面更新（只有 UIA 手工抽样"约 1 秒"，且自己注明"不代表精确延迟测量"）。② 样本是**空数据**——真实样本规模下的内存/耗时未测。③ **开窗 ~400 MiB 是 180 MB 预算的 2.2 倍**，这是必须决策的事（改口径 / 要优化 / 改预算），已上报 Lead。④ 缺"每次测量的离散度"表述（有原始值可自行算）。⑤ 缺独立可跑的测量脚本落盘到 `docs/`（P0.md 里有命令，可复现） |
| **C8 基础 CI（D42）** | `src-tauri/check.ps1:1-17`（fmt → test → clippy → 生成哈希比对 → `npm ci` → `npm run build` → release build）；`.github/` **不存在**；`docs/refactor/ci.md` **不存在** | **未就绪**。`check.ps1` 本身可以作为 CI 入口，且**真的覆盖了 §7 末条要求的门禁**（格式、类型、生成契约一致性、clippy、单测、Windows 构建）——我逐条核对过它的参数传递（PowerShell `$exe, $parameters = $args` 拆包 + `@parameters` 展开，我写了独立探针验证：`cargo clippy --locked --all-targets '--' -D warnings` 实际传成 `clippy|--locked|--all-targets|--|-D|warnings`，**正确**，`'--'` 没有被吞）。**但没有 workflow 文件，也没有任何 CI 运行记录** | ① **没有 `.github/workflows/*.yml`** → D42 未交付（P0-9 在 progress.md 里是"进行中"）。② 无一次 CI 运行日志（"跑过"的证据为零）。③ `check.ps1` 依赖本机 npm 源与工具链，CI 上要走 `windows-latest` 自带 MSVC → **未验证两者等价**。④ 未 pin node/rust 版本。⑤ `check.ps1` 未包含 `measure.ps1`（合理，但要在 CI 文档里写明窗口实测不进 CI） |

---

## 3. 缺陷清单（静态可判定的，按严重程度）

### D-1 ｜中 ｜监听错误被吞掉
- 位置：`src-tauri/src/desktop/mod.rs:18`
- 代码：`Err(e) => eprintln!("watch failed: {e}"),`
- 问题：notify 回调返回的错误只写到 stderr，**没有上抛、没有状态字段、没有事件**。调用方/前端无法得知监听已失效。
- 影响：目录监听静默失效后，界面会停在旧数据且**没有任何提示**。违反 design.md §4「不得吞异常、伪造空结果、无依据重试或静默降级」。
- 建议：P0 探针可保留，但进入正式实现前必须改为「产生一个可见的失败状态（事件或状态字段），由界面显示原因」。
- 触发条件：监听一个随后被删除/权限变更的目录，或 `notify` 内部出错。

### D-2 ｜中低 ｜notify 回调线程里 `expect` 会 panic
- 位置：`src-tauri/src/desktop/mod.rs:44`（`event.emit(&handle).expect("emit change")`）
- 问题：事件发送失败（窗口销毁中/句柄失效）时在 notify 线程 panic。`P0.md:97-104` 记录的 `cargo test` abort（`SendError`、`STATUS_STACK_BUFFER_OVERRUN`）就是这个模式在测试里的表现——说明这不是假想风险。
- 影响：单次 emit 失败会让监听线程死掉，后续所有变化都收不到。
- 建议：改为记录并跳过（配合 D-1 形成可见状态），不要 `expect`。

### D-3 ｜低 ｜未知 schema 版本用了语义不符的错误类型，且无测试
- 位置：`src-tauri/src/storage/mod.rs:12`（`_ => return Err(rusqlite::Error::InvalidQuery)`）
- 问题：`InvalidQuery` 不是"schema 版本高于程序支持"的语义；且**该分支没有任何测试**（§5.2 要求"稳定错误类别"）。
- 建议：定义明确的版本错误；补一条"更高版本 → 明确报错、不动数据"的断言。

### D-4 ｜低 ｜`storage` 与 `usage` 目前只有测试探针，无产品代码
- 位置：`src-tauri/src/storage/mod.rs:2`、`src-tauri/src/usage/mod.rs:2`（整个 `mod tests`）
- 说明：这符合 P0「技术验证」定位，**不是缺陷**；但要在 `acceptance.md` 里标成"探针证据"，避免后续被当成"已实现"。同时注意 `P0.md` 没有明确写"这两个模块目前只有测试代码"。

### D-5 ｜低 ｜`library::Distribution::create` 的 create→canonicalize 之间存在残余物风险
- 位置：`src-tauri/src/library/mod.rs:15-21`
- 说明：`junction::create` 成功但 `source.canonicalize()` 失败时会留一个未登记的入口；对 P0 探针影响很小，正式实现里应保证二者原子化或失败回滚。建议记录到后续阶段。

---

## 4. 证据与口径缺口（不是代码缺陷，但影响签收）

| 编号 | 缺口 | 位置 | 缺什么 |
|---|---|---|---|
| E-1 | **"默认 WebView 目录首次启动被拒绝"无佐证** | `P0.md:49` | 没有任何日志/输出/错误码留档；我实测 `%LOCALAPPDATA%\dev.agentdeck.p0` 也不存在（说明要么没落过盘，要么被清）。要么补一条原始报错，要么删掉该断言 |
| E-2 | **`P0.md` 首节实测数据仍是 GNU+Zig 环境，但未标注"环境已废弃"** | `P0.md:30-49` vs `141-323` | decisions R7 已决定统一到 MSVC；首节的三轮表（47608/43124/38848）是 GNU 结果。文档顺序容易让读者把 GNU 数字当成最终口径。**建议在首节加一句"本节为 GNU+Zig 环境历史记录，最终口径见 MSVC 补测"** |
| E-3 | **`P0.md:49` 写"未验证完整 MSVC 路径、Clippy 或整套 CI"，与后文 MSVC 补测（已跑 clippy）自相矛盾** | `P0.md:49` | 同一文档前后不一致，删/改前者 |
| E-4 | **`P0.md:3` 仍写"或 GNU Rust 与完整 MinGW-w64"** | `P0.md:3` | 与 R7 统一环境决策不一致的口径，建议标注"历史备选" |
| E-5 | **`toolchain.md:29` 的网络事实与我的实测不一致**（我已在 P0-10-pre 报告过：沙箱内 Schannel 失败、沙箱外全部可达；`aka.ms` 现在可下载） | `docs/refactor/toolchain.md:29`、`decisions.md` R1/R3 | 文档里"aka.ms 被阻断是根因"这一结论现在不成立（至少在沙箱外）；不修正会让后来的成员误判 |
| E-6 | **`acceptance.md` 落后于 `P0.md`** | `docs/refactor/acceptance.md:11-24` 仍写"未运行" | 该文件 0:47 更新，`P0.md` 0:53 才补完 MSVC 数据。**这是 Lead 的文件，我不改**——但验收表需要按四态重写 |
| E-7 | **`progress.md` 第 0 节仍写"缺 MSVC link.exe / 当前 Rust 构建状态"** | `docs/refactor/progress.md:19,24` | 同上，已过时（第 5 节已写"阻塞已解除"，同文件自相矛盾） |
| E-8 | **UIA（页面文本）证据是一次性脚本，未落盘** | `P0.md:279-296` | 脚本体在文档里（可复现），但没有留脚本文件与原始 stdout 落盘（`P0.md:298-321` 是粘贴的文本）。建议把脚本存为 `src-tauri/verify-ui.ps1` 或至少把输出存成文件 |

---

## 5. 「假通过」模式专项检查

| 模式 | 我的核查方式 | 结论 |
|---|---|---|
| 用旧工程测试充数 | 新工程是独立 crate（`src-tauri/`），测试在 `src-tauri/src/**/mod.rs` 的 `#[cfg(test)]`；旧工程 `packages/`、`apps/` 的 43 个 vitest 文件**未被引用**，`src-tauri/` 也不依赖它们 | **未发现** |
| 只断言不存在的条件 / 断言过弱 | 逐个读了 5 个测试的 `assert`：均为具体值断言（`user_version==2`、`count==0`、`symlink_metadata().kind()==NotFound`、`b"keep"`、`PermissionDenied`、`[1]`/`[2,3]`/`[4,5]`/`[6]`、`seen.len()==6`） | **未发现**；唯二偏弱处：C3 未显式断言"入口是重解析点"（靠 `unlink()` 内部检查间接兜住）、C4 未断言"目录内容未变" |
| 用界面模拟数据当集成证据 | 页面显示的 `AgentDeck P0` 来自真实 `commands.probe()` IPC；通知计数来自真实 notify 事件 + 真实 Vue 渲染（UIA 读窗） | **未发现**；唯一弱点是 UIA 那轮不是落盘脚本（E-8） |
| 把未运行记为通过 | `acceptance.md` 目前把多数项写成"未运行"（已过时，见 E-6）；`P0.md:49` 主动写出"未验证完整 MSVC 路径、Clippy 或整套 CI" | **未发现**，但 `acceptance.md` 需按四态更新 |
| 环境差异未说明 | `P0.md` 分节写了 GNU 与 MSVC 两种环境；`P0.md:32` 写明 GNU、`141-154` 写明 MSVC + RUSTFLAGS + 隔离 TEMP | **部分说明到位**，但首节未标"历史/废弃"（E-2）、`toolchain.md` 网络结论与实测不符（E-5） |
| 结论超出证据 | `P0.md:47/273` 明确写内存超预算、门槛待确认；`P0.md:28` 明确写"定时重建不能推导托盘唤起耗时或正式阈值" | **未发现**（这一点做得好） |
| 删 / 跳过 / 放宽测试 | 全仓 grep：无 `#[ignore]`；`directory_event` 的改动是把"每次回调都 `.unwrap()` 发送"改成 `Once` 只发首条——它**保留了原来的 2 秒超时和 `source == "fixture"` 断言**，改的是测试自身的竞态（原实现会因 `SendError` panic 中止整个 `cargo test`，`target/ms-tests.log` 有原始崩溃记录），**不是为了掩盖失败而为** | **未发现**；但要记住它**不再断言"一次写入一次事件"**，正式实现需明确事件合并策略 |
| 数字口径误导 | `measure.ps1` 同时给"进程树工作集之和（共享页可能重复）"与"私有提交"；`P0.md` 把两者都列出 | **口径披露到位**；但"180 MB 对哪个口径"是待决问题 |
| 复现不了 | `P0.md` 给出可复制的命令与逐轮原始输出；`target/measure1..3.log`、`ms-window1..3.log` 与文中数字**逐一对得上**，`bindings.ts` 的 SHA256 也与 `P0.md:143` 的 `D9B3184…` **完全一致**（我实测过） | **可复现**；缺口见 E-1、E-8 |

---

## 6. 阻断级缺口（我认定的）

按 P0 通过条件（§8.2）逐条卡：

1. **CI（D42）未交付** — `.github/` 与 `docs/refactor/ci.md` 都不存在，也没有任何一次 CI 运行记录。§7 末条把 CI 的检查项写成了硬要求（"GitHub Actions 执行格式、类型、生成契约一致性、Clippy、单元测试及 Windows 构建"）。`check.ps1` 已把门禁内容写全，**缺的是把它放进 workflow 并真跑一次**。→ **需要开发补（P0-9）**。
2. **"正式性能门槛确定"未决** — 实测开窗 ~400 MiB（工作集之和，含 WebView2 子进程）vs §7 初步预算 180 MB。这不是架构的错（他如实报了），但**P0 通过条件里这一条目前是空的**：需要产品负责人明确 ①"正常窗口内存"用哪个口径（是否含 WebView2 子进程 / 用私有提交还是工作集），② 门槛定多少。→ **需要 Lead 上报产品负责人**。

以上两条**都不是代码缺陷**，是"P0 交付还差一块"。除此之外，我没有发现阻断级的实现问题。

**我的建议**：静态复核这一关可以过；**在 ①CI 落地并真跑一次、②内存口径/门槛有结论、③E-1/E-2/E-3/E-5 的文字缺口补上之后**，再进入第二步实测复核并签 P0。

---

## 7. 我下一步要跑的实测（请 Lead 在构建目录空出来后派工）

按 checklist 的取证格式（命令 + 原始输出 + 退出码 + 环境），**在统一 MSVC 环境下**独立重跑，不采信现有日志：

1. **干净复现构建**：`cargo build --locked --release --features custom-protocol`（记录构建耗时、产物大小、有无 LNK4099→确认只是 PDB 缺失）；`cargo test --locked` 5/5；`cargo fmt --check`；`cargo clippy --locked --all-targets -- -D warnings`。
2. **D37 打假实验**：手改 `src/generated/bindings.ts` 一个字符 → `pwsh -File check.ps1` 必须失败；还原。再改 Rust 某个字段名 → 重新 `--export` → 看差异是否精确落在该字段 → 还原。
3. **C3 在真令牌下重测**：`junction_lifecycle` / `denied_creation` 单独跑（`--exact`），外加我自己写的 PowerShell 探针（我的清单里那条：`mklink /J` 成功、`mklink /D` 失败、`rmdir` 后源仍在），确认**测试之外**的磁盘终态。
4. **C6 复测**：`measure.ps1` 跑 3 轮（用隔离的 `AGENTDECK_P0_WEBVIEW`），核对 6→0→6、PID 不变、以及**工作集 vs 私有提交**两组数字的量级；额外加一次"采样中间态"看释放过程。
5. **C5 独立验证**：我自己写一个固定总量样本（含**非单调/重复 ID**，这是现有样本没覆盖的），验"完整扫描结果 == 逐次增量结果"的集合一致性（补齐现有测试的缺口）。
6. **C1 端到端**：起一次窗口（UIA 读页面文本），确认 `probe` 返回 `AgentDeck P0`、事件计数随写入增长；并核对 `vue-tsc --noEmit` 真的在 `npm run build` 里执行了。
7. **C8 复核**（等 workflow 落地后）：读 workflow 是否等价于 `check.ps1`，是否有一次真实运行记录；在本机用 `check.ps1` 走一遍全流程。

以上 1–6 需要构建目录空闲；7 需要 P0-9 交付。**本轮我没有跑其中任何一项**。

---

## 附：本轮我做过的动作（供核对）

- 只读阅读：`src-tauri/{P0.md,check.ps1,measure.ps1,Cargo.toml,tauri.conf.json,build.rs,.gitignore}`、`src-tauri/src/**`（全部 13 个 `.rs`）、`src/{app/App.vue,app/main.ts,package.json,index.html,tsconfig.json,vite.config.ts,generated/bindings.ts,generated/.gitattributes}`、`docs/refactor/{toolchain,progress,decisions,acceptance}.md`、`src-tauri/gen/schemas/{capabilities,acl-manifests}.json`、`src-tauri/target/{measure1-3,ms-window1-3,ms-fixed,ms-tests,ms-clippy,ms-verify,ms-export,retest,tests-final}.log`。
- 只读命令：`cargo fmt --check`（退出 0，不写 `target/`）；`Get-FileHash` 对比 `bindings.ts`（与 P0.md 一致）；`Get-ItemProperty` 读注册表、`Test-Path` 检查 `%USERPROFILE%\.msvc-toolchain`（存在，400 文件 / 251.9 MB，含 `cl.exe`/`link.exe`/274 个头文件）、`%LOCALAPPDATA%\dev.agentdeck.p0`（不存在）、`msvc-webview`/`p0-webview`/`notify-*`/`link-*` 残留目录存在。
- 语义探针（不涉及被审代码）：PowerShell `$exe, $parameters = $args` 拆包 + `@parameters` 展开的结果（证明 `check.ps1` 的 `'--'` 传参正确）；`Get-FileHash` 对不存在路径在 `Stop` 下抛错（证明哈希比对能兜住缺文件）。
- **未做**：未跑 `cargo build/test/clippy`，未写 `target/`，未改任何被审实现，未 commit/push，未改 `docs/refactor/` 下除本文件外的任何文件。

---

> **后续**：第二步实测复核（2026-12-19）见 [review-p0-measured.md](review-p0-measured.md)。
> D-1..D-5 与 E-1..E-8 已由 P0-11/P0-12 处理，逐条复核结果在该文件第 5 节；
> 本文件的静态结论未被推翻，P0 整体结论在该文件第 1、6 节。
