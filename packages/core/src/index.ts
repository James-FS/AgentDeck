import { SkillSourceSchema, BindingChangeSetSchema } from '@agentdeck/contracts';
import { createHash, randomUUID } from 'node:crypto';
import { mkdir, writeFile, access, mkdtemp, rm, stat, realpath } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import type {
  AdapterInfo, AgentAdapter, AgentId, AgentInstance, Binding, BindingChangeSet, Catalog, ClientCompatibilityReport, SkillSource,
  ClientVersionEvidence, CompatibilityReport, ExecutableIdentity, Project, ScanOutcome, ScanReport,
} from '@agentdeck/contracts';
import {
  inspectExecutable, parseRecognizedVersion, resolvePathExecutable, runVersionCommand, sameExecutable,
  VERSION_CHECK_MAX_OUTPUT_BYTES, VERSION_CHECK_TIMEOUT_MS,
  type ExecutableResolver, type VersionCheckRunner,
} from './version-check.js';
import { buildCapabilityEvidence } from './compatibility.js';
import { classifyCatalog } from './classification.js';
import { clearSkillSourceCache, scanSkillSource, skillSourceId } from './skill-sources.js';
export { readSkillDetails } from './skill-details.js';
export { scanSkillSource, skillSourceId } from './skill-sources.js';

type RegisterInstanceInput = { agentId: string; name?: string; configRoot: string; writable?: boolean };
type RegisterProjectInput = { name?: string; rootPath: string };
type ScanInput = { discover?: boolean; instanceId?: string; projectId?: string; scanRegisteredProjects?: boolean; discoveryContext?: { homeDir: string; env: NodeJS.ProcessEnv } };

export interface ManagerOptions {
  store: ManagerStore;
  adapters: AgentAdapter[];
  homeDir: string;
  demoDir?: string;
  env?: NodeJS.ProcessEnv;
  isolationRoot?: string;
  executableResolver?: ExecutableResolver;
  versionRunner?: VersionCheckRunner;
  platform?: NodeJS.Platform;
  now?: () => Date;
  skillSourceScanner?: typeof scanSkillSource;
}

export interface ManagerStore {
  catalog(): Catalog;
  listInstances(): AgentInstance[];
  listProjects(): Project[];
  listBindings(instanceId: string): Binding[];
  getMetadata(key: string): string | null;
  setMetadata(key: string, value: string): void;
  putInstance(value: AgentInstance): void;
  getInstance(id: string): AgentInstance | null;
  putProject(value: Project): void;
  getProject(id: string): Project | null;
  transaction(write: () => void): void;
  replaceBindings(instanceId: string, values: Binding[]): void;
}

export class ManagerService {
  readonly store: ManagerStore;
  readonly adapters: AgentAdapter[];
  readonly homeDir: string;
  readonly demoDir: string;
  readonly env: NodeJS.ProcessEnv;
  readonly isolationRoot: string;
  readonly executableResolver: ExecutableResolver;
  readonly versionRunner: VersionCheckRunner;
  readonly platform: NodeJS.Platform;
  private readonly now: () => Date;
  private readonly skillSourceScanner: typeof scanSkillSource;
  private readonly skillSourceGenerations = new Map<string, number>();
  private readonly skillSourceScans = new Map<string, Promise<SkillSource>>();

  constructor(options: ManagerOptions) {
    this.store = options.store;
    this.adapters = options.adapters;
    this.homeDir = path.resolve(options.homeDir);
    this.demoDir = path.resolve(options.demoDir ?? (process.env.AGENTDECK_HOME ? path.join(process.env.AGENTDECK_HOME, 'demo') : path.join(process.cwd(), 'work', 'demo')));
    this.env = options.env ?? process.env;
    this.isolationRoot = path.resolve(options.isolationRoot ?? path.join(os.tmpdir(), `agentdeck-version-checks-${process.pid}`));
    this.executableResolver = options.executableResolver ?? resolvePathExecutable;
    this.versionRunner = options.versionRunner ?? runVersionCommand;
    this.platform = options.platform ?? process.platform;
    this.now = options.now ?? (() => new Date());
    this.skillSourceScanner = options.skillSourceScanner ?? scanSkillSource;
  }

  catalog(): Catalog {
    const catalog = this.store.catalog();
    catalog.skillSources = this.readSkillSources();
    return classifyCatalog(catalog);
  }

  private readSkillSources(): SkillSource[] {
    const storedSources = this.store.getMetadata('skillSources');
    if (storedSources === null) return [];
    const sources = JSON.parse(storedSources);
    SkillSourceSchema.array().parse(sources);
    return sources;
  }
  private writeSkillSources(sources: SkillSource[]): void { this.store.setMetadata('skillSources', JSON.stringify(sources)); }
  private bumpSkillSourceGeneration(id: string): number {
    const next = (this.skillSourceGenerations.get(id) ?? 0) + 1;
    this.skillSourceGenerations.set(id, next);
    return next;
  }

  async registerSkillSource(input: { path: string; mode?: 'quick' | 'deep'; followLinks?: boolean }): Promise<SkillSource> {
    const resolved = path.resolve(input.path);
    const sources = this.readSkillSources();
    const id = skillSourceId(resolved);
    const prior = sources.find(item => item.id === id);
    this.bumpSkillSourceGeneration(id);
    const source: SkillSource = { id, path: resolved, mode: input.mode ?? 'quick', followLinks: input.followLinks ?? false,
      watchEnabled: prior?.watchEnabled ?? false, watchStatus: prior?.watchEnabled ? 'error' : 'disabled', watchError: null,
      scannedAt: prior?.mode === (input.mode ?? 'quick') && prior.followLinks === (input.followLinks ?? false) ? prior.scannedAt : null,
      report: prior?.mode === (input.mode ?? 'quick') && prior.followLinks === (input.followLinks ?? false) ? prior.report : null };
    const next = [...sources.filter(item => item.id !== id), source];
    this.writeSkillSources(next);
    return this.scanRegisteredSkillSource(id);
  }

