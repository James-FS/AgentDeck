import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { once } from 'node:events'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { createServer as socket } from 'node:net'
import { dirname, isAbsolute, join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { chromium, expect } from '@playwright/test'
import { createServer } from 'vite'

const evidence = process.env.AGENTDECK_P5_EVIDENCE
if (!evidence || !isAbsolute(evidence)) throw Error('An absolute isolated AGENTDECK_P5_EVIDENCE is required')
const exe = join(evidence, 'bin', 'agentdeck-p0.exe')
const digest = value => createHash('sha256').update(value).digest('hex')
if (digest(readFileSync(exe)) !== 'd150a48b6a034fbf98de0c1ea16629fcefbb5e2429b0694bf9b8e8e4d1a74b22') {
  throw Error('Unexpected locked P5-2 executable')
}
const output = mkdtempSync(join(evidence, 'native-p5-'))
const home = join(output, 'fixture-home')
const project = join(home, 'fixture-project')
const epoch = Date.UTC(2026, 11, 20, 10)
const day = 86400000
const keys = ['CONVERSATION_BODY_SENTINEL', 'TOOL_OUTPUT_SENTINEL', 'API_KEY_SENTINEL']
const patterns = keys.flatMap(label => {
  const hex = digest(label)
  const utf = text => [Buffer.from(text), Buffer.from(text, 'utf16le')]
  return [
    ...utf(label).map(bytes => ({ label, type: 'raw', bytes })),
    ...[...utf(hex), ...utf(hex.toUpperCase()), Buffer.from(hex, 'hex')].map(bytes => ({ label, type: 'sha256', bytes })),
  ]
})
function inspect(channel, bytes) {
  const match = patterns.find(item => bytes.includes(item.bytes))
  if (match) throw Error(channel + ' | ' + match.label + ' | ' + match.type)
}
function record(name, data) {
  const bytes = Buffer.from(JSON.stringify(data, null, 2))
  inspect(name, bytes)
  writeFileSync(join(output, name + '.json'), bytes)
}
function file(relative, rows) {
  const full = join(home, relative)
  mkdirSync(dirname(full), { recursive: true })
  writeFileSync(full, rows.map(value => JSON.stringify(value)).join('\n') + '\n')
}
function manifest(files) {
  return files.map(name => {
    const filename = join(home, name)
    const stat = statSync(filename, { bigint: true })
    return { name, size: String(stat.size), mtimeNs: String(stat.mtimeNs), sha256: digest(readFileSync(filename)) }
  })
}
for (const client of ['.codex', '.claude', '.dsh']) mkdirSync(join(home, client, 'skills'), { recursive: true })
mkdirSync(project)
const originals = ['.codex/sessions/codex.jsonl', '.claude/projects/claude.jsonl', '.dsh/sessions/harness.jsonl']
const codexBase = { thread_id: 'codex-thread', model: 'codex-fixture' }
const harness = {
  type: 'response', session_id: 'harness-thread', response_id: 'ds', seq: 1, timestamp: epoch + 2 * day,
  model: 'harness-fixture', task_started_at: 0, task_ended_at: 100,
  tool: keys[1], env: keys[2],
  usage: { prompt_tokens: 17, prompt_cache_hit_tokens: 6, prompt_cache_miss_tokens: 11, completion_tokens: 7, reasoning_tokens: 2 },
}

console.log('Isolated native P5 evidence directory', output)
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
let before
let fresh
async function launch() {
  const socketProbe = socket()
  await new Promise(resolve => socketProbe.listen(0, '127.0.0.1', resolve))
  const debugPort = socketProbe.address().port
  await new Promise((resolve, reject) => socketProbe.close(error => error ? reject(error) : resolve()))
  const profile = join(output, 'webview-profile')
  const env = {
    ...process.env, AGENTDECK_TEST_ROOT: home, AGENTDECK_P0_WEBVIEW: profile,
    WEBVIEW2_USER_DATA_FOLDER: profile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=' + debugPort,
    CODEX_HOME: join(home, '.codex'), CLAUDE_CONFIG_DIR: join(home, '.claude'), DSH_HOME: join(home, '.dsh'),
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
const field = name => page.getByLabel(name, { exact: true })
const click = async locator => {
  await expect(locator).toBeVisible()
  await locator.click({ timeout: 7000 })
}
const navigate = name => click(page.getByRole('link', { name, exact: true }))
const row = name => page.locator('table.metrics tbody tr').filter({ has: page.getByRole('rowheader', { name, exact: true }) })
const counter = (name, count) => expect(page.locator('.counters li').filter({ hasText: name })).toHaveText(name + ' · ' + count)
async function metric(locator, key, value) {
  await expect(locator.locator('[data-metric="' + key + '"]')).toHaveText(String(value))
}
async function checkUi(name) {
  inspect('UI ' + name, Buffer.from(await page.locator('body').innerText()))
}
async function usageProof(name, dimension, id = null) {
  const response = await page.evaluate(async ({ dimension, id }) => {
    const { commands } = await import('/generated/bindings.ts')
    const query = { start_ms: 0, end_ms: 8640000000000000, dimension, utc_offset_minutes: 0 }
    return dimension === 'Session'
      ? { sessions: await commands.listSessions(query, 0), detail: id ? await commands.getSession(id) : null }
      : { summary: await commands.getUsageSummary(query) }
  }, { dimension, id })
  record('ipc-' + name, response)
  return response
}

async function seed() {
  const init = await page.evaluate(async root => {
    const { commands } = await import('/generated/bindings.ts')
    const agents = await commands.refreshSkills()
    const project = await commands.registerProject(root)
    return { agents, project }
  }, project)
  record('ipc-fixture-setup', init)
  expect(init.agents.status).toBe('ok')
  expect(init.project.status).toBe('ok')
  expect(init.agents.data.map(agent => agent.client).sort()).toEqual(['ClaudeCode', 'Codex', 'DeepSeekHarness'])
  file(originals[0], [{
    ...codexBase, type: 'token_usage_record', timestamp: epoch, response_id: 'r',
    request_started_at: epoch - 1200, request_first_token_at: epoch - 1100, request_ended_at: epoch - 100,
    usage: { input_tokens: 8, cached_input_tokens: 3, output_tokens: 10, reasoning_tokens: 4 },
  }, ...[['r', 10, 4], ['next', 15, 5], ['reset', 2, 1]].map(([id, output, reasoning]) => ({
    ...codexBase, type: 'token_count', timestamp: epoch + 2000, response_id: id,
    info: { last_token_usage: { output_tokens: 99 }, total_token_usage: { output_tokens: output, reasoning_tokens: reasoning } },
  }))])
  file(originals[1], [1, 1, 2].map(attempt => ({
    type: 'assistant', sessionId: 'claude-thread', requestId: 'req', attempt, timestamp: epoch + day + attempt,
    cwd: init.project.data.root,
    message: { model: 'claude-fixture', content: keys[0],
      usage: { input_tokens: 2, output_tokens: 4, cache_read_input_tokens: 3, cache_creation_input_tokens: 5 } },
  })))
  file(originals[2], [harness, harness, {}])
  before = manifest(originals)
  record('source-before', before)
  return { codex: init.agents.data.find(agent => agent.client === 'Codex'), project: init.project.data }
}

async function analysisAndSession(fixture) {
  await navigate('Analytics')
  await click(button('Incremental refresh'))
  await counter('Scanned files', 3)
  await counter('Inserted records', 6)
  await counter('Skipped lines', 1)
  await expect(button('Trend')).toHaveAttribute('aria-pressed', 'true')
  await expect(page.locator('table.metrics tbody tr')).toHaveCount(3)
  await metric(row('2026-12-20'), 'output_total', 17)
  await click(button('Model'))
  const codex = row('codex-fixture')
  const claude = row('claude-fixture')
  const harnessRow = row('harness-fixture')
  for (const [r, fields] of [
    [codex, { output_total: 17, reasoning: 6, measured_tps: 10, avg_ttft_ms: 100, cache_write: 'Unavailable' }],
    [claude, { input_uncached: 4, cache_read: 6, cache_write: 10, output_total: 8, reasoning: 'Unavailable' }],
    [harnessRow, { input_uncached: 11, cache_read: 6, output_total: 7, reasoning: 2, measured_tps: 'Unavailable',
      estimated_tps: 'Unavailable', avg_request_ms: 'Unavailable' }],
  ]) {
    for (const [key, value] of Object.entries(fields)) await metric(r, key, value)
  }
  await expect(page.locator('table.metrics')).toContainText('Output speed · Measured')
  await expect(page.locator('table.metrics')).toContainText('Output speed · Estimated')
  const models = await usageProof('model', 'Model')
  expect(models.summary.status).toBe('ok')
  expect(models.summary.data.map(group => group.output_total).sort((a, b) => a - b)).toEqual([7, 8, 17])
  await click(button('Agent'))
  await metric(row(fixture.codex.name), 'output_total', 17)
  await click(button('Project'))
  await metric(row(fixture.project.name), 'output_total', 8)
  await metric(row('Unassigned'), 'output_total', 24)
  await page.getByRole('combobox', { name: 'Project', exact: true }).selectOption(fixture.project.root)
  await expect(page.locator('table.metrics tbody tr')).toHaveCount(1)
  await page.getByRole('combobox', { name: 'Project', exact: true }).selectOption('')
  await click(button('Heatmap'))
  await expect(page.getByRole('table', { name: 'Requests by weekday and hour (UTC)' })).toBeVisible()
  await expect(page.locator('.heatmap tbody td')).toHaveCount(168)
  await expect(button('Sun 10 · Requests · 3')).toBeVisible()
  await checkUi('analytics')
  await click(button('Model'))
  await click(codex.getByRole('link', { name: 'View sessions', exact: true }))
  await expect(page.getByRole('heading', { name: 'Sessions', exact: true })).toBeVisible()
  await expect(page.locator('.session-list li')).toHaveCount(1)
  await click(button('codex-thread'))
  const detail = page.getByRole('region', { name: 'Session details' })
  await expect(detail).toContainText('codex-thread')
  await expect(detail).toContainText('Unassigned')
  await expect(detail).toContainText('codex-fixture')
  await metric(row('codex-thread'), 'output_total', 17)
  const session = await usageProof('sessions', 'Session')
  expect(session.sessions.status).toBe('ok')
  const id = session.sessions.data.find(group => JSON.parse(group.bucket)[1] === 'codex-thread').bucket
  const proof = await usageProof('session-detail', 'Session', id)
  expect(proof.detail.data.reasoning).toBe(6)
  await checkUi('session')
  console.log('Three client totals, five dimensions, registered project filter, heatmap and session drill-down passed')
}

async function quotaAndClear(fixture) {
  await navigate('Analytics')
  const quota = page.getByRole('region', { name: 'Subscription quota' })
  await quota.getByRole('combobox', { name: 'Quota instance' }).selectOption(fixture.codex.id)
  await expect(quota).toContainText('Not authorized')
  await click(button('Refresh quota'))
  await expect(quota.getByRole('alert')).toContainText('Authorization is required')
  await click(button('Allow official quota requests'))
  await expect(button('Allow official quota requests')).toHaveAttribute('aria-pressed', 'true')
  await click(button('Refresh quota'))
  await expect(quota.getByRole('alert')).toContainText('official quota provider is unavailable')
  await checkUi('quota')
  record('ipc-quota', await page.evaluate(async instance => {
    const { commands } = await import('/generated/bindings.ts')
    return commands.getQuota(instance, null)
  }, fixture.codex.id))

  await field('From (UTC, inclusive)').fill('2026-12-20T00:00')
  await field('Until (UTC, exclusive)').fill('2026-12-21T00:00')
  await metric(row('2026-12-20'), 'output_total', 17)
  await click(page.locator('.maintenance summary'))
  await click(button('Clear usage range'))
  await expect(page.locator('.confirmation')).toContainText('Old records stay excluded')
  await click(button('Confirm clear range'))
  await expect(page.getByText('The selected usage range was cleared.')).toBeVisible()
  await expect(page.getByText('No usage in this range.')).toBeVisible()
  await click(button('Incremental refresh'))
  await counter('Inserted records', 0)
  await expect(page.getByText('No usage in this range.')).toBeVisible()
  await click(page.locator('.maintenance summary'))
  await click(button('Full rebuild'))
  await click(page.locator('.confirmation').getByRole('button', { name: 'Full rebuild', exact: true }))
  await expect(button('Incremental refresh')).toBeEnabled()
  await counter('Inserted records', 0)
  await expect(page.getByText('No usage in this range.')).toBeVisible()
  const addition = '.dsh/sessions/new.jsonl'
  file(addition, [{ ...harness, response_id: 'new', session_id: 'new-thread', timestamp: epoch + 3 * day }])
  fresh = manifest([addition])
  await field('From (UTC, inclusive)').fill('')
  await field('Until (UTC, exclusive)').fill('')
  await click(button('Incremental refresh'))
  await counter('Inserted records', 1)
  await expect(row('2026-12-20')).toHaveCount(0)
  await metric(row('2026-12-23'), 'output_total', 7)
  const rest = await usageProof('retention', 'Trend')
  expect(rest.summary.data.map(i => i.bucket)).toEqual(['2026-12-21', '2026-12-22', '2026-12-23'])
  console.log('Quota authorization/offline boundaries and clear exclusions through incremental and full scans passed')
}

async function scenario() {
  await launch()
  const fixture = await seed()
  await analysisAndSession(fixture)
  await quotaAndClear(fixture)
  const db = new DatabaseSync(join(home, 'skills.db'), { readOnly: true })
  try {
    const entries = db.prepare('SELECT * FROM usage_records ORDER BY occurred_at_ms').all()
    const exclusions = db.prepare('SELECT * FROM usage_exclusions').all()
    expect(entries.length).toBe(4)
    expect(entries.every(entry => entry.occurred_at_ms >= Date.UTC(2026, 11, 21))).toBe(true)
    expect(exclusions).toHaveLength(1)
    record('sqlite-usage-proof', { entries, exclusions })
  } finally {
    db.close()
  }
}

try {
  await scenario()
} finally {
  await stop()
  await vite.close()
  if (before) {
    const after = manifest(originals)
    expect(after).toEqual(before)
    record('source-after', after)
  }
  if (fresh) {
    const after = manifest(fresh.map(item => item.name))
    expect(after).toEqual(fresh)
    record('appended-source', after)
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
  console.log('Read-only source manifests, zero sentinel matches, external requests and page errors in checked channels')
}
