# P7-1 后端 F37/F38 核心与契约独立审查报告

日期：2026-12-26\
审查：独立 reviewer（worker `y83mgfmws98qxh4f4syf14dl`）\
工作树：`D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie`（分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`）\
审查对象：P7-1（F37 应用更新与签名校验、F38 本地数据包导入导出后端核心），交付说明 `work/p7-1-arch-20261226/results.txt`。\
结论：**PASS WITH NOTES（通过，附范围裁定与限制）**

- 代码、隔离构建与复跑结果与架构声明一致；**未发现 Blocker、未发现签名绕过、路径穿越、越权写客户端配置或数据泄漏**。
- 1 项 **Major（范围/契约需确认，非安全缺陷）**：F38 数据包只含设置（主题/语言）、哈希后偏好标记和统计计数，不含设计 §6 提及的“托管内容”；需 Lead/产品负责人明确 F38 当前范围后放行 P7-3 数据包 UI，或先扩展契约并复核。
- 2 项 **Minor** 与 3 项 **Note**：导入失败后残留 before-import 备份文件（m1）、F37 错误归类把缺失/不可读统一为 SourceUnavailable/Offline 且超限归 IntegrityMismatch（m2）；`check` 仅候选不校验签名（n1）、预览回显包内声明 summary（n2）、Cargo.lock 的 autocfg 离线回退（n3）；测试尚有少量边界未覆盖。详见 §4。
- F37/F38 全量核心代码仅通过 debug 隔离根与合成 fixture 验证；真实更新源、生产密钥/签名、安装替换、发布形态和真实用户数据均未在 P7-1 范围内验证。

## 1. 基线、改动与独立验证

| 项目 | 实测 / 证据 |
| --- | --- |
| 分支 / HEAD | `cindy/proud-ritchie` / `ac7c4e06488a0f30efcd01a88adc2e34f8838e13` |
| 审查前 `git status --short` | **71 条**（1 条 `M .gitignore` + 70 条未跟踪），与 Lead 任务卡一致；未清理/提交/切换 |
| `src-tauri/target` | **不存在**（独立构建全部在 `work/p7-3-review-20261226/target`、`tmp`） |
| `bindings.ts` SHA-256 | **`6DA513611E2767BCC85FC326403389D23B7C8D8B2E2E558CF517052F1AB08D70`**，与 P7-1 交付一致 |
| 设计文档 | `docs/refactor/design.md` mtime 仍为 `2026-12-18 23:39:22`，未改 |
| Lead 文档/历史证据 | `progress.md`/`decisions.md` 等由 Lead 在派工前更新（mtime 16:21/18:14）；本轮未写。`work/p7-1-arch-20261226/`、`work/p6-4-*` 未覆盖 |
| 5173 端口 | 无监听（`frozen-check.txt`） |
| 7 个交付文件 | 已逐一核对哈希与内容，见 `work/p7-3-review-20261226/source-and-baseline.txt` |
| 前端兼容 | P6 修复后的 26 个 `src/` 文件中除 `bindings.ts` 外哈希未变（3 个 P6 修复文件与 P6-4 复核哈希一致）；`npx vue-tsc --noEmit` 在 `src/` **exit 0**（`vue-tsc.log`） |

### 独立复跑（隔离输出 `work/p7-3-review-20261226/`）

环境按 `docs/refactor/toolchain.md` §6：MSVC `14.44.35207`、rust-lld、静态 CRT；`CARGO_TARGET_DIR`、`TMP`、`TEMP` 均指向 `work/p7-3-review-20261226/`，未写 `src-tauri/target`。

| 命令（`src-tauri/`） | 结果 | 证据 |
| --- | --- | --- |
| `cargo fmt --check` | **exit 0** | `fmt.log` / `fmt.exit.txt` |
| `cargo metadata --offline --locked --format-version 1 --no-deps` | **exit 0** | `metadata.json` / `metadata.exit.txt` |
| `cargo test --offline --locked` | **exit 0；109/109 通过**（103 旧 + 6 新） | `test.log` / `test.exit.txt` |
| `cargo clippy --offline --locked --all-targets -- -D warnings` | **exit 0**（仅 MSVC PDB `LNK4099` 链接提示，被 lint 明确忽略，非失败） | `clippy.log` / `clippy.exit.txt` |
| `cargo build --offline --locked` | **exit 0** | `build.log` / `build.exit.txt` |
| `npx vue-tsc --noEmit`（`src/`） | **exit 0** | `vue-tsc.log` / `vue-tsc.exit.txt` |

未重跑 `--export`：为避免在只读审查中改写冻结的 `bindings.ts`；已静态核对 72 个 Rust 注册命令与 72 个 TS 命令一一对应，6 个新命令及全部新类型（`UpdateError`/`UpdateCheck`/`AppUpdatePreview`/`StagedUpdate`/`PackageError`/`PackageSettings`/`PackageTheme`/`PackageLanguage`/`PackageSummary`/`PackageExport`/`PackagePreview`/`PackageApplied`）均存在且字段与 Rust 一致，bindings 哈希与架构证据一致。

### 开发者证据核对

- `work/p7-1-arch-20261226/test-final.log`：109 passed / 0 failed；`clippy-final.log`、`build-final.log`、`export-final.log`、`fmt.log` 均显示成功；`results.txt` 记录的 bindings 哈希与当前一致。
- 新增 6 项测试：`update.rs` 2 项（离线/有候选/拒绝降级；签名 fixture、预览 revision、篡改 payload/manifest、缺失签名、AlreadyStaged）；`datapackage.rs` 4 项（allowlist 与敏感哨兵、非法条目/版本/超限/额外字段、失败回滚、预览-确认-备份）。独立复跑均通过。
- 未发现隐藏失败日志或证据被覆盖。

## 2. 依赖与 `Cargo.lock` 变更审查

`Cargo.toml`：
- 新增运行时 `ring = "=0.17.14"`；`tempfile = "=3.23.0"`、`semver = "=1.0.28"` 由原 dev 依赖提升为运行时依赖（Cargo.lock 中原本已有）；`[dev-dependencies]` 仅剩 `same-file = "=1.0.6"`。无其他改动。

`Cargo.lock`（与 `work/p7-1-arch-20261226/Cargo.lock` 对比，独立脚本核对）：
- 新增包全部为 `source = "registry+https://github.com/rust-lang/crates.io-index"`：`ring 0.17.14`、`untrusted 0.9.0`、`getrandom 0.2.17`（另一版本 0.3.4/0.4.4 原有）、`windows-sys 0.52.0`、`windows-targets 0.52.6` 及对应 `windows_* 0.52.6`（ring 的 Windows 目标依赖）。**无 git/path 依赖、无新增网络调用**。
- `autocfg` 由 `1.5.2` 降为 `1.5.1`（架构说明因 1.5.2 不在离线缓存；校验和 `f2032f91…` 存在且为 crates.io 依赖）。该 crate 仅构建期使用，独立离线构建/测试通过；属可接受的离线锁定变更，但建议 Lead 知悉这是与功能无关的 lock 版本回退。
- `windows-targets 0.53.5` 的依赖名因同时存在 0.52.6/0.53.1 消除歧义而显式标注 `windows_i686_gnullvm 0.53.1`，非行为变化。
- `ring 0.17.14` 为成熟加密库（内部含受审计 unsafe 实现）；本轮新增项目代码 `update.rs`/`datapackage.rs` 无 `unsafe`，不引入新网络能力或运行时服务。

## 3. 功能逐项审查

### 3.1 F37 应用更新与签名校验（`src-tauri/src/update.rs`）

| 审查点 | 结论与证据 |
| --- | --- |
| 版本比较 | `manifest()` 用 `semver::Version::parse` 严格解析版本，`cmp_precedence`（忽略 build metadata、按 SemVer 优先级）要求候选严格大于当前；等于/更低返回 `NoUpgrade`，`check()` 转换为 `Current`。不存在降级/重复安装路径。 |
| 签名校验 | `verify()` 固定 Ed25519 公钥（`:115-119`），签名消息为 `AgentDeck/update/v1\n{version}\n{sha256}`，同时绑定版本与摘要；签名缺失→`MissingSignature`，签名字节或版本被改→`InvalidSignature`。payload 非空且 SHA-256 必须严格等于 manifest `sha256`，否则 `IntegrityMismatch`。独立测试 `signed_fixture_and_revalidation` 覆盖篡改 payload/manifest/签名字节、缺失签名、stale revision。 |
| 缺失/无效/篡改/完整性 | 缺失 manifest/root→`SourceUnavailable`；JSON 解析失败→`InvalidManifest`；无效签名/篡改→`InvalidSignature`；payload 改写→`IntegrityMismatch`（独立测试均覆盖）。`verify` 先验签再读 payload，避免未认证数据进入暂存。 |
| 大小限制 | manifest `read(..., 4096)`；payload `read(..., 256*1024*1024)`，读满上限+1 即拒绝；`bytes.len() as u32` 在 256 MiB 内安全。`verify` 仅内存持有并计算摘要；无无限读取。 |
| 预览与确认防竞态 | `preview` 返回 `revision = digest(signed message)`；`stage()` 重新执行完整 `verify()`，若 revision 不一致返回 `PreviewChanged`；若 payload/manifest/签名变化分别被 `IntegrityMismatch`/`InvalidSignature`/`InvalidManifest` 拒绝；调用方不能只凭旧 revision 绕过验签。 |
| 暂存落盘边界 | `stage()` 在数据根创建临时文件，写入、`sync_all`、回读逐字节一致，再 `persist_noclobber(root.join("staged-<sha>.bin"))`。`<sha>` 来自验签后 manifest 且必须等于 payload 的 SHA-256（必然 64 位小写十六进制），无路径穿越；已存在返回 `AlreadyStaged`，不覆盖已有暂存；临时文件失败自动删除。测试验证已有目标内容未被覆盖。 |
| 不执行/不替换 | `update.rs` 只读 `update.json`/`update.bin` 并写 `staged-*.bin`；无 `Command`、无进程启动、无 exe 替换/重命名/注册表操作。符合 P7-1 核心范围。 |
| 测试根仅 debug | `isolated_root()` 以 `if !cfg!(debug_assertions) || AGENTDECK_TEST_ROOT absent => Err(SourceUnavailable)` 限制；`commands::data_dir()` 的 `AGENTDECK_TEST_ROOT` 覆盖也在 `#[cfg(debug_assertions)]` 下。Release 构建不会读取测试根，`check` 固定返回 Offline。无生产路径自动启用测试根。 |
| 路径/TOCTOU | `read()` 在 Windows 使用 `FILE_FLAG_OPEN_REPARSE_POINT` 并检查 `meta.is_file() && !meta.is_symlink()`，拒绝重解析点；`update.json`/`update.bin` 为固定路径，staged 名为验证后 SHA；`verify` 先完整读入内存，`stage` 再验证 revision 并基于同一内存字节写临时文件，无检查后替换源文件的竞态漏洞。`persist_noclobber` 防止覆盖。 |
| 错误枚举 | `UpdateError` 9 个稳定变体（SourceUnavailable/InvalidManifest/InvalidSignature/MissingSignature/IntegrityMismatch/NoUpgrade/PreviewChanged/AlreadyStaged/StageFailed）与 `bindings.ts:955` 一致；命令返回 `Result<_, UpdateError>`，均为可本地化类别、无自由路径/敏感上下文。错误归类瑕疵见 §4 `P7-1-m2`。 |

