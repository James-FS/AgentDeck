# Rust 后端模块拆分设计

A15 · 关联 OPT-03、04、06。依据 P7-UI 期间的 `src-tauri/src/` 读取结果。所有建议路径相对该目录。**此为函数归属设计，当前工程仍用原模块。** 不改变 Rust crate 数量、命令名、序列化、表结构、产品行为或权限。与正在进行的 UI 工作分开实施。

## 先解除反向依赖，再决定是否拆文件

当前 main 调用 commands::bindings，命令调用业务模块，desktop 和 update 又引用 commands。仅拆路由文件无法消除这层依赖。建议先做以下小步改动，按顺序独立复核。

| 当前定义 | 建议归属 | 必须保持的行为 |
| --- | --- | --- |
| commands/mod.rs:127 的 data_dir 与 :150 的 roots | `paths.rs` 仅解析 Tauri 路径和环境 | 不改变调试根、生产目录、CODEX_HOME、错误上下文。同步核对 desktop/mod.rs:370 和 update.rs:62 |
| :136 的 open_index 与 :124 的 index | 路径解析后把目录交给 storage 的开库函数。命令特有的 Failure 上下文留在 commands | storage 不依赖 AppHandle。核对 desktop/mod.rs:207、237 与 desktop/watch.rs:78，保留 skills.db 位置、事务和隔离检查 |
| :140 的 refresh | 在 resources 中组合 discover 和已有 refresh，接收数据库、已解析的根及可选登记参数 | 避免与现有 refresh 重名。命令与后台复用流程，调用方负责事件、进度及重新监听。desktop/mod.rs:334 也要迁移 |
| :19 的 ResourcesChanged | 归到 desktop 已有事件类型旁，由 commands 注册 | 保留事件名、source 字段和触发时机。移除上面六处函数调用后，还要核对 desktop/mod.rs 顶部的类型导入 |

目标路径为“命令或监听入口 → 路径与存储 → 业务操作”，桌面侧负责通知。初始化、手动刷新和重建保留不同职责。不要把现有事务移到事件发送之后，也不要对同一操作发两次刷新通知。

## 72 个命令的归属表

按当前函数定义排列。目标文件均在 `commands/` 下，表中是可独立迁移的逻辑分组。相同文件名表示同一目标。可先在原文件分区，按实际改动冲突逐步提取。较小分组无需立即建文件。

| 候选文件 | 职责 | 数量 | 当前 Rust 函数 |
| --- | --- | ---: | --- |
| `mod.rs` | 阶段探针 | 1 | `probe` |
| `agents.rs` | 客户端发现和登记 | 4 | `list_agents`、`refresh_skills`、`rebuild_skills`、`register_agent` |
| `inventory.rs` | 资源、项目与偏好 | 8 | `list_resources`、`get_resource`、`set_preference`、`list_inventory`、`get_inventory_entry`、`register_project`、`list_projects`、`compare_resources` |
| `edits.rs` | 操作记录、恢复与资源写入 | 6 | `save_resource`、`set_binding_enabled`、`restore_backup`、`list_operations`、`preview_restore`、`binding_version` |
| `mcp.rs` | 原生 MCP 配置 | 4 | `validate_mcp_config`、`read_mcp_config_meta`、`config_concurrency_token`、`save_mcp_server` |
| `managed.rs` | 托管来源、分发、回收 | 12 | `list_library`、`register_library_root`、`import_resource`、`create_library_skill`、`distribute_resource`、`remove_distribution`、`delete_library_item`、`convert_native_to_managed`、`trash_native_resource`、`check_health`、`repair_distribution`、`import_native_resource` |
| `batch.rs` | 批量操作 | 4 | `batch_set_binding_enabled`、`batch_set_authored`、`batch_import_native`、`batch_distribute` |
| `github.rs` | GitHub 导入与更新 | 4 | `preview_github_import`、`import_github_candidate`、`preview_library_update`、`apply_library_update` |
| `templates.rs` | MCP 模板 | 4 | `save_mcp_template`、`get_mcp_template`、`preview_mcp_template_distribution`、`distribute_mcp_template` |
| `managed.rs` | 插件能力 | 1 | `plugin_native_capabilities` |
| `usage.rs` | 用量与会话 | 4 | `get_usage_summary`、`list_sessions`、`get_session`、`clear_usage_range` |
| `quota.rs` | 额度授权与查询 | 3 | `get_quota`、`set_quota_authorization`、`refresh_quota` |
| `usage.rs` | 用量刷新 | 1 | `refresh_usage` |
| `desktop.rs` | 窗口、托盘、搜索和采集 | 10 | `get_desktop_state`、`set_collection_paused`、`set_autostart`、`get_overview_summary`、`get_tray_summary`、`set_tray_language`、`global_search`、`refresh_all`、`request_exit`、`open_main_window` |
| `update.rs` | 应用更新 | 3 | `check_app_update`、`preview_app_update`、`confirm_app_update` |
| `packages.rs` | 数据包 | 3 | `export_data_package`、`preview_data_import`、`confirm_data_import` |

