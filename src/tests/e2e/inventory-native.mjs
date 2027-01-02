// Run from src/ after cargo build --locked with a new isolated CARGO_TARGET_DIR.
import { spawn } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, utimesSync, writeFileSync } from 'node:fs'
import { createServer as socket } from 'node:net'
import { dirname, isAbsolute, join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { chromium, expect } from '@playwright/test'
import { createServer } from 'vite'

const target = process.env.CARGO_TARGET_DIR
const projectSkillsOnly = process.argv.includes('--project-skills')
const compareSkillsOnly = process.argv.includes('--compare-skills')
const compareProjectSkillsOnly = process.argv.includes('--compare-project-skills')
const comparePluginMcpOnly = process.argv.includes('--compare-plugin-mcp')
const comparePluginSkillsOnly = process.argv.includes('--compare-plugin-skills')
const preferencesAndOriginsOnly = process.argv.includes('--preferences-and-origins')
const captureDisclosure = comparePluginMcpOnly || preferencesAndOriginsOnly || comparePluginSkillsOnly
if (!target || !isAbsolute(target)) throw Error('An absolute isolated CARGO_TARGET_DIR is required')
const output = mkdtempSync(join(target, 'native-inventory-'))
const home = join(output, 'fixture-home')
const project = join(home, 'registered-fixture')
const secret = 'NON_EXECUTABLE_FIXTURE_' + randomUUID()
const never = 'agentdeck-fixture-never-execute'
const claudePackage = join(home, '.claude/plugins/cache/local/claude-fixture/1')
const harnessPatch = '- id: harness-row\n  name: "@deepseek-ai/dsh-mcp-client"\n  config:\n'
const skill = name => '---\nname: ' + name + '\ndescription: Synthetic skill\n---\nFixture only.\n'
const localServer = name => ({ mcpServers: { [name]: { command: never, env: { TOKEN: secret } } } })
const inputs = {
  '.codex/config.toml': '[mcp_servers.codex-user]\ncommand="' + never + '"\nenabled=false\n[mcp_servers.codex-user.env]\nTOKEN="' + secret + '"\n[plugins."codex-fixture@local"]\nenabled=false\n',
  '.codex/plugins/cache/local/codex-fixture/1/plugin.json': {
    '$schema': 'https://agent-plugins.org/schemas/1.0.0/plugin.schema.json', name: 'codex-fixture', version: '1',
    skills: './skills', mcpServers: './mcp.json',
  },
  '.codex/plugins/cache/local/codex-fixture/1/skills/owned/SKILL.md': skill('codex-owned-skill'),
  '.codex/plugins/cache/local/codex-fixture/1/undeclared/ignored/SKILL.md': skill('undeclared-cache-skill'),
  '.codex/plugins/cache/local/codex-fixture/1/mcp.json': localServer('codex-owned-server'),
  '.codex/skills/standalone/SKILL.md': skill('unowned-skill'),
  '.agents/plugins/marketplace.json': { plugins: [{ name: 'catalog-only', source: { path: './not-installed' } }] },
  '.claude/plugins/cache/local/claude-fixture/1/.claude-plugin/plugin.json': {
    name: 'claude-fixture', skills: ['./skills'], mcpServers: './.mcp.json',
  },
  '.claude/plugins/cache/local/claude-fixture/1/skills/owned/SKILL.md': skill('claude-owned-skill'),
  '.claude/plugins/cache/local/claude-fixture/1/.mcp.json': localServer('claude-owned-server'),
  '.claude/plugins/installed_plugins.json': {
    version: 2, plugins: { 'claude-fixture@local': [{ scope: 'user', installPath: claudePackage }] },
  },
  '.claude/settings.json': { enabledPlugins: { 'claude-fixture@local': true }, env: { TOKEN: secret } },
  '.claude.json': { mcpServers: { 'claude-user': { type: 'sse', url: 'https://example.invalid/never', headers: { Authorization: secret } } } },
  '.claude/market/.claude-plugin/marketplace.json': { plugins: [{ name: 'claude-catalog-unwired', source: './local' }] },
  '.dsh/profiles/dev/package.json': { dsh: { profile: { bundles: ['@local/harness-fixture'] } } },
  '.dsh/profiles/dev/node_modules/@local/harness-fixture/package.json': {
    name: '@local/harness-fixture', dsh: { bundle: { patch: './cordis.patch.yml' } },
  },
  '.dsh/profiles/dev/node_modules/@local/harness-fixture/cordis.patch.yml':
    harnessPatch + '    serverName: harness-owned\n    transport: stdio\n    command: ' + never + '\n',
  '.dsh/cordis.patch.yml': harnessPatch + '    serverName: harness-user\n    transport: streamable-http\n    url: https://example.invalid/never\n    headers:\n      Authorization: ' + secret + '\n',
  '.dsh/index.json': { format: 1, title: 'Fixture', plugins: [{ name: 'harness-catalog-unwired', versions: [{ version: '1', source: { type: 'npm' } }] }] },
  'registered-fixture/.codex/config.toml': '[mcp_servers.codex-project]\ncommand="' + never + '"\n',
  'registered-fixture/.mcp.json': { mcpServers: { 'claude-project': { command: never } } },
  'registered-fixture/cordis.patch.yml': harnessPatch + '    serverName: harness-project-unwired\n    transport: stdio\n    command: ' + never + '\n',
  'unregistered-fixture/.codex/config.toml': '[mcp_servers.unregistered-codex]\ncommand="' + never + '"\n',
  'unregistered-fixture/.mcp.json': { mcpServers: { 'unregistered-claude': { command: never } } },
}
const leftRoot = compareProjectSkillsOnly ? 'registered-fixture/.claude/skills' : '.codex/skills'
const rightRoot = compareProjectSkillsOnly ? 'registered-fixture/.dsh/skills' : leftRoot
const pluginSkillRoot = owner => '.codex/plugins/cache/local/' + owner + '/1'
const pluginSkillFile = owner => pluginSkillRoot(owner) + '/skills/shared/SKILL.md'
const leftFixture = comparePluginSkillsOnly ? pluginSkillFile('compare-first') : leftRoot + '/compare-first/SKILL.md'
const rightFixture = comparePluginSkillsOnly ? pluginSkillFile('compare-right') : rightRoot + '/compare-right/SKILL.md'
const copyFixture = comparePluginSkillsOnly ? pluginSkillFile('compare-copy') : leftRoot + '/compare-copy/SKILL.md'
const leftBody = 'LEFT_BODY_FIXTURE'
const rightBody = 'RIGHT_BODY_FIXTURE'
const changedBody = 'Changed externally'
if (preferencesAndOriginsOnly) {
  inputs['.codex/skills/.system/builtin-fixture/SKILL.md'] = skill('builtin-fixture')
}
const fixedTime = 1700000000
const comparePackages = [1, 2, 3].map(n => '.codex/plugins/cache/local/compare-plugin/' + n)
const changedManifest = comparePackages[1] + '/plugin.json'
const privateValues = [secret]
if (comparePluginSkillsOnly) {
  privateValues.push(leftBody, rightBody, changedBody)
  for (const name of ['compare-first', 'compare-right', 'compare-copy']) {
    inputs[pluginSkillRoot(name) + '/plugin.json'] = {
      '$schema': 'https://agent-plugins.org/schemas/1.0.0/plugin.schema.json',
      name, version: '1', skills: './skills',
    }
  }
}
if (comparePluginMcpOnly) {
  for (const [index, dir] of comparePackages.entries()) {
    inputs[dir + '/plugin.json'] = {
      '$schema': 'https://agent-plugins.org/schemas/1.0.0/plugin.schema.json', name: 'compare-plugin',
    }
    inputs[dir + '/hooks/fixture.txt'] = index === 1 ? 'Different undeclared file' : 'Shared undeclared file'
  }
  function sentinel(field) {
    const value = 'COMPARE_' + field + '_' + randomUUID()
    privateValues.push(value)
    return value
  }
  for (const path of [
    '.codex/plugins/cache/local/codex-fixture/1/mcp.json',
    '.claude/plugins/cache/local/claude-fixture/1/.mcp.json',
  ]) {
    const url = 'https://example.invalid/' + sentinel('URL')
    privateValues.push(url)
    inputs[path] = { mcpServers: {
      'compare-stdio': { type: 'stdio', command: sentinel('COMMAND'), env: { TOKEN: sentinel('ENV') } },
      'compare-http': { type: 'http', url, headers: { Authorization: sentinel('HEADER') } },
    } }
  }
}
const disclosurePatterns = privateValues.flatMap(value => {
  const digest = createHash('sha256').update(value).digest()
  const hex = digest.toString('hex')
  return [value, hex, hex.toUpperCase()].flatMap(text => [Buffer.from(text), Buffer.from(text, 'utf16le')])
    .concat(digest)
})

function assertPrivate(bytes, label) {
  expect(disclosurePatterns.some(value => bytes.includes(value)), label + ' leaked a private value or hash').toBe(false)
}
if (compareSkillsOnly || compareProjectSkillsOnly || comparePluginSkillsOnly) Object.assign(inputs, {
  [leftFixture]: skill('compare-fixture') + leftBody + '\n',
  [copyFixture]: skill('compare-fixture') + leftBody + '\n',
  [rightFixture]: skill('compare-fixture') + rightBody + '\n',
})
if (projectSkillsOnly) Object.assign(inputs, {
  'registered-fixture/.claude/skills/claude-project/SKILL.md': 'Claude project body only\n',
  'registered-fixture/.dsh/skills/harness-project/SKILL.md': skill('harness-project'),
  'registered-fixture/.agents/skills/harness-flat.md': skill('harness-flat'),
  'unregistered-fixture/.claude/skills/ignored/SKILL.md': skill('unregistered-claude-skill'),
  'unregistered-fixture/.dsh/skills/ignored.md': skill('unregistered-harness-skill'),
})
for (const [name, contents] of Object.entries(inputs)) {
  const file = join(home, name)
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, typeof contents === 'string' ? contents : JSON.stringify(contents))
}
for (const client of ['.claude', '.dsh']) mkdirSync(join(home, client, 'skills'))
if (compareSkillsOnly || compareProjectSkillsOnly || comparePluginSkillsOnly) utimesSync(join(home, rightFixture), fixedTime, fixedTime)
if (comparePluginMcpOnly) utimesSync(join(home, changedManifest), fixedTime, fixedTime)