**F37 主要限制（范围说明，不是本轮缺陷）**：`isolated_root` 在 Release/普通 debug（无 `AGENTDECK_TEST_ROOT`）恒为 `SourceUnavailable`，因此当前没有真实线上 feed、生产公钥、下载传输、安装/替换运行中 exe 或回滚机制；`results.txt` 已明确“仅暂存、不执行、不替换、无生产 key/在线 feed”。生产签名凭据与真实更新安装路径仍是设计 §10 待验证项，须在后续验收/发布准备中闭合，不能把 P7-1 结论外推为 F37 完整发布路径通过。

### 3.2 F38 本地数据包（`src-tauri/src/datapackage.rs`）

| 审查点 | 结论与证据 |
| --- | --- |
| 导出范围与排除项 | `snapshot()` 仅查询 `preferences(id,favorite,authored)`（`resource` 以 `digest` SHA-256 表示）、`library_items` 与 `usage_sessions` 的计数；`Package` 结构仅含 `version/settings/preferences/summary`（`#[serde(deny_unknown_fields)]`）。**不包含**原始 resource id、路径、托管正文、客户端配置、凭据、原始认证配置、quota 快照、备份内容、usage/session 正文、operation 记录或链接路径。测试发送 `private-path/raw-config/secret-token/auth-config/password/sensitive-content/external-link/session-body/prompt-text/sensitive-backup/secret-location` 等哨兵，导出 JSON 均不命中。 |
| 严格 JSON 格式 | 顶层及嵌套结构均 `deny_unknown_fields`；`serde_json::from_str` 拒绝语法错误、尾随数据、重复字段/未知字段；`version` 必须为 1（否则 `UnsupportedVersion`）；`settings` 仅允许枚举小写值 `system/light/dark` 与 `system/zh/en`；偏好条目必须是 64 位**小写**十六进制且不得重复（否则 `UnsafeEntry`）；空串→`EmptyPackage`，总 UTF-8 字节 >4 MiB→`TooLarge`。 |
| 路径边界 | 数据包不传输任何路径；`resource` 字段限定 64 位小写 hex，`../config`、`C:/secret`、`//host/share`、`a:b`、`..\\outside` 等路径串均被拒绝（测试 `reject_invalid_entries`）。导入目标 `targets` 来自本地已有的 `skills` / `local_entries`（排除 Catalog）映射，绝不以包内字符串当路径或直接写磁盘；不重放链接、不创建目录/链接。 |
| 预览与确认一致性 | `plan()` 计算 `added/overwritten/unchanged/unmatched`、`settings_changed`、`summary`，并以 `digest(json, current_settings, backup.preferences, changes, preview)` 生成 `revision`；`apply()` 在 `TransactionBehavior::Immediate` 事务内重新 `plan()` 并比对传入 `revision`，不一致返回 `PreviewChanged`。当前设置变化、DB 偏好变化、目标出现/消失导致的分类变化都会改变 revision；测试覆盖设置变更删除偏好后的 stale revision 与确认前删除偏好导致 `PreviewChanged`，且不落盘备份。 |
| 导入备份 | `apply()` 在修改前将当前 `snapshot(db, current)` 序列化为 JSON 备份，`bytes > 4 MiB` 报 `TooLarge`；写入 `before-import-*.json` 临时文件、`sync_all`、回读校验后 `keep()` 落于应用数据根并返回 basename；备份只含哈希偏好、设置和统计计数，不含秘密/路径/正文。 |
| 事务、复读与回滚 | 所有 `INSERT OR REPLACE INTO preferences(id,favorite,authored)` 在同一 SQLite 事务内；每条写入后用 `SELECT favorite,authored` 复读比对，不符返回 `VerificationFailed`，事务自动回滚。独立测试用触发器制造写入后值不一致，验证返回 `VerificationFailed` 且随后重新预览仍为 overwritten=2（旧值与回滚保持）。`settings` 不回写后端数据库，仅在成功结果 `PackageApplied.settings` 返回由前端应用。 |
| 不写客户端/凭据重绑 | 命令仅打开本地 `skills.db` 与 data_dir 备份；不调用任何 Agent/配置/文件写入；`credentials_require_rebinding` 固定返回 `true`（预览与确认均返回），不授予授权、不接触现有本地凭据；导入成功后仅调用 `desktop::resource_event(app,"import")` 通知刷新。 |
| 失败/异常 | 非法/超限/未知字段/版本/条目→稳定 `PackageError`；数据库错误映射 `Database`；备份失败→`BackupFailed`；复读不一致→`VerificationFailed`；无吞错或伪造成功。见 §4 备份残留与摘要真实性 Notes。 |
| 测试 | 4 项测试覆盖导出敏感哨兵、非法路径/版本/大小/额外字段、触发器写失败回滚、预览-确认-备份-覆盖/新增/未匹配计数与 settings 变更 stale revision；未覆盖重复条目/混合四类计数/无效设置枚举等边界（见 §5）。 |

