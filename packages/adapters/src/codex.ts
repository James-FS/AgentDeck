import TOML from '@iarna/toml';
import { editCodexEnabled, type CodexToggleTarget } from '@agentdeck/change-engine';
import type { AgentAdapter, AgentInstance, Binding, ScanContext, ScanReport } from '@agentdeck/contracts';
import path from 'node:path';
import { readCodexMarketplaces, readCodexPackage, type CodexMarketEntry, type CodexPackage } from './codex-marketplaces.js';
import { readCodexSkillOverrides } from './codex-skill-state.js';
import {
  baseBinding, declaredPath, directDirectories, expandPath, existsDirectory, existsRegularFile, findExecutable,
  instance, isSafePathWithin, isWithin, mcpTransport, object, report, safeMcpFile, safeTomlFile, scanSingleSkill, scanSkillRoot,
} from './shared.js';

function enabledValue(value: unknown): boolean | null {
  const obj = object(value);
  return obj && !Object.hasOwn(obj, 'enabled') ? true : typeof obj?.enabled === 'boolean' ? obj.enabled : null;
}

function pluginChildState(parentEnabled: boolean | null, rawServer: unknown): { enabled: boolean | null; diagnostics: string[] } {
  const server = object(rawServer);
  if (parentEnabled === false) return { enabled: false, diagnostics: ['已由父插件配置停用。'] };
  if (!server) return { enabled: null, diagnostics: ['插件 MCP 条目不是静态表。'] };
  const hasLocalValue = Object.hasOwn(server, 'enabled');
  const localEnabled = typeof server.enabled === 'boolean' ? server.enabled : null;
  if (hasLocalValue && localEnabled === null) {
    return { enabled: null, diagnostics: ['插件 MCP 的 enabled 字段不是静态布尔值。'] };
  }
  if (parentEnabled !== true) {
    return {
      enabled: null,
      diagnostics: hasLocalValue ? ['没有已启用的父插件身份时，子级 enabled 值不能确定生效状态。'] : ['父插件配置状态未知。'],
    };
  }
  return { enabled: hasLocalValue ? localEnabled : true, diagnostics: [] };
}

type PluginConfiguration = { sourcePath: string; key: string; enabled: boolean | null };

function pluginIdentityParts(identity: string): { plugin: string; marketplace: string } | null {
  const match = /^([A-Za-z0-9._-]+)@([A-Za-z0-9._-]+)$/.exec(identity);
  return match ? { plugin: match[1]!, marketplace: match[2]! } : null;
}

function codexPluginConfigurations(config: Record<string, unknown> | null, sourcePath: string): Map<string, PluginConfiguration> {
  const plugins = object(config?.plugins);
  const result = new Map<string, PluginConfiguration>();
  if (!plugins) return result;
  for (const [identity, raw] of Object.entries(plugins)) {
    result.set(identity, { sourcePath, key: `plugins[${JSON.stringify(identity)}]`, enabled: enabledValue(raw) });
  }
  return result;
}

function addConfiguredCodexPlugins(args: {
  context: ScanContext;
  sourcePath: string;
  plugins: Record<string, unknown>;
  bindings: Binding[];
  sourceKind: 'user' | 'repository';
  scope: 'native' | 'project';
  projectId: string | null;
}): void {
  for (const [identity, raw] of Object.entries(args.plugins)) {
    const plugin = object(raw);
    const config: PluginConfiguration = {
      sourcePath: args.sourcePath,
      key: `plugins[${JSON.stringify(identity)}]`,
      enabled: enabledValue(plugin),
    };
    const parts = pluginIdentityParts(identity);
    const parent = baseBinding({
      context: args.context, kind: 'plugin', name: parts?.plugin ?? identity, scope: args.scope,
      sourceKind: args.sourceKind === 'user' ? 'user' : 'repository', sourcePath: args.sourcePath,
      projectId: args.projectId, nativeKey: config.key, enabled: config.enabled,
      origin: 'configuration', pluginId: identity, ...(parts ? { marketplace: parts.marketplace } : {}),
      configurationSourcePath: config.sourcePath, configurationKey: config.key, configurationEnabled: config.enabled,
      cacheState: 'unknown',
      diagnostics: plugin ? (parts ? [] : ['插件身份不包含精确的 name@marketplace 组合。']) : ['插件配置不是静态表。'],
      readOnlyReason: 'Codex 插件开关不在受支持的独立 MCP 变更引擎范围内。',
    });
    args.bindings.push(parent);
    const servers = object(plugin?.mcp_servers);
    if (!servers) continue;
    for (const [serverName, rawServer] of Object.entries(servers).slice(0, 200)) {
      const state = pluginChildState(config.enabled, rawServer);
      args.bindings.push(baseBinding({
        context: args.context, kind: 'mcp', name: serverName, scope: args.scope, sourceKind: 'plugin',
        sourcePath: args.sourcePath, projectId: args.projectId,
        nativeKey: `${config.key}.mcp_servers.${serverName}`, parentId: parent.id,
        enabled: state.enabled, mcpConfig: object(rawServer), origin: 'configuration', pluginId: identity,
        ...(parts ? { marketplace: parts.marketplace } : {}),
        configurationSourcePath: config.sourcePath, configurationKey: `${config.key}.mcp_servers.${serverName}`,
        configurationEnabled: config.enabled, cacheState: 'unknown',
        diagnostics: state.diagnostics,
        readOnlyReason: '插件声明的 MCP 只读；只有独立的 Codex MCP 表可修改。',
      }));
    }
  }
}