function manifest() {
  const roots = ['.codex', '.agents', '.claude', '.dsh', 'registered-fixture', 'unregistered-fixture']
  const files = roots.flatMap(root => readdirSync(join(home, root), { recursive: true })
    .map(child => join(root, child))).concat('.claude.json')
  return files.sort().flatMap(name => {
    const path = join(home, name)
    const metadata = statSync(path, { bigint: true })
    if (!metadata.isFile()) return []
    return [{ name, size: String(metadata.size), mtimeNs: String(metadata.mtimeNs),
      sha256: createHash('sha256').update(readFileSync(path)).digest('hex') }]
  })
}

function record(name, value) {
  const data = JSON.stringify(value, null, 2)
  assertPrivate(Buffer.from(data), 'Evidence or IPC')
  writeFileSync(join(output, name + '.json'), data)
}

const before = manifest()
record('source-before', before)
expect(before).toHaveLength(Object.keys(inputs).length)
console.log('Isolated inventory evidence directory', output)
const vite = await createServer({
  cacheDir: join(output, 'vite-cache'),
  configLoader: 'runner',
  server: { host: 'localhost', port: 5173, strictPort: true },
})
await vite.listen()
let app, browser, page
const childOutput = []
const childStdout = []
const childStderr = []
const pageLogs = []
const pageErrors = []
const externalRequests = []

