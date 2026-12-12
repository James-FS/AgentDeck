import { lstat, realpath } from 'node:fs/promises';
import path from 'node:path';
import {
  containsResourceQuery, prepareResourceQuery, resourceNameRank, searchText, type SkillSearchResponse,
} from '@agentdeck/contracts';
import { readSkillDetails } from '@agentdeck/core';

type Match = SkillSearchResponse['matches'][number];
type Reference = Pick<Match, 'key' | 'bindingId' | 'sourceId' | 'findingPath'>;
export type SkillSearchTarget = Reference & {
  locate: () => Promise<{ path: string; root: string; manifestFile?: boolean; expectedManifest?: string } | null>;
};
type IndexedDocument = {
  fingerprint: string;
  name: string;
  normalizedName: string;
  metadata: string;
  normalizedMetadata: string;
  body: string;
  normalizedBody: string;
  size: number;
};
type Snapshot = {
  documents: Array<{ ref: Reference; document: IndexedDocument }>;
  cache: Map<string, IndexedDocument>;
  total: number;
  failures: number;
  limited: boolean;
  expiresAt: number;
};

const maxManifestBytes = 2 * 1024 * 1024;
const maxIndexChars = 16 * 1024 * 1024;
const maxTargets = 5_000;
const refreshAfterMs = 30_000;

async function locateManifest(location: NonNullable<Awaited<ReturnType<SkillSearchTarget['locate']>>>) {
  const manifest = location.manifestFile ? location.path : path.join(location.path, 'SKILL.md');
  let filename = manifest;
  const info = await lstat(filename).catch(error => {
    if (location.manifestFile || error.code !== 'ENOENT') throw error;
    filename = path.join(location.path, 'skill.md');
    return lstat(filename);
  });
  if (!info.isFile() || info.size > maxManifestBytes) return null;
  const actual = await realpath(filename);
  const samePath = (left: string, right: string) => process.platform === 'win32'
    ? left.toLowerCase() === right.toLowerCase() : left === right;
  if (!samePath(actual, filename) || location.expectedManifest && !samePath(actual, location.expectedManifest)) return null;
  const stamp = (value: typeof info) => `${value.dev}:${value.ino}:${value.size}:${value.mtimeMs}:${value.ctimeMs}`;
  let auxiliary = '';
  if (!location.manifestFile) {
    const auxPath = path.join(location.path, 'agents', 'openai.yaml');
    auxiliary = await realpath(auxPath).then(async resolved => {
      const relative = path.relative(location.path, resolved);
      if (relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) return '';
      return `${resolved}:${stamp(await lstat(resolved))}`;
    }).catch(() => '');
  }
  return { key: `${location.manifestFile ? 'file' : 'directory'}:${actual}`, fingerprint: `${stamp(info)}:${auxiliary}`, bytes: info.size };
}

function snippet(value: string, query: ReturnType<typeof prepareResourceQuery>): string {
  const folded = value.normalize('NFKC').toLowerCase();
  const at = folded.indexOf(query.literal);
  const firstWord = query.words.map(word => folded.indexOf(word)).find(index => index >= 0) ?? 0;
  const start = Math.max(0, (at < 0 ? firstWord : at) - 55);
  const end = start + 200;
  return `${start ? '…' : ''}${value.slice(start, end).replace(/\s+/g, ' ').trim()}${end < value.length ? '…' : ''}`;
}

