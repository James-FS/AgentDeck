import { spawn, spawnSync } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
  rmdirSync, statSync, unlinkSync, writeFileSync } from 'node:fs'
import { createServer as socket } from 'node:net'
import { dirname, isAbsolute, join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { chromium, expect } from '@playwright/test'
import { createServer } from 'vite'

const evidence = process.env.AGENTDECK_P4_EVIDENCE
if (!evidence || !isAbsolute(evidence)) throw Error('An absolute isolated AGENTDECK_P4_EVIDENCE is required')
const exe = join(evidence, 'bin', 'agentdeck-p0.exe')
const digest = value => createHash('sha256').update(value).digest('hex')
if (digest(readFileSync(exe)) !== 'db17874c7f3877e79ab0b9a7e8fe979f6a49bd60e41815927ae173d668c1cc3d') {
  throw Error('Unexpected locked P4-2 executable')
}
const output = mkdtempSync(join(evidence, 'native-p4-'))
const home = join(output, 'fixture-home')
const codex = join(home, '.codex')
const configPath = join(codex, 'config.toml')
const nativePath = join(codex, 'skills', 'standalone')
const localPackage = join(home, 'local-copy')
const stock = join(home, 'offline-first')
const next = join(home, 'offline-second')
const secret = 'P4_SYNTHETIC_CREDENTIAL_' + randomUUID()
const expansion = 'P4_SYNTHETIC_EXPANSION_' + randomUUID()
const variable = '$' + '{FIXTURE_ENV}'
const config = '# keep\r\n[mcp_servers.existing]\r\ncommand = "NEVER_EXECUTE"\r\n'
  + '[mcp_servers.other]\r\nurl = "https://example.invalid"\r\nhttp_headers = { Authorization = "' + secret + '" }\r\n'
const skill = (name, text) => '---\nname: ' + name + '\ndescription: Synthetic fixture\n---\n' + text + '\n'
const originalNative = skill('standalone', 'NATIVE_SOURCE_MARKER')
const originalLocal = skill('local-copy', 'COPY_SOURCE_MARKER')
const oldGithub = skill('sample', 'GitHub previous content')
const newGithub = skill('sample', 'GitHub updated content')
const fixtures = [
  [configPath, config], [join(nativePath, 'SKILL.md'), originalNative],
  [join(localPackage, 'SKILL.md'), originalLocal], [join(stock, 'sample', 'SKILL.md'), oldGithub],
  [join(next, 'sample', 'SKILL.md'), newGithub],
  [join(codex, 'plugins/cache/local/codex-fixture/1/plugin.json'), JSON.stringify({
    '$schema': 'https://agent-plugins.org/schemas/1.0.0/plugin.schema.json', name: 'codex-fixture', version: '1',
  })],
  [join(home, '.agents/plugins/marketplace.json'), JSON.stringify({
    plugins: [{ name: 'catalog-only', source: { path: './not-installed' } }],
  })],
]
for (const [file, value] of fixtures) {
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, value)
}
for (const client of ['.claude', '.dsh']) mkdirSync(join(home, client, 'skills'), { recursive: true })

const patterns = [
  ['credential', secret], ['expansion', expansion],
].flatMap(([label, value]) => {
  const hex = digest(value)
  const utf = text => [Buffer.from(text), Buffer.from(text, 'utf16le')]
  return [
    ...utf(value).map(bytes => ({ label, type: 'raw', bytes })),
    ...[...utf(hex), ...utf(hex.toUpperCase()), Buffer.from(hex, 'hex')].map(bytes => ({ label, type: 'sha256', bytes })),
  ]
})
function inspect(channel, bytes) {
  const match = patterns.find(item => bytes.includes(item.bytes))
  if (match) throw Error(channel + ': ' + match.label + ' matched ' + match.type)
}
function record(name, data) {
  const bytes = Buffer.from(JSON.stringify(data, null, 2))
  inspect(name, bytes)
  writeFileSync(join(output, name + '.json'), bytes)
}
function exact(path, value) {
  expect(readFileSync(path).equals(Buffer.from(value)), 'unexpected bytes in ' + path).toBe(true)
}
function windowsPath(path) {
  return path.replace(/^\\\\\?\\/, '').replace(/^Global\\/, '').toLowerCase()
}
function layout(distribution, value) {
  const entry = distribution.entry_path
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command',
    '$ErrorActionPreference = "Stop"; $entry = Get-Item -LiteralPath $env:AGENTDECK_JUNCTION_ENTRY; $entry.LinkType; @($entry.Target)[0]',
  ], {
    env: { ...process.env, AGENTDECK_JUNCTION_ENTRY: entry.replace(/^\\\\\?\\/, '') },
    encoding: 'utf8', windowsHide: true,
  })
  if (result.error) throw result.error
  if (result.status !== 0) throw Error('Could not inspect isolated junction')
  const [kind, target] = result.stdout.trim().split(/\r?\n/)
  expect(kind).toBe('Junction')
  expect(windowsPath(target)).toBe(windowsPath(distribution.expected_source_path))
  exact(join(entry, 'SKILL.md'), value)
}
async function library(name) {
  const result = await page.evaluate(async () => {
    const { commands } = await import('/generated/bindings.ts')
    return commands.listLibrary()
  })
  record('ipc-' + name, result)
  expect(result.status).toBe('ok')
  return result.data
}

