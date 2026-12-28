import { spawn } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { createServer as socket } from 'node:net'
import { dirname, isAbsolute, join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { chromium, expect } from '@playwright/test'
import { createServer } from 'vite'

const target = process.env.CARGO_TARGET_DIR
const evidence = process.env.AGENTDECK_P3_EVIDENCE
if (!target || !isAbsolute(target) || !evidence || !isAbsolute(evidence)) {
  throw Error('Absolute isolated CARGO_TARGET_DIR and AGENTDECK_P3_EVIDENCE are required')
}
const output = mkdtempSync(join(evidence, 'native-p3-'))
const home = join(output, 'fixture-home')
const configPath = join(home, '.codex/config.toml')
const skillPath = join(home, '.codex/skills/probe/SKILL.md')
const profile = join(output, 'webview-profile')
const secret = 'P3_SYNTHETIC_CREDENTIAL_' + randomUUID()
const neverExpand = 'P3_SYNTHETIC_EXPANSION_' + randomUUID()
const variable = '$' + '{FIXTURE_ENV}'
const digest = value => createHash('sha256').update(value).digest('hex')
const originalSkill = '---\nname: probe\ndescription: Original description\n---\nOriginal body\n'
const editedSkill = originalSkill.replace('Original description', 'Edited description').replace('Original body', 'Edited body')
const externalSkill = editedSkill.replace('Edited body', 'External markdown line')
const originalConfig = [
  '\uFEFF# preserve this comment',
  '[foo."a.b"]',
  's = """abc',
  'enabled = true"""',
  '[[skills.config]]',
  "path = '" + skillPath + "'",
  'enabled = true # target only',
  '[mcp_servers.first]',
  'command = "fixture-never-execute" # preserve this comment',
  'args = ["' + variable + '"]',
  '[mcp_servers.other]',
  'url = "https://example.invalid"',
  'http_headers = { Authorization = "' + secret + '" }',
  '',
].join('\r\n')
const disabledConfig = originalConfig.replace('enabled = true # target only', 'enabled = false # target only')
const updatedConfig = originalConfig.replace('fixture-never-execute', 'fixture-never-execute-updated')
const externalConfig = originalConfig.replace('fixture-never-execute', 'fixture-never-execute-external')
for (const [path, contents] of [[configPath, originalConfig], [skillPath, originalSkill]]) {
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, contents)
}
for (const client of ['.claude', '.dsh']) mkdirSync(join(home, client, 'skills'), { recursive: true })

const privateValues = [secret, neverExpand]
const forbiddenDigests = [...privateValues, originalConfig, disabledConfig, updatedConfig, externalConfig].map(digest)
const patterns = [...privateValues, ...forbiddenDigests, ...forbiddenDigests.map(x => x.toUpperCase())]
  .flatMap(value => [Buffer.from(value), Buffer.from(value, 'utf16le')])
  .concat(forbiddenDigests.map(value => Buffer.from(value, 'hex')))
function inspect(label, bytes) {
  if (patterns.some(value => bytes.includes(value))) throw Error(label + ' contained a credential or forbidden hash')
}
function record(name, data) {
  const bytes = Buffer.from(JSON.stringify(data, null, 2))
  inspect(name, bytes)
  writeFileSync(join(output, name + '.json'), bytes)
}
function onDisk(path, expected) {
  expect(readFileSync(path).equals(Buffer.from(expected)), 'Exact bytes of ' + path).toBe(true)
}

