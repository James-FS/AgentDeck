---
name: agentdeck-trace
description: 从 AgentDeck 页面、报错、命令或资源字段追踪到实际数据源、写入点和相关测试。适合解释功能、定位入口及分析修改影响。
---

# 跨端追踪

确认目标工作树和具体动作。优先搜索完整页面文字、错误码或调用名。翻译文本先查对应键，再找使用位置。只读追踪不启动应用、不改文件。

## 按目标工程选择路径

- Vue 3 + Tauri 2 从 `src/features/` 或 `src/app/` 定位组件，从 `src/generated/bindings.ts` 对照命令名，再到 `src-tauri/src/commands/`、业务模块、客户端适配器和存储。检查返回值如何更新界面，事件订阅是否随窗口清理。
- 仅在明确追溯旧版时，从[旧版归档](../../../docs/refactor/legacy-retirement.md)打开对应快照；`apps/web/`、`apps/server/` 和 `packages/` 不在当前桌面树内。不要用历史接口或测试解释当前行为。

## 示例与交付

桌面 Skills 手动刷新：[Skills.vue](../../../src/features/resources/Skills.vue) 中的 `commands.refreshSkills` → [生成绑定](../../../src/generated/bindings.ts) 的 `refresh_skills` → [Rust 命令](../../../src-tauri/src/commands/mod.rs) 中的刷新与资源事件。对比显式重建时从同一页面的 `commands.rebuildSkills` 追到 `rebuild_skills`。

按“入口 → 调用 → 数据变化 → 页面反馈”列出文件、符号、相关测试和未证实的环节。区分磁盘存在、配置启用、客户端加载。若需要定位偶发偏差，转到[故障定位](../diagnosing-bugs/SKILL.md)。