async function launch(label) {
  const port = socket()
  await new Promise(resolve => port.listen(0, '127.0.0.1', resolve))
  const debugPort = port.address().port
  await new Promise((resolve, reject) => port.close(error => error ? reject(error) : resolve()))
  const profile = join(output, 'profile-' + label)
  const env = {
    ...process.env,
    AGENTDECK_TEST_ROOT: home, AGENTDECK_P0_WEBVIEW: profile,
    WEBVIEW2_USER_DATA_FOLDER: profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=' + debugPort,
    CODEX_HOME: join(home, '.codex'), CLAUDE_CONFIG_DIR: join(home, '.claude'), DSH_HOME: join(home, '.dsh'),
  }
  delete env.AGENTDECK_P0_FIXTURE
  app = spawn(join(target, 'debug', 'agentdeck-p0.exe'), [], { env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] })
  app.stdout.on('data', chunk => { childOutput.push(chunk); childStdout.push(chunk) })
  app.stderr.on('data', chunk => { childOutput.push(chunk); childStderr.push(chunk) })
  const url = 'http://127.0.0.1:' + debugPort
  await expect.poll(async () => {
    if (app.exitCode !== null) throw Error('Hidden app exited ' + app.exitCode)
    const response = await fetch(url + '/json/list').catch(() => null)
    return response?.ok ? (await response.json()).some(item => item.url.startsWith('http://localhost:5173')) : false
  }, { timeout: 20000 }).toBe(true)
  browser = await chromium.connectOverCDP(url)
  const context = browser.contexts()[0]
  const isApp = candidate => candidate.url().startsWith('http://localhost:5173')
  await expect.poll(() => context.pages().some(isApp)).toBe(true)
  page = context.pages().find(isApp)
  page.on('pageerror', error => pageErrors.push(error.message))
  if (captureDisclosure) page.on('console', message => pageLogs.push(message.text()))
  page.on('request', request => {
    const url = new URL(request.url())
    if ((url.protocol === 'http:' || url.protocol === 'https:')
      && !['localhost', '127.0.0.1', 'ipc.localhost'].includes(url.hostname)) externalRequests.push(url.hostname)
  })
  await page.waitForLoadState('domcontentloaded')
  await page.evaluate(() => localStorage.setItem('ui.language', 'en'))
  await page.reload()
  await expect(page.getByRole('link', { name: 'Plugins', exact: true })).toBeVisible()
}

async function stop() {
  if (browser) await browser.close()
  browser = undefined
  if (app && app.exitCode === null && app.signalCode === null) {
    const exited = once(app, 'close')
    app.kill()
    await exited
  }
  app = undefined
}

function verifyNoDisclosure() {
  expect(Buffer.concat(childOutput).includes(secret), 'fixture secret leaked into the app log').toBe(false)
  expect(pageErrors.some(message => message.includes(secret)), 'fixture secret leaked into page errors').toBe(false)
  expect(pageErrors).toEqual([])
  expect(externalRequests).toEqual([])
}

async function snapshot() {
  return page.evaluate(async () => {
    const { commands } = await import('/generated/bindings.ts')
    function unwrap(result) {
      if (result.status === 'error') throw Error(result.error.kind + ' · ' + result.error.context)
      return result.data
    }
    const inventory = {}
    for (const kind of ['Plugin', 'Catalog', 'Mcp', 'Skill']) {
      const result = unwrap(await commands.listInventory({
        kind, offset: 0, keyword: '', favorite: false, authored: false,
      }))
      if (result.next !== null) throw Error('Unexpected fixture pagination')
      inventory[kind] = await Promise.all(result.items.map(async item => ({
        item, detail: unwrap(await commands.getInventoryEntry(item.binding_id)),
      })))
    }
    return { projects: unwrap(await commands.listProjects()), inventory }
  })
}

async function navigate(label) {
  await page.getByRole('link', { name: label, exact: true }).click()
  await expect(page.getByRole('heading', { name: label, exact: true })).toBeVisible()
}

async function selectRow(name, source, target, status = 'Configuration unknown') {
  const row = page.locator('button.resource').filter({ has: page.getByText(name, { exact: true }) })
  await row.click()
  const detail = page.locator('article')
  await expect(detail.getByRole('heading', { name, exact: true })).toBeVisible()
  await expect(detail).toContainText(source)
  if (status) await expect(detail).toContainText(status)
  else await expect(detail.locator('.resource-status')).toHaveCount(0)
  await expect(detail).toContainText(target)
  expect((await detail.innerText()).includes(secret), 'fixture secret leaked into detail').toBe(false)
  return detail
}

