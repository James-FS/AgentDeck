import { createHash } from 'node:crypto';
import type { AgentAdapter, Binding, ScanContext, ScanReport } from '@agentdeck/contracts';
import { isSeq, parseDocument } from 'yaml';
import path from 'node:path';
import {
  baseBinding, boundedText, expandPath, existsDirectory,
  existsRegularFile, findExecutable, instance, isSafePathWithin, isWithin, report, scanSkillRoot,
} from './shared.js';
import { CUSTOM_TAGS, mapValue, rowSequence, staticBoolean, staticString, staticMcpConfig, type YNode } from './dsh-patch.js';
import { scanDshBuiltins } from './dsh-builtin.js';
import { dshDependencyProvenance, dshPatchNames, linkDshOverrides, readDshProfiles, type DshProfile } from './dsh-profiles.js';
import { markDshToggleTarget } from './dsh-toggle.js';

interface DshSkillRoot { root: string; boundary: string; rank: number; shared: boolean; project: boolean; profiles?: string[]; conditional?: boolean }

function stableRowKey(sourcePath: string, rawId: string | null, rowIndex: number, rawSource: string): string {
  if (rawId) return rawId;
  const digest = createHash('sha256').update(`${sourcePath}\0${rowIndex}\0${rawSource}`).digest('hex').slice(0, 20);
  return `unidentified-${digest}`;
}

async function scanProfilePatch(context: ScanContext, file: string, boundary: string, profile: string, projectScope: boolean, diagnostics: string[], skillRoots: DshSkillRoot[], definition?: DshProfile): Promise<Binding[]> {
  if (!(await isSafePathWithin(boundary, file))) {
    diagnostics.push(`DSH profile "${profile}" 跨越符号链接或 junction，已跳过。`);
    return [];
  }
  let sourceText: string;
  try { sourceText = await boundedText(file); }
  catch {
    diagnostics.push(`DSH profile "${profile}" 的 patch 不可读或超限，其条目已跳过。`);
    return [];
  }
  const document = parseDocument(sourceText, { customTags: CUSTOM_TAGS, schema: 'core' });
  if (document.errors.length > 0) {
    diagnostics.push(`DSH profile "${profile}" 包含非法 YAML，其条目已跳过。`);
    return [];
  }
  if (!isSeq(document.contents)) {
    diagnostics.push(`DSH profile "${profile}" 未使用受支持的静态插件行序列，其条目已跳过。`);
    return [];
  }
  const bindings: Binding[] = [];
  const rows = rowSequence(document.contents);
  for (const [index, row] of rows.entries()) {
    if (!row || typeof row !== 'object') continue;
    const rawId = staticString(mapValue(row, 'id'));
    const id = stableRowKey(file, rawId, index, (row as YNode).source ?? '');
    const packageName = staticString(mapValue(row, 'name'));
    const disabledNode = mapValue(row, 'disabled');
    const disabled = staticBoolean(disabledNode);
    const state = disabled === null ? null : !disabled;
    const scope = projectScope ? 'project' : 'native';
    const sourceKind = projectScope ? 'repository' : 'user';
    const projectId = projectScope ? context.project?.id ?? null : null;
    const rowDiagnostics: string[] = [];
    if (!rawId) rowDiagnostics.push('该 DSH patch 行没有静态 id；绑定身份使用其有限行位置与内容摘要。');
    if (disabled === null) rowDiagnostics.push('DSH disabled 值缺失或为动态表达式；有效配置状态未知。');
    const parent = baseBinding({
      context, kind: 'plugin', name: packageName ?? `DSH profile row ${index + 1}`, scope, sourceKind,
      projectId, sourcePath: file, nativeKey: `profiles.${profile}.plugins.${id}`,
      enabled: state,
      origin: 'configuration', configurationSourcePath: file,
      configurationKey: `profiles.${profile}.plugins.${id}`, configurationEnabled: state,
      cacheState: 'unknown',
      diagnostics: rowDiagnostics,
      readOnlyReason: '在验证官方 manager 语义前，DSH profile patch 条目保持只读。',
    });
    parent.dshProfile = profile;
    if (rawId) parent.dshRowId = rawId;
    if (packageName) {
      parent.pluginId = packageName;
      parent.provenance = definition ? dshDependencyProvenance(definition, packageName) ?? {
        kind: 'unknown', path: file, reason: '已找到用户 patch 行，缺少可核对的插件包来源。',
      } : { kind: 'unknown', path: file, reason: '已找到用户 patch 行，缺少可核对的插件包来源。' };
    }
    bindings.push(parent);
    if (packageName === '@deepseek-ai/dsh-skill-filesystem' && state !== false) {
      const customRoots = mapValue(mapValue(row, 'config'), 'customSkillDirs');
      if (isSeq(customRoots)) {
        for (const node of customRoots.items.slice(0, 40)) {
          const value = staticString(node);
          if (!value || value.includes('\0') || !path.isAbsolute(value)) continue;
          const home = context.instance.userHomeDir ?? path.dirname(context.instance.configRoot);
          const anchors = [context.project?.rootPath, context.instance.configRoot, home].filter((item): item is string => Boolean(item));
          const customBoundary = anchors.find(anchor => isWithin(anchor, value));
          if (!customBoundary) continue;
          const projectRoot = context.project?.rootPath;
          const inProject = projectScope && Boolean(projectRoot && isWithin(projectRoot, value));
          if (projectScope && !inProject) continue;
          skillRoots.push({ root: path.resolve(value), boundary: customBoundary, rank: 300, shared: false, project: inProject,
            conditional: disabledNode !== undefined && disabled === null,
            ...(profile === 'user' ? {} : { profiles: [profile] }) });
        }
      }
    }
    await markDshToggleTarget(context, parent, sourceText, rawId, packageName);

    if (packageName !== '@deepseek-ai/dsh-mcp-client') continue;
    const config = mapValue(row, 'config');
    const serverName = staticString(mapValue(config, 'serverName'));
    if (!serverName) {
      diagnostics.push(`DSH MCP 行 "${id}" 没有静态服务器名；未暴露为 MCP 绑定。`);
      continue;
    }
    bindings.push(baseBinding({
      context, kind: 'mcp', name: serverName, scope, sourceKind, projectId,
      sourcePath: file, nativeKey: `profiles.${profile}.plugins.${id}.config.serverName`, parentId: parent.id,
      mcpConfig: staticMcpConfig(config),
      enabled: state,
      mcpTransport: ['stdio'].includes(staticString(mapValue(config, 'transport')) ?? '') ? 'stdio'
        : ['http', 'sse', 'streamable-http'].includes(staticString(mapValue(config, 'transport')) ?? '') ? 'http' : 'unknown',
      origin: 'configuration', configurationSourcePath: file,
      configurationKey: `profiles.${profile}.plugins.${id}.config.serverName`, configurationEnabled: state,
      cacheState: 'unknown',
      diagnostics: state === null ? rowDiagnostics : [],
      readOnlyReason: '该 MCP 服务器隶属 DSH 插件行，不能独立修改。',
    }));
  }
  return bindings;
}