console.log('Isolated native P4 evidence directory', output)
const vite = await createServer({
  cacheDir: join(output, 'vite-cache'), configLoader: 'runner',
  server: { host: 'localhost', port: 5173, strictPort: true },
})
await vite.listen()
const stdout = []
const stderr = []
const errors = []
const consoleLogs = []
const requests = []
let app, browser, page
async function launch() {
  const socketProbe = socket()
  await new Promise(resolve => socketProbe.listen(0, '127.0.0.1', resolve))
  const debugPort = socketProbe.address().port
  await new Promise((resolve, reject) => socketProbe.close(error => error ? reject(error) : resolve()))
  const profile = join(output, 'webview-profile')
  const env = {
    ...process.env, AGENTDECK_TEST_ROOT: home, AGENTDECK_P0_WEBVIEW: profile,
    WEBVIEW2_USER_DATA_FOLDER: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=' + debugPort,
    CODEX_HOME: codex, CLAUDE_CONFIG_DIR: join(home, '.claude'), DSH_HOME: join(home, '.dsh'), FIXTURE_ENV: expansion,
  }
  delete env.AGENTDECK_P0_FIXTURE
  app = spawn(exe, [], { env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] })
  app.stdout.on('data', data => stdout.push(data))
  app.stderr.on('data', data => stderr.push(data))
  const base = 'http://127.0.0.1:' + debugPort
  await expect.poll(async () => {
    if (app.exitCode !== null) throw Error('Hidden app exited ' + app.exitCode)
    const response = await fetch(base + '/json/list').catch(() => null)
    return response?.ok ? (await response.json()).some(item => item.url.startsWith('http://localhost:5173')) : false
  }, { timeout: 20000 }).toBe(true)
  browser = await chromium.connectOverCDP(base)
  page = browser.contexts()[0].pages().find(item => item.url().startsWith('http://localhost:5173'))
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', message => consoleLogs.push(message.text()))
  page.on('request', event => {
    const url = new URL(event.url())
    if (['http:', 'https:'].includes(url.protocol) && !['localhost', '127.0.0.1', 'ipc.localhost'].includes(url.hostname)) {
      requests.push(url.hostname)
    }
  })
  await page.waitForLoadState('domcontentloaded')
  await page.evaluate(() => localStorage.setItem('ui.language', 'en'))
  await page.reload()
}

async function stop() {
  if (browser) await browser.close()
  if (app && app.exitCode === null && app.signalCode === null) {
    const closed = once(app, 'close')
    app.kill()
    await closed
  }
}

const button = name => page.getByRole('button', { name, exact: true })
const inPanel = name => page.locator('article').getByRole('button', { name, exact: true })
const input = name => page.getByRole('textbox', { name, exact: true })
const row = name => page.locator('button.resource').filter({ has: page.getByText(name, { exact: true }) })
const panel = () => page.locator('article')
const click = async locator => {
  await expect(locator).toBeVisible()
  await locator.click({ timeout: 7000 })
}
const confirm = name => click(page.locator('.confirm').getByRole('button', { name, exact: true }))
const completed = () => expect(page.getByRole('status').filter({ hasText: 'Operation completed.' })).toBeVisible()
async function target() {
  const select = page.getByRole('combobox', { name: 'Target instance', exact: true })
  const option = select.locator('option').filter({ hasText: /Codex/i })
  await expect(option).toHaveCount(1)
  await select.selectOption({ label: await option.textContent() })
}
async function source(name, proof) {
  const data = await library(proof)
  const items = data.items.filter(item => item.name === name)
  expect(items).toHaveLength(1)
  return { item: items[0], root: data.root, distribution: data.distributions.find(d => d.library_item_id === items[0].id) }
}
async function checkUi(label) {
  inspect(label, Buffer.from(await page.locator('body').innerText()))
}

