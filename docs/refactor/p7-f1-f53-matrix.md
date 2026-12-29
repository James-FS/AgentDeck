# P7 · F1–F53 功能核验矩阵

2026-12-27 · P7-23 · cindy/proud-ritchie · 基准 ac7c4e0，含工作树现有本地实现。按 [设计 §2](design.md) 核对 F1–F53，已纳入 P7-23 后的[本机复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)。通过 10，通过（附限制）33，部分 9，受阻 1。此处记录技术证据，产品签收见 [P7-23 产品签收材料](acceptance.md#p7-23-产品签收材料)。

## 读表方法

“通过”表示已有对应行为证据。“通过（附限制）”表示已覆盖主流程，样本、平台或能力受限。“部分”表示仍缺关键能力或端到端证据。“受阻”表示尝试验证时遇到明确阻碍。“未运行”适用于没有执行证据的检查。P2–P6 动态证据主要采用 Windows MSVC debug、合成样本和隔离 WebView2。真实客户端加载、生产网络和用户环境均不在结论内。

Rust 路径从 `src-tauri/src/` 起算，命令入口见 `commands/mod.rs`，打包文件从 `src-tauri/` 起算。Vue 路径从 `src/features/` 起算，app 和 shared 从 `src/` 起算。spec.ts 位于 `src/tests/unit/`，p1.spec.ts 和 mjs 位于 `src/tests/e2e/`。报告位于本目录。证据缩写对应 [验收记录](acceptance.md) 同名阶段及下列审查。

- P1：[视觉和框架](review-p1.md)。P2：[客户端能力矩阵](p2-client-capability-matrix.md)、[库存原生验证](review-p2-4b-inventory-native.md)、[后端接线](review-p2-4b-backend-wiring.md)。
- P3：[写入及恢复](review-p3-1-core-r2.md)、[MCP](review-p3-2-mcp.md)、[最终界面](review-p3-3b-final.md)。
- P4：[托管库](review-p4-1-library-recheck.md)、[扩展操作](review-p4-2-core.md)、[界面](review-p4-3b-ui.md)。
- P5：[采集](review-p5-1-usage.md)、[解析](review-p5-2-parsers.md)、[分析界面](review-p5-3-ui.md)。
- P6：[桌面核心](review-p6-2c-recheck.md)、[界面](review-p6-3-ui.md)、验收记录 P6-4B。
- U：[更新与数据包](review-p7-1-core.md) 的 P7-1b 增量章节、[设置页](review-p7-3-ui.md)、`work/p7-1b-arch-20261226/results.txt`、`work/p7-6-review-20261226/`。
- W：[打包审查](review-p7-2-packaging.md)、`work/p7-4-review-20261226/artifact-check.txt`、`work/p7-6-review-20261226/recheck-release.log`。

## 逐项结论

| 编号 | 需求摘要 | 主要实现与入口 | 证据 | 状态 | 说明 |
|---|---|---|---|---|---|
| F1 | 发现 Skill 和插件目录，原地登记后文件位置与内容不变 | agents/、resources/mod.rs · register_agent | P2、codex-native.mjs、[P7-15](p7-release-gap-audit.md#p7-15-专项复测) | 通过（附限制） | 隔离验证独立 Skill、插件原地登记和取消，原文件保留。真实系统拖放和客户端加载未验证。 |
| F2 | 托管 Skills、Plugins，能区分托管源与原生目录 | library/mod.rs · list_library，resources/Library.vue | P4、library.spec.ts | 通过（附限制） | Skill 与 Plugin 可复制入库，Plugin 未开放分发。 |
| F3 | 统一浏览 Skills、Plugins、MCP，三类均可搜索和查看详情 | resources/inventory.rs，resources/Inventory.vue、Skills.vue | P2、inventory-native.mjs | 通过 | 本地库存与详情，远程目录不在此范围。 |
| F4 | 按具体关联启用、停用或修改，重新读取后状态与实际配置相符 | resources/write.rs · set_binding_enabled、save_resource | P3、p3-native.mjs | 通过（附限制） | 以真实关联为目标，Codex Skill 可启停；Claude 和 Harness 缺权威开关时拒绝。 |
| F5 | 监控只读，不修改 Agent 日志、配置或请求路径 | usage/collect.rs、usage/collect/ | P5、p5-native.mjs | 通过（附限制） | 合成日志只读，索引写入应用库，未接入真实请求链路。 |
| F6 | 从本地目录、GitHub、已发现资源导入，支持直接新建 | library/mod.rs、library/github.rs · import_resource、create_library_skill | P4、p4-native.mjs、[P7-17](p7-release-gap-audit.md#p7-17-专项复测) | 部分 | 本地和已发现资源可复制，可新建 Skill。公开 GitHub HTTPS 导入和提交固定已实现，已测模拟响应与隔离快照。实网未验证。 |
| F7 | 同一托管资源分发给多个兼容 Agent，可独立控制各关联 | library/mod.rs · distribute_resource、remove_distribution | P4、library/managed_tests.rs、[P7-15](p7-release-gap-audit.md#p7-15-专项复测) | 通过（附限制） | 隔离验证 Windows NTFS 用户范围及已登记项目的目录 Skill 分发和独立解除。共享路径中的真实客户端加载未验证。 |
| F8 | 编辑并保存 Markdown、JSON、YAML、TOML 文本 | resources/write.rs、resources/mcp_write.rs，resources/McpEditor.vue | P3、mcp-editor.spec.ts | 通过（附限制） | 格式保留在样本中验证；敏感配置不自动回填全文。 |
| F9 | 中性低饱和界面，通过第 3 节视觉验收 | shared/style.css、app/App.vue | P1、p1.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 通过（附限制） | 新版 P1 视觉矩阵和十个原生页面导航已复验。十页与所有主题和尺寸的组合未逐一验证。 |
| F10 | 资源页常驻导航、列表、详情三栏，切换资源不跳页 | resources/Resources.vue、shared/SplitView.vue | P1、p1.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 通过 | 切换条目保持当前资源页，P1 回归通过。 |
| F11 | 拖动调整列表与详情宽度，窗口缩放后仍可操作 | shared/SplitView.vue | P1、split-view.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 通过 | 回归覆盖拖动、宽度边界、缩放和恢复。 |
| F12 | 首次进入总览，再次打开恢复上次页面 | app/router.ts、app/preferences.ts | P1、router.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 通过 | 首次总览及页面恢复有 P1 证据，当前隔离原生主窗关闭重建后恢复设置页。 |
| F13 | 浅色、深色及跟随系统均可切换 | app/preferences.ts、settings/Settings.vue | P1、preferences.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 通过（附限制） | 浏览器明暗及跟随系统回归通过；未单测原生跨进程暗色恢复。 |
| F14 | Codex、Claude Code、DeepSeek Harness 分别提供真实格式样本与能力矩阵 | agents/、p2-client-capability-matrix.md | P2、review-p2-client-adapters-recheck.md、[P7-14](p7-release-gap-audit.md#p7-14-第二轮资源发现共享-skill-和项目归属2026-12-27) | 通过（附限制） | 已对照三端脱敏格式及合成样本。目标发行版本、真实加载和运行行为未验证。 |
| F15 | 自动发现客户端，允许手动登记自定义目录 | resources/mod.rs · discover、register_agent，agents/Agents.vue | P2、review-p2-client-registration-ui.md | 通过（附限制） | 默认路径、环境变量和手工根，隔离测试不继承真实根。 |
| F16 | 同类客户端多个实例可独立查看和选择 | resources/mod.rs · instance_id，agents/Agents.vue | P2、resources/tests.rs | 通过 | 按客户端和物理根辨认实例。 |
| F17 | 共享目录保留各实例关联，物理资源和同源用量不重复计数，资源部分在 P2 验收 | resources/mod.rs、usage/collect.rs | P2、P5、usage/collect/tests.rs、[P7-19](p7-release-gap-audit.md#p7-19-专项复测) | 通过（附限制） | 合成样本按物理来源去重。同客户端别名沿用既有归属，跨客户端共用冲突会跳过。无稳定请求 ID 时仍存在计数口径限制。 |
| F18 | 同名同内容独立副本聚合，内容不同可展开对比并定位真实副本 | resources/compare.rs、resources/inventory/comparison/，resources/SkillComparison.vue | P2、review-p2-6-f18-plugin-skills-ui.md | 通过（附限制） | 按 R19 覆盖用户、项目、插件 Skill、已装 Plugin 和脱敏 MCP，不比较 Catalog。 |
| F19 | P2 支持按项目筛资源，P5 按可靠的项目归属筛用量 | register_project、resources/inventory.rs、usage/query.rs | P2、P5、review-p2-5-claude-harness.md | 通过（附限制） | 三端已登记项目 Skill，项目 MCP 限 Codex/Claude；未知用量单列。 |
| F20 | 可辨认托管、用户安装、自定义目录、项目、插件提供、内置和缓存来源 | resources/inventory.rs、library/mod.rs，resources/Inventory.vue | P2、P4、review-p2-f20-f21-f22.md | 通过（附限制） | 本地来源和托管库分开核对，远程同步与运行时来源未覆盖。 |
| F21 | 默认隐藏内置及仅缓存资源，可筛选查看，已停用配置仍可见 | resources/inventory.rs，resources/Inventory.vue | review-p2-f20-f21-f22.md、inventory.spec.ts | 通过（附限制） | 可筛选，CacheOnly 生产定位器未验证。 |
| F22 | 自制标记独立于来源，刷新及重启后保留 | resources/mod.rs · preference，resources/Skills.vue | review-p2-f20-f21-f22.md、resources/tests.rs | 通过 | 自制、收藏和来源分别存储或派生。 |
| F23 | 按操作风险确认，覆盖、删除及批量配置变更前展示影响 | resources/write.rs、library/batch.rs，history/History.vue | P3、P4、history.spec.ts、[P7-15](p7-release-gap-audit.md#p7-15-专项复测) | 通过（附限制） | 涉及覆盖与批量变更的确认包含并发版本复核。按项执行和报告，批次内失败可能与成功并存。 |
| F24 | 修改前备份受影响文件，备份失败不得继续覆盖 | backup/mod.rs、resources/write.rs | P3、resources/write/tests.rs | 通过 | ACL、写前备份和备份失败中止均有测试。 |
| F25 | 从历史查看差异并恢复，外部变更会阻止直接覆盖 | preview_restore、restore_backup，history/History.vue | P3、history.spec.ts、p3-native.mjs | 通过（附限制） | 外部变化阻断直接覆盖，敏感差异不展示原文。 |
| F26 | 每个资源默认保留最近 10 次修改对应的备份，历史可辨认备份是否可用 | resources/write.rs · list_operations，history/History.vue | P3、review-p3-1-core-r2.md | 通过 | 最近 10 份适用于资源修改历史，另有缺失、损坏和过期状态。 |
| F27 | 批量启停、标记自制、导入托管库和分发，逐项报告结果 | library/batch.rs，resources/Library.vue | P4、review-p4-2-core.md、library.spec.ts、[P7-15](p7-release-gap-audit.md#p7-15-专项复测) | 通过（附限制） | 逐项预览、报告与撤销已测。同配置按逆序恢复，外部改写阻止覆盖。真实回收站未验。 |
| F28 | 按时间、Agent、模型、项目筛选 Token，展示输入、输出及可用的缓存和推理分类 | usage/query.rs，usage/Usage.vue | P5、usage.spec.ts、[P7-19](p7-release-gap-audit.md#p7-19-专项复测)、[统计与界面复验](p7-token-ui-implementation.md) | 通过（附限制） | 三端登记实例与三种手动来源使用合成样本，缺失不当作零。实际版本待验。 |
| F29 | 展示可靠的订阅额度、周期、使用比例、重置时间及数据更新时间 | quota/mod.rs，usage/QuotaControls.vue、overview/QuotaSummary.vue | P5、review-p5-1-usage.md、[P7-19](p7-release-gap-audit.md#p7-19-专项复测)、[本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件) | 部分 | Codex 本地及授权 App Server 请求、Claude 可选状态栏快照均有隔离证据。真实订阅、目标版本与 Harness 可靠窗口待验证。 |
| F30 | 区分输出速率、首 Token 延迟和请求耗时，标记数据质量 | usage/collect/、usage/query.rs，usage/Usage.vue | P5、usage/tests.rs、[统计与界面复验](p7-token-ui-implementation.md) | 通过（附限制） | 分别计算实测、估算速度，首 Token 延迟与请求用时各报样本数。历史记录不足不测速。 |
| F31 | 后台增量采集，手动刷新后与同范围完整索引一致 | usage/collect.rs、desktop/watch.rs | P5、usage/collect/tests.rs、[P7-19](p7-release-gap-audit.md#p7-19-专项复测)、[统计与界面复验](p7-token-ui-implementation.md) | 通过（附限制） | 已测增量、重放、重建、模型切换及 Harness 多帧 Zstandard。手动来源不监视。真实日志及 Harness SQLite 未验。 |
| F32 | 托盘用量与额度摘要与主窗口同源同口径 | desktop/summary.rs，overview/useSummary.ts、Popover.vue | P6、search_and_shared_summary、[P7-19](p7-release-gap-audit.md#p7-19-专项复测)、[统计与界面复验](p7-token-ui-implementation.md) | 通过（附限制） | 主窗与托盘共用本地日汇总。实际托盘浮窗与真实额度限制同前。 |
| F33 | 提供趋势、模型、Agent、项目分析及活跃度热力图 | usage/query.rs，usage/Usage.vue | P5、usage.spec.ts、[统计与界面复验](p7-token-ui-implementation.md) | 通过 | 含按时、日、月的趋势，按模型堆叠、命中率、模型和客户端占比、7×24 热力图与会话跳转。 |
| F34 | 从汇总进入会话，查看起止、归属、模型、Token 构成和可用性能指标 | list_sessions、get_session，usage/Usage.vue | P5、p5-native.mjs、[统计与界面复验](p7-token-ui-implementation.md) | 通过（附限制） | 会话按来源和标识定位，展示范围内及整场差异。仅保留元数据，模型或性能可缺失。 |
| F35 | 首次后台索引已有记录，后续从已提交进度继续 | usage/collect.rs、usage/schema.sql、desktop/mod.rs | P5、usage/collect/tests.rs、[P7-19](p7-release-gap-audit.md#p7-19-专项复测)、[统计与界面复验](p7-token-ui-implementation.md) | 通过（附限制） | 已测物理游标、重启续扫及历史快照。Harness 变化后按文件有界重读，手动导入只在用户选择时运行。 |
| F36 | 长期保留统计，主动清理后旧记录不被自动重导 | usage/query.rs · clear，usage/schema.sql | P5、p5-native.mjs | 通过（附限制） | 清理排除区间不重导，覆盖区间内所有客户端、模型和项目。 |
| F37 | 检查应用版本，用户确认安装，签名无效时拒绝安装 | update.rs，settings/AppUpdate.vue | U、desktop.spec.ts、[P7-21](p7-release-gap-audit.md#p7-21-专项复测)、[本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件) | 部分 | 正式 HTTPS 源与独立公钥接线、同目录安装、版本检查及回滚已实现。合成程序通过，正式信任根、线上源、真实升级及完整启动健康待验。 |
| F38 | 核心功能稳定后支持本地数据包导入导出，排除认证凭据及敏感配置 | datapackage.rs、library/portable.rs，settings/DataPackages.vue、PackageContents.vue | U、desktop.spec.ts、[P7-20](p7-release-gap-audit.md#p7-20-专项复测)、[本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件) | 通过（附限制） | 新增显式设置与偏好导出，无库文档。V1 白名单和过期确认不变。隔离跨数据根恢复通过，真实系统对话框和生产迁移未验。 |
| F39 | 收藏可持久化并通过列表快捷筛选，无独立收藏页 | resources/mod.rs · set_preference，resources/Skills.vue、Inventory.vue | P2、inventory.spec.ts | 通过 | 列表快捷筛选，偏好写入 SQLite。 |
| F40 | 手动检查 GitHub 托管资源更新，预览本地与目标差异，确认后更新 | library/github.rs · preview_library_update、apply_library_update | P4、library/p42_tests.rs、[P7-17](p7-release-gap-audit.md#p7-17-专项复测) | 部分 | 公开 GitHub HTTPS 路径已实现，模拟提交固定、离线差异、确认及失败恢复已测。实网 TLS、远程下载和跨卷配置未验证。 |
| F41 | 拖入目录识别资源类型，允许选择原地登记或复制导入 | resources/Library.vue · onDragDropEvent、import_resource | P4、library.spec.ts、[P7-15](p7-release-gap-audit.md#p7-15-专项复测) | 部分 | 单目录识别、标准布局登记客户端根、独立 Skill 和插件登记、复制与取消已测。真实系统拖放及目录选择对话框未验证。 |
| F42 | 原生资源可复制导入或确认后转为托管，转换须备份并验证链接 | library/mod.rs · convert_native_to_managed、import_native_resource | P4、p4-native.mjs | 通过（附限制） | 仅合格用户级目录 Skill 可转换，备份、建链和失败保全已测。 |
| F43 | 用户拥有的原生资源可移入回收站，禁止降级为永久删除 | library/recycle.rs · trash_native_resource | P4、review-p4-1-library-recheck.md、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 部分 | 保护与拒绝逻辑有合成样本，真实 IFileOperation 回收站未执行。没有永久删除降级。 |
| F44 | 检测链接失效、源缺失及无效引用，说明原因，仅按用户请求执行明确的修复 | library/mod.rs · check_health、repair_distribution | P4、library/managed_tests.rs | 通过（附限制） | 显式修复；健康检查不重写源身份或版本。 |
| F45 | 识别已有插件市场、版本，按客户端原生能力安装、更新、卸载 | library/plugins_native.rs · plugin_native_capabilities | P4、review-p4-2-core.md、[P7-18](p7-release-gap-audit.md#p7-18-专项复测)、[本机能力与隔离复验](p7-release-gap-audit.md#p7-额度更新数据包与插件) | 部分 | 三端原生范围沿用 P7-18。已补 CLI 内容漂移拒绝与模拟进程参数验证，实际市场、CLI 和加载未验。 |
| F46 | 插件详情列出所含组件，Skills 与 MCP 可回溯所属插件 | resources/inventory.rs，resources/Inventory.vue | review-p2-4c-f46-owner-edges.md、inventory-native.mjs、[P7-18](p7-release-gap-audit.md#p7-18-专项复测) | 通过（附限制） | 显式组件与 owner 可导航，内联 MCP 和默认目录推断受限，原生市场与实际加载未验证。 |
| F47 | MCP 支持原生配置及托管模板，按目标格式分发 | library/mcp_template.rs，resources/Library.vue | P4、library/p42_tests.rs、[P7-16](p7-release-gap-audit.md#p7-16-专项复测) | 通过（附限制） | 用户级唯一目标可分发、复核并独立解除，目标漂移或有损转换会拒绝。合成凭据未进入普通索引与包。系统凭据绑定及客户端加载未验。 |
| F48 | MCP 表单及原始配置编辑可校验保存，静态检查不启动服务 | resources/mcp_write.rs，resources/McpEditor.vue | review-p3-2-mcp.md、mcp-editor.spec.ts | 通过（附限制） | 表单限可定位既有字段，原始编辑提交完整内容，校验不启动服务。 |
| F49 | 托盘左键打开用量额度浮窗，右键打开系统菜单 | desktop/tray.rs、desktop/mod.rs，overview/Popover.vue | P6、review-p6-checklist.md、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 受阻 | 隔离窗口消息可触发回调，Shell_NotifyIconGetRect 返回 0x80004005，真实点击、右键菜单和浮窗焦点仍受阻。 |
| F50 | 开机自启动默认关闭，开启后静默进入托盘 | desktop/startup.rs、desktop/mod.rs，settings/Settings.vue | P6、desktop.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 部分 | 默认关闭、mock 注册表适配器及隔离 --silent 已测。真实 Run 键与登录重启未验证。 |
| F51 | 简体中文、英文，默认跟随系统，可手动切换 | app/preferences.ts、app/translations.ts，settings/Settings.vue | P1、P6、translations.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 通过（附限制） | 前端及十个原生页面中英文已复验，默认跟随系统有 P1 证据。真实托盘语言跨进程未单测。 |
| F52 | Ctrl + K 搜索资源、客户端及项目，选择结果可定位 | app/GlobalSearch.vue、app/targets.ts、desktop/summary.rs · search | P6、desktop.spec.ts、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 通过（附限制） | 分发经所属库项定位。隔离 1200 Skill 的 128 次索引搜索最大 27.50 ms，更大索引未验证。 |
| F53 | Windows 安装版与免安装压缩包均可运行，共用新版标准数据目录 | packaging.ps1、packaging/setup.cpp、commands/mod.rs · data_dir | W、review-p7-3-ui.md、[P7-22](p7-release-gap-audit.md#p7-22-质量复验) | 部分 | 当前 Setup 和 ZIP 同源，已验证隔离安装、解压、锁定旧文件保全及配置指定 AgentDeck-v2。正式 Release 启动及真实共用数据目录未验证。 |

## 安全检查与证据边界

- **原地、写入与回滚**。P2 核对源文件不变，P3 覆盖版本冲突、ACL、备份失败、复读、敏感哨兵和格式保留。P4 真实 NTFS 链接与解除有证据，真实回收站动作未运行。P5 用量索引不存对话正文，清理按时间范围跨全部实例生效。
- **更新与恢复**。P7-1b 的 116 项 Rust 测试含有效及无效签名、完整性、超限、路径穿越、硬链接、junction、目标变化和写入失败回滚。F38 只恢复根层白名单文档，冲突跳过。明文摘要不认证来源，启发式筛查不能保证识别手写秘密。不安全或超大的文档可能阻断完整导出，可单独导出设置、偏好与参考计数。P7-20 优先保留导入前设置和已有偏好，已测目录抢占、提交前进程退出和发布后外部改写。断电与任意恶意并发未测。
- **版本归属**。按[进度](progress.md)与[当前交接](handoff-current.md)中的时间和哈希核对构建。P7-1 的计数包已扩展，P7-2 旧包及 P7-22 复验仅代表各自快照。P1 已清理的旧 target 日志不能补作证据，仍可查独立审查报告。
- **发布门槛**。[最近一次完整本机复验](p7-release-gap-audit.md#p7-额度更新数据包与插件)只证明该次安装和解包载荷一致。正式运行、真实签名更新、注册表登录及 GitHub Actions 未验。按 [R25](decisions.md) 统计含 WebView2 的完整进程树，门槛 420 MiB，[Q1 尚未达标](handoff-q1.md)。产品签收见[验收记录](acceptance.md#p7-23-产品签收材料)。
