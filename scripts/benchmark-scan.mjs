// Run with pnpm exec tsx scripts/benchmark-scan.mjs
import assert from 'node:assert/strict';
import { mkdir, realpath, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { createSkillSearchIndex } from '../apps/server/src/skill-search-index.ts';
import { codexAdapter } from '../packages/adapters/src/index.ts';
import { ManagerService } from '../packages/core/src/index.ts';
import { AgentDeckStore } from '../packages/storage/src/index.ts';
import { createTestDirectory, removeTestDirectory } from '../tests/helpers.ts';

async function measure(run) {
  const times = [];
  for (let i = 0; i < 6; i++) {
    const start = performance.now();
    await run();
    times.push(performance.now() - start);
  }
  const first = times.shift();
  return { firstMs: first.toFixed(1), medianMs: times.sort((a, b) => a - b)[2].toFixed(1) };
}

// Keep adapter I/O out of the SQLite and classification measurements.
async function scan(count) {
  const store = new AgentDeckStore(':memory:');
  try {
    const rows = new Map();
    const adapter = { ...codexAdapter, scan: async ({ instance }) => ({
      bindings: rows.get(instance.id), diagnostics: [],
    }) };
    const manager = new ManagerService({ store, adapters: [adapter], homeDir: process.cwd(), env: {} });
    for (let i = 0; i < 10; i++) {
      const { id } = manager.registerInstance({ agentId: 'codex', configRoot: path.resolve(String(i)) });
      rows.set(id, Array.from({ length: count / 10 }, (_, j) => ({
        id: id + j, name: 'test' + j, instanceId: id, projectId: null, sourcePath: process.cwd(),
        kind: 'skill', enabled: true, diagnostics: [], writable: false,
      })));
    }
    return await measure(async () => {
      const result = await manager.scan();
      assert.equal(result.bindings.length, count);
      assert.equal(result.lastScan.status, 'succeeded');
    });
  } finally { store.close(); }
}

async function search(count) {
  const root = await createTestDirectory('bench-index');
  try {
    const targets = [];
    for (let i = 0; i < count; i++) {
      const dir = path.join(root, String(i));
      await mkdir(dir);
      await writeFile(path.join(dir, 'SKILL.md'), `---\nname: test-${i}\ndescription: benchmark\n---\nmarker`);
      targets.push({ key: String(i), locate: async () => ({ root, path: await realpath(dir) }) });
    }
    const index = createSkillSearchIndex(() => targets);
    return await measure(async () => {
      index.invalidate();
      const result = await index.search('marker');
      assert.equal(result.matches.length, count);
    });
  } finally { await removeTestDirectory(root); }
}

for (const n of [100, 1000, 5000]) console.log('scan', n, await scan(n));
console.log('index', 300, await search(300));