const dbPath = join(home, 'skills.db')
function diskSnapshot() {
  const db = new DatabaseSync(dbPath, { readOnly: true })
  try {
    return {
      projects: db.prepare('SELECT root FROM registered_projects ORDER BY root').all().map(row => row.root),
      entries: db.prepare('SELECT id, resource, agent, owner, data FROM local_entries ORDER BY id').all()
        .map(row => ({ ...row, data: JSON.parse(row.data) })),
      agents: db.prepare('SELECT id, data FROM agents ORDER BY id').all()
        .map(row => ({ id: row.id, client: JSON.parse(row.data).client })),
      skillBindings: db.prepare('SELECT id, skill FROM bindings ORDER BY id').all(),
    }
  } finally {
    db.close()
  }
}

async function projectSkillsScenario() {
  const openSkills = async () => {
    await navigate('Skills')
    await page.locator('.skill-extra summary').click()
    await page.getByRole('button', { name: 'Project skills', exact: true }).click()
    await expect(page.getByRole('heading', { name: 'Project skills', exact: true })).toBeVisible()
  }
  const checkProject = async registered => {
    await page.getByRole('combobox', { name: 'Scope' }).selectOption(registered.id)
    await expect(page.locator('button.resource')).toHaveCount(3)
    for (const [name, target] of [
      ['claude-project', '.claude\\skills'], ['harness-project', '.dsh\\skills'],
      ['harness-flat', '.agents\\skills\\harness-flat.md'],
    ]) {
      const detail = await selectRow(name, 'Project', target)
      await expect(detail).toContainText(registered.root)
    }
  }
  await launch('project-first')
  await openSkills()
  await expect(page.getByText('No matching resources', { exact: true })).toBeVisible()
  expect((await snapshot()).projects).toEqual([])
  await page.locator('fieldset.filters details summary').click()
  await page.getByRole('textbox', { name: 'Project root' }).fill(project)
  await page.getByRole('button', { name: 'Register project', exact: true }).click()
  await expect(page.getByRole('combobox', { name: 'Scope' }).locator('option')
    .filter({ hasText: 'registered-fixture' })).toHaveCount(1)
  const [registered] = (await snapshot()).projects
  await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  await checkProject(registered)
  const committed = await snapshot()
  expect(committed.inventory.Skill.filter(row => row.item.origin === 'Project')).toHaveLength(3)
  record('project-ipc', committed)
  await stop()
  const db = diskSnapshot()
  const rows = db.entries.filter(row => row.data.kind === 'Skill' && row.data.origin === 'Project')
  expect(rows).toHaveLength(3)
  expect(rows.every(row => row.data.scope.Project.id === registered.id)).toBe(true)
  record('project-sqlite', db)
  await launch('project-reopen')
  await openSkills()
  await checkProject(registered)
  expect(await snapshot()).toEqual(committed)
  await stop()
  expect(diskSnapshot()).toEqual(db)
  console.log('Registered Claude and Harness project Skills, source boundaries, and restart passed')
}

async function compareSkillsScenario() {
  await launch('compare-skills')
  await navigate('Skills')
  if (comparePluginSkillsOnly) {
    const viewName = 'Plugin-provided skills'
    await page.locator('.skill-extra summary').click()
    await page.getByRole('button', { name: viewName, exact: true }).click()
    await expect(page.getByRole('heading', { name: viewName, exact: true })).toBeVisible()
    await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  }
  if (compareProjectSkillsOnly) {
    await page.locator('.skill-extra summary').click()
    await page.getByRole('button', { name: 'Project skills', exact: true }).click()
    await page.locator('fieldset.filters details summary').click()
    await page.getByRole('textbox', { name: 'Project root' }).fill(project)
    await page.getByRole('button', { name: 'Register project', exact: true }).click()
    const scope = page.getByRole('combobox', { name: 'Scope' })
    await expect(scope.locator('option').filter({ hasText: 'registered-fixture' })).toHaveCount(1)
    const [registered] = (await snapshot()).projects
    await scope.selectOption(registered.id)
    await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  }
  await page.getByRole('textbox', { name: 'Search resources' }).fill('compare-fixture')
  await expect(page.locator('button.resource')).toHaveCount(compareProjectSkillsOnly || comparePluginSkillsOnly ? 3 : 2)
  const article = page.locator('article')
  const click = name => article.getByRole('button', { name, exact: true }).click()
  await click('Compare copies')
  const left = article.getByRole('combobox', { name: 'Left copy' })
  const right = article.getByRole('combobox', { name: 'Right copy' })
  await expect(left.locator('option')).toHaveCount(3)
  const choose = async (input, folder) => {
    const option = input.locator('option').filter({ hasText: '\\' + folder + '\\' })
    await expect(option).toHaveCount(1)
    await input.selectOption({ label: await option.textContent() })
  }
  await choose(left, 'compare-first')
  await choose(right, 'compare-right')
  await click('Compare')
  const diff = article.getByRole('region', { name: 'Differences' })
  await expect(diff).toContainText(leftBody)
  await expect(diff).toContainText(rightBody)
  await expect(diff).toContainText('Indexed version')
  await expect(diff).toContainText('Current version')
  const expectedPath = (fixture, folder) => comparePluginSkillsOnly ? join(home, fixture) : folder + '\\SKILL.md'
  await expect(article.getByRole('region', { name: 'Left copy' }))
    .toContainText(expectedPath(leftFixture, 'compare-first'))
  await expect(article.getByRole('region', { name: 'Right copy' }))
    .toContainText(expectedPath(rightFixture, 'compare-right'))
  if (comparePluginSkillsOnly) {
    const digest = path => createHash('sha256').update(inputs[path]).digest('hex')
    await expect(diff.locator('dd')).toHaveText([
      digest(leftFixture), digest(leftFixture), digest(rightFixture), digest(rightFixture),
    ])
    await expect(diff.getByRole('heading', { name: 'Removed · Line 6' })).toBeVisible()
    await expect(diff.getByRole('heading', { name: 'Added · Line 6' })).toBeVisible()
  }
  await click('Open right details')
  await expect(article).toContainText(expectedPath(rightFixture, 'compare-right'))
  if (comparePluginSkillsOnly) {
    await expect(article.getByRole('button', { name: 'Plugin · compare-right', exact: true })).toBeVisible()
  }
  await expect(article.getByRole('region', { name: 'Differences' })).toHaveCount(0)
  await click('Compare copies')
  await choose(left, 'compare-first')
  await choose(right, 'compare-copy')
  await click('Compare')
  await expect(diff).toContainText('The two copies have identical content.')
  await choose(right, 'compare-right')
  if (comparePluginSkillsOnly) {
    await click('Compare')
    await expect(diff).toContainText(rightBody)
  }
  const file = join(home, rightFixture)
  try {
    writeFileSync(file, inputs[rightFixture] + changedBody + '\n')
    await click('Compare')
    await expect(article.getByRole('alert')).toContainText('Right copy · The file changed after indexing.')
    await expect(article.getByRole('region', { name: 'Differences' })).toHaveCount(0)
  } finally {
    writeFileSync(file, inputs[rightFixture])
    utimesSync(file, fixedTime, fixedTime)
  }
  await stop()
  const bytes = readFileSync(dbPath)
  expect(bytes.includes(leftBody)).toBe(false)
  expect(bytes.includes(rightBody)).toBe(false)
  if (comparePluginSkillsOnly) {
    const stored = diskSnapshot()
    const copies = stored.entries.filter(row => row.data.definition.Skill?.name === 'compare-fixture')
    expect(copies).toHaveLength(3)
    expect(new Set(copies.map(row => row.resource)).size).toBe(3)
    expect(copies.every(row => row.owner && row.data.origin === 'Plugin')).toBe(true)
    record('plugin-skills-sqlite', copies)
    for (const name of readdirSync(home).filter(name => name.startsWith('skills.db'))) {
      assertPrivate(readFileSync(join(home, name)), 'SQLite ' + name)
    }
    console.log('Plugin-provided Skill paths, line 6 diff, exact SHA-256, right owner link, identical comparison, and Changed reset passed')
  }
  console.log('Skill copy groups, physical paths, real line differences, identical copies and stale version passed')
}

