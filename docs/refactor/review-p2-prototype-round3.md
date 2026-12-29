# P2-1 Codex Skills 样板第三轮独立复核

日期：2026-12-19　结论：**退回**

## 结论

P2-1 仍不建议签收，暂不建议解锁 Sol。启动检查和手动增量刷新能发现普通新增、修改、移除；但本轮独立原生复测证明：若 Skill 正文变更、文件身份/长度/最后修改时间均不变，刷新会返回旧解析结果，只有显式“重建索引”才读到新正文。Windows 可保留文件最后修改时间，这个情形不是不成立的假设。§3.1 和 §7 承诺检查后续变化及手动刷新检查变化，没有写明该元数据盲区，也没有查到 D49 对此范围缩减的产品批准。按现有文字，本项记 **P2-R1 失败**；需满足当前契约，或由产品负责人正式明确并批准元数据缓存的盲区，之后再复核。

其余已执行的核心样板链路、Windows 长路径状态、身份/多实例关联、错误契约、SQLite、绑定、Vue 和隔离验证通过。F46 插件归属、三类资源全覆盖及项目范围仍未覆盖；本结论不外推为三客户端或整个 P2 已通过。

## 基线、范围与隔离

- 目标仓库 D:/Code/AgentDeck/.cindy-worktrees/proud-ritchie；分支 cindy/proud-ritchie；HEAD ac7c4e06488a0f30efcd01a88adc2e34f8838e13。审查开始与结束时 git 根、分支、HEAD 一致。开始时 status 为既有 M .gitignore、既有 untracked 文档/证据及 src/、src-tauri/；未见本轮实现改动。本报告是唯一新增仓库文档。
- 独立结果保存在 work/review-p2-prototype-round3-20261219-reviewer-3/。Cargo target、TEMP/TMP、CODEX_HOME、npm cache、Vitest/Vite cache、绑定副本、构建产物、测试脚本、SQLite、合成客户端样本、WebView2 数据目录和日志均在该目录的物理路径内。Rust 首次编译因长目标路径触发 MSVC D8050，后用仅映射至本审查目录的 R: 缩短 Cargo target 路径；最终 Rust 测试的 TEMP/TMP 和所有原生样本使用物理审查目录路径。没有把前轮或 Astra target 作为输出目录。
- 原生测试只使用脚本创建的 Codex 配置及 Skills。应用由 AGENTDECK_TEST_ROOT 指向样本，debug 测试窗口隐藏；使用独立 WebView2 profile 和端口。未访问真实用户 Codex 配置，未操作桌面前台或系统键盘。E2E 使用 Playwright API 直接连隐藏 WebView2，没有运行 Playwright CLI，也没有写默认 test-results/playwright。
- 首轮、二轮报告及 P1/P2 既有证据未改。未改实现、Settings、P1 测试、progress/decisions/acceptance/handoff 或 design；未清理、覆盖、还原、提交、合并或推送。

## 十二项清单判定

### P2-R1 实例发现与扫描边界 — **失败**

- 依据：F1/F15/F16，§3.1、§4、§6、§7，D47、D49。实现：src/app/App.vue:24-34、src/features/resources/Skills.vue:67-96、src-tauri/src/commands/mod.rs:69-109、src-tauri/src/resources/mod.rs:247-359、src-tauri/src/agents/codex/mod.rs:100-210。
- 普通增量路径通过：空库启动发现已有合成 Skills；已有快照先可读后检查变化；应用重启前新增/修改/移除能更新索引；页面手动刷新也能更新新增/修改/移除；资源 ID 和收藏偏好保留；无变化刷新无 SQLite 写入；损坏配置回滚，不覆盖旧快照。空快照/首次启动、v1 快照打开与偏好迁移、应用重开、无周期性扫描均有独立证据。§7 的显式重建路径与增量刷新分离；代码未发现定时全盘扫描。
- **阻断证据：相同元数据的正文改写。** 在隔离原生 E2E 中对已索引的 353 字符路径 Skill 原位改写等长描述，并用 Windows SetLastWriteTimeUtc 恢复原时间；脚本同时断言 dev、ino、长度和 mtimeNs 一致。native-e2e-round3-evidence.log 记录：
  - 改写前后 size=55、mtimeNs=1797688566804411500、dev=2852179880、ino=1407374884365863 完全相同；
  - SHA-256 从 260c1cbc770a49696d5a0c9961b8d5ad04b021e536d81fcc8f1b3b3ffe30efe9 变为 a4abb414b19549d5f306e9ea06a43bd05c0a0663c68eae5a6294932264b4c96f；
  - refreshSkills 后数据库/界面仍为旧描述 changed manually；显式 rebuildSkills 后才变成 changed manuaLly。