console.log('Isolated native P3 evidence directory', output)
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
  const probe = socket()
  await new Promise(resolve => probe.listen(0, '127.0.0.1', resolve))
  const debugPort = probe.address().port
  await new Promise((resolve, reject) => probe.close(error => error ? reject(error) : resolve()))
  const env = {
    ...process.env, AGENTDECK_TEST_ROOT: home, AGENTDECK_P0_WEBVIEW: profile,
    WEBVIEW2_USER_DATA_FOLDER: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=' + debugPort,
    CODEX_HOME: join(home, '.codex'), CLAUDE_CONFIG_DIR: join(home, '.claude'), DSH_HOME: join(home, '.dsh'),
    FIXTURE_ENV: neverExpand,
  }
  delete env.AGENTDECK_P0_FIXTURE
  app = spawn(join(target, 'debug', 'agentdeck-p0.exe'), [], { env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] })
  app.stdout.on('data', chunk => stdout.push(chunk))
  app.stderr.on('data', chunk => stderr.push(chunk))
  const base = 'http://127.0.0.1:' + debugPort
  await expect.poll(async () => {
    if (app.exitCode !== null) throw Error('Hidden app exited ' + app.exitCode)
    const response = await fetch(base + '/json/list').catch(() => null)
    return response?.ok ? (await response.json()).some(item => item.url.startsWith('http://localhost:5173')) : false
  }, { timeout: 20000 }).toBe(true)
  browser = await chromium.connectOverCDP(base)
  const context = browser.contexts()[0]
  page = context.pages().find(item => item.url().startsWith('http://localhost:5173'))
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
const inDetail = name => page.locator('article').getByRole('button', { name, exact: true })
const click = async control => {
  await expect(control).toBeVisible()
  await control.click()
}
const navigate = name => click(page.getByRole('link', { name, exact: true }))
const backupDir = join(home, 'backups')
async function audit(name, operationId) {
  const data = await page.evaluate(async id => {
    const { commands } = await import('/generated/bindings.ts')
    const history = await commands.listOperations(null, 0)
    return { history, preview: id ? await commands.previewRestore(id) : null }
  }, operationId ?? null)
  record(name, data)
  expect(data.history.status).toBe('ok')
  if (operationId) expect(data.preview.status).toBe('ok')
  return data
}
async function chooseOperation(id, targetId, action) {
  await page.getByRole('textbox', { name: 'Target ID' }).fill(targetId)
  const row = page.locator('button.operation').filter({ hasText: action })
  await expect(row).toHaveCount(1)
  await click(row)
  await expect(page.locator('article')).toContainText(id)
  await expect(page.locator('article')).toContainText('Backup available')
  await click(button('Preview restore'))
}
async function confirmExternalRestore() {
  await expect(page.getByRole('alert')).toContainText('external change')
  await expect(button('Confirm restore')).toBeDisabled()
  await page.getByRole('checkbox', { name: 'I reviewed the differences and confirm overwriting the external change' }).check()
  await click(button('Confirm restore'))
  await expect(page.getByRole('status')).toContainText('Restored. Operation ID:')
}

