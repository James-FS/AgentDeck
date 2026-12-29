// Run from work/<run>/src, next to a freshly built debug backend. Never start a release build.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdir, mkdtemp, readFile, writeFile } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { createServer } from 'node:net'
import { join, resolve, sep } from 'node:path'

const work = resolve(import.meta.dirname, '../../../../work')
const run = resolve('..')
if (!run.startsWith(work + sep) || process.cwd() !== join(run, 'src')) throw Error('Run from an isolated work/<run>/src')
const require = createRequire(resolve('package.json'))
const { chromium, expect } = require('@playwright/test')
const { createServer: vite } = require('vite')
const config = JSON.parse(await readFile('../src-tauri/tauri.conf.json', 'utf8'))
const url = new URL(config.build.devUrl)
if (url.hostname !== 'localhost' || config.identifier !== 'dev.agentdeck.p0') throw Error('Expected local development configuration')
const evidence = await mkdtemp(join(run, 'ui-webview-'))
const server = await vite({ configLoader: 'runner', cacheDir: join(evidence, 'cache'),
  server: { host: url.hostname, port: Number(url.port), strictPort: true } })
const routes = ['overview', 'skills', 'plugins', 'mcp', 'instructions', 'clients', 'projects', 'analytics', 'sessions', 'history', 'settings']

async function capture(scale) {
  const output = join(evidence, String(scale))
  const data = join(output, 'data')
  const profile = join(output, 'profile')
  const codex = join(output, 'codex')
  const project = join(output, 'sample')
  const skill = join(codex, 'skills', 'review')
  for (const folder of [data, profile, project, skill]) await mkdir(folder, { recursive: true })
  await writeFile(join(data, 'collection.paused'), '')
  await writeFile(join(codex, 'AGENTS.md'), '# Review\n\nUse local test data.')
  await writeFile(join(codex, 'config.toml'), 'project_doc_max_bytes = 8192\n')
  await writeFile(join(skill, 'SKILL.md'), '---\nname: review\ndescription: Review project changes.\n---\n\n# Review\n')
  const probe = createServer()
  await new Promise(resolve => probe.listen(0, '127.0.0.1', resolve))
  const { port } = probe.address()
  await new Promise(resolve => probe.close(resolve))
  const endpoint = 'http://127.0.0.1:' + port
  const child = spawn(join(run, 'target/debug/agentdeck-p0.exe'), [], {
    windowsHide: true, stdio: ['ignore', 'ignore', 'inherit'], env: {
      ...process.env, AGENTDECK_TEST_ROOT: data, AGENTDECK_P0_WEBVIEW: profile,
      CODEX_HOME: codex, CLAUDE_CONFIG_DIR: join(output, 'claude'), DSH_HOME: join(output, 'harness'),
      WEBVIEW2_USER_DATA_FOLDER: profile,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--disable-background-networking --remote-debugging-port=' + port + ' --force-device-scale-factor=' + scale,
    },
  })
  let browser
  try {
    await once(child, 'spawn')
    // The WebView2 debugging endpoint starts asynchronously with this specific process.
    await expect.poll(async () => {
      if (child.exitCode !== null) throw Error('Debug app exited with ' + child.exitCode)
      const response = await fetch(endpoint + '/json/list').catch(error => {
        if (error.cause?.code === 'ECONNREFUSED') return null
        throw error
      })
      return response && (await response.json()).some(target => target.url.startsWith(url.origin + '/'))
    }, { timeout: 20000 }).toBe(true)
    browser = await chromium.connectOverCDP(endpoint)
    const page = browser.contexts()[0].pages().find(page => page.url().startsWith(url.origin + '/'))
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    page.on('console', message => { if (message.type() === 'error') errors.push(message.text()) })
    await page.locator('main').waitFor()
    const invoke = (name, args) => page.evaluate(([cmd, body]) => window.__TAURI_INTERNALS__.invoke(cmd, body), [name, args])
    expect((await invoke('get_desktop_state')).app_data_dir).toBe(data)
    await invoke('register_agent', { client: 'Codex', root: codex })
    await invoke('register_project', { root: project })
    await page.evaluate(() => {
      localStorage.setItem('ui.language', 'zh')
      localStorage.setItem('ui.theme', 'light')
      localStorage.setItem('ui.material', 'glass')
    })
    await page.reload({ waitUntil: 'domcontentloaded' })
    const size = await page.evaluate(() => [devicePixelRatio, innerWidth, innerHeight])
    expect(size[0]).toBeCloseTo(scale, 2)
    for (const route of routes) {
      await page.goto(url.href + '#/' + route)
      await page.locator('nav a.router-link-active[href="#/' + route + '"]').waitFor()
      await page.locator('main h1').first().waitFor()
      if (route === 'skills') await page.locator('.detail-hero').waitFor()
      if (route === 'instructions') {
        await page.locator('.instruction-controls select').first().selectOption({ index: 1 })
        await page.locator('.instruction-controls button').click()
        await page.locator('.instruction-list button').filter({ hasText: '预计选中' }).first().click()
        await page.locator('.markdown-preview').waitFor()
      }
      if (route === 'settings') {
        const glass = page.getByRole('switch')
        await expect(glass).toHaveAttribute('aria-checked', 'true')
        await glass.press('Space')
        await expect(page.locator('main > header')).toHaveCSS('backdrop-filter', 'none')
        await glass.press('Space')
        await expect(page.locator('main > header')).toHaveCSS('backdrop-filter', /blur/)
      }
      await page.screenshot({ path: join(output, route + '.png'), animations: 'disabled' })
      await expect(page.locator('[role=alert]')).toHaveCount(0)
      const widths = await page.locator('html,main,.split > section').evaluateAll(els => els.map(el => el.scrollWidth - el.clientWidth))
      expect(Math.max(...widths), route).toBeLessThanOrEqual(1)
    }
    expect(errors).toEqual([])
    console.log({ size, output, pages: routes.length })
  } finally {
    if (browser) await browser.close()
    if (child.exitCode === null && child.signalCode === null) {
      const done = once(child, 'close')
      child.kill()
      await done
    }
  }
}
await server.listen()
try {
  for (const scale of [1, 1.25, 1.5]) await capture(scale)
} finally {
  await server.close()
}
