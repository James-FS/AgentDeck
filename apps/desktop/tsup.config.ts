import { defineConfig } from 'tsup';

export default defineConfig({
  entry: { service: 'apps/desktop/src/service.mjs' },
  format: ['esm'],
  outExtension: () => ({ js: '.mjs' }),
  platform: 'node',
  target: 'node22',
  outDir: 'apps/desktop/dist',
  clean: true,
  noExternal: [/^@agentdeck\//, 'zod'],
  external: ['@fastify/static', '@iarna/toml', 'better-sqlite3', 'fastify', 'jsonc-parser', 'yaml'],
});