async function scenario() {
  await launch()
  await navigate('Skills')
  await expect(page.locator('button.resource')).toHaveCount(1)
  for (const [action, state, bytes] of [
    ['Disable', 'Disabled in config', disabledConfig], ['Enable', 'Enabled in config', originalConfig],
  ]) {
    await click(inDetail(action))
    await expect(page.locator('article')).toContainText('backup before writing')
    await click(inDetail('Confirm state change'))
    await expect(page.getByRole('status')).toContainText('Configuration state updated.')
    await expect(page.locator('article')).toContainText(state)
    onDisk(configPath, bytes)
  }

  for (const name of ['Favorite', 'Self-made']) {
    await click(inDetail(name))
    await expect(inDetail(name)).toHaveAttribute('aria-pressed', 'true')
  }
  await click(inDetail('Edit'))
  await expect(page.getByRole('textbox', { name: 'New SKILL.md contents' })).toBeEmpty()
  await page.getByRole('textbox', { name: 'New SKILL.md contents' }).fill(editedSkill)
  await click(inDetail('Review save'))
  await click(inDetail('Confirm save'))
  await expect(page.getByRole('status')).toContainText('Saved. Operation ID:')
  await expect(page.locator('article')).toContainText('Edited description')
  await click(button('Refresh'))
  await expect(page.locator('article')).toContainText('Edited description')
  for (const name of ['Favorite', 'Self-made']) await expect(inDetail(name)).toHaveAttribute('aria-pressed', 'true')
  onDisk(skillPath, editedSkill)
  const [{ id: skillSave, target: skillResource, action: skillAction }] = (await audit('skill-save-ipc')).history.data
  expect(skillAction).toBe('save')
  onDisk(join(backupDir, skillSave), originalSkill)
  console.log('Skill toggle byte preservation, text save, preference retention and backup passed')

  await navigate('Activity')
  writeFileSync(skillPath, externalSkill)
  await chooseOperation(skillSave, skillResource, 'Save')
  await expect(page.getByRole('region', { name: 'Differences' })).toContainText('External markdown line')
  await expect(page.getByRole('region', { name: 'Differences' })).toContainText('Original body')
  await confirmExternalRestore()
  onDisk(skillPath, originalSkill)
  const [{ id: skillRestore, action: restoreAction }] = (await audit('skill-restored-ipc')).history.data
  expect(restoreAction).toBe('restore')
  onDisk(join(backupDir, skillRestore), externalSkill)
  console.log('Markdown history diff, explicit external conflict acknowledgment and restore passed')

  await navigate('MCP')
  const row = page.locator('button.resource').filter({ has: page.getByText('first', { exact: true }) })
  await click(row)
  await click(inDetail('Static check and edit'))
  const stamp = statSync(configPath, { bigint: true }).mtimeNs
  const badConfig = "[mcp_servers.first]\nurl='file://invalid-probe-value'\n"
  await page.getByRole('textbox', { name: 'Paste complete configuration' }).fill(badConfig)
  await click(inDetail('Static check'))
  const staticIssues = page.getByRole('list', { name: 'Static check issues' })
  await expect(staticIssues).toContainText('Invalid HTTP URL')
  await expect(staticIssues).not.toContainText('invalid-probe-value')
  await expect(inDetail('Review save')).toBeDisabled()
  onDisk(configPath, originalConfig)
  expect(statSync(configPath, { bigint: true }).mtimeNs).toBe(stamp)
  record('static-ipc', await page.evaluate(async input => {
    const { commands } = await import('/generated/bindings.ts')
    return commands.validateMcpConfig('Toml', input)
  }, badConfig))
  const mode = page.getByRole('combobox', { name: 'Edit mode', exact: true })
  await expect(mode).toBeVisible()
  await mode.selectOption('field')
  await page.getByRole('textbox', { name: 'New field value' }).fill('fixture-never-execute-updated')
  await click(inDetail('Review save'))
  await click(inDetail('Confirm save'))
  await expect(page.getByRole('status').filter({ hasText: 'MCP configuration saved.' })).toBeVisible()
  onDisk(configPath, updatedConfig)
  const [{ id: mcpSave, target: mcpBinding, action: mcpAction }] = (await audit('mcp-save-ipc')).history.data
  expect(mcpAction).toBe('mcp')
  onDisk(join(backupDir, mcpSave), originalConfig)
  inspect('MCP UI', Buffer.from(await page.locator('body').innerText()))

  await navigate('Activity')
  writeFileSync(configPath, externalConfig)
  await chooseOperation(mcpSave, mcpBinding, 'Edit MCP')
  const diff = page.getByRole('region', { name: 'Differences' })
  await expect(diff).toContainText('opaque concurrency token')
  await expect(diff).toContainText('[REDACTED:current]')
  await expect(diff).toContainText('[REDACTED:backup]')
  inspect('Sensitive History UI', Buffer.from(await page.locator('body').innerText()))
  const sensitive = await audit('mcp-sensitive-preview-ipc', mcpSave)
  expect(sensitive.preview.data.redacted).toBe(true)
  expect(sensitive.preview.data.current_version).toBeNull()
  expect(sensitive.preview.data.external_change).toBe(true)
  const saved = sensitive.history.data.find(entry => entry.id === mcpSave)
  expect([saved.before_version, saved.after_version]).toEqual(['', ''])
  await confirmExternalRestore()
  onDisk(configPath, originalConfig)
  const [{ id: mcpRestore, action: restoredMcp }] = (await audit('mcp-restored-ipc')).history.data
  expect(restoredMcp).toBe('restore')
  onDisk(join(backupDir, mcpRestore), externalConfig)
  expect(existsSync(join(backupDir, 'version.key'))).toBe(true)

  const dbPath = join(home, 'skills.db')
  const db = new DatabaseSync(dbPath, { readOnly: true })
  try {
    const journal = db.prepare('SELECT * FROM operations ORDER BY rowid').all()
    const backups = db.prepare('SELECT operation FROM backups ORDER BY operation').all()
    expect(journal.map(row => row.action)).toEqual(['toggle', 'toggle', 'save', 'restore', 'mcp', 'restore'])
    expect(backups.map(row => row.operation).sort()).toEqual(journal.map(row => row.id).sort())
    const tokens = journal.filter(row => row.locator === 'mcp').flatMap(row => [row.before_version, row.after_version])
    expect(tokens).toHaveLength(4)
    expect(tokens.every(token => token.startsWith('v1:'))).toBe(true)
    record('sqlite-operations-and-backups', { journal, backups })
  } finally {
    db.close()
  }
  console.log('MCP static issues without writes, safe field save, HMAC restore and SQLite audit passed')
}

let scenarioFailure
try {
  await scenario()
} catch (error) {
  scenarioFailure = error
} finally {
  await stop()
  await vite.close()
  if (scenarioFailure) {
    const data = Buffer.from(scenarioFailure.stack ?? String(scenarioFailure))
    inspect('Scenario failure details', data)
    writeFileSync(join(output, 'scenario-failure.log'), data)
  }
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
  console.log('No credential or forbidden hash in inspected IPC, UI, SQLite or logs; zero external HTTP requests')
}
if (scenarioFailure) throw scenarioFailure
