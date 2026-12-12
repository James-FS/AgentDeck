import path from 'node:path';
import type { Binding, ResourceProvenance } from '@agentdeck/contracts';
import { directDirectories, existsRegularFile, isSafePathWithin, object, safeMcpFile } from './shared.js';

export interface DshProfile {
  id: string;
  directory: string;
  manifestPath: string;
  bundles: string[] | null;
  dependencies: Record<string, unknown>;
}

export const dshPatchNames = ['cordis.patch.yml', 'cordis.patch.yaml'];
const profileId = /^[a-z0-9][a-z0-9._-]{0,99}$/i;
const packageName = /^(?:@[a-z0-9._-]+\/)?[a-z0-9][a-z0-9._-]*$/i;

export async function readDshProfiles(boundary: string, directory: string, diagnostics: string[]): Promise<DshProfile[]> {
  const profiles: DshProfile[] = [];
  if (!(await isSafePathWithin(boundary, directory))) return profiles;
  for (const candidate of await directDirectories(directory, diagnostics, 'DSH profiles')) {
    const id = path.basename(candidate);
    if (!profileId.test(id) || /^(?:node_modules|backup)(?:[._-]|$)|(?:^|[._-])(?:backup|bak)(?:[._-]|$)/i.test(id)) continue;
    if (!(await isSafePathWithin(boundary, candidate))) continue;
    const manifestPath = path.join(candidate, 'package.json');
    let manifest: Record<string, unknown> | null = null;
    if (await existsRegularFile(manifestPath)) {
      if (!(await isSafePathWithin(boundary, manifestPath))) continue;
      manifest = object(await safeMcpFile(manifestPath, diagnostics, 'DSH profile 元数据'));
      if (!manifest) continue;
    }
    if (!manifest && !(await Promise.all(dshPatchNames.map(name => existsRegularFile(path.join(candidate, name))))).some(Boolean)) continue;
    const definition = object(object(manifest?.dsh)?.profile);
    if (manifest && (!definition || !Array.isArray(definition.bundles))) continue;
    // Launcher-managed manifests carry the profile's id, including when copied to a backup directory.
    if (typeof manifest?.name === 'string' && manifest.name.startsWith('dsh-profile-') && manifest.name !== `dsh-profile-${id}`) continue;
    if (Array.isArray(definition?.bundles) && definition.bundles.length > 40) diagnostics.push(`DSH profile "${id}" 的 bundle 列表超过上限。`);
    const bundles = Array.isArray(definition?.bundles)
      ? [...new Set(definition.bundles.slice(0, 40).filter((value): value is string => typeof value === 'string' && packageName.test(value)))] : null;
    profiles.push({ id, directory: candidate, manifestPath, bundles, dependencies: object(manifest?.dependencies) ?? {} });
  }
  return profiles;
}

export function dshDependencyProvenance(profile: DshProfile, name: string): ResourceProvenance | undefined {
  const parts = name.split('/');
  const pkg = parts.slice(0, name.startsWith('@') ? 2 : 1).join('/');
  const specifier = Object.hasOwn(profile.dependencies, pkg) ? profile.dependencies[pkg] : undefined;
  if (!packageName.test(pkg) || typeof specifier !== 'string' || !specifier.trim()) return;
  if (/^(?:file:|link:|workspace:|[.]{1,2}[\\/])/.test(specifier) || path.isAbsolute(specifier)) {
    return { kind: 'local', path: profile.manifestPath, reason: '此 profile 将插件包声明为本地依赖。' };
  }
  const officialRegistryPackage = pkg.startsWith('@deepseek-ai/') && /^[\w.*~^<>=| +\-]+$/.test(specifier);
  return { kind: officialRegistryPackage ? 'official' : 'third-party', path: profile.manifestPath,
    reason: officialRegistryPackage ? '此 profile 显式声明 DeepSeek 官方包依赖。' : '此 profile 显式声明外部插件包依赖。' };
}

export function linkDshOverrides(bindings: Binding[]): void {
  const bundledRows = new Map<string, Binding[]>();
  for (const binding of bindings) {
    if (binding.kind !== 'plugin' || binding.origin !== 'filesystem' || !binding.dshProfile || !binding.dshRowId) continue;
    const key = `${binding.dshProfile}\n${binding.dshRowId}`;
    const rows = bundledRows.get(key) ?? [];
    rows.push(binding);
    bundledRows.set(key, rows);
  }
  for (const binding of bindings) {
    if (binding.kind !== 'plugin' || binding.origin !== 'configuration' || !binding.dshProfile || !binding.dshRowId || binding.projectId) continue;
    const matches = bundledRows.get(`${binding.dshProfile}\n${binding.dshRowId}`) ?? [];
    const [base] = matches;
    if (matches.length !== 1 || !base?.provenance || !base.pluginId) continue;
    if (binding.pluginId && binding.pluginId !== base.pluginId) continue;
    binding.name = base.name;
    binding.pluginId = base.pluginId;
    binding.provenance = { ...base.provenance, reason: `${base.provenance.reason} 用户 patch 通过同一 profile 和行 ID 覆盖该条目。` };
    if (base.builtinSourcePath) {
      binding.sourceKind = 'builtin';
      binding.builtinSourcePath = base.builtinSourcePath;
    }
    binding.configurationStateReason = '状态来自该 profile 的静态用户覆盖；后续配置层及会话状态未验证。';
  }
}