async function managedFlow() {
  await click(page.getByRole('link', { name: 'Skills', exact: true }))
  await expect(row('standalone')).toBeVisible()
  await click(button('Managed Library'))
  await click(page.locator('summary').filter({hasText:'Create Skill'}))
  await input('New Skill name').fill('junction-probe')
  await click(button('Create Skill'))
  await completed()
  await expect(panel().getByRole('heading', { name: 'junction-probe', exact: true })).toBeVisible()
  const created = await source('junction-probe', 'created')
  const sourcePath = join(created.root, created.item.id, 'SKILL.md')
  const generated = readFileSync(sourcePath, 'utf8')
  expect(generated).toContain('# junction-probe')
  await target()
  await click(inPanel('Distribute'))
  await completed()
  const link = (await source('junction-probe', 'linked')).distribution
  layout(link, generated)

  await click(inPanel('Delete managed source'))
  await confirm('Delete managed source')
  await expect(page.getByRole('alert')).toContainText('1 distribution remains')
  layout(link, generated)

  // Change only this isolated link entry to simulate target drift without touching the managed source.
  rmdirSync(link.entry_path)
  mkdirSync(link.entry_path)
  const marker = join(link.entry_path, 'keep.txt')
  writeFileSync(marker, 'DO_NOT_REMOVE')
  const before = statSync(marker, { bigint: true }).mtimeNs
  await click(inPanel('Check health'))
  await expect(panel()).toContainText('Destination changed')
  exact(marker, 'DO_NOT_REMOVE')
  expect(statSync(marker, { bigint: true }).mtimeNs).toBe(before)
  unlinkSync(marker)
  rmdirSync(link.entry_path)
  await click(inPanel('Check health'))
  await expect(panel()).toContainText('Broken link or missing destination')
  expect(existsSync(link.entry_path)).toBe(false)
  await click(inPanel('Repair link'))
  expect(existsSync(link.entry_path)).toBe(false)
  await confirm('Repair link')
  await expect(panel()).toContainText('No health issues found.')
  layout(link, generated)

  await click(inPanel('Remove distribution'))
  await confirm('Remove distribution')
  await completed()
  expect(existsSync(link.entry_path)).toBe(false)
  exact(sourcePath, generated)
  await click(inPanel('Delete managed source'))
  await click(page.locator('.confirm').getByRole('button', { name: 'Cancel', exact: true }))
  exact(sourcePath, generated)

  const originalStamp = statSync(join(localPackage, 'SKILL.md'), { bigint: true }).mtimeNs
  await click(page.locator('summary').filter({hasText:'Import from folder'}))
  await input('Local directory path').fill(localPackage)
  await click(button('Copy into Managed Library'))
  await completed()
  const copied = await source('local-copy', 'local-copy')
  exact(join(localPackage, 'SKILL.md'), originalLocal)
  exact(join(copied.root, copied.item.id, 'SKILL.md'), originalLocal)
  expect(statSync(join(localPackage, 'SKILL.md'), { bigint: true }).mtimeNs).toBe(originalStamp)

  await click(button('Back to Skills snapshot'))
  await click(row('standalone'))
  await click(panel().locator('.native-actions summary'))
  await click(inPanel('Move to Recycle Bin'))
  await click(inPanel('Cancel'))
  exact(join(nativePath, 'SKILL.md'), originalNative)
  await click(panel().locator('.native-actions summary'))
  await click(inPanel('Convert to managed'))
  await click(inPanel('Convert to managed'))
  await expect(page.getByRole('status')).toContainText('Operation completed.')
  await click(button('Managed Library'))
  const converted = await source('standalone', 'converted')
  expect(windowsPath(converted.distribution.entry_path)).toBe(windowsPath(nativePath))
  layout(converted.distribution, originalNative)
  console.log('Created, linked, protected source, detected drift/break without writes, repaired, unlinked, copied and converted')
}

async function githubFlow() {
  await click(inPanel('Offline GitHub import'))
  await input('GitHub HTTPS URL').fill('https://github.com/team/repo')
  await input('Repository subpath').fill('sample')
  await input('40-character commit SHA').fill('a'.repeat(40))
  await click(inPanel('Preview import'))
  await expect(page.getByRole('alert')).toContainText('GitHub network transport is unavailable')
  await input('Offline snapshot path').fill(stock)
  await click(inPanel('Preview import'))
  await expect(panel()).toContainText('Local snapshot verified')
  await click(inPanel('Confirm import'))
  await expect(panel().getByRole('heading', { name: 'sample', exact: true })).toBeVisible()
  await target()
  await click(inPanel('Distribute'))
  await completed()
  const initial = await source('sample', 'github-import')
  layout(initial.distribution, oldGithub)
  await click(inPanel('Preview update'))
  await input('40-character commit SHA').fill('b'.repeat(40))
  await input('Offline snapshot path').fill(next)
  await click(inPanel('Preview update'))
  await expect(page.getByRole('list', { name: 'Differences' })).toContainText('SKILL.md')
  await expect(page.getByRole('list', { name: 'Affected distributions' })).toContainText(initial.distribution.entry_path)
  layout(initial.distribution, oldGithub)
  await click(inPanel('Confirm backup and update'))
  await expect(page.getByRole('status').filter({ hasText: 'Operation ID' })).toBeVisible()
  const updated = await source('sample', 'github-updated')
  layout(updated.distribution, newGithub)
  exact(join(stock, 'sample', 'SKILL.md'), oldGithub)
  exact(join(next, 'sample', 'SKILL.md'), newGithub)
  console.log('GitHub offline boundary, verified import, impacted links and confirmed update passed')
}

