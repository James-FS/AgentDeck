---
name: agentdeck-trace
description: 从 AgentDeck 页面、报错、命令或资源字段追踪到实际数据源、写入点和相关测试。适合解释功能、定位入口及分析修改影响。
---

# 跨端追踪

确认目标工作树和具体动作。优先搜索完整页面文字、错误码或调用名。翻译文本先查对应键，再找使用位置。只读追踪不启动应用、不改文件。

## 按目标工程选择路径

- Vue 3 + Tauri 2 从 `src/features/` 或 `src/app/` 定位组件，从 `src/generated/bindings.ts` 对照命令名，再到 `src-tauri/src/commands/`、业务模块、客户端适配器和存储。检查返回值如何更新界面，事件订阅是否随窗口清理。
- 旧版从 `apps/web/src/` 的组件或 store 进入 `api.ts`，再查 `apps/server/src/app.ts` 和 `packages/` 中实际调用的模块。不要混用两版的接口或测试。

## 示例与交付

新版手动刷新可从 `Skills.vue` 和 `Inventory.vue` 搜索 `commands.refreshSkills`，核对生成绑定中的 `refresh_skills`，再追踪 Rust 中的发现、刷新和事件通知。显式重建另查 `rebuildSkills`。

按“入口 → 调用 → 数据变化 → 页面反馈”列出文件、符号、相关测试和未证实的环节。区分磁盘存在、配置启用、客户端加载。若需要定位偶发偏差，转到[故障定位](../diagnosing-bugs/SKILL.md)。
