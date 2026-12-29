# IPC 通信规范

A05 · 适用于[新版工作树](../project/项目架构.md)。按[功能地图](../project/功能地图.md)查 72 个命令的调用位置。以下步骤供后续获得修改授权的开发任务使用。

## 契约来源

1. Rust 在 `src-tauri/src/commands/mod.rs` 定义命令，`bindings()` 通过 collect_commands 和 collect_events 注册。相关业务类型从所属模块导出，核对 Serde 的字段名、枚举和序列化方向。
2. `src-tauri/src/main.rs` 选择导出或运行。运行时 `desktop::run` 安装 invoke handler 并挂载事件。
3. Vue 引用 `src/generated/bindings.ts` 的 commands、events 和类型。不要手写第二套同名接口。区分 Rust 发给页面的 Serialize 类型与页面传回的 Deserialize 类型，按生成签名使用。

## 两类返回值

| 示例 | 调用约定 | 页面处理 |
| --- | --- | --- |
| `saveResource(resourceId, expectedVersion, content)` | 调用 `save_resource`，Rust 返回 Result，绑定以 status 区分 ok 和 error | 成功取得操作标识。版本冲突保留草稿并提示复核，不覆盖外部变化 |
| `getDesktopState()`、`validateMcpConfig(format, content)` | 分别直接返回桌面状态和校验问题数组 | 按返回类型处理，不能机械解构 status |

生成器的 typedError 会继续抛出 Error 实例。业务错误分支并不涵盖传输异常。由能展示错误并恢复界面状态的调用层处理，不能把失败转成空数据或成功。新错误枚举同时核对 `src/app/translations.ts` 的两种语言。

## 六类应用事件

| 生成属性 | 事件名 | App.vue 当前响应 |
| --- | --- | --- |
| resourcesChanged | resources-changed | 更新资源、摘要与目录事件计数 |
| usageUpdated | usage-updated | 通知用量页和摘要重读 |
| quotaUpdated | quota-updated | 通知额度和摘要重读 |
| scanProgress | scan-progress | 更新进度和扫描错误 |
| desktopAction | desktop-action | 主窗口核对路由后导航 |
| desktopStateChanged | desktop-state-changed | 重读桌面状态、更新摘要 |

这里仅列业务注册事件。生成文件还包括 Tauri 自带的窗口等事件。事件用于通知，写入是否成功以命令结果及复读为准。检查 `src-tauri/tauri.conf.json` 中主窗口和浮窗各自的权限。订阅随组件销毁释放，注册延迟完成也要处理。

## 变更顺序

- 先确定调用者和 Rust 业务语义。新增命令核对注册、参数顺序、ID 含义、空值和错误类型。涉及时间时明确毫秒、时区与区间端点。更改事件时同时核对发布端与监听端。
- 仅契约、生成工具变更或集成验收需要时，在独占的新版 `src-tauri/` 下运行 `cargo run --locked -- --export`。此命令会覆盖绑定。记录生成前后差异，保留 `src/generated/.gitattributes` 的 LF 规则。意外差异必须查明。
- 审阅生成结果后同步调用方。Rust 参数 `expected_version` 对应绑定参数 `expectedVersion`。不能把资源 ID、绑定 ID、操作 ID 互换。
- 先定向验证两端。若变更依赖真实序列化、窗口权限或事件生命周期，再做隔离原生验证。CI 的 `check.ps1` 会重新生成并比较哈希，不能在只读或共享目录执行。