const MAX_CODEX_PLUGIN_PACKAGES = 300;
const MAX_CODEX_PLUGIN_DIRECTORY_ENTRIES = 2400;
const MAX_PLUGIN_SKILLS = 100;
const MAX_PLUGIN_MCP_SERVERS = 200;

async function scanCodexPluginCache(args: {
  context: ScanContext;
  configuration: Map<string, PluginConfiguration>;
  markets: Map<string, CodexMarketEntry>;
  bindings: Binding[];
  diagnostics: string[];
}): Promise<Set<string>> {
  const configRoot = args.context.instance.configRoot;
  const cacheRoot = path.join(configRoot, 'plugins', 'cache');
  const represented = new Set<string>();
  if (!(await isSafePathWithin(configRoot, cacheRoot))) return represented;
  let packagesScanned = 0;
  let entriesScanned = 0;
  const readDirectories = async (directory: string): Promise<string[]> => {
    if (entriesScanned >= MAX_CODEX_PLUGIN_DIRECTORY_ENTRIES) return [];
    const entries = await directDirectories(directory, args.diagnostics, 'Codex plugin cache directory');
    const remaining = Math.max(0, MAX_CODEX_PLUGIN_DIRECTORY_ENTRIES - entriesScanned);
    entriesScanned += Math.min(entries.length, remaining);
    if (entries.length > remaining) args.diagnostics.push('Codex 插件缓存目录扫描达到条目上限。');
    return entries.slice(0, remaining);
  };
  for (const marketplaceDir of await readDirectories(cacheRoot)) {
    const marketplace = path.basename(marketplaceDir);
    if (marketplace.startsWith('.')) continue;
    if (!(await isSafePathWithin(configRoot, marketplaceDir))) continue;
    for (const pluginDir of await readDirectories(marketplaceDir)) {
      const directoryName = path.basename(pluginDir);
      if (directoryName.startsWith('.')) continue;
      if (!(await isSafePathWithin(configRoot, pluginDir))) continue;
      for (const versionDir of await readDirectories(pluginDir)) {
        if (++packagesScanned > MAX_CODEX_PLUGIN_PACKAGES) {
          args.diagnostics.push('Codex 插件缓存包扫描达到包数上限。');
          return represented;
        }
        if (!(await isSafePathWithin(configRoot, versionDir))) continue;
        const pkg = await readCodexPackage(configRoot, versionDir, args.diagnostics);
        if (!pkg) continue;
        const { manifestPath, manifest } = pkg;
        const identity = `${directoryName}@${marketplace}`;
        const manifestName = typeof manifest.name === 'string' ? manifest.name : null;
        const nameMismatch = manifestName !== null && manifestName !== directoryName;
        const config = nameMismatch ? undefined : args.configuration.get(identity);
        const version = path.basename(versionDir);
        const displayName = typeof manifest.name === 'string' && manifest.name.length <= 120 && !/[\r\n\0]/.test(manifest.name)
          ? manifest.name : directoryName;
        const parent = baseBinding({
          context: args.context, kind: 'plugin', name: displayName, scope: 'native', sourceKind: 'plugin',
          sourcePath: manifestPath, projectId: null, nativeKey: `cache:${marketplace}/${directoryName}/${version}`,
          identityPath: versionDir, enabled: config?.enabled ?? null,
          origin: 'cache', pluginId: identity, pluginVersion: version, marketplace,
          pluginIdentityVerified: manifestName === directoryName,
          ...(config ? { configurationSourcePath: config.sourcePath, configurationKey: config.key, configurationEnabled: config.enabled } : { configurationEnabled: null }),
          cacheState: 'present',
          diagnostics: [
            ...(nameMismatch ? ['插件 manifest 名称与缓存目录身份不一致，已撤销配置关联。'] : []),
            ...(!nameMismatch && !config ? ['该缓存版本在 config.toml 中没有精确匹配的已启用插件身份。'] : []),
          ],
          readOnlyReason: '缓存插件版本只读；无法从缓存内容推断当前运行版本。',
        });
        const installRecordPath = path.join(pluginDir, '.codex-remote-plugin-install.json');
        if (!nameMismatch && await isSafePathWithin(configRoot, installRecordPath) && await existsRegularFile(installRecordPath)) {
          const install = object(await safeMcpFile<unknown>(installRecordPath, args.diagnostics, 'Codex remote plugin install record'));
          if (install?.schema_version === 1 && typeof install.remote_plugin_id === 'string'
            && /^[A-Za-z0-9_-]{1,160}$/.test(install.remote_plugin_id) && parent.classification) {
            parent.classification.installationEvidence = {
              path: installRecordPath, scope: 'unknown',
              reason: '包目录有 schema_version=1 的远程安装记录；没有 scope 或选用版本字段，不能确认使用范围、当前缓存版本或启用状态。',
            };
          } else args.diagnostics.push('Codex 远程安装记录结构不受支持，未作为安装范围证据。');
        }
        args.bindings.push(parent);
        if (!nameMismatch) represented.add(identity);

        const provenance = parent.pluginIdentityVerified ? args.markets.get(identity)?.provenance : undefined;
        if (provenance) setPluginProvenance(parent, provenance);
        else parent.provenance = { kind: 'unknown', path: manifestPath, reason: '缓存包缺少可核对的市场来源。' };
        await scanCodexPluginComponents(args.context, configRoot, pkg, parent, config, args.bindings, args.diagnostics);
      }
    }
  }
  return represented;
}

