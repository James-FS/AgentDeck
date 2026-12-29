# P2-6 R19 Plugin/MCP 比较核心独立复核

## 结论

**退回。** 资源身份、真实安装记录复核、Catalog 拒绝、Skills 原路径及 MCP 敏感值隔离基础通过；但当前 R19 核心不足以证明“已安装 Plugin”差异，也没有产生有用的 MCP 脱敏差异。`Comparison` 只返回通用版本和行变更，没有声明这是局部投影。用户把空差异解释为两份已安装 Plugin/MCP 相同是合理的，当前实现却可能在内容不同的情况下返回空差异。

本结论限 R19 F18 compare 核心，不评价后续 UI/E2E 或整个 P2。

## 基线与冻结状态

- 工作树：`D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie`
- 分支：`cindy/proud-ritchie`
- HEAD：`ac7c4e06488a0f30efcd01a88adc2e34f8838e13`
- 开始状态含已有 `.gitignore` 修改和既存未跟踪成果；全部保留。
- Astra `work/p2-6-f18-native-astra-1/frozen.csv` 的五项哈希与当前文件匹配，独立验证结束后再次匹配。详见 `work/review-p2-6-f18-plugin-mcp-luna-20261222-1/frozen-hash-check.json`。
- `src-tauri/target` 开始和结束均不存在；本轮 Cargo target、TEMP/TMP、日志都在 `work/review-p2-6-f18-plugin-mcp-luna-20261222-1/`。

## 依据与发现

R19 批准的范围是本地静态 Skills 和已安装 Plugin；MCP 要提供脱敏差异，同时禁止原始凭据进入 IPC、展示、日志或持久化；未安装 Catalog 排除。正式 F18 要比较不同内容并定位真实副本。R19 没有把已安装 Plugin 缩小为 manifest 与两种 component 投影，也没有把 MCP 比较缩小为只看 transport。

### 阻断 1：已安装 Plugin 投影不覆盖安装内容，空差异会被误读

`src-tauri/src/resources/inventory/comparison.rs:43-66` 对 Plugin 只投影 manifest 相对路径和摘要，以及 owner 关系下声明的 Skill 摘要、声明 MCP 的路径和 transport。它不覆盖安装副本中未声明的文件，也不包含组件声明本身以外的 package 文件内容；`StaticPart::Mcp` 又只保留 transport 和固定掩码。

因此仅改动同一安装根内未声明文件（例如插件脚本或 hook 文件），Plugin 的 indexed/current 投影不变，和另一份投影比较会得到空 `changes` 及相同投影版本。`Comparison` 在 `compare.rs:29-50` 没有 coverage/projection 标记，不能告诉调用者“只是声明 Skill/MCP 子集相同”。这不足以支持 R19 中“已安装 Plugin”的差异结论。

**最小修复与复验：** 对经安装记录验证的真实 package root 建立确定的只读安装内容投影，至少覆盖根内文件相对路径、增删和文件内容变化；静态读取，不执行内容，不允许越出安装根。新增仅改未声明文件的正反例，比较必须显示该变化，且两份完整安装内容相同才可返回空差异。若存在明确无法安全比较的文件类型，应返回明示的不支持/不完整结果，不能静默返回相等。仅给 manifest/声明 component 投影另贴“有限范围”标签不能自行缩小已批准 R19；若要这样缩小范围须由产品负责人另行批准。

### 阻断 2：MCP 投影安全但无法提供脱敏差异

`inventory/comparison.rs:15-19,27-32,56-60` 的 MCP 投影只有 `path`（独立 MCP 时为 `None`）、transport 和常量 `[REDACTED]`。command、args、URL、工作目录、env/header 的字段结构和值都丢弃。对于同 transport、但配置不同的 MCP，投影完全相同，`compare.rs:128-153` 返回相同版本和空 `changes`。transport 不同虽能被识别为投影变化，但它不是对其余 MCP 设置的脱敏差异。