**F38 范围缺口（P7-1-M1，Major，需裁定）**：本实现明确只导出“设置（主题/语言）+ 偏好标记（hash）+ 计数（library_items/sessions）”，不包含托管库内容（文件/条目内容），也不包含其他设置项（目录/启用项等）。正式 `design.md` §6 写“导出明确列出包含的设置、托管内容和统计范围”，`F38` 要求本地数据包导入导出。当前结果在 `results.txt` 中如实声明“No managed file bodies... transported. Library item and session counts are informational.”，但没有产品负责人/Lead 将 F38 缩小为“仅设置/偏好/统计元数据”的决策记录。建议在放行 P7-3 数据包 UI 前二选一：① Lead/产品负责人明确批准该缩小范围并记入 `decisions.md`、在 UI/验收中如实标注“数据包不含托管库内容”；② 在 P7-1 合同中扩展托管内容的只读导出/导入（仍排除凭据、路径链接、备份与正文），并重新独立复核。此问题为范围合同问题，非安全绕过/数据损坏。

## 4. 发现清单（编号化）

### P7-1-M1 — Major（范围/契约需确认，非阻断安全缺陷）

- 位置：`src-tauri/src/datapackage.rs:36-99`（`Package` 仅含 `version/settings/preferences/summary`）、`results.txt`；“导出范围”声明无托管正文/仅统计。
- 事实：`export_data_package` 不导出托管库内容、资源目录/其他设置、也不传递任何路径/链接；`summary.library_items`/`sessions` 只是计数。正式设计 §6 提到导出需明确列出包含的设置、托管内容和统计范围。
- 影响：P7-3 前端只能在合同下实现设置/偏好/计数导入导出；若产品期望数据包搬迁/恢复托管内容，当前合同无法满足，后续需改 schema/API/测试并重审。
- 建议：Lead/产品负责人按 F38 决策范围并记录；若接受当前安全最小集，需在 P7-3 UI 与 P7-5 验收中明确披露，避免记为“完整数据包”。