async function comparePluginMcpScenario() {
  await launch('compare-plugin-mcp')
  await navigate('Plugins')
  await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  const search = page.getByRole('textbox', { name: 'Search resources' })
  await search.fill('compare-plugin')
  const rows = page.locator('button.resource')
  await expect(rows).toHaveCount(3)
  const article = page.locator('article')
  const click = name => article.getByRole('button', { name, exact: true }).click()
  const diff = article.getByRole('region', { name: 'Differences' })
  await click('Compare copies')
  const left = article.getByRole('combobox', { name: 'Left copy' })
  const right = article.getByRole('combobox', { name: 'Right copy' })
  const choose = async (input, number) => {
    const option = input.locator('option').filter({ hasText: '\\' + number + '\\plugin.json' })
    await expect(option).toHaveCount(1)
    await input.selectOption({ label: await option.textContent() })
  }
  await choose(left, 1)
  await choose(right, 3)
  await click('Compare')
  await expect(diff).toContainText('No differences found.')
  await choose(right, 2)
  await click('Compare')
  await expect(diff.locator('pre').first()).toContainText('fixture.txt')
  await expect(diff).toContainText('[REDACTED')
  expect(new Set(await diff.locator('dd').allTextContents()).size).toBe(1)
  const file = join(home, changedManifest)
  const original = readFileSync(file)
  try {
    writeFileSync(file, Buffer.concat([original, Buffer.from(' ')]))
    await click('Compare')
    await expect(article.getByRole('alert')).toContainText('Right copy · The file changed after indexing.')
    await expect(diff).toHaveCount(0)
  } finally {
    writeFileSync(file, original)
    utimesSync(file, fixedTime, fixedTime)
  }
  await search.fill('')
  await page.getByRole('combobox', { name: 'Plugin list type' }).selectOption('Catalog')
  await expect(article).toContainText('Marketplace entry · Installation unverified')
  await expect(article.getByRole('button', { name: 'Compare copies' })).toHaveCount(0)
  await navigate('MCP')
  const indexed = await snapshot()
  record('compare-ipc-inventory', indexed)
  for (const [key, transport] of [['compare-stdio', 'Stdio'], ['compare-http', 'Http']]) {
    await search.fill(key)
    await expect(rows).toHaveCount(2)
    await click('Compare copies')
    await expect(left.locator('option')).toHaveCount(2)
    await expect(article).toContainText('MCP comparison shows only redacted differences.')
    await expect(article.getByRole('button', { name: 'Back to details', exact: true })).toBeVisible()
    await click('Compare')
    await expect(diff).toBeVisible()
    assertPrivate(Buffer.from(await page.content()), 'Page HTML')
    assertPrivate(Buffer.from(await page.locator('body').innerText()), 'Page text')
    await expect(diff).toContainText('[REDACTED')
    expect(new Set(await diff.locator('dd').allTextContents()).size).toBe(1)
    const copies = indexed.inventory.Mcp.filter(({ item }) => item.definition.Mcp.key === key)
    expect(copies.map(({ item }) => item.definition.Mcp.transport)).toEqual([transport, transport])
    const response = await page.evaluate(async ([leftId, rightId]) => {
      const { commands } = await import('/generated/bindings.ts')
      return commands.compareResources(leftId, rightId)
    }, copies.map(({ item }) => item.resource_id))
    record(key + '-ipc', response)
    expect(response.status).toBe('ok')
    expect(response.data.changes.length).toBeGreaterThan(0)
    expect(JSON.stringify(response.data.changes)).toContain('[REDACTED')
  }
  record('compare-sqlite', diskSnapshot())
  await stop()
  for (const name of readdirSync(home).filter(name => name.startsWith('skills.db'))) {
    assertPrivate(readFileSync(join(home, name)), 'SQLite ' + name)
  }
  console.log('Plugin private-file changes with equal versions, identical control, Changed reset, Catalog exclusion, and redacted Stdio/Http comparisons passed')
}

