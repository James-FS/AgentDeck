# Git 文件管理与交付清单

A08 · 对应 OPT-12。检查对象为 `D:\Code\AgentDeck\.cindy-worktrees\proud-ritchie`，分支 `cindy/proud-ritchie`，HEAD `ac7c4e06488a0f30efcd01a88adc2e34f8838e13`，P7-14 第二轮。**下列 126 项当时全部未跟踪。** 清单只记录本次快照和建议，不代表已提交或可发布。

## 交付决策

范围限定在 src、src-tauri 和 .github。前端 56 项、桌面工程 69 项、工作流 1 项。建议保留或核对纳入 122 项，3 项历史材料单独评估，1 项运行输出排除。此处“纳入”指版本管理，安装包有独立的载荷清单。

| 分类 | 数量 | 建议 |
| --- | ---: | --- |
| 前端源码与样式 | 30 | 建议纳入 |
| 生成契约与换行规则 | 2 | 成对纳入 |
| 前端工程入口与配置 | 7 | 建议纳入 |
| Vue 单元测试 | 11 | 保留 |
| 浏览器和原生测试 | 6 | 保留，区分运行条件 |
| Rust 独立测试文件 | 10 | 保留 |
| Rust 模块及 SQL（含内嵌测试） | 44 | 建议纳入 |
| 历史验证材料 | 3 | 单独评估归档 |
| 运行输出 | 1 | 排除提交 |
| Rust 工程、打包和资源 | 11 | 建议纳入 |
| CI 工作流 | 1 | 核对触发条件后纳入 |

## 目录之外的必要核对

- 根 `.gitignore` 在重构树有未提交差异，增加了 `src/test-results/`。迁移后同步更新规则。当前检查已排除 node_modules、dist、work、src/test-results、src-tauri/target 和 src-tauri/gen。注意 `src/generated/` 属于前端契约，要与 `src-tauri/gen/` 区分。
- 重构树跟踪了 AGENTS.md、四个项目技能和 `docs/refactor/design.md`。另有 82 个未跟踪的重构资料文件，单独复核 progress、decisions、acceptance、handoff-current、p7-release-gap-audit、开发指南和历史证据的用途及脱敏情况。不能因代码清单已齐就忽略这些资料。
- `.claude/skills/` 使用本机目录链接，核对目标后避免重复提交链接目标内容。主目录的[项目技能](../Skills使用说明.md)包含按需启用的多 Agent 协作技能，合并时保留两边有效规则，不直接覆盖。主目录原有设计类 Skills 的删除状态另行确认。
- 根 fixtures、README、启动脚本和开发工具链按真实引用检查。不要纳入真实客户端配置、凭据、用户数据库、原始对话、机器 ACL 记录、构建缓存或本地绝对路径依赖。

## 重点文件

- `src/generated/bindings.ts` 必须与 Rust 注册和 `.gitattributes` 的 LF 规则一致。Cargo.lock、package-lock.json、图标、安装器 setup.cpp、usage/schema.sql 都是可复原工程的输入。
- `p4-native.mjs`、`p5-native.mjs` 校验特定阶段的可执行文件摘要。保留测试与前提，不能跳过校验或把旧程序结果当成新候选验证。其他原生脚本也要核对各自 CARGO_TARGET_DIR 和证据目录。
- P0.md、measure.ps1、verify-ui.ps1 作为历史材料评估，不在当前用户账户运行旧脚本。verify-ui.stdout.txt 为运行输出，建议排除提交。排除不等于删除。
- 发行候选另查 `src-tauri/packaging.ps1` 的 frontendInputs、backendInputs 和 packagingInputs。对照实际输出 AgentDeck.exe、AgentDeck-Setup.exe、AgentDeck-Portable.zip。此处没有验证二进制、安装或签名。

## 交接前复核

在目标工作树根目录按需使用下面的只读命令。第一条显示分支及变更，第二条合并已跟踪和未忽略的新文件，第三条用于解释某个路径为什么被忽略。

```powershell
git --no-optional-locks status -sb -uall -- src src-tauri .github .gitignore docs/refactor
git ls-files -co --exclude-standard -- src src-tauri .github
git check-ignore -v -- src-tauri/target/debug/example.exe src-tauri/gen/example.json src/test-results/example.txt
```

1. 对比路径增删及下列指纹。可用 `Get-FileHash -Algorithm SHA256 -LiteralPath 'src/package.json'` 读取完整摘要。表中仅显示工作区字节摘要的前 12 位供定位，换行变化也会改变摘要。正式放行使用完整摘要和文件差异。
2. 确认每项变更归属，查看已跟踪差异和未跟踪内容。若现场继续变化，重新核对受影响项。不要将整个工作树批量暂存。
3. 由负责人在授权后按功能分批集成，复核暂存范围并在干净检出验证。仅凭当前分支名或提交号无法恢复这 126 项。目录切换顺序见[迁移清单](最终项目目录迁移清单.md)。

## 文件明细

