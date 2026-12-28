// Synthetic metadata only. No filesystem or client access.
// 仅用于 P1 交互与视觉演示：不是发现、扫描或解析结果，不能当作集成证据（design.md §7）。
// 名称全部为虚构，不含真实客户端路径、用户名或凭据。
export const demoSkills = [
  ['review-notes', 'managed', '整理代码审查意见', 'Summarize code review findings'],
  ['release-log', 'native', '从提交记录生成更新说明', 'Draft release notes from commits'],
  ['query-plan', 'managed', '解释查询计划与索引使用', 'Explain query plans and indexes'],
  ['test-matrix', 'native', '列出边界条件和测试用例', 'List edge cases and test scenarios'],
  ['doc-outline', 'managed', '整理文档章节与标题', 'Outline documentation sections'],
  ['api-digest', 'managed', '汇总接口变更与兼容影响', 'Summarize API changes and compatibility'],
  ['bug-triage', 'native', '按症状归类缺陷并给出复现步骤', 'Group defects by symptom with repro steps'],
  ['perf-trace', 'managed', '解读采样火焰图与热点函数', 'Read sampling profiles and hot functions'],
  ['prompt-lint', 'managed', '检查提示词的长度与歧义', 'Check prompt length and ambiguity'],
  ['migration-check', 'native', '核对数据库迁移脚本的顺序', 'Verify database migration ordering'],
  ['changelog-audit', 'managed', '校对更新日志的版本号', 'Proofread changelog version numbers'],
  ['fixture-build', 'native', '按格式生成合成测试样本', 'Build synthetic test fixtures by format'],
] as const