  async scanRegisteredSkillSource(id: string, options: { force?: boolean; expectedRootRealPath?: string } = {}): Promise<SkillSource> {
    const pending = this.skillSourceScans.get(id);
    if (pending) {
      await pending;
      // A watcher event that arrived during a scan must trigger one follow-up pass.
      return this.scanRegisteredSkillSource(id, options);
    }
    const task = this.performSkillSourceScan(id, options);
    this.skillSourceScans.set(id, task);
    try { return await task; } finally { if (this.skillSourceScans.get(id) === task) this.skillSourceScans.delete(id); }
  }

  private async performSkillSourceScan(id: string, options: { force?: boolean; expectedRootRealPath?: string }): Promise<SkillSource> {
    const sources = this.readSkillSources();
    const source = sources.find(item => item.id === id);
    if (!source) throw new ManagerError(404, 'SKILL_SOURCE_NOT_FOUND', '所选资源入口未登记。');
    const generation = this.bumpSkillSourceGeneration(id);
    const report = await this.skillSourceScanner(source, options);
    const scannedAt = this.now().toISOString();
    const baseline = source.fingerprints === undefined;
    let changes = source.changes ?? null;
    let nextFingerprints: Record<string, { hash: string; status: 'recognized' | 'candidate' }> = Object.fromEntries(
      Object.entries(source.fingerprints ?? {}).map(([key, value]) => [key, typeof value === 'string' ? { hash: value, status: 'recognized' as const } : value]),
    );
    if (report.status !== 'failed' && (!report.diagnostics.length || report.status === 'partial')) {
      const current = new Map<string, { hash: string; status: 'recognized' | 'candidate' }>();
      const fingerprint = async (root: string, finding: { logicalPath: string; actualPath: string; status: string; contentHash?: string }): Promise<string | null> => {
        if (finding.status !== 'recognized' && finding.status !== 'candidate') return null;
        try {
          const actualRoot = await realpath(root);
          const manifest = await realpath(finding.logicalPath);
          const rel = path.relative(actualRoot, manifest);
          if (rel === '..' || rel.startsWith(`..${path.sep}`) || path.isAbsolute(rel)) return null;
          const info = await stat(manifest);
          if (!info.isFile()) return null;
          return finding.contentHash ?? 'unhashed-existing-manifest';
        } catch { return null; }
      };
      for (const finding of report.findings) {
        const hash = await fingerprint(source.path, finding);
        if (hash) {
          const resolved = path.resolve(finding.logicalPath);
          current.set(process.platform === 'win32' ? resolved.toLocaleLowerCase('en-US') : resolved, { hash, status: finding.status as 'recognized' | 'candidate' });
        }
      }
      const prior = new Map<string, { hash: string; status: 'recognized' | 'candidate' }>();
      for (const [key, value] of Object.entries(source.fingerprints ?? {})) {
        prior.set(key, typeof value === 'string' ? { hash: value, status: 'recognized' } : value);
      }
      const added = [...current.keys()].filter(key => !prior.has(key)).slice(0, 100);
      const modified = [...current.keys()].filter(key => prior.has(key)
        && (current.get(key)?.hash !== prior.get(key)?.hash || current.get(key)?.status !== prior.get(key)?.status)).slice(0, 100);
      const removed = report.status === 'complete' && !report.diagnostics.length ? [...prior.keys()].filter(key => !current.has(key)).slice(0, 100) : [];
      nextFingerprints = report.status === 'complete' && !report.diagnostics.length
        ? Object.fromEntries(current)
        : Object.fromEntries([...prior, ...current]);
      if (Object.keys(nextFingerprints).length > 5_000) nextFingerprints = Object.fromEntries(Object.entries(nextFingerprints).slice(-5_000));
      changes = { scannedAt, baseline, truncated: added.length + modified.length + removed.length >= 100,
        added: baseline ? [] : added, modified: baseline ? [] : modified, removed: baseline ? [] : removed };
    }
    const updated: SkillSource = { ...source, scannedAt, report, changes, fingerprints: nextFingerprints };
    const currentSources = this.readSkillSources();
    const current = currentSources.find(item => item.id === id);
    if (!current) throw new ManagerError(404, 'SKILL_SOURCE_NOT_FOUND', '扫描期间该资源入口已被移除。');
    if (this.skillSourceGenerations.get(id) !== generation
      || current.path !== source.path || current.mode !== source.mode || current.followLinks !== source.followLinks) return current;
    const committed: SkillSource = { ...updated,
      ...(current.watchEnabled === undefined ? {} : { watchEnabled: current.watchEnabled }),
      ...(current.watchStatus === undefined ? {} : { watchStatus: current.watchStatus }),
      ...(current.watchError === undefined ? {} : { watchError: current.watchError }) };
    this.writeSkillSources([...currentSources.filter(item => item.id !== id), committed]);
    return committed;
  }

  removeSkillSource(id: string): void {
    this.bumpSkillSourceGeneration(id);
    clearSkillSourceCache(id);
    const sources = this.readSkillSources();
    this.writeSkillSources(sources.filter(item => item.id !== id));
  }
  updateSkillSource(id: string, update: Partial<Pick<SkillSource, 'watchEnabled' | 'watchStatus' | 'watchError'>>): SkillSource {
    const sources = this.readSkillSources();
    const current = sources.find(item => item.id === id);
    if (!current) throw new ManagerError(404, 'SKILL_SOURCE_NOT_FOUND', '所选资源入口未登记。');
    if (update.watchEnabled !== undefined && update.watchEnabled !== current.watchEnabled) this.bumpSkillSourceGeneration(id);
    const next = { ...current, ...update };
    this.writeSkillSources(sources.map(item => item.id === id ? next : item));
    return next;
  }
  adapterInfos(): AdapterInfo[] { return this.adapters.map(adapter => adapter.info); }