function setPluginProvenance(binding: Binding, provenance: NonNullable<Binding['provenance']>) {
  binding.provenance = { ...provenance };
  if (provenance.kind === 'builtin') {
    binding.sourceKind = 'builtin';
    binding.builtinSourcePath = provenance.path;
  }
}

async function scanCodexPluginComponents(context: ScanContext, boundary: string, pkg: CodexPackage, parent: Binding,
  config: PluginConfiguration | undefined, bindings: Binding[], diagnostics: string[]) {
  const { directory, manifest, manifestPath, portable } = pkg;
  const overlay = object(object(manifest.extensions)?.['com.openai']);
  const declarations = portable ? './skills' : manifest.skills ?? './skills';
  const skillPaths = typeof declarations === 'string' ? [declarations]
    : Array.isArray(declarations) ? declarations.filter((value): value is string => typeof value === 'string').slice(0, 20) : [];
  if (!skillPaths.length && declarations !== undefined && !Array.isArray(declarations)) diagnostics.push('Codex 插件 Skills 声明结构不受支持。');
  const metadata = {
    context, parentId: parent.id, projectId: parent.projectId,
    ...(parent.pluginId ? { pluginId: parent.pluginId } : {}),
    ...(parent.pluginVersion ? { pluginVersion: parent.pluginVersion } : {}),
    ...(parent.marketplace ? { marketplace: parent.marketplace } : {}),
    ...(config ? { configurationSourcePath: config.sourcePath, configurationKey: config.key } : {}),
    configurationEnabled: config?.enabled ?? null, origin: parent.origin ?? 'filesystem', cacheState: parent.cacheState ?? 'unknown', diagnostics,
  };
  const seenSkillRoots = new Set<string>();
  for (const declaration of skillPaths) {
    const skillRoot = declaredPath(directory, declaration);
    if (!skillRoot) { diagnostics.push('Codex 插件 Skill 声明越界或不是包内相对路径。'); continue; }
    if (seenSkillRoots.has(skillRoot)) continue;
    seenSkillRoots.add(skillRoot);
    if (!(await isSafePathWithin(boundary, skillRoot))) {
      if (await existsDirectory(skillRoot)) diagnostics.push('Codex 插件 Skill 声明跨越符号链接或 junction，已跳过。');
      continue;
    }
    if (await existsRegularFile(path.join(skillRoot, 'SKILL.md')) || await existsRegularFile(path.join(skillRoot, 'skill.md'))) {
      bindings.push(...await scanSingleSkill({ directory: skillRoot, scope: parent.scope, ...metadata }));
    } else {
      const children = await scanSkillRoot({ root: skillRoot, scope: parent.scope, sourceKind: 'plugin', ...metadata });
      bindings.push(...children.slice(0, MAX_PLUGIN_SKILLS));
      if (children.length > MAX_PLUGIN_SKILLS) diagnostics.push('某个 Codex 插件 Skills 根超过子项上限。');
    }
  }

  const defaultMcp = portable ? './mcp.json' : './.mcp.json';
  const declaredMcp = overlay?.mcpServers ?? manifest.mcpServers ?? manifest.mcp_servers
    ?? (await existsRegularFile(path.join(directory, defaultMcp)) ? defaultMcp : undefined);
  let mcpSource = manifestPath;
  let serverValues: unknown = declaredMcp;
  if (typeof declaredMcp === 'string') {
    const mcpPath = declaredPath(directory, declaredMcp);
    serverValues = null;
    if (!mcpPath) diagnostics.push('Codex 插件 MCP 声明越界或不是包内相对路径。');
    else if (!(await isSafePathWithin(boundary, mcpPath))) {
      if (await existsRegularFile(mcpPath)) diagnostics.push('Codex 插件 MCP 声明跨越符号链接或 junction，已跳过。');
    } else {
      mcpSource = mcpPath;
      const mcpObject = object(await safeMcpFile(mcpPath, diagnostics, 'Codex 插件 MCP 清单'));
      serverValues = mcpObject?.mcpServers ?? mcpObject?.mcp_servers ?? mcpObject;
    }
  }
  const servers = object(serverValues);
  if (!servers) return;
  for (const [serverName, rawServer] of Object.entries(servers).slice(0, MAX_PLUGIN_MCP_SERVERS)) {
    const state = pluginChildState(config?.enabled ?? null, rawServer);
    bindings.push(baseBinding({
      ...metadata, kind: 'mcp', name: serverName, scope: parent.scope, sourceKind: 'plugin',
      sourcePath: mcpSource, nativeKey: parent.nativeKey + '.mcpServers.' + serverName,
      enabled: state.enabled, mcpTransport: mcpTransport(rawServer), mcpConfig: object(rawServer), diagnostics: state.diagnostics,
      readOnlyReason: '插件附带的 MCP 保持只读。',
    }));
  }
  if (Object.keys(servers).length > MAX_PLUGIN_MCP_SERVERS) diagnostics.push('某个 Codex 插件 MCP 清单超过子项上限。');
}