async function preferencesAndOriginsScenario() {
  const rows = page => page.locator('button.resource')
  const preference = (region, name) => region.getByRole('button', { name, exact: true })
  const labels = ['Favorite', 'Self-made']
  const plugin = 'codex-fixture'
  const sqlitePreferences = resourceId => {
    const db = new DatabaseSync(dbPath, { readOnly: true })
    try {
      return db.prepare(`
        SELECT p.id, p.favorite, p.authored, l.id AS binding_id, l.data->>'origin' AS origin
        FROM preferences p JOIN local_entries l ON l.resource = p.id WHERE p.id = ?
        ORDER BY l.id
      `).all(resourceId)
    } finally {
      db.close()
    }
  }

  await launch('preferences-first')
  await navigate('Plugins')
  await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  await expect(rows(page)).toHaveCount(3)
  const pluginRow = () => rows(page).filter({ has: page.getByText(plugin, { exact: true }) })
  await pluginRow().click()
  const article = () => page.locator('article')
  const filters = () => page.locator('fieldset.filters')
  for (const name of labels) {
    await expect(preference(article(), name)).toHaveAttribute('aria-pressed', 'false')
    await preference(article(), name).click()
    await expect(preference(article(), name)).toHaveAttribute('aria-pressed', 'true')
  }
  for (const name of labels) {
    await preference(filters(), name).click()
    await expect(preference(filters(), name)).toHaveAttribute('aria-pressed', 'true')
    await expect(rows(page)).toHaveCount(1)
    await expect(pluginRow()).toBeVisible()
    await preference(filters(), name).click()
    await expect(rows(page)).toHaveCount(3)
  }
  await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  await expect(article().getByRole('heading', { name: plugin, exact: true })).toBeVisible()
  for (const name of labels) await expect(preference(article(), name)).toHaveAttribute('aria-pressed', 'true')
  const indexed = await snapshot()
  record('preferences-ipc-before-restart', indexed)
  const { item } = indexed.inventory.Plugin.find(({ item }) => item.definition.Plugin.name === plugin)
  expect([item.origin, item.favorite, item.authored]).toEqual(['User', true, true])
  assertPrivate(Buffer.from(await page.content()), 'Inventory page HTML')

  await page.getByRole('combobox', { name: 'Plugin list type' }).selectOption('Catalog')
  await expect(article()).toContainText('Marketplace entry · Installation unverified')
  for (const name of labels) await expect(page.getByRole('button', { name, exact: true })).toHaveCount(0)
  await stop()
  const stored = sqlitePreferences(item.resource_id)
  expect(stored).toEqual([{
    id: item.resource_id, binding_id: item.binding_id, origin: 'User', favorite: 1, authored: 1,
  }])
  record('preferences-sqlite', stored)

  await launch('preferences-reopen')
  await navigate('Plugins')
  const source = () => page.getByRole('combobox', { name: 'Source', exact: true })
  await expect(source().locator('option:checked')).toHaveText('Exclude built-in and cache-only')
  await source().selectOption('User')
  await pluginRow().click()
  await expect(article()).toContainText('User installation')
  for (const name of labels) {
    await expect(preference(article(), name)).toHaveAttribute('aria-pressed', 'true')
    await preference(filters(), name).click()
    await expect(rows(page)).toHaveCount(1)
    await expect(pluginRow()).toBeVisible()
  }
  const reopened = await snapshot()
  record('preferences-ipc-after-restart', reopened)
  expect(reopened.inventory.Plugin.find(({ item: entry }) => entry.resource_id === item.resource_id)?.item).toEqual(item)

  await navigate('Skills')
  const search = () => page.getByRole('textbox', { name: 'Search resources' })
  await expect(source().locator('option:checked')).toHaveText('Exclude built-ins')
  await expect(rows(page).filter({ hasText: 'unowned-skill' })).toBeVisible()
  await search().fill('builtin-fixture')
  await expect(page.getByText('No matching resources', { exact: true })).toBeVisible()
  await expect(rows(page)).toHaveCount(0)
  await source().selectOption('Builtin')
  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page).first()).toContainText('builtin-fixture')
  const pluginSkills = 'Plugin-provided skills'
  await page.locator('.skill-extra summary').click()
  await page.getByRole('button', { name: pluginSkills, exact: true }).click()
  await expect(page.getByRole('heading', { name: pluginSkills, exact: true })).toBeVisible()
  await source().selectOption({ label: 'Exclude built-in and cache-only' })
  await expect(rows(page).filter({ hasText: 'unowned-skill' })).toBeVisible()
  await search().fill('builtin-fixture')
  await expect(page.getByText('No matching resources', { exact: true })).toBeVisible()
  await expect(rows(page)).toHaveCount(0)
  await source().selectOption('Builtin')
  await expect(rows(page)).toHaveCount(1)
  await expect(rows(page).first()).toContainText('builtin-fixture')
  await expect(rows(page).first()).toContainText('Built-in')
  assertPrivate(Buffer.from(await page.content()), 'Built-in inventory page HTML')
  await stop()
  expect(sqlitePreferences(item.resource_id)).toEqual(stored)
  for (const name of readdirSync(home).filter(name => name.startsWith('skills.db'))) {
    assertPrivate(readFileSync(join(home, name)), 'SQLite ' + name)
  }
  console.log('Resource preferences, independent list filters, refresh/restart, SQLite resource key and origin, Catalog exclusion, and Built-in source filters passed')
}