### P7-1-m1 — Minor：导入失败/回滚后残留 `before-import-*.json` 备份文件

- 位置：`src-tauri/src/datapackage.rs:258-289`。`tmp.keep()` 在遍历 `changes` 写库及复读验证之前执行；当 `VerificationFailed`/`Database` 等错误使事务回滚时，备份文件已保留在应用数据根目录，无清理或操作记录引用。
- 影响：不影响数据库一致性（事务仍回滚；触发器测试已验证），但失败导入会在数据目录累积无主备份文件；备份虽仅含哈希/设置/计数，无凭据，但属未清理残留。
- 建议：写入/复读/提交全部成功后再 `keep`（或失败时删除备份），或将该备份纳入操作记录；并补充失败场景不残留文件的测试。

### P7-1-m2 — Minor：F37 错误归类把不可读/超限与缺失混为 Offline 或 IntegrityMismatch

- 位置：`src-tauri/src/update.rs:63-84`（`open/read/metadata` 错误一律 `SourceUnavailable`；超过 limit 返回 `IntegrityMismatch`）、`update.rs:96-110`（`check` 将任何 `SourceUnavailable` 转为 `Offline`）。
- 影响：若 `update.json` 已存在但权限不足/读取失败，`check_app_update` 会显示 Offline 而不是可诊断错误；manifest 超过 4 KiB 或 payload 超过 256 MiB 会报 `IntegrityMismatch` 而非 `InvalidManifest`/独立大小错误，降低故障诊断与错误枚举语义清晰度。无安全绕过（preview/confirm 仍拒绝或继续返回错误）。
- 建议：区分 `NotFound`（Offline）与 I/O 错误（如 SourceUnavailable/IO），对超限使用明确的 `InvalidManifest`/大小错误或至少在契约/界面说明；补充对应测试。

### P7-1-n1 — Note：`check_app_update` 只返回未验签的候选，前端必须依赖 preview 验签

- `update.rs:86-112`：`check` 仅解析 manifest 版本并返回 `Available`，不校验签名/摘要；`preview_app_update` 才完整验签/校验 payload。结果说明称“Available means a candidate only”，实现符合该说明；但 UI 不可把 `Available` 当已验签可安装状态，P7-3 必须走 preview→confirm，否则伪造 manifest 可显示“有更新”但预览失败。建议在 UI 契约/译者文案中明确。