async function addCodexMarketPackages(context: ScanContext, markets: Map<string, CodexMarketEntry>,
  configuration: Map<string, PluginConfiguration>, bindings: Binding[], diagnostics: string[], projectId: string | null) {
  const directories = new Set<string>();
  for (const [identity, entry] of markets) {
    const pkg = entry.pkg;
    if (!pkg) continue;
    directories.add(pkg.directory);
    const config = configuration.get(identity);
    const parent = baseBinding({
      context, kind: 'plugin', name: entry.name, scope: projectId ? 'project' : 'native', sourceKind: 'plugin',
      projectId, sourcePath: pkg.manifestPath, nativeKey: 'market:' + identity, origin: 'filesystem',
      pluginId: identity, marketplace: entry.marketplace, pluginIdentityVerified: true, enabled: config?.enabled ?? null,
      ...(config ? { configurationSourcePath: config.sourcePath, configurationKey: config.key, configurationEnabled: config.enabled } : {}),
      readOnlyReason: '市场源代码只读。',
    });
    setPluginProvenance(parent, entry.provenance);
    if (!config) parent.configurationStateReason = '已找到市场源文件，当前没有对应的静态启用配置。';
    bindings.push(parent);
    await scanCodexPluginComponents(context, pkg.directory, pkg, parent, config, bindings, diagnostics);
  }
  return directories;
}