async function inventoryScenario() {
  await launch('first')
  await navigate('Plugins')
  await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  await expect(page.locator('button.resource')).toHaveCount(3)
  for (const [name, target, status, components] of [
    ['codex-fixture', 'plugin.json', 'Disabled in user config', ['Skill · codex-owned-skill', 'MCP · codex-owned-server']],
    ['claude-fixture', '.claude-plugin\\plugin.json', 'Enabled in user config', ['Skill · claude-owned-skill', 'MCP · claude-owned-server']],
    ['@local/harness-fixture', 'package.json', 'Declared in profile', ['MCP · harness-row/harness-owned']],
  ]) {
    const detail = await selectRow(name, 'User installation', target, status)
    await expect(detail).toContainText('Runtime loading unverified')
    const componentList = detail.getByRole('list', { name: 'Components' })
    await expect(componentList.getByRole('listitem')).toHaveCount(components.length)
    for (const component of components) {
      await componentList.getByRole('button', { name: component, exact: true }).click()
      await expect(detail.getByRole('button', { name: 'Plugin · ' + name, exact: true })).toBeVisible()
      await detail.getByRole('button', { name: 'Plugin · ' + name, exact: true }).click()
      await expect(componentList).toBeVisible()
    }
  }
  await page.getByRole('combobox', { name: 'Plugin list type' }).selectOption('Catalog')
  await expect(page.locator('button.resource')).toHaveCount(1)
  const catalog = await selectRow('catalog-only', 'User installation', 'marketplace.json', null)
  await expect(catalog).toContainText('Marketplace entry · Installation unverified')
  const first = await snapshot()
  record('ipc-before-registration', first)
  expect(first.projects).toEqual([])
  expect(first.inventory.Plugin.map(row => row.item.kind)).toEqual(['Plugin', 'Plugin', 'Plugin'])
  const configByName = Object.fromEntries(first.inventory.Plugin.map(({item}) => [item.definition.Plugin.name, item.plugin_configuration]))
  expect(configByName).toEqual({
    'codex-fixture': { setting: 'Disabled', market: 'local', cache_version: '1', profile: null },
    'claude-fixture': { setting: 'Enabled', market: 'local', cache_version: null, profile: null },
    '@local/harness-fixture': { setting: 'Declared', market: null, cache_version: null, profile: 'dev' },
  })
  expect(first.inventory.Catalog.map(row => row.item.definition.Catalog.name)).toEqual(['catalog-only'])
  expect(first.inventory.Plugin.map(row => row.item.resource_id)).not.toContain(first.inventory.Catalog[0].item.resource_id)

  await navigate('Skills')
  await expect(page.locator('article')).toContainText('Owning plugin unknown')
  await page.locator('.skill-extra summary').click()
  await page.getByRole('button', { name: 'Plugin-provided skills', exact: true }).click()
  await expect(page.locator('button.resource')).toHaveCount(2)
  const ownedSkill = await selectRow('codex-owned-skill', 'Provided by plugin', 'SKILL.md')
  await expect(ownedSkill.getByRole('button', { name: 'Plugin · codex-fixture' })).toBeVisible()

  await navigate('MCP')
  await expect(page.locator('button.resource')).toHaveCount(6)
  for (const [name, target, transport] of [
    ['codex-user', 'config.toml', 'Standard input/output'], ['claude-user', '.claude.json', 'SSE'],
    ['harness-row/harness-user', 'cordis.patch.yml', 'HTTP'],
  ]) {
    const detail = await selectRow(name, 'User installation', target)
    await expect(detail).toContainText(transport)
    await expect(detail).toContainText('Owning plugin unknown')
  }
  expect(first.inventory.Mcp.map(row => row.item.definition.Mcp.key).sort()).toEqual([
    'claude-owned-server', 'claude-user', 'codex-owned-server', 'codex-user',
    'harness-row/harness-owned', 'harness-row/harness-user',
  ])
  const ownedMcp = await selectRow('claude-owned-server', 'Provided by plugin', '.mcp.json')
  await expect(ownedMcp.getByRole('button', { name: 'Plugin · claude-fixture' })).toBeVisible()

  await page.locator('fieldset.filters details summary').click()
  await page.getByRole('textbox', { name: 'Project root' }).fill(project)
  await page.getByRole('button', { name: 'Register project', exact: true }).click()
  const scope = page.getByRole('combobox', { name: 'Scope' })
  await expect(scope.locator('option').filter({ hasText: 'registered-fixture' })).toHaveCount(1)
  const registered = await snapshot()
  expect(registered.projects).toHaveLength(1)
  const [registeredProject] = registered.projects
  expect(registeredProject.proof).toBe('Registered')
  expect(registeredProject.root.endsWith('\\registered-fixture')).toBe(true)
  await scope.selectOption(registeredProject.id)
  await page.getByRole('button', { name: 'Refresh', exact: true }).click()
  await expect(page.locator('button.resource')).toHaveCount(2)
  await expect(page.getByRole('button', { name: 'Refresh', exact: true })).toBeEnabled()
  for (const [name, target] of [['codex-project', '.codex\\config.toml'], ['claude-project', '.mcp.json']]) {
    const detail = await selectRow(name, 'Project', target)
    await expect(detail).toContainText(registeredProject.root)
  }
  const committed = await snapshot()
  record('ipc-after-registration', committed)
  expect(committed.inventory.Mcp.map(row => row.item.definition.Mcp.key).sort()).toEqual([
    'claude-owned-server', 'claude-project', 'claude-user', 'codex-owned-server', 'codex-project',
    'codex-user', 'harness-row/harness-owned', 'harness-row/harness-user',
  ])
  expect(committed.inventory.Catalog).toEqual(first.inventory.Catalog)
  const rows = Object.values(committed.inventory).flat()
  expect(rows).toHaveLength(15)
  const edges = new Map()
  for (const { item, detail } of committed.inventory.Plugin) {
    for (const component of detail.components) edges.set(component.binding_id, item.binding_id)
  }
  expect(edges.size).toBe(5)
  expect(committed.inventory.Skill.map(row => row.item.definition.Skill.name).sort()).toEqual([
    'claude-owned-skill', 'codex-owned-skill', 'unowned-skill',
  ])
  for (const { item, detail } of rows) {
    expect(detail.entry).toEqual(item)
    expect(detail.owner?.binding_id ?? null).toBe(edges.get(item.binding_id) ?? null)
    if (item.kind !== 'Skill' || item.owner_binding) expect(item.state).toBe('Unknown')
    if (item.kind === 'Mcp') expect(item.version).toBeNull()
  }
  await stop()

  const stored = diskSnapshot()
  record('sqlite-first-close', stored)
  expect(readFileSync(dbPath).includes(secret), 'fixture secret leaked into the SQLite file').toBe(false)
  expect(stored.projects).toEqual([registeredProject.root])
  expect(stored.agents.map(row => row.client).sort()).toEqual(['ClaudeCode', 'Codex', 'DeepSeekHarness'])
  const standalone = committed.inventory.Skill.find(row => row.item.definition.Skill.name === 'unowned-skill').item
  expect(stored.skillBindings).toEqual([{ id: standalone.binding_id, skill: standalone.resource_id }])
  expect(stored.entries.map(row => row.id).sort()).toEqual(rows.map(row => row.item.binding_id)
    .filter(id => id !== standalone.binding_id).sort())
  for (const row of stored.entries) {
    const item = rows.find(candidate => candidate.item.binding_id === row.id).item
    expect(row).toMatchObject({ resource: item.resource_id, agent: item.instance_id, owner: item.owner_binding, data: item })
  }

  await launch('reopen')
  await navigate('MCP')
  const reopenedScope = page.getByRole('combobox', { name: 'Scope' })
  await reopenedScope.selectOption(registeredProject.id)
  await expect(page.locator('button.resource')).toHaveCount(2)
  await selectRow('claude-project', 'Project', '.mcp.json')
  await navigate('Plugins')
  const reopenedPlugin = await selectRow('codex-fixture', 'User installation', 'plugin.json', 'Disabled in user config')
  await reopenedPlugin.getByRole('button', { name: 'Skill · codex-owned-skill', exact: true }).click()
  await expect(reopenedPlugin.getByRole('button', { name: 'Plugin · codex-fixture', exact: true })).toBeVisible()
  const reopened = await snapshot()
  record('ipc-reopened', reopened)
  expect(reopened).toEqual(committed)
  await stop()
  const storedAgain = diskSnapshot()
  record('sqlite-reopened', storedAgain)
  expect(storedAgain).toEqual(stored)
  expect(readFileSync(dbPath).includes(secret), 'fixture secret leaked into reopened SQLite file').toBe(false)
  verifyNoDisclosure()
  console.log('Three Plugins, five component edges, one Catalog, eight MCP Bindings, registered project and restart assertions passed')
}

