import { strict as assert } from 'node:assert';
import { execSync, spawnSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdirSync, mkdtempSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';

if (process.platform !== 'win32' || process.arch !== 'x64') {
  throw new Error('Windows x64 desktop packaging must run on Windows x64.');
}

const desktop = dirname(fileURLToPath(import.meta.url));
const makeInstaller = process.argv.includes('--installer');
const work = join(desktop, '..', '..', 'work', 'desktop-packaging');
mkdirSync(work, { recursive: true });
const run = mkdtempSync(join(work, 'run-'));
const stage = join(run, 'stage');
mkdirSync(stage);

for (const file of ['package.json', 'package-lock.json', 'forge.config.cjs']) {
  copyFileSync(join(desktop, 'packaging', file), join(stage, file));
}
for (const file of ['main.mjs', 'preload.cjs', 'smoke.mjs', 'appearance.mjs']) {
  copyFileSync(join(desktop, 'src', file), join(stage, file));
}
copyFileSync(join(desktop, 'dist', 'service.mjs'), join(stage, 'service.mjs'));
cpSync(join(desktop, '..', 'web', 'dist'), join(stage, 'web'), { recursive: true });

// Forge handles the staged native dependencies for the target runtime.
execSync('npm ci --ignore-scripts --no-audit --no-fund', { cwd: stage, stdio: 'inherit' });
if (makeInstaller) {
  // electron-winstaller's install script selects its vendored 7-Zip for the host.
  execSync('npm rebuild electron-winstaller --foreground-scripts --ignore-scripts=false', { cwd: stage, stdio: 'inherit' });
}
const forge = join(stage, 'node_modules', '@electron-forge', 'cli', 'dist', 'electron-forge.js');
const forgeEnv = { ...process.env };
delete forgeEnv.npm_config_user_agent; // Use the staging package-lock.json even when pnpm launches this script.
if (forgeEnv.HTTPS_PROXY || forgeEnv.HTTP_PROXY) forgeEnv.ELECTRON_GET_USE_PROXY ??= '1';
const packaging = spawnSync(process.execPath, [forge, makeInstaller ? 'make' : 'package', '--platform=win32', '--arch=x64'], {
  cwd: stage,
  stdio: 'inherit',
  env: forgeEnv,
});
if (packaging.error) throw packaging.error;
assert.equal(packaging.status, 0, 'Electron Forge packaging failed.');

const executable = join(stage, 'out', 'AgentDeck-win32-x64', 'AgentDeck.exe');
const smokeDirectory = join(run, 'smoke 验证');
const smokeProfile = join(smokeDirectory, 'profile');
mkdirSync(smokeProfile, { recursive: true });
const appearanceFile = join(smokeProfile, 'desktop-appearance.json');
const startingBounds = { x: 0, y: 0, width: 960, height: 620 };
writeFileSync(appearanceFile, JSON.stringify({ theme: 'light', bounds: startingBounds }));
const smoke = spawnSync(executable, ['--agentdeck-packaging-smoke'], {
  cwd: smokeDirectory,
  env: { ...process.env, AGENTDECK_DESKTOP_SMOKE_DIR: smokeDirectory },
  stdio: 'inherit',
  timeout: 60_000,
  windowsHide: true,
});
if (smoke.error) throw smoke.error;
const result = JSON.parse(readFileSync(join(smokeDirectory, 'result.json'), 'utf8'));
assert.equal(smoke.status, 0, result.error ?? 'Packaged desktop app failed.');
assert.equal(result.arch, 'x64');
assert(result.initialBounds.width <= startingBounds.width && result.initialBounds.height <= startingBounds.height,
  'The desktop window did not restore its prior size.');
const savedAppearance = JSON.parse(readFileSync(appearanceFile, 'utf8'));
assert.equal(savedAppearance.theme, 'dark');
assert.deepEqual(savedAppearance.bounds, result.windowBounds, 'The desktop window did not save its resized bounds.');
await assert.rejects(fetch(new URL('/health', result.origin), { signal: AbortSignal.timeout(3000) }),
  { name: 'TypeError' }, 'The local service was still reachable after desktop exit.');

const database = new DatabaseSync(join(smokeDirectory, 'data', 'state.sqlite'), { readOnly: true });
try {
  const saved = database.prepare('SELECT value FROM metadata WHERE key = ?').get('resourcePreferences');
  assert.equal(JSON.parse(saved.value).display.showBuiltin, true, 'The database did not retain the change.');
} finally {
  database.close();
}

console.log(`Validated Electron ${result.electron} (ABI ${result.modules}, ${result.arch}), SQLite persistence, and desktop recovery.`);
console.log(`Packaged executable: ${executable}`);
if (makeInstaller) {
  const installer = join(stage, 'out', 'make', 'squirrel.windows', 'x64', 'AgentDeck-Setup-x64.exe');
  assert(statSync(installer).size > 0, 'The Windows installer is empty.');
  console.log(`Windows installer: ${installer}`);
}