独立复跑的 `native_compare_mcp_redacts_toml_json_yaml_values_and_errors` 明确将 TOML 中凭据哨兵换成另一个值，然后断言序列化比较结果逐字节相同（`inventory/comparison.rs:272-273`）。这证明安全值改动被无差别吞掉，而非返回可供用户理解的脱敏变化。

**最小修复与复验：** 对两条已证明身份的 MCP 配置做仅内存的 typed/redacted compare projection：能说明哪些安全结构或设置有变化，输出只包含安全字段定位/固定脱敏变化标记，不包含原值或原值摘要，不写入 SQLite，不执行/展开配置。新增相同配置为空差异、同 transport 下只改 command/URL/env/header/token 等哨兵值产生非空脱敏差异的用例；逐项断言 sentinel 不进入成功/错误序列化、SQLite 字节和日志，且比较不增加数据库写入。当前返回结果不满足 R19，必须退回。

## 已通过的核心边界

- 比较入口仍接收真实 Resource ID；`compare.rs:103-120` 对同 ID、缺失 ID、类型不同和 Catalog 做拒绝。Catalog 的 native compare 用例验证未安装 catalog row 不能作为 Plugin 副本。
- Plugin 本身仍以物理 manifest Resource ID 表示，比较时通过已登记 agent、安装记录/manifest、owner 及 adapter 重新验证当前来源；`inventory/comparison.rs:69-135`、`agents/mod.rs:236-276`。撤销安装或 Harness profile bundle 后测试得到 NotFound，而不是伪装成功。
- compare 只读；定向测试在调用前后核对 `db.total_changes()`。Skills 仍走 `read_skill` 的资源 ID、物理文件身份、版本和行差异路径，旧分支未被替换。**本轮没有运行旧 Skills compare 测试**，按增量范围仅静态核对。
- MCP parser/投影不回传 raw key/value/command/URL/args/env/header/token。独立 Rust 用例在成功/解析错误序列化和 SQLite 字节中查哨兵。reviewer 自身 `*.log` 的四类哨兵搜索结果为 0；这不替代未来 IPC/UI 集成验证。

## 独立增量验证

环境为 Windows；MSVC 用户工具链来自 `docs/refactor/toolchain.md §6`。`CARGO_TARGET_DIR=work/review-p2-6-f18-plugin-mcp-luna-20261222-1/cargo-target`，`TEMP/TMP` 指向同目录 `temp/`。未单独运行 build，定向 `cargo test` 本身完成了隔离编译和链接。

| 命令 | 结果 | 证据 |
| --- | --- | --- |
| `rustfmt --edition 2024 --config skip_children=true --check src/resources/compare.rs src/resources/inventory.rs src/resources/inventory/comparison.rs src/agents/mod.rs src/agents/components.rs`（`src-tauri`） | exit 0 | `work/review-p2-6-f18-plugin-mcp-luna-20261222-1/rustfmt.log` |
| `cargo test --offline --locked native_compare_ -- --nocapture`（`src-tauri`） | exit 0，3 passed、50 filtered | `work/review-p2-6-f18-plugin-mcp-luna-20261222-1/native-compare-tests.log` |

命令/退出码、环境和哈希检查见 `work/review-p2-6-f18-plugin-mcp-luna-20261222-1/{commands.txt,results.json,environment.txt,frozen-hash-check.json}`。测试输出含 MSVC 静态库 PDB 缺失的 LNK4099 警告，最终退出码为 0。

## 其他范围说明

当前能力矩阵 F18 段仍把 Plugin/MCP compare 写成“未接入”，本轮已经增加后端 compare core，但尚无 UI；后续矩阵应区分核心 API 与 UI 接线状态。本轮没有改矩阵、绑定或 UI。

未运行全量 Rust suite、Clippy、前端、原生 IPC、Plugin/MCP UI 或视觉矩阵；未访问真实配置、启动客户端、插件或 MCP server。以上未覆盖项不改变两项核心阻断。