try {
  if (preferencesAndOriginsOnly) await preferencesAndOriginsScenario()
  else if (comparePluginMcpOnly) await comparePluginMcpScenario()
  else if (compareSkillsOnly || compareProjectSkillsOnly || comparePluginSkillsOnly) await compareSkillsScenario()
  else if (projectSkillsOnly) await projectSkillsScenario()
  else await inventoryScenario()
} finally {
  await stop()
  await vite.close()
  const after = manifest()
  record('source-after', after)
  expect(after).toEqual(before)
  if (captureDisclosure) {
    const stdout = Buffer.concat(childStdout)
    const stderr = Buffer.concat(childStderr)
    assertPrivate(stdout, 'Native stdout')
    assertPrivate(stderr, 'Native stderr')
    assertPrivate(Buffer.from(JSON.stringify(pageErrors)), 'Page errors')
    assertPrivate(Buffer.from(JSON.stringify(pageLogs)), 'WebView console')
    writeFileSync(join(output, 'native-stdout.log'), stdout)
    writeFileSync(join(output, 'native-stderr.log'), stderr)
    record('webview-console', pageLogs)
    record('page-errors', pageErrors)
    record('external-requests', externalRequests)
  }
  verifyNoDisclosure()
  if (captureDisclosure) console.log('Source SHA-256/size/mtimeNs unchanged; zero external HTTP requests and zero private value/hash hits')
}