- 实现原因是 agents/codex/mod.rs:164-180 只以文件 ID、长度与修改时间复用解析结果。Windows 允许应用/同步工具保留或恢复最后写入时间，导致旧描述和内容摘要在刷新后继续展示。虽然显式重建可恢复，但正式设计没有将“元数据三元组视为变化契约”写明，也没有批准此盲区。故按当前 §3.1/§7 文字退回；需要实现满足变化检查，或由产品负责人按 D49 正式定义/批准此限制并更新验收依据。
- 未单独用全新 DB 从 Skills 路由作为初始路由启动；Skills.vue 的首读调用 listAgents 同一 initialize，之后走 refreshSkills，静态调用路径已核对。手动登记的整个根目录消失时会返回 InvalidRoot 并保留旧快照；该场景未动态运行，设计未规定应自动注销还是保留并报错。

### P2-R2 只读扫描与解析完整性 — **通过（当前样本）**

- 依据：F1/F14，§2/§5.1/§6/§7，D28/D31/D39。agents/codex/mod.rs:53-99,100-210 只读配置和 SKILL.md，不执行内容；错误格式被标为 Invalid，缺失文件为 Missing，配置/读取错误返回错误而不是空成功。
- resources::tests::snapshot_identity_and_preferences 的样本覆盖 BOM、CRLF、多行 YAML、有效/损坏/缺失 front matter、enabled=false 和伪凭据哨兵，并对 Skill、配置文件逐字节断言扫描后未改写；数据库中不包含哨兵。原生 E2E 多个扫描窗口的清单含 SHA256/长度/mtimeNs，扫描前后逐项相等。cargo test 15/15 和 native-e2e-round3-evidence.log exit 0。
- 结论限于合成 Codex Skills 样本，不代表其他客户端格式或实际加载状态。

### P2-R3 三类资源与来源证据 — **未运行 / 未覆盖**

- 依据：F3/F14/F20/F21/F46，§2/§5.1/§5.2/§8.2。当前模型只实现 ResourceKind::Skill 与 Scope::User，来源只见 User/Custom/Builtin。没有插件清单、MCP、缓存或其余资源类型样本；F46 Skills/MCP 回溯插件归属没有样本依据，保持未覆盖。

### P2-R4 资源身份、聚合与共享关联 — **通过（Windows 已测范围）**

- 依据：F17/F18，§5.1/§5.2，D6/D10/D22/D47。agents/codex/mod.rs:133-209,213-270 使用文件入口状态比较和文件句柄身份；resources/tests.rs:132-161,288-320,364-409 有 junction、硬链接、独立副本及长路径断言。
- cargo test --locked 15/15：shared_directory_preserves_both_bindings、hard_links_share_identity_but_copies_do_not、长路径四种配置路径和重扫偏好等用例通过。原生 E2E 实测硬链接共享同一 Resource ID 且两个实例各保留 Binding；独立同名同内容副本拥有不同 ID；详情按具体 ID 返回，偏好重开和重扫保留；junction 与两 Binding 用 Rust 用例验证。长路径文件达到 353 字符；无扩展前缀、带 \\?\ 前缀、大小写变化、斜杠组合均将 enabled=false 保持为 Disabled，Binding 仍存在，源文件与配置字节未变。E2E 手动变化与启动变化均再次断言状态。
- Windows 路径比较在 same_entry 中将斜杠及盘符/UNC 扩展前缀规范化后用 CompareStringOrdinal 忽略大小写比较；比较失败显式返回 OS 错误，没有兜底状态。未动态构造 UNC 共享路径，也未强制触发 CompareStringOrdinal 的零返回错误分支。

### P2-R5 用户范围与项目范围 — **未运行 / 项目范围未覆盖**

- 依据：F19，§5.1/§5.2，D6/D23。当前 Binding 只有用户范围；没有项目实体及两个项目根目录样本。不得把用户范围样板记为项目范围通过。

### P2-R6 SQLite 身份、事务与重读一致性 — **通过（当前 schema/样本）**

- 依据：§4/§5.1/§5.2/§6/§8.2，D26/D39。storage/mod.rs:1-30 开启外键并迁移；Binding 外键指向资源及实例。resources/mod.rs:247-359 的初始化/增量刷新/显式重建用事务；写入使用条件 upsert，扫描失败回滚。
- cargo test --locked 15/15 覆盖空快照标记、v1 快照打开/升级、偏好迁移、未知 schema 拒绝、共享删除/保留关联及失败后旧快照不变。原生 E2E 实际关闭并重开应用后读取 SQLite 结果和偏好。只核实当前样板 schema，没有重验 P0 的全部历史迁移。