### 前端源码与样式（30）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src/app/App.vue` | `9663D2CD02D3` |
| `src/app/GlobalSearch.vue` | `BFB1979558CF` |
| `src/app/desktop.ts` | `3495F54C15A9` |
| `src/app/main.ts` | `82ACA5A29E00` |
| `src/app/preferences.ts` | `E2CF617B6537` |
| `src/app/router.ts` | `3F3F575DCFE0` |
| `src/app/targets.ts` | `16FDD43BD14F` |
| `src/app/translations.ts` | `436776542CD7` |
| `src/features/agents/Agents.vue` | `FE4B53E9D7DE` |
| `src/features/history/History.vue` | `E632B069C323` |
| `src/features/overview/Overview.vue` | `89B890776F06` |
| `src/features/overview/Popover.vue` | `9229484C7934` |
| `src/features/overview/QuotaSummary.vue` | `45C288956502` |
| `src/features/overview/useSummary.ts` | `A0A68884B390` |
| `src/features/resources/BrowserSkills.vue` | `9F989DA489E2` |
| `src/features/resources/Inventory.vue` | `9886CA5B889C` |
| `src/features/resources/Library.vue` | `7420A8F78DDA` |
| `src/features/resources/McpEditor.vue` | `B6DB89A6D955` |
| `src/features/resources/Resources.vue` | `7A073CC0FC53` |
| `src/features/resources/SkillComparison.vue` | `32CCA48A8120` |
| `src/features/resources/Skills.vue` | `405176B148A3` |
| `src/features/resources/demo.ts` | `0AF1919C18B8` |
| `src/features/settings/AppUpdate.vue` | `9D7EED693EA5` |
| `src/features/settings/DataPackages.vue` | `0AEED35FD168` |
| `src/features/settings/PackageContents.vue` | `59B1F693B641` |
| `src/features/settings/Settings.vue` | `8B44724C7325` |
| `src/features/usage/QuotaControls.vue` | `FE9DF7DF24F1` |
| `src/features/usage/Usage.vue` | `B49A9AB374AE` |
| `src/shared/SplitView.vue` | `3E0A1F3CDB7D` |
| `src/shared/style.css` | `74C709E94F2F` |

### 生成契约与换行规则（2）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src/generated/.gitattributes` | `433633B1150E` |
| `src/generated/bindings.ts` | `8CC474ED59D8` |

### 前端工程入口与配置（7）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src/index.html` | `50590B9DEF5C` |
| `src/package-lock.json` | `E339D0A9870C` |
| `src/package.json` | `843E8BB0C19F` |
| `src/playwright.config.ts` | `3687118D39FA` |
| `src/tsconfig.json` | `A17E42560E7D` |
| `src/vite.config.ts` | `735F7031CAA0` |
| `src/vitest.config.ts` | `460506372DBF` |

### Vue 单元测试（11）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src/tests/unit/desktop.spec.ts` | `6E9CE9F42B6C` |
| `src/tests/unit/history.spec.ts` | `37164ED528FF` |
| `src/tests/unit/inventory.spec.ts` | `4520A9A5E67F` |
| `src/tests/unit/library.spec.ts` | `5CE8D1F3CDF0` |
| `src/tests/unit/mcp-editor.spec.ts` | `071BD9D9F2C7` |
| `src/tests/unit/preferences.spec.ts` | `E51878D4D18D` |
| `src/tests/unit/router.spec.ts` | `E8B132E7E354` |
| `src/tests/unit/skills.spec.ts` | `E350562E2D41` |
| `src/tests/unit/split-view.spec.ts` | `E0B1F469D444` |
| `src/tests/unit/translations.spec.ts` | `DE57B846348D` |
| `src/tests/unit/usage.spec.ts` | `98954B0A3009` |

### 浏览器和原生测试（6）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src/tests/e2e/codex-native.mjs` | `26F795ED2541` |
| `src/tests/e2e/inventory-native.mjs` | `E781E6D7B98A` |
| `src/tests/e2e/p1.spec.ts` | `1DD1CAC4AD31` |
| `src/tests/e2e/p3-native.mjs` | `933C62DBA024` |
| `src/tests/e2e/p4-native.mjs` | `F3B2595BF72F` |
| `src/tests/e2e/p5-native.mjs` | `D55D8D0AE9A2` |

### Rust 独立测试文件（10）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src-tauri/src/agents/claude/tests.rs` | `2733ED12EC1B` |
| `src-tauri/src/agents/harness/tests.rs` | `57366C016391` |
| `src-tauri/src/library/managed_tests.rs` | `42B0FE62DF8C` |
| `src-tauri/src/library/p42_tests.rs` | `490BDCAC7FF7` |
| `src-tauri/src/resources/inventory/tests.rs` | `A37D6A16D650` |
| `src-tauri/src/resources/mcp_write/tests.rs` | `C269EE00C209` |
| `src-tauri/src/resources/tests.rs` | `AA3F89B956BE` |
| `src-tauri/src/resources/write/tests.rs` | `A8C41264A707` |
| `src-tauri/src/usage/collect/tests.rs` | `3FEFE6CED087` |
| `src-tauri/src/usage/tests.rs` | `76B03800A4EA` |