async function scanCodexProject(context: ScanContext, bindings: Binding[], diagnostics: string[], inspectedRoots: Set<string>,
  globalProvenance: Map<string, NonNullable<Binding['provenance']>>) {
  const project = context.project;
  if (!project) return;
  for (const root of [
    { directory: path.join(project.rootPath, '.agents', 'skills'), publicRoot: true },
    { directory: path.join(project.rootPath, '.codex', 'skills'), publicRoot: false },
  ]) {
    if (!(await isSafePathWithin(project.rootPath, root.directory))) {
      if (await existsDirectory(root.directory)) diagnostics.push('Codex 项目 Skill 根目录跨越符号链接或 junction，已跳过。');
      continue;
    }
    inspectedRoots.add(root.directory);
    bindings.push(...await scanSkillRoot({ root: root.directory, context, scope: 'project', sourceKind: 'repository',
      projectId: project.id, origin: 'filesystem', diagnostics,
      ...(root.publicRoot ? { location: { category: 'project', rootPath: root.directory, evidencePath: root.directory,
        reason: '适配器扫描的项目 .agents/skills 共享目录。' } } : {}),
    }));
  }
  const projectConfigPath = path.join(project.rootPath, '.codex', 'config.toml');
  const projectConfigPathSafe = !(await existsRegularFile(projectConfigPath)) || await isSafePathWithin(project.rootPath, projectConfigPath);
  if (!projectConfigPathSafe) {
    diagnostics.push('Codex 项目 config.toml 跨越符号链接或 junction，已跳过。');
  } else {
    const projectParsed = await safeTomlFile(projectConfigPath, diagnostics, 'Codex project config.toml', (text) => {
      if (/\r(?!\n)/.test(text)) throw new Error('unsupported-line-ending');
      return TOML.parse(text.replace(/\r\n/g, '\n')) as Record<string, unknown>;
    });
    const projectConfig = projectParsed.value;
    const projectMarkets = await readCodexMarketplaces(context, projectConfig, diagnostics, true, inspectedRoots);
    await addCodexMarketPackages(context, projectMarkets, codexPluginConfigurations(projectConfig, projectConfigPath), bindings, diagnostics, project.id);
    if (projectConfig) {
      await readCodexSkillOverrides(bindings, projectConfig, projectConfigPath, project.id);
      const projectServers = object(projectConfig.mcp_servers);
      if (projectServers) {
        for (const [serverName, raw] of Object.entries(projectServers)) {
          const server = object(raw);
          const enabled = server && server.enabled === undefined ? true : typeof server?.enabled === 'boolean' ? server.enabled : null;
          const notes = server?.enabled === undefined ? ['Codex 将缺失的 enabled 字段默认视为启用。'] : [];
          bindings.push(baseBinding({
            context, kind: 'mcp', name: serverName, scope: 'project', sourceKind: 'repository',
            sourcePath: projectConfigPath, projectId: project.id, nativeKey: `mcp_servers.${serverName}`, enabled,
            origin: 'configuration', configurationSourcePath: projectConfigPath,
            configurationKey: `mcp_servers.${serverName}`, configurationEnabled: enabled,
            mcpTransport: mcpTransport(server), mcpConfig: server,
            diagnostics: notes, readOnlyReason: '项目级 Codex MCP 配置在本轮为只读。',
          }));
        }
      }
      const projectPlugins = object(projectConfig.plugins);
      if (projectPlugins) addConfiguredCodexPlugins({
        context, sourcePath: projectConfigPath, plugins: projectPlugins, bindings,
        sourceKind: 'repository', scope: 'project', projectId: project.id,
      });
    }
    for (const binding of bindings) {
      if (binding.projectId !== project.id || binding.kind !== 'plugin' || binding.origin !== 'configuration' || !binding.pluginId) continue;
      const source = projectMarkets.get(binding.pluginId)?.provenance ?? globalProvenance.get(binding.pluginId);
      if (source) setPluginProvenance(binding, source);
      else binding.provenance = { kind: 'unknown', path: binding.sourcePath, reason: '配置引用缺少可核对的市场来源。' };
    }
  }
}