### P2-R7 Tauri 命令错误契约与传播 — **通过（有限错误样本）**

- 依据：§4/§5.2/§8.2，D37/D39。Rust Failure { kind, context } 在 resources/mod.rs:8-59；命令在 commands/mod.rs:50-120 增加安全上下文；generated/bindings.ts:101-135 声明错误类型；中英文类别在 app/translations.ts:1-18，App.vue:52 和 Skills.vue:122 显示本地化类别及上下文。
- 隐藏原生 IPC 对损坏配置返回 InvalidConfig 与 Codex #<12位摘要> / config.toml，UI 英文错误可见；伪凭据哨兵及样本绝对根路径均不出现在返回错误。NotFound 返回摘要 ID 上下文。证据：native-e2e-round3-evidence.log、Rust sentinel/错误测试及 cargo-test-physical-temp.log。没有将原始 TOML、解析原文或任意请求 ID 作为上下文。中文错误 UI 有代码映射，但本轮原生 E2E 使用英文 locale。

### P2-R8 Rust 生成绑定 — **通过**

- 依据：§4/§5.2/§7/§8.2，D19/D37/D39。把 src-tauri 和前端源复制到本轮 binding-copy/，用本轮 ui-build/ 满足 Tauri 上下文，运行 cargo run --locked --manifest-path D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-prototype-round3-20261219-reviewer-3\binding-copy\src-tauri\Cargo.toml -- --export，exit 0。复制品生成前、生成后及正式 src/generated/bindings.ts 的 SHA256 均为 CC946D3FD1517FFC9420181AC8C344978C01F7AFEE61F1C83A6C087CF007F8CB。正式生成文件未被命令写入；frontend-build.log 的 vue-tsc --noEmit 通过。

### P2-R9 Vue 列表与详情的真实数据路径 — **通过（Codex Skills 样板）**

- 依据：F3/F18，§3.1/§4/§5.2，D10/D37。Tauri 路由在 router.ts:1-14 选择 Skills.vue；其 listResources、getResource 和收藏操作使用生成绑定及真实 SQLite ID。
- 隐藏 WebView2→Tauri IPC→SQLite E2E 实际打开 Skills 页面、筛选/搜索、详情、共享关联副本切换、收藏重读、缺失 ID 和错误状态。不是 mock invoke 代替集成证据。日志：native-e2e-round3-evidence.log，exit 0。

### P2-R10 演示样本与真实发现数据边界 — **通过（样板范围）**

- 依据：F14/F15，§2/§7/§8.2，D2/D39。router.ts:12 仅浏览器端 Skills 选演示页 Resources.vue，Tauri 端选真实 Skills.vue；详情写明“只读扫描快照/未验证实际加载”。原生 E2E 的显示资源全来自隔离客户端目录、Rust 命令和 SQLite，没有拿 UI mock/演示行冒充扫描结果，也没有声称 Skill 已实际加载。

### P2-R11 测试有效性、样本完整性与隔离 — **通过（执行范围）**

- 依据：§7/§8.2、AGENTS.md、D39/D40/D41 及 P0 隔离约束。Rust 用例断言具体状态、ID、Binding、源字节、偏好和回滚；无变化用 Connection::total_changes() 验证零写入。Vitest 与 vue-tsc 通过。原生脚本对只读扫描前后的目录逐文件比对 hash、大小、mtimeNs；每次测试改动发生在检查窗口外。
- E2E Playwright 是直接 Playwright API 脚本，pageerror handler 仅记录，不会单凭未处理页面异常让脚本失败；关键目标链路仍有明确命令/UI/DB/manifest 断言。此监听器强度不作为独立“无页面异常”证明。
- cargo fmt/test/clippy/build 的 target/TEMP 均在本轮审查目录；测试没有写受版本管理的 fixture、默认 Playwright output 或旧证据。native-e2e-round3-evidence.log 为最终独立运行，exit 0。

### P2-R12 安全与异常状态回归 — **通过（有限样本）**

- 依据：§4/§5.2/§6/§7，D2/D26/D28/D31，AGENTS.md。静态调用链只解析 TOML/YAML/Markdown，不执行 Skill 内容；扫描源只读。伪凭据哨兵未进入 SQLite/IPC 错误；损坏配置返回显式类别并回滚，拒绝权限用例保留 PermissionDenied，数据库未知版本拒绝打开。未增加掩盖错误的 fallback。
- 锁文件已无 serde_yaml 与 unsafe-libyaml package；Cargo.lock 固定 yaml_serde 0.10.7 → libyaml-rs 0.3.0，cargo tree --locked -i yaml_serde 与 -i libyaml-rs 均 exit 0。rusqlite 0.37.0 的 bundled 直接依赖也由 cargo tree、Windows 测试构建及原生 E2E 验证。dunce 已从 Cargo.toml 移出直接依赖，但仍由 Tauri 依赖链带入锁文件。依赖链可用不等于没有 unsafe 代码、解析器漏洞或其他安全风险；本轮未跑 audit/fuzz。