### P7-1-n2 — Note：F38 预览回显包内声明的 `summary`，属未验证元数据

- `datapackage.rs:189-207`：`PackagePreview.summary` 直接复制包内 `summary`，不是用当前数据库核验的真实计数；结果称其 informational。UI 不应把未导入/未核验的计数当成真实结果展示；建议在 P7-3 标记为“包声明”或另行对当前匹配计数展示。

### P7-1-n3 — Note：`Cargo.lock` 将 `autocfg` 由 1.5.2 降为 1.5.1

- 位置：`src-tauri/Cargo.lock:108-111`。理由为离线缓存无 1.5.2；所有新增/变更包均来自 crates.io registry，无 git/path/新网络依赖；独立离线 `metadata/test/clippy/build` 全部通过。属可接受构建依赖回退，需记录以免后续网络环境误以为可无成本升级/回滚；无功能回归证据。

## 5. 测试覆盖与残余观察

- 独立复跑 `cargo test --offline --locked`：109/109 通过（6 项新测试全部通过）。
- **F37 未直接覆盖**：`InvalidManifest` 分支（语法错误/未知字段/超限 manifest）、`UpdateCheck::Current` 的 `check` 分支（当前版本等于/高于候选）、SemVer 预发布/build metadata 优先级、payload 超 256 MiB 上限、Windows symlink/重解析拒绝的正反例（代码静态具备防护，测试未构造）；不阻断，但建议补充以固化安全断言。
- **F38 未直接覆盖**：重复 resource hash 拒绝、同一包内 added/overwritten/unchanged/unmatched 四类同时计数、非法 settings 枚举/缺失字段、备份失败/清理路径；静态代码路径清晰；不阻断。
- 未重跑 `--export`（避免改写冻结 bindings）；bindings 哈希与 72 命令/类型静态核对通过。

## 6. 未验证与范围限制（不得写成通过）

- **F37 发布路径**：无真实在线 feed、生产公钥/签名密钥托管、下载/传输、安装器替换运行中 exe、回滚/重启后验证；Release 及普通 debug 下 `isolated_root` 返回 `SourceUnavailable`（Offline）；仅 debug `AGENTDECK_TEST_ROOT` + 合成 `update.json`/`update.bin`/fixture Ed25519 密钥验证核心校验与暂存。真实系统级更新流程仍待 P7-5/发布准备，不在 P7-1 结论范围。
- **F38 数据包**：未实现/未验证托管内容、资源目录、其他设置的导出导入（见 P7-1-M1）；仅合成 SQLite fixture 验证，未验证真实用户数据库、真实 UI 文件选择/保存、恢复后凭据重绑的实际用户流程（P7-3/P7-5 负责）。
- 未执行真实客户端配置写入、真实网络、真实 HKCU/HKLM 注册表、真实用户数据、桌面/键盘/托盘操作；所有测试使用隔离临时目录。
- 未执行 Release 构建、性能复测、打包/安装版与免安装包验证（P7-2/P7-5）。
- 本轮未重跑原生 WebView2 E2E 或前端业务 E2E；前端仅验证 `vue-tsc --noEmit` 兼容；P7-3 接入 UI 后需补单元/DOM/E2E 证据。

## 7. 本轮写入清单

- 新增报告：`docs/refactor/review-p7-1-core.md`
- 新增隔离证据：`work/p7-3-review-20261226/`（`frozen-check.txt`、`source-and-baseline.txt`、`commands.txt`、`metadata.json`、`fmt.*`、`test.*`、`clippy.*`、`build.*`、`vue-tsc.*`、隔离 `target/`/`tmp/`）
- 未修改 `src/`、`src-tauri/`、`src/generated/bindings.ts`、`docs/refactor/design.md`、Lead 维护文档或任何既有证据；审查前仓库状态 71 条，新增本报告后为 72 条（仅本报告新增），未提交、未推送、未清理。

## P7-1b 增量复核：F38 托管内容扩展与 m1/m2 修复（2026-12-26，追加）

复核对象：`work/p7-1b-arch-20261226/results.txt`。\
增量结论：**PASS WITH NOTES（通过，附白名单范围与残余限制）**

- **P7-1-M1 已闭合（按安全文档白名单口径）**：F38 现在实际导出并导入符合条件的 Skill/Plugin 托管文档，而不是仅计数；不对外部配置写入、不重放链接。
- **P7-1-m1、P7-1-m2 已闭合**，新增 7 项测试覆盖对应修复；未发现新的 Blocker/Major 安全缺陷。
- 残余 1 项 **Minor（P7-1b-m1）** 与若干 **Note**：导出/导入仅覆盖安全文档子集而非完整托管库备份；个别库项不安全/超大时会使所有数据包操作 fail-fast；启发式文本过滤/明文摘要/并发替换等限制已在结果中披露。详见后文。

### 1. 增量改动、基线与独立复跑