async function scanProfiles(context: ScanContext, boundary: string, profiles: DshProfile[], projectScope: boolean,
  diagnostics: string[], skillRoots: DshSkillRoot[]): Promise<Binding[]> {
  const bindings: Binding[] = [];
  for (const profile of profiles) {
    for (const name of dshPatchNames) {
      const file = path.join(profile.directory, name);
      if (!(await existsRegularFile(file))) continue;
      bindings.push(...await scanProfilePatch(context, file, boundary, profile.id, projectScope, diagnostics, skillRoots, profile));
    }
  }
  return bindings;
}

async function scanDshSkills(context: ScanContext, roots: DshSkillRoot[], diagnostics: string[], inspectedRoots: Set<string>): Promise<Binding[]> {
  const found = new Map<string, Binding>();
  for (const root of roots.sort((a, b) => a.rank - b.rank)) {
    if (!(await isSafePathWithin(root.boundary, root.root))) {
      if (await existsDirectory(root.root)) diagnostics.push('DSH Skill 根目录跨越符号链接或 junction，已跳过。');
      continue;
    }
    inspectedRoots.add(root.root);
    const skills = await scanSkillRoot({ root: root.root, context, scope: root.project ? 'project-directory' : 'user-global',
      origin: 'filesystem', sourceKind: root.project ? 'repository' : 'user', projectId: root.project ? context.project!.id : null,
      maxDepth: 1, flatMarkdown: true, diagnostics,
      ...(root.shared ? { location: { category: root.project ? 'project' : 'user-global', rootPath: root.root, evidencePath: root.root,
        reason: 'Harness Skill provider 扫描的 .agents/skills 共享目录。' } } : {}),
    });
    for (const binding of skills) {
      const current = found.get(binding.id);
      if (current) {
        if (current.dshSkillProfiles && root.profiles) current.dshSkillProfiles = [...new Set([...current.dshSkillProfiles, ...root.profiles])];
        else if (!root.profiles && current.dshSkillProfiles) {
          delete current.dshSkillProfiles;
          current.dshSkillRank = root.rank;
        }
        continue;
      }
      binding.dshSkillRank = root.rank;
      if (root.profiles) binding.dshSkillProfiles = root.profiles;
      if (root.conditional) binding.configurationStateReason = '自定义目录已在磁盘发现，所属 provider 的启停由动态配置决定。';
      found.set(binding.id, binding);
    }
  }
  return [...found.values()];
}