  async compatibilityReport(): Promise<CompatibilityReport> {
    const generatedAt = this.now().toISOString();
    const instances = this.store.listInstances();
    const clients: ClientCompatibilityReport[] = [];
    for (const adapter of this.adapters) {
      const registered = instances.filter(instance => instance.agentId === adapter.id);
      if (registered.length === 0) {
        const knownAgent = isAgentId(adapter.id);
        const agentId = adapter.id as AgentId;
        const configRoot = knownAgent ? this.defaultConfigRoot(agentId) : null;
        const candidate = knownAgent ? await this.currentExecutable(agentId, generatedAt) : null;
        const configurationState = configRoot && await directoryExists(configRoot) ? 'present' : 'missing';
        const status = candidate ? 'executable-unverified' : configurationState === 'present' ? 'configuration-only' : 'not-found';
        clients.push({
          id: stableId('compatibility', `${agentId}\0unregistered`), agentId, agentName: adapter.info.name,
          instanceId: null, instanceName: null, configRoot, status, configurationState,
          executableCandidate: candidate, versionEvidence: null, checkedAt: null,
          capabilities: buildCapabilityEvidence({ agentId, versionEvidence: null, optedInCodexWrite: false }),
          diagnostics: [
            ...(candidate ? ['存在 PATH 可执行候选；尚未检查出已识别的客户端版本。这不证明官方安装。'] : []),
            ...(configurationState === 'present' && !candidate ? ['The configuration directory exists, but no PATH executable candidate was found.'] : []),
          ],
        });
        continue;
      }
      for (const instance of registered) clients.push(await this.clientCompatibility(adapter.info.name, instance, generatedAt));
    }
    return { generatedAt, clients };
  }

  async checkVersion(instanceId: string): Promise<CompatibilityReport> {
    const instance = this.store.getInstance(instanceId);
    if (!instance) throw new ManagerError(404, 'INSTANCE_NOT_FOUND', '所选 Agent 实例未登记。');
    if (instance.discovery === 'demo') {
      const diagnostics = instance.diagnostics.filter(item => !item.startsWith('版本检查：'));
      diagnostics.push('版本检查：隔离演示实例不探测主机可执行文件。');
      this.store.putInstance({ ...instance, version: null, executable: null, versionEvidence: null, diagnostics });
      return this.compatibilityReport();
    }
    const agentId = instance.agentId as AgentId;
    const checkedAt = this.now().toISOString();
    let candidate: ExecutableIdentity | null = null;
    let versionEvidence: ClientVersionEvidence | null = null;
    let message: string | null = null;
    try {
      if (!isAgentId(instance.agentId)) throw new Error('unsupported-client');
      const executable = await this.executableResolver(agentId, this.env);
      candidate = executable ? await inspectExecutable(executable, checkedAt) : null;
      if (!candidate) {
        message = '版本检查：服务 PATH 上未发现可执行候选。';
      } else if (agentId !== 'codex' && agentId !== 'claude-code') {
        message = '版本检查：该客户端没有已验证的版本检查命令。';
      } else {
        const isolated = await this.createIsolatedVersionEnvironment(agentId, instanceId);
        try {
          const output = await this.versionRunner({
            executable: candidate.path, args: ['--version'], cwd: isolated.cwd, env: isolated.env,
            timeoutMs: VERSION_CHECK_TIMEOUT_MS, maxOutputBytes: VERSION_CHECK_MAX_OUTPUT_BYTES,
          });
          const parsed = output.exitCode === 0 ? parseRecognizedVersion(agentId, output.stdout) : null;
          if (!parsed) {
            message = '版本检查：输出未匹配已识别的 CLI 版本签名。';
          } else {
            versionEvidence = { ...parsed, executable: candidate, platform: this.platform, checkedAt };
          }
        } catch {
          message = '版本检查：隔离版本命令失败、超时或超出输出上限。';
        } finally {
          await rm(isolated.directory, { recursive: true, force: true }).catch(() => undefined);
        }
      }
    } catch {
      message = '版本检查：服务无法解析或检查 PATH 可执行候选。';
    }
    const confirmedCandidate = candidate ? await inspectExecutable(candidate.path, checkedAt) : null;
    const confirmedEvidence = versionEvidence && sameExecutable(candidate, confirmedCandidate) ? versionEvidence : null;
    if (versionEvidence && !confirmedEvidence) message = '版本检查：检查期间可执行文件发生变化，已丢弃存储的版本证据。';
    const latestInstance = this.store.getInstance(instanceId) ?? instance;
    const diagnostics = latestInstance.diagnostics.filter(item => !item.startsWith('版本检查：'));
    if (message) diagnostics.push(message);
    this.store.putInstance({
      ...latestInstance,
      executable: confirmedCandidate?.path ?? null,
      version: confirmedEvidence?.version ?? null,
      versionEvidence: confirmedEvidence,
      checkedAt,
      diagnostics,
    });
    return this.compatibilityReport();
  }