## 本轮独立命令、退出码与证据

所有日志位于 work/review-p2-prototype-round3-20261219-reviewer-3/。表中 Cargo target 使用本审查目录内路径；R: 仅为本审查物理目录的路径映射。

| 独立命令 | 退出码 / 结果 | 证据 |
|---|---:|---|
| cargo fmt --check --manifest-path src-tauri/Cargo.toml | 0 | cargo-fmt.log |
| cargo test --locked --manifest-path src-tauri/Cargo.toml（target R:\cargo-target，TEMP/TMP 为 review 物理路径） | 0；15 passed | cargo-test-physical-temp.log |
| cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings | 0；有 MSVC 静态 CRT 缺 PDB 的 LNK4099 链接提示 | cargo-clippy.log |
| cargo build --locked --manifest-path src-tauri/Cargo.toml | 0 | cargo-build.log |
| 隔离副本 cargo run --locked --manifest-path D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-prototype-round3-20261219-reviewer-3\binding-copy\src-tauri\Cargo.toml -- --export | 0；三份绑定 hash 相同 | binding-export.log |
| cargo tree --locked -i yaml_serde / -i libyaml-rs / -i rusqlite / -i dunce | 各 0 | cargo-tree-yaml-serde.log、cargo-tree-libyaml.log、cargo-tree-rusqlite.log、cargo-tree-dunce.log |
| npm.cmd --prefix src test -- --config D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-prototype-round3-20261219-reviewer-3\vitest.round3.config.ts | 0；27/27 | vitest.log，Vitest cache 位于 vitest-cache/ |
| npm.cmd --prefix src run build -- --outDir D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-prototype-round3-20261219-reviewer-3\ui-build | 0；含 vue-tsc --noEmit | frontend-build.log、产物 ui-build/ |
| node D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie\work\review-p2-prototype-round3-20261219-reviewer-3\codex-native-round3.mjs（直接 Playwright API、隐藏 WebView2） | 0；首启/快照刷新/回滚/身份/UI/metadata 探针通过 | native-e2e-round3-evidence.log；样本、DB、profile 与 manifest 在 cargo-target/native-EbsHZP/ |

为保持可复核性，另保留已修正审查环境/脚本问题的失败日志：第一次 Cargo 编译因绝对 target 路径导致 MSVC D8050（cargo-test.log, exit 101）；把测试 TEMP 也置于映射盘时，temp fixture 用 R: 而 Windows canonicalize 返回物理 D:，路径等价断言失败（cargo-test-shortpath.log, exit 101）。改为仅 Cargo target 使用映射盘、TEMP/TMP 用物理 review 路径后 cargo-test-physical-temp.log 15/15。原生 E2E 的 native-e2e-round3.log 同因 R: 与 canonical D: 入口别名失败；native-e2e-round3-physical.log 已通过该路径断言，之后分别因 PowerShell 脚本执行策略、以及本轮新增 rebuild 探针沿用旧快照基线而中止（native-e2e-round3-metadata.log、native-e2e-round3-final.log）。修正为进程级 -ExecutionPolicy Bypass 且用 rebuild 后基线重验后，native-e2e-round3-final2.log 与最终带元数据值的 native-e2e-round3-evidence.log 均 exit 0。以上失败属于本轮隔离工具/探针初始设置；最终证据来自独立重新运行，不引用 Astra 自测结果替代。

## 未覆盖项及解锁建议

- **必须关闭**：R1 对正文变化但文件身份、长度、mtime 不变的盲区。当前实现与 E2E 已有可重复证据；若产品接受“普通增量刷新以元数据判定未变化、特殊情况下由用户重建”的边界，需要产品负责人按 D49 明确批准，并在正式方案/验收中定义该契约；否则由 Astra 修复后再独立复测。现阶段不建议解锁 Sol。
- 未验证 UNC 共享路径和 CompareStringOrdinal OS 错误分支、手动实例根目录整体消失时的用户预期、非 Windows/非 NTFS、release/性能/audit/fuzz。原生复测使用一个合成 Windows/NTFS 环境。
- F46 插件归属、MCP、其他资源类型/来源、项目范围及 Claude Code/DeepSeek Harness 均未覆盖。没有把 Codex 样板结论外推成全 P2 通过。
- 本轮没有复跑 P1/Settings 测试；既有 P1 语言 radio 独立失败归因维持原报告，本轮不作新的归因结论。