`bindings()`、collect_commands、collect_events 和探针专用类型先留在 mod.rs。保留 6 个应用事件和原注册顺序。子模块处理函数按最小必要可见性暴露，核对 Tauri 命令宏和 Specta 注册路径能否共同编译。与业务模块同名时在命令侧显式使用 crate 路径。不要仅凭函数同名认定绑定未变。原始调用位置见[功能地图](../../project/功能地图.md)。

## library/mod.rs 的第二阶段拆分

建议优先抽取平台链接实现。以下是职责归属，不能按起止行直接剪切。跨平台同名函数及 cfg 条件必须成组保留。

| 归属 | 函数 | 不可打散的约束 |
| --- | --- | --- |
| 保留 mod.rs | mutate、外部类型、错误转换、已有子模块声明 | mutate 仍负责事务和提交后刷新。磁盘副作用与数据库回滚的差异另见 R10 |
| paths.rs | text、check、exists、valid、random、root、ensure_root、register、identity、file_id | 保留平台实现、路径边界、重定向限制和文件身份 |
| items.rs | tree、copy、kind、item_row、dist_row、list、item、dist、source、insert、create、import_native、import | 不改变入库校验、源身份和复制范围 |
| links.rs | link、points、reparse_data、mount_target、unlink、unlink_checked | 保留平台分支和同一句柄上的入口、目标复核。不得递归进入源目录 |
| distribution.rs | destination、native、validate_link、archived_tree、archive、audit、install、distribute、convert、convert_with、remove | 保留冲突确认、备份、安装、复核及失败状态，先保持 install 内部顺序不变 |
| disposal.rs 或继续留在 mod.rs | delete、trash、trash_with | 保留已分发阻断与回收失败保护。沿用现有 recycle.rs |
| health.rs | health、health_by_target、repair | 只检查和显式修复分别处理。错误分类调整另案，见 [A09](重复代码与过度防御专项分析.md) |

现有 batch、github、mcp_template、plugins_native、portable、recycle 继续复用。先查 `portable.rs` 的显式 super 导入、`github.rs` 的 super::identity，以及 managed_tests、p42_tests 和其他子模块的 super::*。迁移某个函数时核对调用方及可见性，不用全局 pub 暴露私有操作。不能以结构调整为由放松路径或凭据检查。

## 其余四个文件的取舍

| 文件 | 建议先做 | 继续保留 |
| --- | --- | --- |
| `datapackage.rs` | 先识别 :336 起的内嵌测试。若测试维护困难，单独移到 datapackage/tests.rs。parse、snapshot、export 为导出相关，plan、preview、apply 为导入流程，snapshot 也供预览使用 | 类型和共用格式定义保留。apply 内的修订号校验、备份、事务、临时目录保全与提交顺序保持整体 |
| `resources/mod.rs` | 只在确有冲突时分离查询 records、agents、list、detail、preference 与发现 discover、discover_roots | initialize、rebuild、refresh、write_snapshot 与 ScanMode 一起维护。same_entry、path_text、digest 有跨模块调用，先保留接口 |
| `resources/write.rs` | 历史查询 history、list、source、mask、diff、preview 可形成只读分组 | binding_version、binding、mcp_target、token、meta、config_token、resource 解析目标。file、recorded_version、load 为共享辅助。format_text、两种 replace、create、apply 维护写入顺序 |
| `resources/inventory.rs` | 项目登记 register_project、projects 与 Project 方法成组。查询 list、detail 与 Query、InventoryPage、InventoryDetail 成组 | Entry 的 new、project_skill、from_file、owned_by 及 replace 保留索引语义，comparison 已独立，不重复拆分 |

## 实施与验收顺序

1. 冻结基准，记录绑定、当前 72 个命令及 6 个业务事件。若正在新增命令，重新生成归属表后才分工。后端准备与 UI 实现不并发改共享文件。
2. 先迁移共享路径、开库、刷新及事件类型，定向核对调试根隔离、客户端登记、自动与手动刷新、更新源。搜索 desktop、update 对 commands 的剩余引用，确认没有新增依赖环。
3. 选择一个低风险查询组试迁移。验证编译、注册与绑定差异，核对前端调用及业务错误。若出现不明命令名或序列化变化，停止后续拆分，回退该候选批次。
4. 只有前两步稳定后再处理 library。按[文件操作安全](../../../.agents/skills/agentdeck-file-safety/SKILL.md)选取隔离的链接、目标漂移、回收失败和提交后刷新用例。问题修复与纯搬迁分开验收。
5. 其余模块没有独立收益时保留原状。按[测试与验收](../../development/测试与验收.md)复用有效证据，正式集成时集中检查。此次没有迁移、编译或导出绑定。