  private async clientCompatibility(agentName: string, original: AgentInstance, generatedAt: string): Promise<ClientCompatibilityReport> {
    const instance = original.discovery === 'demo'
      ? await this.clearDemoVersionObservation(original, generatedAt)
      : isAgentId(original.agentId) ? await this.refreshExecutableObservation(original, generatedAt) : original;
    const configurationState = await directoryExists(instance.configRoot) ? 'present' : 'missing';
    const candidate = instance.discovery === 'demo' || !isAgentId(instance.agentId) || !instance.executable ? null : await inspectExecutable(instance.executable, generatedAt);
    const versionEvidence = isAgentId(instance.agentId) && validVersionEvidence(instance.versionEvidence, instance.agentId)
      && sameExecutable(instance.versionEvidence.executable, candidate) ? instance.versionEvidence : null;
    const status = instance.discovery === 'demo' ? 'demo'
      : versionEvidence ? 'verified-client'
        : candidate ? 'executable-unverified'
          : configurationState === 'present' ? 'configuration-only' : 'not-found';
    const diagnostics = [
      ...instance.diagnostics,
      ...(status === 'verified-client' ? ['已识别精确的 CLI 版本输出签名；这不验证发行方身份、桌面应用安装或资源运行状态。'] : []),
      ...(status === 'executable-unverified' ? ['存在 PATH 可执行候选，但其 CLI 版本输出未识别。这不证明官方安装。'] : []),
      ...(status === 'configuration-only' ? ['配置根是目录，但 PATH 上未发现可执行候选。'] : []),
    ];
    if (instance.versionEvidence && !versionEvidence) {
      const latest = this.store.getInstance(instance.id) ?? instance;
      if (sameVersionEvidence(latest.versionEvidence, instance.versionEvidence)) {
        this.store.putInstance({ ...latest, version: null, versionEvidence: null });
      }
    }
    const refreshed = this.store.getInstance(instance.id) ?? instance;
    const refreshedEvidence = isAgentId(refreshed.agentId) && validVersionEvidence(refreshed.versionEvidence, refreshed.agentId)
      && sameExecutable(refreshed.versionEvidence.executable, candidate) ? refreshed.versionEvidence : null;
    return {
    id: stableId('compatibility', `${refreshed.agentId}\0${refreshed.id}`),
      agentId: refreshed.agentId as AgentId, agentName, instanceId: refreshed.id, instanceName: refreshed.name,
      configRoot: refreshed.configRoot, status: refreshed.discovery === 'demo' ? 'demo' : refreshedEvidence ? 'verified-client'
        : candidate ? 'executable-unverified' : configurationState === 'present' ? 'configuration-only' : 'not-found',
      configurationState, executableCandidate: candidate,
      versionEvidence: refreshedEvidence, checkedAt: refreshedEvidence?.checkedAt ?? refreshed.checkedAt ?? null,
      capabilities: isAgentId(refreshed.agentId) ? buildCapabilityEvidence({
        agentId: refreshed.agentId, versionEvidence: refreshedEvidence,
        optedInCodexWrite: refreshed.agentId === 'codex' && refreshed.discovery !== 'demo' && refreshed.writable,
        optedInZCodeWrite: refreshed.agentId === 'zcode' && refreshed.discovery !== 'demo' && refreshed.writable,
        optedInProfileWrite: ['claude-code', 'deepseek-harness'].includes(refreshed.agentId) && refreshed.discovery !== 'demo' && refreshed.writable,
      }) : [],
      diagnostics: [...new Set(diagnostics)],
    };
  }

  private async refreshExecutableObservation(original: AgentInstance, checkedAt: string): Promise<AgentInstance> {
    if (!isAgentId(original.agentId)) return original;
    const agentId = original.agentId;
    let candidate: ExecutableIdentity | null = null;
    try {
      const executable = await this.executableResolver(agentId, this.env);
      candidate = executable ? await inspectExecutable(executable, checkedAt) : null;
    } catch { /* resolver failure invalidates any previously stored candidate observation */ }
    const latest = this.store.getInstance(original.id) ?? original;
    if (latest.agentId !== original.agentId || latest.discovery === 'demo') return latest;
    const oldEvidence = validVersionEvidence(latest.versionEvidence, agentId) ? latest.versionEvidence : null;
    const retainedEvidence = oldEvidence && sameExecutable(oldEvidence.executable, candidate) ? oldEvidence : null;
    const candidatePath = candidate?.path ?? null;
    const evidenceWasCleared = latest.versionEvidence !== undefined && latest.versionEvidence !== null && retainedEvidence === null;
    const legacyVersionWasCleared = latest.version !== null && retainedEvidence === null;
    const changed = latest.executable !== candidatePath || evidenceWasCleared || legacyVersionWasCleared
      || (retainedEvidence && latest.version !== retainedEvidence.version);
    if (!changed) return latest;
    const refreshed: AgentInstance = {
      ...latest,
      executable: candidatePath,
      version: retainedEvidence?.version ?? null,
      versionEvidence: retainedEvidence,
      checkedAt,
      diagnostics: latest.diagnostics.filter(item => !item.startsWith('版本检查：')),
    };
    this.store.putInstance(refreshed);
    return refreshed;
  }

  private async clearDemoVersionObservation(original: AgentInstance, checkedAt: string): Promise<AgentInstance> {
    if (original.executable === null && original.version === null && !original.versionEvidence) return original;
    const cleared: AgentInstance = { ...original, executable: null, version: null, versionEvidence: null, checkedAt };
    this.store.putInstance(cleared);
    return cleared;
  }

  private async currentExecutable(agentId: AgentId, checkedAt: string): Promise<ExecutableIdentity | null> {
    try {
      const candidate = await this.executableResolver(agentId, this.env);
      return candidate ? inspectExecutable(candidate, checkedAt) : null;
    } catch { return null; }
  }