### Rust 模块及 SQL（含内嵌测试）（44）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src-tauri/src/agents/claude/mcp.rs` | `947B59EA9F2B` |
| `src-tauri/src/agents/claude/mod.rs` | `F34C7FAF4B52` |
| `src-tauri/src/agents/claude/plugins.rs` | `E03C43D7F40C` |
| `src-tauri/src/agents/claude/usage.rs` | `FA2D356546EB` |
| `src-tauri/src/agents/codex/mcp.rs` | `420F17B671F6` |
| `src-tauri/src/agents/codex/mod.rs` | `F03AB65EDAFE` |
| `src-tauri/src/agents/codex/plugins.rs` | `DEB337F37ED5` |
| `src-tauri/src/agents/codex/usage.rs` | `136AE965ED6C` |
| `src-tauri/src/agents/components.rs` | `68C051EB5652` |
| `src-tauri/src/agents/harness/mcp.rs` | `F13E9B410FAA` |
| `src-tauri/src/agents/harness/mod.rs` | `26273238C569` |
| `src-tauri/src/agents/harness/plugins.rs` | `85EE08ACE651` |
| `src-tauri/src/agents/harness/usage.rs` | `3EF75959A16B` |
| `src-tauri/src/agents/mod.rs` | `EE054712E71B` |
| `src-tauri/src/backup/mod.rs` | `4A3BE210C3CF` |
| `src-tauri/src/commands/mod.rs` | `2FC315429F6A` |
| `src-tauri/src/datapackage.rs` | `B66D179DC75C` |
| `src-tauri/src/desktop/mod.rs` | `89D67AF57FF0` |
| `src-tauri/src/desktop/startup.rs` | `C09755E97B18` |
| `src-tauri/src/desktop/summary.rs` | `AEEB57274575` |
| `src-tauri/src/desktop/tray.rs` | `BF1F16CB20A2` |
| `src-tauri/src/desktop/watch.rs` | `A0AAB05F2130` |
| `src-tauri/src/library/batch.rs` | `46BA260E4E30` |
| `src-tauri/src/library/github.rs` | `6F48B3725150` |
| `src-tauri/src/library/mcp_template.rs` | `3549EBC49F53` |
| `src-tauri/src/library/mod.rs` | `05CB65E3462D` |
| `src-tauri/src/library/plugins_native.rs` | `FD48D2249933` |
| `src-tauri/src/library/portable.rs` | `2EE6E9696796` |
| `src-tauri/src/library/recycle.rs` | `C05A7AF7AC95` |
| `src-tauri/src/main.rs` | `E7D776D0DDA3` |
| `src-tauri/src/quota/mod.rs` | `6660AFBFA4F2` |
| `src-tauri/src/resources/compare.rs` | `BA7C42FB60D5` |
| `src-tauri/src/resources/inventory.rs` | `DAD1EEAB7FC2` |
| `src-tauri/src/resources/inventory/comparison.rs` | `BB55421AED27` |
| `src-tauri/src/resources/inventory/comparison/private.rs` | `1864E58E51B8` |
| `src-tauri/src/resources/mcp_write.rs` | `24BEB2B05392` |
| `src-tauri/src/resources/mod.rs` | `833E8698E1FE` |
| `src-tauri/src/resources/write.rs` | `70794A9B4CCC` |
| `src-tauri/src/storage/mod.rs` | `35748C537C73` |
| `src-tauri/src/update.rs` | `DFF265FC22F9` |
| `src-tauri/src/usage/collect.rs` | `1EA309B06616` |
| `src-tauri/src/usage/mod.rs` | `D8743788D0B5` |
| `src-tauri/src/usage/query.rs` | `A1CAE048DFE5` |
| `src-tauri/src/usage/schema.sql` | `8166E9E037D6` |

### 历史验证材料（3）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src-tauri/P0.md` | `5D3B33B87F9B` |
| `src-tauri/measure.ps1` | `5FC2B3A66284` |
| `src-tauri/verify-ui.ps1` | `7DECC510BE3E` |

### 运行输出（1）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src-tauri/verify-ui.stdout.txt` | `515E48580F4E` |

### Rust 工程、打包和资源（11）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `src-tauri/.gitignore` | `795484301E3E` |
| `src-tauri/Cargo.lock` | `7C86B381D4AF` |
| `src-tauri/Cargo.toml` | `A1308E9E3901` |
| `src-tauri/build.rs` | `487059EAF8A9` |
| `src-tauri/check.ps1` | `301C62481A02` |
| `src-tauri/icons/icon.ico` | `BD390536E9E7` |
| `src-tauri/packaging.ps1` | `3A2E21F573C2` |
| `src-tauri/packaging/README.md` | `367DD20F1127` |
| `src-tauri/packaging/setup.cpp` | `C477E362ACCB` |
| `src-tauri/rust-toolchain.toml` | `B05AA20C94AC` |
| `src-tauri/tauri.conf.json` | `9F85AE0E72CD` |

### CI 工作流（1）

| 相对路径 | SHA-256 前 12 位 |
| --- | --- |
| `.github/workflows/p0-checks.yml` | `59038E0D7072` |