| 项目 | 实测 |
| --- | --- |
| 本次增量文件 | 相对 P7-2 快照仅 `src-tauri/src/datapackage.rs`、`src-tauri/src/library/mod.rs`、新 `src-tauri/src/library/portable.rs`、`src-tauri/src/update.rs` 及 `src/generated/bindings.ts` 变化，与 P7-1b 声明一致 |
| 当前增量哈希 | `datapackage.rs=b66d179d…908d8`、`library/mod.rs=05cb65e3…bf92e`、`library/portable.rs=2ee6e969…7e68`、`update.rs=dff265fc…1aa1`、`bindings.ts=8CC474ED59D80100C96ED78B268F618CFC66CC72BCC99BC754A164F503B3B42F` |
| 未变项 | `Cargo.toml=a1308e9e…c828e`、`Cargo.lock=7c86b381…fd8744`（与 P7-1/P7-2 相同，无新依赖）；`design.md` mtime 未变；`src-tauri/target` 不存在 |
| 前端兼容 | 除 `bindings.ts` 外 26 个 P6 `src/` 文件哈希未变（3 个 P6 修复文件仍匹配 `9663…`/`e664…`/`9d03…`）；`npx vue-tsc --noEmit` exit 0；`npx vitest run` exit 0（11 文件 98/98） |
| 开发者证据 | `work/p7-1b-arch-20261226/checks.txt`：fmt/test/clippy/build/export/vue-tsc 均 0；`test-final.log` 116/116（109 旧 + 7 新）；独立复跑一致 |

独立复跑（`work/p7-3b-recheck-20261226/`，MSVC 工具链 §6，隔离 `CARGO_TARGET_DIR`/`TMP`/`TEMP`，未写 `src-tauri/target`）：

| 命令 | 结果 | 证据 |
| --- | --- | --- |
| `cargo fmt --check` | exit 0 | `fmt.log`/`fmt.exit.txt` |
| `cargo test --offline --locked` | **exit 0；116/116 通过** | `test.log`/`test.exit.txt` |
| `cargo clippy --offline --locked --all-targets -- -D warnings` | exit 0（仅 LNK4099 提示） | `clippy.log`/`clippy.exit.txt` |
| `cargo build --offline --locked` | exit 0 | `build.log`/`build.exit.txt` |
| `npx vue-tsc --noEmit`（`src/`） | exit 0 | `vue-tsc.log` |
| `npx vitest run`（`src/`） | exit 0；98/98 | `vitest.log` |

未重跑 `--export`（避免改写冻结 `bindings.ts`）；静态核对 `bindings.ts` 新增 `ContentKind`/`ContentAction`/`ContentFile`/`ContentEntry`、`PackageError::LibraryIo`、`PackageExport.content`/`PackagePreview.content`、`PackageApplied.restored`、`UpdateError::SourceIo`/`SourceTooLarge` 与 Rust 声明一致，命令名/签名未变。审查前仓库状态 73 条（含前两份审查报告），本次仅追加本报告章节及 `work/p7-3b-recheck-20261226/`，状态仍为 73 条。

### 2. P7-1-M1（F38 托管内容）复核

- **包结构**：`Package` V1 新增必填 `content: Vec<Content>`（`#[serde(deny_unknown_fields)]`），每项含 `id`（32 位小写 hex）、`name`、`kind: Skill|Plugin`、`files: [{info:{path,bytes,sha256}, text}]`；`PackageExport`/`PackagePreview` 返回 `content: Vec<ContentEntry{id,name,kind,files:[ContentFile],action}>`，`PackageApplied.restored` 报告新增库项数。`PackageExport.json`/导入 JSON 中的文本仅用于传输与保存，返回给 UI 的元数据不含正文。
- **导出白名单**（`src-tauri/src/library/portable.rs`）：
  - 仅 `library_items` 中 `kind IN ('Skill','Plugin')`，最多 **512** 个候选库项（超出 `TooLarge`）；每条仅读取根标记 `SKILL.md`（Skill）或根 `plugin.json`（Plugin），以及可选的 `README.md`、`LICENSE`。**不递归**任何子目录；脚本、子目录、MCP 模板、复杂插件、原生配置、备份、分发记录、原始来源 URL 均不读取/不序列化。
  - 单文件上限 **512 KiB**、合计文本上限 **8 MiB**、序列化 JSON 上限 **16 MiB**（`datapackage.rs:13`）；所有读取/校验在同步路径内有界。
  - `plugin.json` 必须严格解析为仅含字符串 `name` 的 JSON 且通过 `valid()` 与 `safe_text()`；`SKILL.md`/README/LICENSE 必须 UTF-8、非空且通过保守文本过滤；不满足的标记/条目被跳过，不导出。
  - `safe_text()` 拒绝 NUL、凭据关键词（password/token/api_key/authorization/bearer/private key/credential/sk-/ghp_/akia/cookie:/session_id/密钥/密码等）及长度 ≥32 且含数字的长不透明串；会保守地误排除部分正常文本。
  - 路径/链接防护：每次读取前 `check()`（拒绝 `..`、重解析祖先）、Windows `FILE_FLAG_OPEN_REPARSE_POINT` + `is_file`/非 symlink + `FILE_ATTRIBUTE_REPARSE_POINT` 检查 + `GetFileInformationByHandle` 要求 `nNumberOfLinks==1`（拒绝硬链接与重解析点）；测试覆盖硬链接外泄与 junction。