  private defaultConfigRoot(agentId: AgentId): string {
    switch (agentId) {
      case 'codex': return path.resolve(this.env.CODEX_HOME || path.join(this.homeDir, '.codex'));
      case 'claude-code': return path.resolve(this.env.CLAUDE_CONFIG_DIR || path.join(this.homeDir, '.claude'));
      case 'zcode': return path.resolve(this.env.ZCODE_HOME || path.join(this.homeDir, '.zcode'));
      case 'deepseek-harness': return path.resolve(this.env.DSH_HOME || path.join(this.homeDir, '.dsh'));
    }
  }

  private async createIsolatedVersionEnvironment(agentId: AgentId, instanceId: string): Promise<{ directory: string; cwd: string; env: NodeJS.ProcessEnv }> {
    await mkdir(this.isolationRoot, { recursive: true });
    const directory = await mkdtemp(path.join(this.isolationRoot, `version-check-${stableId('instance', `${agentId}\0${instanceId}`)}-`));
    const home = path.join(directory, 'home');
    const cwd = path.join(directory, 'cwd');
    const appData = path.join(directory, 'appdata');
    const localAppData = path.join(directory, 'local-appdata');
    const configRoot = path.join(directory, 'client-config');
    const codexConfigRoot = path.join(configRoot, 'codex');
    const claudeConfigRoot = path.join(configRoot, 'claude');
    const zcodeConfigRoot = path.join(configRoot, 'zcode');
    const dshConfigRoot = path.join(configRoot, 'deepseek-harness');
    await Promise.all([home, cwd, appData, localAppData, codexConfigRoot, claudeConfigRoot, zcodeConfigRoot, dshConfigRoot].map(item => mkdir(item, { recursive: true })));
    const env: NodeJS.ProcessEnv = {
      PATH: this.env.PATH ?? this.env.Path ?? '',
      HOME: home,
      USERPROFILE: home,
      HOMEDRIVE: path.parse(home).root.replace(/[\\/]$/, ''),
      HOMEPATH: `\\${home.slice(path.parse(home).root.length).replace(/^[\\/]+/, '')}`,
      APPDATA: appData,
      LOCALAPPDATA: localAppData,
      XDG_CONFIG_HOME: configRoot,
      CODEX_HOME: codexConfigRoot,
      CLAUDE_CONFIG_DIR: claudeConfigRoot,
      ZCODE_HOME: zcodeConfigRoot,
      DSH_HOME: dshConfigRoot,
      TMP: directory,
      TEMP: directory,
      CI: '1',
      NO_COLOR: '1',
      TERM: 'dumb',
    };
    for (const key of ['SystemRoot', 'WINDIR', 'COMSPEC', 'PATHEXT']) {
      const value = this.env[key];
      if (value !== undefined) env[key] = value;
    }
    return { directory, cwd, env };
  }

  registerInstance(input: RegisterInstanceInput): AgentInstance {
    const adapter = this.adapter(input.agentId);
    if (!adapter) throw new ManagerError(400, 'UNSUPPORTED_AGENT', `${input.agentId} 没有已注册的适配器。`);
    const configRoot = path.resolve(input.configRoot);
    const existing = this.store.listInstances().find(instance =>
      instance.agentId === input.agentId && canonical(instance.configRoot) === canonical(configRoot),
    );
    const discovery = 'manual' as const;
    const instance: AgentInstance = {
      id: existing?.id ?? stableId('instance', `${input.agentId}\0${canonical(configRoot)}`),
      agentId: input.agentId,
      name: input.name?.trim() || existing?.name || `${adapter.name} (manual)`,
      configRoot,
      userHomeDir: existing?.userHomeDir ?? this.homeDir,
      version: existing?.versionEvidence?.version ?? null,
      executable: existing?.executable ?? null,
      ...(existing?.versionEvidence ? { versionEvidence: existing.versionEvidence } : { versionEvidence: null }),
      discovery,
      ...(existing?.desktopResourceRoot ? { desktopResourceRoot: existing.desktopResourceRoot } : {}),
      ...(existing?.inventoryScan ? { inventoryScan: existing.inventoryScan } : {}),
      // Supported switches are enabled by default; explicit read-only registration remains available.
      writable: input.writable !== false && isAgentId(input.agentId),
      togglePolicy: input.writable === false ? 'read-only' : 'default',
      togglePolicyVersion: 1,
      checkedAt: this.now().toISOString(),
      diagnostics: [...(existing?.diagnostics ?? []), ...(input.writable === true && !isAgentId(input.agentId)
        ? ['该适配器本轮没有写入支持；登记为只读。']
        : [])],
    };
    this.store.putInstance(instance);
    return instance;
  }

  registerProject(input: RegisterProjectInput): Project {
    const rootPath = path.resolve(input.rootPath);
    const name = input.name?.trim() || path.basename(rootPath) || rootPath;
    const project: Project = { id: stableId('project', canonical(rootPath)), name, rootPath };
    this.store.putProject(project);
    return project;
  }

  async scan(input: ScanInput = {}): Promise<Catalog> {
    const outcome: ScanOutcome = { status: 'succeeded', completedAt: '', succeeded: 0, failures: [] };
    await this.scanInto(input, outcome);
    return this.completeScan(outcome);
  }

  private completeScan(outcome: ScanOutcome): Catalog {
    outcome.completedAt = this.now().toISOString();
    if (outcome.failures.length) outcome.status = outcome.succeeded || outcome.status === 'partial' ? 'partial' : 'failed';
    this.store.transaction(() => {
      this.store.setMetadata('lastScan', JSON.stringify(outcome));
      if (outcome.status === 'succeeded') this.store.setMetadata('lastScanAt', outcome.completedAt);
    });
    return this.catalog();
  }