async function templateFlow() {
  await click(inPanel('New template'))
  await input('Command').fill('node')
  await input('Arguments').fill(variable)
  await input('Required environment variable names').fill('API_TOKEN')
  await click(inPanel('Save template'))
  await completed()
  await target()
  await click(inPanel('Preview template distribution'))
  const preview = page.getByRole('region', { name: 'Preview template distribution' })
  await expect(preview).toContainText('The target supports every template field.')
  await expect(preview).toContainText('[REDACTED]')
  await expect(preview).toContainText(variable)
  await checkUi('UI template preview')
  await click(inPanel('Confirm template distribution'))
  await expect(page.getByRole('status').filter({ hasText: 'Operation ID' })).toBeVisible()
  const saved = readFileSync(configPath, 'utf8')
  expect(saved.includes(variable) && saved.includes('$' + '{API_TOKEN}') && saved.includes('NEVER_EXECUTE')
    && saved.includes(secret) && !saved.includes(expansion)).toBe(true)

  await click(inPanel('New template'))
  await page.getByRole('combobox', { name: 'Transport', exact: true }).selectOption('Sse')
  await input('URL').fill('https://example.invalid/sse')
  await input('Required header names').fill('Authorization')
  await click(inPanel('Save template'))
  await completed()
  const stamp = statSync(configPath, { bigint: true }).mtimeNs
  await target()
  await click(inPanel('Preview template distribution'))
  await expect(page.getByRole('alert')).toContainText('Lossy conversion blocked')
  await expect(page.getByRole('list', { name: 'Unsupported fields on target' })).toContainText('transport.sse')
  await expect(inPanel('Confirm template distribution')).toHaveCount(0)
  exact(configPath, saved)
  expect(statSync(configPath, { bigint: true }).mtimeNs).toBe(stamp)
  await checkUi('UI incompatible template')
  await library('templates')
  console.log('Template creation, lossless redacted preview and distribution, literal variables and lossy rejection passed')
}

async function pluginFlow() {
  await click(inPanel('Plugin capabilities'))
  const select = page.getByRole('combobox', { name: 'Client', exact: true })
  for (const client of ['Codex', 'ClaudeCode', 'DeepSeekHarness']) {
    await select.selectOption(client)
    await click(inPanel('Check capabilities'))
    await expect(panel().locator('dd').filter({ hasText: 'UnsupportedOperation' })).toHaveCount(3)
    const result = await page.evaluate(async value => {
      const { commands } = await import('/generated/bindings.ts')
      return commands.pluginNativeCapabilities(value)
    }, client)
    record('ipc-plugin-' + client, result)
    expect(result.status).toBe('ok')
    const numbers = panel().locator('dd')
    await expect(numbers.nth(0)).toHaveText(String(result.data.catalog_entries))
    await expect(numbers.nth(1)).toHaveText(String(result.data.installed_entries))
    if (client === 'Codex') expect([result.data.catalog_entries, result.data.installed_entries]).toEqual([1, 1])
  }
  await checkUi('UI plugin capabilities')
  console.log('Plugin capability counts and native operation boundaries passed')
}

async function scenario() {
  await launch()
  await managedFlow()
  await githubFlow()
  await templateFlow()
  await pluginFlow()
  const db = new DatabaseSync(join(home, 'skills.db'), { readOnly: true })
  try {
    record('sqlite-audit', {
      library: db.prepare('SELECT * FROM library_items ORDER BY id').all(),
      distributions: db.prepare('SELECT * FROM distributions ORDER BY id').all(),
      operations: db.prepare('SELECT * FROM operations ORDER BY rowid').all(),
    })
  } finally {
    db.close()
  }
}

try {
  await scenario()
} finally {
  await stop()
  await vite.close()
  for (const name of readdirSync(home).filter(name => name.startsWith('skills.db'))) {
    inspect('SQLite ' + name, readFileSync(join(home, name)))
  }
  for (const [name, chunks] of [['stdout', stdout], ['stderr', stderr]]) {
    const bytes = Buffer.concat(chunks)
    inspect(name, bytes)
    writeFileSync(join(output, name + '.log'), bytes)
  }
  record('page-errors', errors)
  record('webview-console', consoleLogs)
  record('external-requests', requests)
  expect(errors).toEqual([])
  expect(requests).toEqual([])
  console.log('Zero credential or hash hits, external HTTP requests and page errors in checked channels')
}