export const deepSeekHarnessAdapter: AgentAdapter = {
  id: 'deepseek-harness',
  name: 'DeepSeek Harness',
  info: {
    id: 'deepseek-harness', name: 'DeepSeek Harness',
    description: 'DSH profile patch 与 Skill 的静态扫描，以及部分用户插件行开关；不执行表达式。',
    supportedKinds: ['skill', 'plugin', 'mcp'],
    writeSupport: ['supported static user cordis.patch.yaml/yml plugin disabled switches; project, protected modules and child MCP remain read-only'],
  },
  async discover({ homeDir, env }) {
    const root = expandPath(env.DSH_HOME || path.join(homeDir, '.dsh'), homeDir);
    const executable = await findExecutable(env, ['dsh']);
    if (!(await existsDirectory(root)) && !executable) return [];
    return [instance({ agentId: 'deepseek-harness', name: 'DeepSeek Harness', configRoot: root, executable })];
  },
  async scan(context: ScanContext): Promise<ScanReport> {
    const bindings: Binding[] = context.globalScan ? structuredClone(context.globalScan.bindings) : [];
    const diagnostics: string[] = [];
    const root = context.instance.configRoot;
    const inspectedRoots = new Set(context.globalScan?.roots);
    if (!context.globalScan && await existsDirectory(root)) inspectedRoots.add(root);
    const home = context.instance.userHomeDir ?? path.dirname(root);
    const project = context.project;
    const skillRoots: DshSkillRoot[] = context.globalScan ? [] : [
      { root: path.join(root, 'skills'), boundary: root, rank: 400, shared: false, project: false },
      { root: path.join(home, '.agents', 'skills'), boundary: home, rank: 500, shared: true, project: false },
    ];
    if (project) {
      skillRoots.push(
        { root: path.join(project.rootPath, '.dsh', 'skills'), boundary: project.rootPath, rank: 100, shared: false, project: true },
        { root: path.join(project.rootPath, '.agents', 'skills'), boundary: project.rootPath, rank: 200, shared: true, project: true },
      );
    }
    const profiles = context.globalScan ? [] : await readDshProfiles(root, path.join(root, 'profiles'), diagnostics);
    if (!context.globalScan) {
      for (const filename of dshPatchNames) {
        const file = path.join(root, filename);
        if (await existsRegularFile(file)) bindings.push(...await scanProfilePatch(context, file, root, 'user', false, diagnostics, skillRoots));
      }
      for (const profile of profiles) inspectedRoots.add(profile.directory);
      bindings.push(...await scanProfiles(context, root, profiles, false, diagnostics, skillRoots));
    }
    if (project) {
      const projectProfiles = await readDshProfiles(project.rootPath, path.join(project.rootPath, '.dsh', 'profiles'), diagnostics);
      for (const profile of projectProfiles) inspectedRoots.add(profile.directory);
      bindings.push(...await scanProfiles(context, project.rootPath, projectProfiles, true, diagnostics, skillRoots));
    }
    bindings.push(...await scanDshSkills(context, skillRoots, diagnostics, inspectedRoots));
    if (!context.globalScan) {
      await scanDshBuiltins(context, bindings, diagnostics, profiles, inspectedRoots);
      linkDshOverrides(bindings);
    }
    return { ...await report(bindings, diagnostics), roots: [...inspectedRoots] };
  },
};
