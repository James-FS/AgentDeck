# Vue 前端开发

A03 · 适用于[新版工作树](../project/项目架构.md)。当前 npm 工程根为 `src/`，下列路径相对它。主目录的 pnpm 工作区仍服务旧版。先查[功能地图](../project/功能地图.md)确定现有页面和调用方。

## 修改入口

| 任务 | 首先查看 | 检查重点 |
| --- | --- | --- |
| 启动、导航、全局搜索 | `app/main.ts`、`app/App.vue`、`app/router.ts`、`app/targets.ts` | 哈希路由、目标 ID、窗口角色、返回与重开 |
| 页面行为 | `features/<业务>/` | 状态归属、请求顺序、取消和失败反馈 |
| 主题、语言、分栏 | `app/preferences.ts`、`app/translations.ts`、`shared/SplitView.vue`、`shared/style.css` | 语言键、窄屏、键盘操作、持久化 |
| 跨页状态 | `app/desktop.ts` | 桌面快照、事件计数和草稿保护 |
| 跨端字段 | `generated/bindings.ts` | 只查类型，不直接编辑。源定义在 Rust |

## 新增或调整页面

1. 同一业务的页面、子组件和组合式函数放在对应 feature。局部状态先用 ref 和 computed，跨页面共享再放 Pinia。仅在出现实际复用时移入 shared。
2. 路由由 `app/router.ts` 的 pages 映射生成。客户端与项目复用 Agents，用量与会话复用 Usage。检查传入的 page 和查询参数。外壳按路由路径重建页面，仅改变 query 时需让已有组件响应更新。
3. 涉及导航时检查 `App.vue` 的菜单、`GlobalSearch.vue`、`targets.ts` 和桌面动作传入的目标。托管项经 `skills` 路由定位，保留 library 和 distribution 的具体含义。
4. 对照中英文文案与错误枚举。仅保存必要的界面偏好。草稿、凭据、完整配置和原始请求内容不写入 localStorage、日志或持久化状态。

## 请求和窗口生命周期

- 用户搜索 A 后立即切换到 B 时，晚返回的 A 不能覆盖 B 的数据、错误或加载状态。参考 `features/overview/useSummary.ts` 和 `app/desktop.ts` 的请求序号。单次无竞争的读取无需机械增加序号。
- 区分加载中、空结果、业务错误和 IPC 异常。保留冲突草稿，不把未返回的额度或用量显示成零。写入成功但刷新失败时，提示实际影响，不自动重复提交。
- 监听随窗口或组件销毁释放。若异步注册在卸载后才完成，立即释放返回的监听函数。参考 `App.vue` 的 subscribe 和 `Library.vue` 的拖放监听。
- 当前 protectDraft 用于窗口关闭等入口。若页面会在切换条目时卸载编辑器，单独确认丢弃策略，不推定所有导航都已受保护。
- 普通浏览器里的 Skills 使用 `BrowserSkills.vue`。资源写入、真实托盘和窗口重建必须用对应桌面证据验证。

## 示例：修改会话筛选

沿 `features/usage/Usage.vue` 的 drill、query 和 read 查路由及请求，核对 [IPC](IPC通信规范.md) 和 Rust 的 `usage/query.rs`。筛选应先于分组、分页生效。确认空值表示全部还是未归属。仅改界面时先看 `tests/unit/usage.spec.ts`，若改变查询语义再补 Rust 侧检查。其他场景按[测试与验收](测试与验收.md)选测。