  private async scanInto(input: ScanInput, outcome: ScanOutcome, globalSnapshots = new Map<string, ScanReport>()): Promise<void> {
    if (input.discover) {
      const discoveryContext = input.discoveryContext ?? { homeDir: this.homeDir, env: this.env };
      const discovered = await Promise.allSettled(this.adapters.map(adapter => adapter.discover(discoveryContext)));
      const previousInstances = this.store.listInstances();
      for (let index = 0; index < discovered.length; index += 1) {
        const result = discovered[index];
        const adapter = this.adapters[index];
        if (!result || !adapter) continue;
        if (result.status !== 'fulfilled') {
          outcome.failures.push({ agentId: adapter.id, instanceId: null, projectId: null,
            stage: 'discovery', message: '客户端发现失败；保留已登记实例，未发现的来源可能缺失。' });
          continue;
        }
        const seenIds = new Set<string>();
        for (const found of result.value) {
          const configRoot = path.resolve(found.configRoot);
          const existing = previousInstances.find(instance =>
            instance.agentId === adapter.id && canonical(instance.configRoot) === canonical(configRoot),
          );
          const id = existing?.id ?? found.id;
          seenIds.add(id);
          const executable = found.executable ? await inspectExecutable(found.executable, this.now().toISOString()) : null;
          const oldEvidence = existing && validVersionEvidence(existing.versionEvidence, adapter.id as AgentId)
            && sameExecutable(existing.versionEvidence.executable, executable) ? existing.versionEvidence : null;
          const diagnostics = [...new Set([...(existing?.diagnostics ?? []), ...found.diagnostics])]
            .filter(item => oldEvidence || !item.startsWith('版本检查：'));
          if (existing?.discovery === 'manual') {
            // Rediscovery refreshes identity but never revokes a deliberate write opt-in.
            this.store.putInstance({
              ...existing, userHomeDir: path.resolve(discoveryContext.homeDir),
              version: oldEvidence?.version ?? null, versionEvidence: oldEvidence,
              ...(found.desktopResourceRoot ? { desktopResourceRoot: found.desktopResourceRoot } : {}),
              executable: executable?.path ?? null, checkedAt: this.now().toISOString(), diagnostics,
            });
            continue;
          }
          this.store.putInstance({
            ...found,
            ...(existing?.inventoryScan ? { inventoryScan: existing.inventoryScan } : {}),
            id,
            configRoot: existing?.configRoot ?? configRoot,
            userHomeDir: path.resolve(discoveryContext.homeDir),
            agentId: adapter.id,
            discovery: 'auto',
            writable: isAgentId(adapter.id),
            togglePolicy: 'default',
            togglePolicyVersion: 1,
            executable: executable?.path ?? null,
            version: oldEvidence?.version ?? null,
            versionEvidence: oldEvidence,
            diagnostics,
          });
        }
        for (const old of previousInstances.filter(item => item.agentId === adapter.id && !seenIds.has(item.id))) {
          await this.refreshExecutableObservation(old, this.now().toISOString());
        }
      }
    }

    const project = input.projectId ? this.store.getProject(input.projectId) : null;
    if (input.projectId && !project) throw new ManagerError(404, 'PROJECT_NOT_FOUND', '所选项目未登记。');
    const registered = this.store.listInstances();
    const instances = input.instanceId ? registered.filter(instance => instance.id === input.instanceId) : registered;
    if (input.instanceId && instances.length === 0) throw new ManagerError(404, 'INSTANCE_NOT_FOUND', '所选 Agent 实例未登记。');

    for (const instance of instances) {
      if (!instance.userHomeDir) {
        instance.userHomeDir = instance.discovery === 'demo' ? this.demoDir : this.homeDir;
        this.store.putInstance(instance);
      }
      const adapter = this.adapter(instance.agentId);
      if (!adapter) {
        outcome.failures.push({ agentId: instance.agentId, instanceId: instance.id, projectId: project?.id ?? null,
          stage: 'scan', message: '此实例的适配器不可用；保留上一次的索引。' });
        continue;
      }
      // Upgrade legacy permissions once; preserve subsequent explicit read-only choices.
      if (instance.discovery !== 'demo' && isAgentId(instance.agentId) && (!instance.togglePolicy
        || ['claude-code', 'deepseek-harness'].includes(instance.agentId) && instance.togglePolicy === 'default' && !instance.togglePolicyVersion)) {
        instance.writable = true;
        instance.togglePolicy = 'default';
        instance.togglePolicyVersion = 1;
        this.store.putInstance(instance);
      }
      let report: ScanReport;
      try {
        const globalScan = project ? globalSnapshots.get(instance.id) : undefined;
        report = await adapter.scan(project ? { instance, project, ...(globalScan ? { globalScan } : {}) } : { instance });
      } catch {
        // Preserve the last known index when an adapter cannot complete a scan.
        const prior = this.store.getInstance(instance.id);
        if (prior) this.store.putInstance({ ...prior, diagnostics: [...new Set([...prior.diagnostics, '扫描失败；保留上一次的索引。'])] });
        outcome.failures.push({ agentId: instance.agentId, instanceId: instance.id, projectId: project?.id ?? null,
          stage: 'scan', message: '扫描失败；保留上一次的索引，当前资源状态可能已过期。' });
        continue;
      }
      this.store.transaction(() => {
        const scanned = report.bindings.map(binding => {
          const demoCodexMcp = instance.discovery === 'demo' && instance.agentId === 'codex' && binding.kind === 'mcp' && binding.name === 'agentdeck-demo' && binding.writable && isInside(binding.sourcePath, instance.configRoot);
          const explicitlyWritableCodex = instance.discovery !== 'demo' && instance.agentId === 'codex' && instance.writable && binding.writable;
          const explicitlyWritableZCode = instance.discovery !== 'demo' && instance.agentId === 'zcode' && instance.writable && binding.writable && binding.toggleTarget?.agentId === 'zcode';
          const explicitlyWritableProfile = instance.discovery !== 'demo' && ['claude-code', 'deepseek-harness'].includes(instance.agentId)
            && instance.writable && binding.writable && binding.toggleTarget?.agentId === instance.agentId;
          const writable = Boolean(demoCodexMcp || explicitlyWritableCodex || explicitlyWritableZCode || explicitlyWritableProfile);
          return {
          ...binding,
          instanceId: instance.id,
          writable,
          readOnlyReason: writable ? null : binding.readOnlyReason ?? '该资源没有已验证的写入机制。',
          diagnostics: [...binding.diagnostics, ...report.diagnostics],
          updatedAt: this.now().toISOString(),
          };
        });
        const bindings = this.store.listBindings(instance.id);
        const priorBindings = bindings.filter(binding => binding.projectId === (project?.id ?? null));
        const retained = bindings.filter(binding => binding.projectId !== null && binding.projectId !== project?.id);
        const merged = new Map<string, Binding>();
        for (const binding of retained) merged.set(binding.id, binding);
        for (const binding of scanned) merged.set(binding.id, binding);
        if (report.diagnostics.length > 0) {
          const currentIds = new Set(scanned.map(binding => binding.id));
          for (const binding of priorBindings) if (!currentIds.has(binding.id)) merged.set(binding.id, binding);
        }
        this.store.replaceBindings(instance.id, [...merged.values()]);
        const scopeKey = `${instance.id}:${project?.id ?? 'user'}`;
        const baselineScopes = JSON.parse(this.store.getMetadata('bindingChangeBaselines') ?? '{}');
        if (!baselineScopes || typeof baselineScopes !== 'object' || Array.isArray(baselineScopes)
          || Object.values(baselineScopes).some(value => typeof value !== 'boolean')) {
          throw new Error('Invalid bindingChangeBaselines');
        }
        const baseline = baselineScopes[scopeKey] !== true;
        if (report.diagnostics.length === 0) baselineScopes[scopeKey] = true;
        this.store.setMetadata('bindingChangeBaselines', JSON.stringify(baselineScopes));
        const priorById = new Map(priorBindings.map(binding => [binding.id, binding]));
        const currentById = new Map(scanned.filter(binding => binding.projectId === (project?.id ?? null)).map(binding => [binding.id, binding]));
        const signature = (binding: Binding) => JSON.stringify({ enabled: binding.enabled, configurationStateReason: binding.configurationStateReason,
          writable: binding.writable, sourcePath: path.resolve(binding.sourcePath), toggleTarget: binding.toggleTarget ?? null });
        const summary = (binding: Binding, before?: Binding): BindingChangeSet['added'][number] => ({
          id: binding.id, name: binding.displayName ?? binding.name, path: binding.sourcePath, kind: binding.kind,
          ...(before ? { before: statusLabel(before), after: statusLabel(binding) } : {}),
        });
        const allAdded = baseline ? [] : [...currentById.keys()].filter(id => !priorById.has(id)).flatMap(id => {
          const binding = currentById.get(id); return binding ? [summary(binding)] : [];
        });
        const allRemoved = baseline || report.diagnostics.length > 0 ? [] : [...priorById.keys()].filter(id => !currentById.has(id)).flatMap(id => {
          const binding = priorById.get(id); return binding ? [summary(binding)] : [];
        });
        const allStatusChanged = baseline ? [] : [...currentById.keys()].flatMap(id => {
          const priorBinding = priorById.get(id); const currentBinding = currentById.get(id);
          return priorBinding && currentBinding && signature(priorBinding) !== signature(currentBinding) ? [summary(currentBinding, priorBinding)] : [];
        });
        const change: BindingChangeSet = { id: randomUUID(), scannedAt: this.now().toISOString(),
          instanceId: instance.id, projectId: project?.id ?? null, baseline, partial: report.diagnostics.length > 0,
          truncated: allAdded.length > 100 || allRemoved.length > 100 || allStatusChanged.length > 100,
          totals: { added: allAdded.length, removed: allRemoved.length, statusChanged: allStatusChanged.length },
          added: allAdded.slice(0, 100), removed: allRemoved.slice(0, 100), statusChanged: allStatusChanged.slice(0, 100) };
        const changeHistory = this.store.getMetadata('bindingChanges');
        const history: BindingChangeSet[] = JSON.parse(changeHistory ?? '[]');
        BindingChangeSetSchema.array().parse(history);
        this.store.setMetadata('bindingChanges', JSON.stringify([...history.slice(-49), change]));
        const prior = this.store.getInstance(instance.id);
        if (prior && (prior.diagnostics.includes('扫描失败；保留上一次的索引。') || !project && report.roots)) {
          const checkedAt = this.now().toISOString();
          this.store.putInstance({ ...prior, diagnostics: prior.diagnostics.filter(item => item !== '扫描失败；保留上一次的索引。'),
            ...(!project && report.roots ? { inventoryScan: {
              checkedAt, lastSuccessfulAt: report.diagnostics.length || !report.roots.length ? prior.inventoryScan?.lastSuccessfulAt ?? null : checkedAt,
              roots: report.roots, diagnostics: report.diagnostics,
            } } : {}),
          });
        }
      });
      if (report.diagnostics.length) {
        outcome.status = 'partial';
        outcome.failures.push({ agentId: instance.agentId, instanceId: instance.id, projectId: project?.id ?? null,
          stage: 'scan', message: '扫描结果不完整，部分资源可能仍为上次扫描的状态。' });
        continue;
      }
      outcome.succeeded += 1;
      if (input.scanRegisteredProjects && !project && report.roots?.length
        && (instance.agentId === 'codex' || instance.agentId === 'deepseek-harness')) {
        globalSnapshots.set(instance.id, report);
      }
    }
    if (input.scanRegisteredProjects && !input.projectId) {
      for (const registeredProject of this.store.listProjects()) {
        await this.scanInto({ projectId: registeredProject.id, ...(input.instanceId ? { instanceId: input.instanceId } : {}) }, outcome, globalSnapshots);
      }
    }
  }