- **导入校验与边界**：`parse()` 对整包做 16 MiB/空串/严格 JSON/版本 1/偏好 hex 唯一性校验，再调用 `portable::validate()`；校验 `content` 最多 512 项、id 唯一且 32 位小写 hex、name 合法且大小写不敏感唯一、文件路径仅允许标记+README/LICENSE 且不重复、字节/摘要一致（不符→`VerificationFailed`）、每文件/总文本上限、`allowed()` 过滤；未知字段/重复条目/非法路径/符号链接或重解析点均拒绝或跳过。
- **冲突语义（只新增不覆盖）**：`portable::preview()` 对每个项按顺序返回 `IdConflict`（库中已有同 id/relative_path）、`NameConflict`（已有同名，小写比较）、`DirectoryConflict`（库根下已有同 id 目录）、否则 `Add`；只有 `Add` 会被恢复，冲突项不覆盖。`plan()` 的 `revision` 同时绑定 `json`、`current` 设置、当前偏好、`changes`、完整 `preview`（含 content 动作/哈希）以及 `destination_version()`（库根路径与目录 identity），防止预览后根位置/状态变化。
- **恢复写入**：`restore()` 仅在 `managed_root()` 下操作；默认库根不存在时按规范创建 `library`，自定义/默认根都经 `check()`、`canonicalize()`，拒绝任何组件为 `.codex`/`.claude`/`.dsh` 或位于已登记 Agent 根下的路径（不写客户端配置）。每项用 `tempfile::tempdir_in(root)` 精确 id 前缀 + `rand_bytes(0)` 独占创建目录，`File::create_new` 写每个允许文件，逐文件复读 `document()` 校验 SHA-256，计算 `tree()` 版本并复核目录 identity，`INSERT INTO library_items(... relative_path=?1 ...)` 后回读验证 name/kind/identity/version 全部一致；不写 distributions/links，不写其他表。
- **备份、事务与回滚清理（P7-1-m1）**：`apply()` 在修改前生成当前状态备份 JSON（含当前 content/偏好/计数/设置），临时文件经 `crate::backup::protect()` 设置当前用户 ACL 并回读逐字节校验；任何失败通过 Drop 移除备份临时文件与新建 `TempDir` 目录；仅 `tx.commit()` 成功后对备份文件与新目录调用 `disable_cleanup(true)` 保留。测试 `library_rollback_and_backup_failure` 覆盖备份目录缺失（`BackupFailed`）、触发器使 `library_items` 插入失败（`Database`）后库目录为空且无 `before-import-*` 备份残留；`failed_write_rolls_back_preferences` 继续验证偏好触发失败回滚与无备份残留。空默认库根可能保留（结果已披露）。
- **不重放链接/凭据**：导入只写库文档与偏好（偏好仍只匹配已存在本地资源 ID 的 SHA-256，不导入计数为用量）；不写客户端配置/注册表/启动项，不创建链接/分发，不恢复 MCP 模板或凭据；`credentials_require_rebinding` 与 `settings` 仍固定返回/由 UI 应用。
- **残余限制披露核对**：`results.txt` 已明确披露：① 保守文本过滤会排除良性文本，且**无法识别用户手写到任意正文的无标签秘密**；② 数据包为**明文**，逐文件摘要只能发现损坏，不能提供来源真实认证或防重新签名；③ **未做崩溃/断电及对抗性并发目录替换测试**；④ 仅覆盖白名单文档子集，脚本/子目录/MCP 模板/复杂插件/不hash文本不传输；⑤ 未做真实生产更新/发布/用户数据/原生 UI/IPC 测试。上述披露真实且与代码一致。

### 3. P7-1-m1、P7-1-m2 修复与新增测试确认

- **m1（备份残留）已闭合**：见上节；原先 `apply()` 在写库前 `keep` 导致失败残留，现改为 `NamedTempFile` + `protect` + 写后回读，仅在 `tx.commit()` 成功后 `disable_cleanup(true)`，失败自动清理；新建库目录同样由 `TempDir` 守卫并在失败时清理；空默认库根保留已披露。
- **m2（错误归类）已闭合**：`UpdateError` 新增 `SourceIo`、`SourceTooLarge`；`read()` 将 NotFound 映射 `SourceUnavailable`、非 NotFound 打开/读取/非普通文件/Windows 重解析点映射 `SourceIo`、超过 4096 B manifest 或 256 MiB payload 映射 `SourceTooLarge`；`check()` 仅把 `SourceUnavailable` 映射 `Offline`，其余错误上抛。测试 `distinguish_invalid_offline_and_io` 覆盖 malformed JSON→`InvalidManifest`、预发布版本等于/高于当前→`Current`/`Available`、4097 B manifest→`SourceTooLarge`、目录/junction→`SourceIo`；`signed_fixture_and_revalidation` 新增 payload 超 256 MiB→`SourceTooLarge`。
- **新增 7 项测试**（总数 116）：`update.rs` `distinguish_invalid_offline_and_io`；`datapackage.rs` `mixed_preferences_and_invalid_schema`、windows 下的 `library_roundtrip_and_conflicts`、`library_rejects_links_traversal_and_tampering`、`registered_root_and_plugin_manifest`、`changed_root_and_client_root_block_restore`、`library_rollback_and_backup_failure`。独立复跑 116/116 通过，覆盖备份失败/回滚清理、路径穿越/硬链接/junction/摘要篡改、插件严格清单、插件不安全/超限跳过或报错、库根/客户端根变更阻断、冲突语义（Id/Name/Directory），以及偏好混合计数/重复键/非法设置。