export const codexAdapter: AgentAdapter = {
  id: 'codex',
  name: 'Codex',
  info: {
    id: 'codex', name: 'Codex', description: 'Codex 本地资源发现、有限配置扫描及受限用户配置开关。',
    supportedKinds: ['skill', 'plugin', 'mcp'],
    writeSupport: ['experimental: default supported independent user MCP switches; explicit read-only respected', 'Codex 0.159.2/win32: user config-root Skill overrides and configured local marketplace plugin toggles'],
  },
  async discover({ homeDir, env }): Promise<AgentInstance[]> {
    const root = expandPath(env.CODEX_HOME || path.join(homeDir, '.codex'), homeDir);
    const executable = await findExecutable(env, ['codex']);
    const hasConfig = await existsRegularFile(path.join(root, 'config.toml'));
    const hasSkills = await existsDirectory(path.join(homeDir, '.agents', 'skills')) || await existsDirectory(path.join(root, 'skills'));
    if (!hasConfig && !hasSkills && !executable) return [];
    const found = instance({ agentId: 'codex', name: 'Codex', configRoot: root, executable, userHomeDir: homeDir });
    return [found];
  },
  async scan(context: ScanContext): Promise<ScanReport> {
    const { instance: agent } = context;
    const bindings: Binding[] = [];
    const diagnostics: string[] = [];
    const inspectedRoots = new Set<string>();
    if (context.globalScan && context.project) {
      const globalBindings = structuredClone(context.globalScan.bindings);
      const provenance = new Map<string, NonNullable<Binding['provenance']>>();
      for (const binding of globalBindings) {
        if (binding.kind === 'plugin' && binding.pluginId && binding.provenance && binding.provenance.kind !== 'unknown') {
          provenance.set(binding.pluginId, binding.provenance);
        }
      }
      await scanCodexProject(context, globalBindings, diagnostics, inspectedRoots, provenance);
      return { ...await report(globalBindings, diagnostics), roots: [...(context.globalScan.roots ?? []), ...inspectedRoots] };
    }
    if (await existsDirectory(agent.configRoot)) inspectedRoots.add(agent.configRoot);
    const configPath = path.join(agent.configRoot, 'config.toml');
    const configPathSafe = !(await existsRegularFile(configPath)) || await isSafePathWithin(agent.configRoot, configPath);
    if (!configPathSafe) {
      diagnostics.push('Codex config.toml 跨越符号链接或 junction，已跳过。');
    }
    const parsed = configPathSafe ? await safeTomlFile(configPath, diagnostics, 'Codex config.toml', (text) => {
      if (/\r(?!\n)/.test(text)) throw new Error('unsupported-line-ending');
      return TOML.parse(text.replace(/\r\n/g, '\n')) as Record<string, unknown>;
    }) : { value: null, text: null };
    const config = parsed.value;
    const pluginConfigurations = codexPluginConfigurations(config, configPath);
    const markets = await readCodexMarketplaces(context, config, diagnostics, false, inspectedRoots);

    if (config) {
      const standalone = object(config.mcp_servers);
      if (standalone) {
        const writableInstance = agent.writable;
        for (const [serverName, raw] of Object.entries(standalone)) {
          const server = object(raw);
          const state = server && server.enabled === undefined ? true : typeof server?.enabled === 'boolean' ? server.enabled : null;
          const transport = mcpTransport(server);
          const tableCount = parsed.text ? countCodexServerTables(parsed.text, serverName) : 0;
          const enabledFieldIsSupported = !server || server.enabled === undefined || typeof server.enabled === 'boolean';
          const supported = tableCount === 1 && server !== null && enabledFieldIsSupported;
          const writable = writableInstance && supported;
          const reasons: string[] = [];
          if (server?.enabled === undefined) reasons.push('Codex 将缺失的 enabled 字段默认视为启用。');
          else if (server && typeof server.enabled !== 'boolean') reasons.push('enabled 字段不是 TOML 布尔值。');
          if (tableCount !== 1) reasons.push('目标表重复或无法安全定位其语法。');
          if (transport !== 'stdio') reasons.push('原生写入证据仅适用于独立 STDIO MCP 条目。');
          if (writableInstance && supported) reasons.push('实验性写入授权适用于结构受支持的独立用户级 MCP（含 HTTP 与未知传输）；原生证据仍限于已验收的 STDIO 范围，客户端运行状态未观察。');
          bindings.push(baseBinding({
            context, kind: 'mcp', name: serverName, scope: 'native', sourceKind: 'user',
            sourcePath: configPath, projectId: null, nativeKey: `mcp_servers.${serverName}`, enabled: state,
            origin: 'configuration', configurationSourcePath: configPath, configurationKey: `mcp_servers.${serverName}`,
            configurationEnabled: state,
            mcpTransport: transport, mcpConfig: server,
            writable,
            readOnlyReason: writable ? null : !writableInstance
              ? '此实例已设为只读。'
              : 'TOML 目标表无法唯一定位。',
            diagnostics: reasons,
          }));
        }
      }
      const plugins = object(config.plugins);
      const cacheIdentities = await scanCodexPluginCache({ context, configuration: pluginConfigurations, markets, bindings, diagnostics });
      if (plugins) {
        const configOnly = Object.fromEntries(Object.entries(plugins).filter(([identity, raw]) =>
          !cacheIdentities.has(identity) || Boolean(object(raw)?.mcp_servers),
        ));
        addConfiguredCodexPlugins({
          context, sourcePath: configPath, plugins: configOnly, bindings, sourceKind: 'user', scope: 'native', projectId: null,
        });
      }
    } else {
      await scanCodexPluginCache({ context, configuration: pluginConfigurations, markets, bindings, diagnostics });
    }

    const userHome = agent.userHomeDir ?? path.dirname(agent.configRoot);
    const roots: Array<{ root: string; boundary: string; scope: 'user-global'; source: 'user' | 'builtin' }> = [
      { root: path.join(userHome, '.agents', 'skills'), boundary: userHome, scope: 'user-global', source: 'user' },
      { root: path.join(agent.configRoot, 'skills'), boundary: agent.configRoot, scope: 'user-global', source: 'user' },
      { root: path.join(agent.configRoot, 'skills', '.system'), boundary: agent.configRoot, scope: 'user-global', source: 'builtin' },
    ];
    for (const root of roots) {
      if (!(await isSafePathWithin(root.boundary, root.root))) {
        if (await existsDirectory(root.root)) diagnostics.push('Codex Skill 根目录跨越符号链接或 junction，已跳过。');
        continue;
      }
      inspectedRoots.add(root.root);
      bindings.push(...await scanSkillRoot({
        root: root.root, context, scope: root.scope, sourceKind: root.source,
        ...(root.root === path.join(userHome, '.agents', 'skills') ? {
          location: {
            category: 'user-global' as const,
            rootPath: root.root, evidencePath: root.root,
            reason: '适配器明确扫描的 .agents/skills 用户或项目资源库；不是 Agent 独占目录，也不单独证明多个 Agent 共用。',
          },
        } : {}),
        projectId: null,
        origin: 'filesystem', diagnostics,
      }));
    }


    const marketDirectories = await addCodexMarketPackages(context, markets, pluginConfigurations, bindings, diagnostics, null);
    for (const binding of bindings) {
      if (binding.kind !== 'plugin' || binding.origin !== 'configuration' || !binding.pluginId) continue;
      const source = markets.get(binding.pluginId);
      if (source) setPluginProvenance(binding, source.provenance);
      else binding.provenance = { kind: 'unknown', path: binding.sourcePath, reason: '配置引用缺少可核对的市场来源。' };
    }
    for (const pluginDir of await directDirectories(path.join(agent.configRoot, 'plugins'), diagnostics, 'Codex plugin directory')) {
      const pluginName = path.basename(pluginDir);
      // These are infrastructure containers, not plugin packages.
      if (['cache', 'data', 'marketplaces'].includes(pluginName) || pluginName.startsWith('.')) continue;
      if (marketDirectories.has(pluginDir) || !(await isSafePathWithin(agent.configRoot, pluginDir))) continue;
      const pkg = await readCodexPackage(agent.configRoot, pluginDir, diagnostics);
      const parent = baseBinding({
        context, kind: 'plugin', name: pluginName, scope: 'native', sourceKind: 'plugin', sourcePath: pluginDir,
        projectId: null, nativeKey: `plugin-dir:${path.resolve(pluginDir)}`, origin: 'filesystem', cacheState: 'unknown',
        readOnlyReason: '本适配器不修改文件系统插件的启用状态。',
      });
      parent.provenance = { kind: 'local', path: pkg?.manifestPath ?? pluginDir, reason: '从用户插件目录发现的本地资源。' };
      if (pkg) {
        bindings.push(parent);
        await scanCodexPluginComponents(context, agent.configRoot, pkg, parent, undefined, bindings, diagnostics);
        continue;
      }
      const skillsRoot = path.join(pluginDir, 'skills');
      const bundledSkills = await isSafePathWithin(agent.configRoot, skillsRoot) ? await scanSkillRoot({
        root: skillsRoot, context, scope: 'native', sourceKind: 'plugin', parentId: parent.id, diagnostics,
        projectId: null, origin: 'filesystem',
      }) : [];
      if (bundledSkills.length) bindings.push(parent, ...bundledSkills);
    }
    await readCodexSkillOverrides(bindings, config, configPath, null);
    for (const binding of bindings) {
      if (binding.parentId !== null || binding.projectId !== null) continue;
      let target: CodexToggleTarget | undefined;
      if (binding.kind === 'skill' && binding.scope === 'user-global' && binding.sourceKind === 'user') {
        const configSkillRoot = path.join(agent.configRoot, 'skills');
        const groupedSkill = roots.some(root => isWithin(root.root, binding.sourcePath)
          && path.dirname(binding.sourcePath) !== root.root);
        const manifest = path.join(binding.sourcePath, 'SKILL.md');
        if (path.dirname(binding.sourcePath) === configSkillRoot
          && await existsRegularFile(manifest) && await isSafePathWithin(agent.configRoot, manifest)) {
          target = { kind: 'skill', path: manifest };
          binding.controlScope = 'user-config-skill';
        } else if (!groupedSkill) {
          binding.readOnlyReason = '初期仅验证配置根 skills 内的独立 SKILL.md；共享目录、项目和内置 Skill 保持只读。';
        }
      }
      if (binding.kind === 'plugin' && binding.origin === 'cache' && binding.pluginId && binding.configurationSourcePath === configPath) {
        const parts = pluginIdentityParts(binding.pluginId);
        const market = parts ? object(object(config?.marketplaces)?.[parts.marketplace]) : null;
        if (market?.source_type === 'local' && typeof market.source === 'string' && path.isAbsolute(market.source) && typeof pluginConfigurations.get(binding.pluginId)?.enabled === 'boolean') {
          target = { kind: 'plugin', id: binding.pluginId };
          binding.controlScope = 'local-marketplace-plugin';
        } else binding.readOnlyReason = '初期仅验证已配置的本地市场插件整体开关；远程市场、未登记缓存和未知状态保持只读。';
      }
      if (!target) continue;
      binding.configurationSourcePath = configPath;
      binding.configurationKey = target.kind === 'skill' ? `skills.config[path=${JSON.stringify(target.path)}]` : `plugins[${JSON.stringify(target.id)}]`;
      let structurallySupported = false;
      try {
        if (parsed.text === null) throw new Error('missing-config');
        const check = editCodexEnabled(parsed.text, binding.name, binding.enabled ?? true, target);
        binding.enabled = check.previousEnabled;
        binding.configurationEnabled = check.previousEnabled;
        structurallySupported = true;
      } catch { binding.enabled = null; binding.configurationEnabled = null; }
      const verifiedVersion = agent.versionEvidence?.signature === 'codex-cli-version' && agent.versionEvidence.version === '0.159.2' && agent.versionEvidence.platform === 'win32';
      binding.writable = agent.discovery !== 'demo' && agent.writable && verifiedVersion && structurallySupported;
      binding.readOnlyReason = binding.writable ? null : !structurallySupported
        ? '配置缺失或目标覆盖不能唯一安全定位；不创建文件或改写未知结构。'
        : !verifiedVersion ? '此开关仅验收 Codex CLI 0.159.2 / Windows；请检查版本，其他版本保持只读。'
        : '此实例已设为只读。';
      binding.diagnostics.push(target.kind === 'skill'
        ? '仅修改该 Codex 实例的按路径覆盖；Skill 原文保持不变。配置读取状态不代表当前会话已加载，变更后重启 Codex。'
        : '修改插件身份的整体开关，影响该身份全部缓存版本的 Skill/MCP/其他组件；不修改缓存，当前会话运行状态未知。');
    }
    await scanCodexProject(context, bindings, diagnostics, inspectedRoots, new Map([...markets].map(([id, entry]) => [id, entry.provenance])));
    return { ...await report(bindings, diagnostics), roots: [...inspectedRoots] };
  },
};

function countCodexServerTables(text: string, serverName: string): number {
  // This is a locator confidence check only; @iarna/toml has already validated syntax.
  // The editor performs token-aware section location before allowing a write.
  const header = /^\s*\[mcp_servers\.(?:"((?:[^"\\]|\\.)*)"|'([^']*)'|([A-Za-z0-9_-]+))\]\s*(?:#.*)?$/gm;
  let count = 0;
  for (const match of text.matchAll(header)) {
    let parsedName = match[2] ?? match[3];
    if (match[1] !== undefined) {
      try { parsedName = JSON.parse(`"${match[1]}"`) as string; } catch { continue; }
    }
    if (parsedName === serverName) count += 1;
  }
  return count;
}