  async initializeDemo(): Promise<Catalog> {
    await mkdir(this.demoDir, { recursive: true });
    const samples: Array<{ agentId: string; relative: string; name: string; skill: string }> = [
      { agentId: 'codex', relative: 'codex', name: 'Codex Demo', skill: 'codex-review' },
      { agentId: 'claude-code', relative: 'claude-code', name: 'Claude Code Demo', skill: 'claude-review' },
      { agentId: 'zcode', relative: 'zcode', name: 'ZCode Demo', skill: 'zcode-review' },
      { agentId: 'deepseek-harness', relative: 'deepseek-harness', name: 'DeepSeek Harness Demo', skill: 'dsh-review' },
    ];
    const skillBody = (name: string, client: string) => `---\nname: ${name}\ndescription: Isolated ${client} AgentDeck demo skill.\n---\n\nUse this local sample to review a change before committing.\n`;
    const instances: AgentInstance[] = [];
    for (const sample of samples) {
      const configRoot = path.join(this.demoDir, sample.relative);
      const instance: AgentInstance = {
        id: stableId('instance', `demo\0${sample.agentId}`), agentId: sample.agentId,
        name: sample.name, configRoot, userHomeDir: this.demoDir, version: null, executable: null,
        discovery: 'demo', writable: sample.agentId === 'codex',
        checkedAt: this.now().toISOString(),
        diagnostics: ['隔离演示文件；不触碰真实 Agent 配置。', '客户端版本兼容性为实验性，尚未验收。'],
      };
      await mkdir(configRoot, { recursive: true });
      const skillDirectory = path.join(configRoot, 'skills', sample.skill);
      await mkdir(skillDirectory, { recursive: true });
      await writeIfMissing(path.join(skillDirectory, 'SKILL.md'), skillBody(sample.skill, sample.name));
      instances.push(instance);
      this.store.putInstance(instance);
    }

    const codex = instances.find(instance => instance.agentId === 'codex')!;
    const codexConfig = path.join(codex.configRoot, 'config.toml');
    await writeIfMissing(codexConfig, '[mcp_servers.agentdeck-demo]\ncommand = "node"\nargs = ["-e", "process.exit(0)"]\nenabled = true\n');
    const outcome: ScanOutcome = { status: 'succeeded', completedAt: '', succeeded: 0, failures: [] };
    for (const instance of instances) {
      // Aggregate only the isolated demo scans; a later success must not hide an earlier failure.
      await this.scanInto({ instanceId: instance.id }, outcome);
    }
    return this.completeScan(outcome);
  }

