import path from 'node:path';
import type { ResourceProvenance, ScanContext } from '@agentdeck/contracts';
import { declaredPath, existsRegularFile, isSafePathWithin, isWithin, object, safeMcpFile } from './shared.js';

export interface CodexPackage {
  directory: string;
  manifestPath: string;
  manifest: Record<string, unknown>;
  portable: boolean;
}

export async function readCodexPackage(boundary: string, directory: string, diagnostics: string[]): Promise<CodexPackage | null> {
  for (const relative of ['plugin.json', '.codex-plugin/plugin.json']) {
    const manifestPath = path.join(directory, relative);
    if (!(await existsRegularFile(manifestPath)) || !(await isSafePathWithin(boundary, manifestPath))) continue;
    const manifest = object(await safeMcpFile(manifestPath, diagnostics, 'Codex 插件清单'));
    if (manifest) return { directory, manifestPath, manifest, portable: relative === 'plugin.json' };
  }
  return null;
}

const identifier = /^[A-Za-z0-9][A-Za-z0-9._-]{0,119}$/;
const reservedMarkets = new Set(['openai-bundled', 'openai-bundled-alpha', 'openai-primary-runtime', 'openai-curated', 'openai-curated-remote']);

export interface CodexMarketEntry {
  name: string;
  marketplace: string;
  provenance: ResourceProvenance;
  pkg: CodexPackage | null;
}

interface MarketRoot {
  root: string;
  boundary: string;
  kind: ResourceProvenance['kind'];
  expectedName?: string;
}

export async function readCodexMarketplaces(context: ScanContext, config: Record<string, unknown> | null,
  diagnostics: string[], projectOnly = false, inspectedRoots?: Set<string>): Promise<Map<string, CodexMarketEntry>> {
  const configRoot = context.instance.configRoot;
  const userHome = context.instance.userHomeDir ?? path.dirname(configRoot);
  const scopeRoot = projectOnly ? context.project!.rootPath : userHome;
  const roots: MarketRoot[] = [];
  if (!projectOnly && context.instance.discovery !== 'demo') {
    for (const name of ['openai-bundled', 'openai-bundled-alpha']) {
      roots.push({ root: path.join(configRoot, '.tmp/bundled-marketplaces', name), boundary: configRoot, kind: 'builtin', expectedName: name });
    }
    roots.push({ root: path.join(userHome, '.cache/codex-runtimes/codex-primary-runtime/plugins/openai-primary-runtime'),
      boundary: userHome, kind: 'official', expectedName: 'openai-primary-runtime' });
  }
  roots.push({ root: scopeRoot, boundary: scopeRoot, kind: 'local' });
  for (const [name, raw] of Object.entries(object(config?.marketplaces) ?? {}).slice(0, 100)) {
    if (!identifier.test(name) || reservedMarkets.has(name)) continue;
    const market = object(raw);
    if (market?.source_type === 'local' && typeof market.source === 'string' && path.isAbsolute(market.source)) {
      const source = process.platform === 'win32' ? market.source.replace(/^\\\\\?\\(?=[A-Za-z]:)/, '') : market.source;
      const boundary = !projectOnly && isWithin(configRoot, source) ? configRoot : scopeRoot;
      if (isWithin(boundary, source)) roots.push({ root: source, boundary, kind: 'local', expectedName: name });
    } else if (!projectOnly && market?.source_type === 'git' && typeof market.source === 'string' && market.source.trim()) {
      roots.push({ root: path.join(configRoot, '.tmp/marketplaces', name), boundary: configRoot, kind: 'third-party', expectedName: name });
    }
  }

  const candidates = new Map<string, CodexMarketEntry>();
  const conflicts = new Set<string>();
  const seen = new Set<string>();
  for (const root of roots) {
    const file = path.resolve(root.root, '.agents/plugins/marketplace.json');
    if (seen.has(file) || !(await existsRegularFile(file)) || !(await isSafePathWithin(root.boundary, file))) continue;
    inspectedRoots?.add(path.resolve(root.root));
    const catalog = object(await safeMcpFile(file, diagnostics, 'Codex 市场清单'));
    const name = catalog?.name;
    if (!catalog || typeof name !== 'string' || !identifier.test(name) || (root.expectedName && root.expectedName !== name)
      || (reservedMarkets.has(name) && root.kind !== 'builtin' && root.kind !== 'official') || !Array.isArray(catalog.plugins)) continue;
    seen.add(file);
    if (catalog.plugins.length > 300) diagnostics.push('Codex 市场清单超过 300 个条目，已截断。');
    for (const raw of catalog.plugins.slice(0, 300)) {
      const entry = object(raw);
      if (typeof entry?.name !== 'string' || !identifier.test(entry.name)) continue;
      const source = object(entry.source);
      const sourceType = source?.source ?? source?.type;
      const declaration = typeof entry.source === 'string' ? entry.source : sourceType === 'local' ? source?.path : null;
      const directory = typeof declaration === 'string' ? declaredPath(root.root, declaration) : null;
      const pkg = directory ? await readCodexPackage(root.boundary, directory, diagnostics) : null;
      const remote = (sourceType === 'url' || sourceType === 'git-subdir') && typeof source?.url === 'string' && Boolean(source.url.trim());
      const matched = pkg?.manifest.name === entry.name ? pkg : null;
      const declaredPublisher = object(matched?.manifest.author)?.name ?? object(matched?.manifest.interface)?.developerName;
      const publisher = typeof declaredPublisher === 'string' && declaredPublisher.length <= 120 && !/[\r\n\0]/.test(declaredPublisher)
        ? declaredPublisher.trim() : '';
      const kind = matched ? root.kind : remote && root.kind !== 'builtin' && root.kind !== 'official' ? 'third-party' : 'unknown';
      const reason = kind === 'builtin' ? 'Codex 桌面随包市场条目与包清单身份一致。'
        : kind === 'official' ? 'Codex 官方运行时市场条目与包清单身份一致。'
          : kind === 'local' ? '本地市场条目与包清单身份一致。'
            : kind === 'third-party' ? '配置的外部市场或市场条目声明了 Git 来源。'
              : '发现市场条目，当前缺少可核对的包清单。';
      const identity = `${entry.name}@${name}`;
      if (candidates.has(identity)) conflicts.add(identity);
      candidates.set(identity, { name: entry.name, marketplace: name, pkg: matched, provenance: {
        kind, path: file, reason, ...(publisher ? { publisher } : {}),
      } });
    }
  }
  for (const identity of conflicts) candidates.delete(identity);
  return candidates;
}