### 4. 本轮残余发现

#### P7-1b-m1 — Minor：任一个既有库项不安全/超大/不可读会使所有数据包操作 fail-fast（无项级诊断）

- 位置：`src-tauri/src/datapackage.rs:135-163、195-199`、`src-tauri/src/library/portable.rs:249-287`。`plan()`（预览与导入确认）在计算偏好前无条件调用 `snapshot()`，而 `snapshot()` 会扫描全部 Skill/Plugin 库项并读取其标记/文档；若库中存在硬链接/重解析点、不可读文件、非 UTF-8 之外触发 `UnsafeEntry`/`LibraryIo`/`TooLarge` 的条目；或超过 512 项/8 MiB 文本，则**即使导入的是仅偏好/空 content 的包也会失败**，且错误类别不含条目 ID/路径上下文。
- 影响：安全上选择 fail-closed，但可用性和可诊断性受限（用户难以定位哪个库项阻断数据包）。不构成泄漏或静默覆盖；结果未声称该场景已覆盖并发/异常库。
- 建议：后续可在 `PackageError` 之外给 UI 提供阻断项 ID（不含敏感路径）或让仅偏好备份不需要读取全部库文档；至少补充 P7-3 UI 错误提示与测试说明。

#### P7-1b-n1 — Note：导出仅覆盖“可导出的文档子集”，不提供未包含项的清单

- `portable::snapshot()` 对被过滤的名称/无合格标记/不安全文本/缺文件条目直接 `continue`，不输出 skipped 项或原因；`ContentEntry.action` 仅有 `Included`（导出侧）。`summary.library_items` 仍统计全部库项。`results.txt` 已要求 UI 将实际 `content` 列表与信息性总数分开，但产品仍需确认“托管内容”是安全文档子集而非完整库备份；若期望脚本/子目录/复杂插件/MCP 模板完整迁移，当前合同仍不覆盖。建议 P7-3 UI 明确显示包含项/文件并提示未包含项不导出。

#### P7-1b-n2 — Note：残余安全边界已披露，需在验收中保留

- 已核实 `results.txt` 对“启发式凭据标记过滤无法识别手写无标签秘密且可能排除良性文本”“明文包与摘要只能检测损坏、不能认证来源或抵抗重签名”“未测崩溃/断电与并发目录替换”的披露与实现一致；这些不应被写成“已解决/已通过”的强安全承诺。`safe_text` 对如 `task-management`（含 `sk-`）等良性文本可能误排除。
- P7-1 的 `Package` V1 结构新增必填 `content` 后，早先 P7-1 仅计数数据包不再能导入（`CorruptPackage`）；因为处于预发布阶段且结果已声明，按可接受范围限制记录，不阻断。

#### P7-1b-n3 — Note：新增错误变体等待 P7-3 前端本地化

- `bindings.ts` 已新增 `PackageError::LibraryIo`、`UpdateError::SourceIo`/`SourceTooLarge`；当前 P6 前端虽可编译（`vue-tsc`/`vitest` 通过），但尚未有对应中文/英文字符串。P7-3 接入更新/数据包 UI 时必须补齐本地化与错误展示；本轮不要求改前端。

### 5. 测试与未验证限制

- 独立复跑：Rust **116/116**、clippy `-D warnings`、build、fmt、`vue-tsc`、Vitest **98/98** 全 exit 0；未重跑 `--export` 以冻结 bindings。
- **未覆盖边界（非阻断）**：512 项上限与总 8 MiB 文本上限的边界测试、单文件 512 KiB 可选文档边界、`LibraryIo` 分类的具体路径、极其异常磁盘/并发替换/断电故障；其余核心安全路径已有测试或静态验证。
- **未改变的范围限制**：F37 仍无真实在线 feed/生产密钥/安装替换；F38 仅为合成 SQLite/文件 fixture，未经过真实 UI 文件选择/保存、原生 IPC/E2E、真实用户数据；未执行 Release/性能/真实客户端/网络/注册表/键盘操作。

### 6. 增量写入清单

- 追加 `docs/refactor/review-p7-1-core.md` 本章节；新增 `work/p7-3b-recheck-20261226/`（`frozen-check.txt`、`source-and-baseline.txt`、`commands.txt`、`fmt.*`、`test.*`、`clippy.*`、`build.*`、`vue-tsc.*`、`vitest.*`；隔离 `target`/`tmp` 在记录后清理）。
- 未修改 `src/`、`src-tauri/`、`src/generated/bindings.ts`、`docs/refactor/design.md`、Lead 文档或既有证据；未提交、未推送、未清理既有成果；审查结束 `src-tauri/target` 不存在、status 仍为 73。