  adapter(id: string): AgentAdapter | undefined { return this.adapters.find(item => item.id === id); }
}

export class ManagerError extends Error {
  constructor(readonly statusCode: number, readonly code: string, message: string) { super(message); }
}

async function directoryExists(directory: string): Promise<boolean> {
  try { return (await stat(directory)).isDirectory(); } catch { return false; }
}

function isAgentId(value: string): value is AgentId {
  return value === 'codex' || value === 'claude-code' || value === 'zcode' || value === 'deepseek-harness';
}

function statusLabel(binding: Binding): string {
  return binding.enabled === true ? 'enabled' : binding.enabled === false ? 'disabled' : 'unknown';
}

function validVersionEvidence(value: unknown, agentId: AgentId): value is ClientVersionEvidence {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
  const candidate = value as Partial<ClientVersionEvidence>;
  const expectedSignature = agentId === 'codex' ? 'codex-cli-version' : agentId === 'claude-code' ? 'claude-code-version' : null;
  return expectedSignature !== null
    && candidate.signature === expectedSignature
    && typeof candidate.version === 'string'
    && /^\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.-]+)?$/.test(candidate.version)
    && typeof candidate.platform === 'string'
    && typeof candidate.checkedAt === 'string'
    && Boolean(candidate.executable && typeof candidate.executable.path === 'string'
      && typeof candidate.executable.realPath === 'string'
      && typeof candidate.executable.fileIdentity === 'string'
      && typeof candidate.executable.checkedAt === 'string');
}

function sameVersionEvidence(left: ClientVersionEvidence | null | undefined, right: ClientVersionEvidence | null | undefined): boolean {
  return Boolean(left && right && left.version === right.version && left.signature === right.signature
    && left.platform === right.platform && left.checkedAt === right.checkedAt
    && sameExecutable(left.executable, right.executable));
}

export function stableId(kind: string, value: string): string {
  return `${kind}_${createHash('sha256').update(value).digest('hex').slice(0, 24)}`;
}
export { inspectExecutable, parseRecognizedVersion, resolvePathExecutable, runVersionCommand, sameExecutable } from './version-check.js';
export type { ExecutableResolver, VersionCheckRunner, VersionRunnerInput, VersionRunnerOutput } from './version-check.js';
export function canonical(inputPath: string): string { return path.resolve(inputPath).replace(/\\/g, '/').toLocaleLowerCase('en-US'); }
function isInside(candidate: string, parent: string): boolean {
  const relative = path.relative(path.resolve(parent), path.resolve(candidate));
  return relative === '' || (!relative.startsWith(`..${path.sep}`) && relative !== '..' && !path.isAbsolute(relative));
}
async function writeIfMissing(filePath: string, contents: string): Promise<void> {
  try { await access(filePath); } catch {
    await mkdir(path.dirname(filePath), { recursive: true });
    try { await writeFile(filePath, contents, { flag: 'wx' }); }
    catch (error) { if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error; }
  }
}
