# AgentDeck 持续集成与本机检查

**已验证的示例**：`main@2190e715` 的 [Windows P0 运行通过](https://github.com/James-FS/AgentDeck/actions/runs/52898892198)。旧快照的“尚未运行”只指当时。 [工作流](../../.github/workflows/p0-checks.yml)调用 [check.ps1](../../src-tauri/check.ps1)，执行格式、Rust 测试、严格 Clippy、绑定一致性、前端依赖安装与构建、Windows Release 构建。Vitest、Playwright 和发行包验证单独执行。[最近一次完整本机复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)记录了这些检查的实际范围。

以下为 P0 工作流建立过程与历史复验。请按[开发指南](p7-developer-guide.md)隔离本地构建，避免在工作树原件直接运行会安装依赖和导出绑定的检查脚本。

维护：Lead（开发 P0-9 原负责，因上游 503 中断由 Lead 补齐）。最后更新：2026-12-19。
适用：design.md §7 末条（GitHub Actions 执行格式、类型、生成契约一致性、Clippy、单元测试及 Windows 构建）、§8.2 P0 行、D42。

## 1. 交付物

| 文件 | 内容 |
|---|---|
| `.github/workflows/p0-checks.yml` | 唯一的 P0 workflow（1 job / 4 steps） |
| `src-tauri/check.ps1` | 检查入口（架构写，CI 直接调用它） |
| `src-tauri/rust-toolchain.toml` | 把 Rust 版本固定进仓库（`channel = "1.100.1"`） |

## 2. workflow 做了什么

触发：`push` 与 `pull_request`。`runs-on: windows-latest`，`shell: pwsh`，`permissions: contents: read`，
并发组 `${{ github.workflow }}-${{ github.ref }}` 且 `cancel-in-progress: true`。

| # | 步骤 | 说明 |
|---|---|---|
| 1 | `actions/checkout@v7.0.1` | 检出 |
| 2 | `working-directory: src-tauri` 下 `rustup toolchain install`（**无参**，读 `src-tauri/rust-toolchain.toml`）→ `rustup show active-toolchain` → 断言 `rustc --version` 匹配 `^rustc 1\.100\.1 ` → `cargo --version` / `cargo fmt --version` / `cargo clippy --version` | **固定 Rust 1.100.1**，且**版本只有一个来源**（`rust-toolchain.toml`）；workflow 里不另抄版本号，避免两处漂移。**不用 `rustup default`**：目录级覆盖由 `rust-toolchain.toml` 生效（复核实测：`it's active because: overridden by '…\src-tauri\rust-toolchain.toml'`） |
| 3 | `actions/setup-node@v7.2.0`（`node-version: 24.22.3`，`cache: npm`，`cache-dependency-path: src/package-lock.json`） | **固定 Node 24.22.3**；`src/` 是独立 npm 工程（有自己的 `package-lock.json`，不在旧 pnpm workspace 里） |
| 4 | `pwsh -NoProfile -File src-tauri/check.ps1` | **与本地完全同一条路径** |

`check.ps1` 的七步（CI 的实际门禁）：

| 顺序 | 命令 | 对应 §7 末条 |
|---|---|---|
| 1 | `cargo fmt --check` | 格式 |
| 2 | `cargo test --locked` | 单元测试 |
| 3 | `cargo clippy --locked --all-targets -- -D warnings` | Clippy |
| 4 | 记录 `src/generated/bindings.ts` 的 SHA256 → `cargo run --locked -- --export` → 比对哈希，不等则 `throw 'Bindings changed...'` | **生成契约一致性** |
| 5 | `npm.cmd --prefix ../src ci` | 前端依赖（`src/package-lock.json`） |
| 6 | `npm.cmd --prefix ../src run build` | 前端类型与构建（`build` = `vue-tsc --noEmit && vite build`，**类型检查真的在里面**） |
| 7 | `cargo build --locked --release --features custom-protocol` | **Windows 构建**（Release；`custom-protocol` 才嵌入 dist） |

## 3. 版本固定策略

- **Rust**：版本**只有一个来源** —— `src-tauri/rust-toolchain.toml`
  （`channel = "1.100.1"`、`profile = "minimal"`、`components = ["rustfmt","clippy"]`、`targets = ["x86_64-pc-windows-msvc"]`）。
  workflow 在 `working-directory: src-tauri` 下跑**无参** `rustup toolchain install`，由 rustup 读该文件安装，
  再用 `rustup show active-toolchain` 与 `rustc --version` 断言版本（`^rustc 1\.100\.1 `）。
  Lead 与复核都已在本机验证：该目录下 active toolchain = `1.100.1-x86_64-pc-windows-msvc`，
  **active because: overridden by …\src-tauri\rust-toolchain.toml**；该工具链下 `cargo test` 5/5、`cargo fmt --check`、`cargo clippy -D warnings` 都过。
- **Node**：固定 24.22.3（与 `src/` 本机验证用的版本一致）。注意仓库根的 `.nvmrc` 是 `24.7.0`，属于**旧 pnpm 工程**，P0 不用它。
- **Actions 版本**：`actions/checkout@v7.0.1`、`actions/setup-node@v7.2.0`（都写版本号，不用 `@main`）。
- **依赖锁定**：`src-tauri/Cargo.lock`、`src/package-lock.json` 都在仓库里，`cargo` 用 `--locked`。

## 4. CI 不需要 toolchain.md 里那套手工环境变量

`docs/refactor/toolchain.md` §6 的 `INCLUDE` / `LIB` / `RUSTFLAGS` / `CC=cl.exe` 是**这台开发机的补丁**：
本机没有安装 Visual Studio，只能从 Microsoft 官方下载域手工装 MSVC 14.44.35207 组件到 `%USERPROFILE%\.msvc-toolchain`。
`windows-latest` runner **自带 Visual Studio 的 MSVC 与 Windows SDK**，`cc-rs` 会自己定位 `cl.exe`，
默认链接器就是 MSVC 的 `link.exe`。所以 workflow **不设置**这些变量，也**不写**任何本机路径
（Lead 全仓 grep 过：`msvc-toolchain` / `RUSTFLAGS` / `agentdeck-toolchain` 只出现在文档里；仓库没有 `.cargo/config.toml`）。

## 5. 本机对等验证（2026-12-19，Lead 亲自执行）

统一 MSVC 环境（`toolchain.md` §6），且 `$env:TMP = "$PWD\target"; $env:TEMP = $env:TMP`（**必须显式设**，否则 `cargo test` 5 个测试全报 `PermissionDenied`）：

| 检查 | 结果 |
|---|---|
| `pwsh -NoProfile -File src-tauri/check.ps1` | **exit 0**（fmt → test → clippy → 生成哈希比对 → `npm ci` → `npm run build` → release 构建，全过；只有 LNK4099 缺 CRT PDB 的警告，不影响退出码） |
| `cargo test --locked` | **5/5 通过**（`storage::tests::migration`、`library::tests::junction_lifecycle`、`library::tests::denied_creation`、`usage::tests::incremental`、`desktop::directory_event`） |
| `desktop::directory_event` 稳定性 | 单独连跑 **15/15 通过**（此前存在间歇性中止，已用 `std::sync::Once` 修好） |
| `cargo fmt --check` / `cargo clippy --locked --all-targets -- -D warnings` | 均 exit 0 |
| **D37 打假实验** | 手工往 `src/generated/bindings.ts` 末尾追加一行注释 → `check.ps1` 在哈希比对该步 **exit 1**，报 `Bindings changed. Review and commit regenerated output.`；`check.ps1` 内的 `--export` 已把文件重生成回原内容（哈希回到 `D9B31844…`，5134 B） |
| 固定工具链（1.100.1）下 | fmt / test / clippy 全过（见 §3） |

⚠️ **关键限制（不得省略）**：**这个 workflow 从未在 GitHub 上真实跑过。**
本会话没有推仓库、也没有触发任何 Actions 运行。所以「CI 门禁」目前的证据是
**本机对等执行 check.ps1 exit 0**，不是一次真实的 CI 运行。**不要把它写成已跑过。**

## 6. 未覆盖项（明确列出，不当作已完成）

| 未覆盖 | 为什么 / 何时补 |
|---|---|
| `src-tauri/measure.ps1`、`src-tauri/verify-ui.ps1` | 需要交互式 Windows 桌面与 WebView2；CI runner 没有可用桌面会话。P0 阶段在本机手跑（见 `acceptance.md`「性能基线」） |
| `release` 打包 / 安装包体积 / 签名 | P7 才有对象（`bundle.active=false`，P0 不打包） |
| `+crt-static` 与 P7 打包形态一致性 | 本机用静态 CRT 是因为自装 MSVC 组件缺 CRT 运行时；CI runner 的 MSVC 自带。**P7 需复测并统一** |
| **真实 GitHub Actions 运行记录** | 需要把仓库推上去并触发；本会话无此授权，也未做 |
| 旧工程测试（`apps/`、`packages/` 的 43 个 vitest + playwright） | §8.2：**不能用旧工程测试替代新工程验证**。旧工程按 D45 待 P7 验收后移除 |
| 真实数据规模下的性能 | P0 为空样本（见 `acceptance.md`「性能基线」） |

## 7. 待办 / 建议

1. **推仓库后跑一次 workflow 并留运行记录**（这是把 CI 从「本机对等」升级为「真实 CI 证据」的唯一方式）。
2. `measure.ps1` / `verify-ui.ps1` 这类桌面实测**不进 CI**，但可以在 P7 的验收文档里作为「手动检查项」列出。
3. 如需更强门禁，可加 `cargo audit` 或依赖新鲜度检查——**P0 未做，也不在当前范围**。

## P7-22 本机复验增量

使用冻结源码快照、匹配锁文件的现成依赖和本机 Windows x64 MSVC 工具链逐项运行。格式、Rust 152/152、生成绑定一致性、前端类型、构建与当前 Release 两种发行形态通过。CI 对应的严格 Clippy 在 `src-tauri/src/agents/mod.rs:36` 报 `clippy::path_ends_with_ext`，退出 101。匹配目标是完整目录段 `.dsh`，诊断中的扩展名建议不等价。保留现有门禁。未联网安装依赖或触发远程工作流。详见 [P7-22 质量复验](p7-release-gap-audit.md#p7-22-质量复验)。

## P7 本机严格门禁补验

该次快照对 `.dsh` 使用完整目录段匹配。隔离 Windows x64 MSVC 上严格 Clippy 退出 0，Rust 152/152、生成绑定一致，锁定依赖离线 `npm ci`、类型、构建和 Windows Release 打包通过。真实 GitHub Actions 未运行。详见 [P7 本机缺项补验](p7-release-gap-audit.md#p7-本机缺项补验)。