export function createSkillSearchIndex(getTargets: () => SkillSearchTarget[]) {
  let snapshot: Snapshot | undefined;
  let revision = 0;
  let builtRevision = -1;
  let building: Promise<void> | undefined;

  async function rebuild() {
    const currentRevision = revision;
    const targets = getTargets();
    const next: Snapshot = { documents: [], cache: new Map(), total: targets.length, failures: 0,
      limited: targets.length > maxTargets, expiresAt: 0 };
    let chars = 0;
    // Parallelize filesystem checks only. Commit documents in order under the shared size limit.
    const batchSize = 8;
    const selected = targets.slice(0, maxTargets);
    for (let i = 0; i < selected.length; i += batchSize) {
      if (currentRevision !== revision) return;
      const batch = await Promise.allSettled(selected.slice(i, i + batchSize).map(async ({ locate, ...ref }) => {
        const location = await locate();
        return { ref, location, manifest: location && await locateManifest(location) };
      }));
      for (const result of batch) {
        if (currentRevision !== revision) return;
        if (result.status === 'rejected') { next.failures += 1; continue; }
        const { ref, location, manifest } = result.value;
        try {
          if (!location || !manifest) { next.failures += 1; continue; }
          const current = next.cache.get(manifest.key);
          let document = current ?? snapshot?.cache.get(manifest.key);
          if (document?.fingerprint !== manifest.fingerprint) {
            if (manifest.bytes > maxIndexChars - chars) { next.limited = true; continue; }
            const detail = await readSkillDetails(location.path, { includeSupports: false, allowedRoot: location.root,
              ...(location.manifestFile ? { manifestFile: true } : {}) });
            const metadata = [detail.description, detail.author, detail.version, detail.license, ...detail.dependencies].filter(Boolean).join('\n');
            const normalizedMetadata = searchText(metadata);
            const normalizedBody = searchText(detail.body);
            const normalizedName = searchText(detail.name);
            document = { fingerprint: manifest.fingerprint, name: detail.name, normalizedName, metadata, normalizedMetadata,
              body: detail.body, normalizedBody,
              size: detail.name.length + normalizedName.length + metadata.length + normalizedMetadata.length + detail.body.length + normalizedBody.length };
          }
          if (!current) {
            if (chars + document.size > maxIndexChars) { next.limited = true; continue; }
            chars += document.size;
            next.cache.set(manifest.key, document);
          }
          next.limited ||= document.body.length > 1_000_000;
          next.documents.push({ ref, document });
        } catch { next.failures += 1; }
      }
    }
    if (currentRevision === revision) {
      next.expiresAt = Date.now() + refreshAfterMs;
      snapshot = next;
      builtRevision = currentRevision;
    }
  }

  return {
    invalidate() { revision += 1; },
    async search(input: string): Promise<SkillSearchResponse> {
      const query = prepareResourceQuery(input);
      while (!snapshot || builtRevision !== revision || snapshot.expiresAt <= Date.now()) {
        building ??= rebuild().finally(() => { building = undefined; });
        await building;
      }
      const matches: Match[] = [];
      const byDocument = new Map<IndexedDocument, Pick<Match, 'field' | 'rank' | 'snippet'> | null>();
      for (const { ref, document } of snapshot.documents) {
        if (!byDocument.has(document)) {
          const rank = resourceNameRank(query, [document.name]);
          if (rank) byDocument.set(document, { field: 'name', rank, snippet: document.name });
          else if (containsResourceQuery(query, document.normalizedMetadata, document.metadata)) {
            byDocument.set(document, { field: 'metadata', rank: 3, snippet: snippet(document.metadata, query) });
          } else if (query.words.length > 1 && query.words.every(word =>
            document.normalizedName.includes(word) || document.normalizedMetadata.includes(word))) {
            byDocument.set(document, { field: 'metadata', rank: 2, snippet: snippet(`${document.name}\n${document.metadata}`, query) });
          } else if (containsResourceQuery(query, document.normalizedBody, document.body) || query.words.length > 1 && query.words.every(word =>
            document.normalizedName.includes(word) || document.normalizedMetadata.includes(word) || document.normalizedBody.includes(word))) {
            byDocument.set(document, { field: 'body', rank: 1, snippet: snippet(document.body, query) });
          } else byDocument.set(document, null);
        }
        const match = byDocument.get(document);
        if (match) matches.push({ ...ref, ...match, name: document.name });
      }
      matches.sort((left, right) => right.rank! - left.rank!);
      return { query: input, offset: 0, pageSize: maxTargets, examined: snapshot.documents.length + snapshot.failures,
        totalCandidates: snapshot.total, nextOffset: null, failures: snapshot.failures, truncated: false,
        indexed: true, coverageLimited: snapshot.limited, matches };
    },
  };
}
