import { expect, test, type Page } from '@playwright/test'

// Load the desktop routes without a WebView or a real client profile.
async function desktop(page: Page, language: 'zh' | 'en', theme: 'light' | 'dark', label = 'main') {
  await page.addInitScript(({ language, theme, label }) => {
    localStorage.setItem('ui.language', language)
    localStorage.setItem('ui.theme', theme)
    localStorage.setItem('ui.material', 'glass')
    const instance = { id: 'codex:sample', client: 'Codex', name: 'Codex', root: 'D:\\sample\\.codex', discovery: 'Manual', capabilities: ['ReadUserSkills'] }
    const project = { id: 'sample', name: 'Desktop tools', root: 'D:\\sample\\tools', proof: 'Registered' }
    const trend = [1250, 952, 1500, 0, 1100, 1720, 1420].map((output, index) => ({
      bucket: '2026-12-' + (20 + index), models: ['sample-model'], instance_id: instance.id, project_id: project.root,
      account_id: null, start_ms: 1798268400000, end_ms: 1798268410000,
      requests: 5, input_uncached: 700, output_total: output, cache_read: 600, cache_write: null, reasoning: 0,
      measured_tps: null, estimated_tps: null, unavailable: 5, avg_ttft_ms: null, avg_request_ms: null,
      measured_samples: 0, estimated_samples: 0, ttft_samples: 0, duration_samples: 0,
      cache_samples: 5, cache_input: 1300, cache_hits: 600, complete_tokens: 5,
    }))
    const today = trend[6]
    const session = { ...today, bucket: JSON.stringify([instance.id, 'session-01']) }
    localStorage.setItem('usage.sessions.session', session.bucket)
    const skillNames = ['check-types', 'review-' + 'long-resource-name-'.repeat(5)]
    const entries = ['Plugin', 'Mcp'].map(kind => ({
      kind, binding_id: kind, resource_id: kind, instance_id: instance.id, origin: 'User', storage: 'Native', scope: 'User',
      state: 'Enabled', favorite: false, authored: false, path: instance.root, target: instance.root + '\\example.json',
      definition: kind === 'Plugin' ? { Plugin: { name: 'project-notes' } } : { Mcp: { key: 'local-docs', transport: 'Stdio' } },
    }))
    Object.assign(window, {
      isTauri: true,
      __TAURI_INTERNALS__: {
        metadata: { currentWindow: { label }, currentWebview: { label } },
        transformCallback: () => 1,
        invoke: async (command: string, args: { id: string; query: { kind: string; dimension: string }; bindingId: string }) => {
          if (command.startsWith('plugin:event|')) return 1
          switch (command) {
            case 'set_tray_language': return
            case 'get_desktop_state': return {
              collection_paused: false, tray_ready: true, watcher_sources: [instance.root],
              app_data_dir: 'D:\\sample\\data', last_scan_at: null, last_usage_refresh_at: null,
            }
            case 'list_agents': return [instance]
            case 'list_projects': return [project]
            case 'get_tray_summary':
            case 'get_overview_summary': return {
              trend, today, local_day: today.bucket, resources: { skills: 2, plugins: 1, mcp: 1, managed: 1, abnormal: 0 },
              attention: [], quotas: [{ instance_id: instance.id, status: 'Available', account_id: null, state: {
                snapshot: { source: 'Local', fetched_at_ms: today.end_ms, expires_at_ms: null,
                  windows: [{ period_ms: 18000000, used_ratio: 0.4, reset_at_ms: null }] },
              } }],
            }
            case 'get_usage_summary': return args.query.dimension === 'Model' ? [{ ...today, bucket: 'sample-model' }] : trend
            case 'list_sessions': return [session]
            case 'get_session': return session
            case 'get_recent_performance': return null
            case 'list_session_performance': return { summary: session, next: null, records: [] }
            case 'list_resources': return { next: null, items: skillNames.map(name => ({
              name, ids: [name], description: 'Inspect a local working tree.', clients: ['Codex'], status: 'Normal',
            })) }
            case 'get_resource': return {
              summary: { id: args.id, name: args.id, kind: 'Skill', description: 'Inspect a local working tree.',
                path: instance.root + '\\skills\\' + args.id + '\\SKILL.md', version: 'a'.repeat(64), status: 'Normal', favorite: false, authored: false },
              bindings: [],
            }
            case 'list_library': return {
              root: 'D:\\sample\\library', distributions: [], folders: [],
              items: [{ id: 'lib', name: skillNames[0], kind: 'Skill', origin: 'Created', version: '1' }],
            }
            case 'list_inventory': return { items: entries.filter(item => item.kind === args.query.kind), next: null }
            case 'get_inventory_entry': return { entry: entries.find(item => item.binding_id === args.bindingId), components: [], owner: null }
            case 'list_operations': return [{ id: 'operation', target: instance.root, action: 'save', availability: 'Available', created: '2026-12-26 10:30:00' }]
            default: throw Error('Missing desktop fixture for ' + command)
          }
        },
      },
    })
  }, { language, theme, label })
}

const pages = {
  overview: '.overview .share', skills: '.detail-hero', plugins: '.resource-detail', mcp: '.resource-detail',
  instructions: '.instruction-controls', clients: '.quota-block', projects: '.project-links',
  analytics: '.metrics-head', sessions: '.session-heading', history: '.operation', settings: '.settings-nav',
  'skills?library=': '.library-actions',
}

for (const scale of [1, 1.25, 1.5]) {
  test('desktop layout and material stability at ' + scale * 100 + '%', async ({ browser }, info) => {
    const context = await browser.newContext({
      deviceScaleFactor: scale, viewport: { width: 1440 / scale, height: 900 / scale }, reducedMotion: 'reduce',
    })
    try {
      const page = await context.newPage()
      const errors: string[] = []
      page.on('pageerror', error => errors.push(error.message))
      await desktop(page, scale === 1.25 ? 'en' : 'zh', scale === 1 ? 'light' : 'dark')
      for (const [path, selector] of Object.entries(pages)) {
        await page.goto('/#/' + path)
        await expect(page.locator(selector).first()).toBeVisible()
        await expect(page.locator('[role=alert]')).toHaveCount(0)
        const dimensions = await page.evaluate(() => {
          const root = document.documentElement
          const panes = [...document.querySelectorAll<HTMLElement>(
            'main, .split > section, .totals, .trend-panel, .metrics-head, .session-workspace, .settings-page',
          )]
          const measure = () => panes.map(el => [el.offsetLeft, el.offsetTop, el.clientWidth, el.clientHeight, el.scrollHeight])
          const glass = measure()
          root.dataset.material = 'plain'
          const plain = measure()
          root.dataset.material = 'glass'
          return { glass, plain, overflow: panes.filter(el => el.scrollWidth > el.clientWidth + 1).map(el => el.className) }
        })
        expect(dimensions.glass, path).toEqual(dimensions.plain)
        expect(dimensions.overflow, path).toEqual([])
        await page.screenshot({ path: info.outputPath(path.includes('?') ? 'library.png' : path + '.png') })
      }
      const tray = await context.newPage()
      tray.on('pageerror', error => errors.push(error.message))
      await tray.setViewportSize({ width: 380, height: 480 })
      await desktop(tray, 'zh', 'light', 'popover')
      await tray.goto('/#/overview')
      await expect(tray.locator('.pop-kpi')).toBeVisible()
      await expect(tray.locator('.pop-actions')).toBeInViewport({ ratio: 1 })
      await tray.screenshot({ path: info.outputPath('popover.png') })
      expect(errors).toEqual([])
    } finally {
      await context.close()
    }
  })
}

test('command menu restores focus and the keyboard can move across resource rows', async ({ page }) => {
  await desktop(page, 'en', 'light')
  await page.goto('/#/skills')
  const rows = page.locator('.resource')
  await rows.first().focus()
  await page.keyboard.press('ArrowDown')
  await expect(rows.nth(1)).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('.detail-hero h1')).toHaveText(/long-resource-name/)
  await page.keyboard.press('Control+k')
  await expect(page.getByRole('dialog').getByRole('combobox')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(rows.nth(1)).toBeFocused()
  await page.keyboard.press('Control+k')
  await page.keyboard.press('ArrowUp')
  await expect(page.getByRole('dialog').getByRole('option', { selected: true })).toHaveText('Settings')
  await page.keyboard.press('Enter')
  await expect(page.locator('.settings-nav')).toBeVisible()
  await page.getByRole('button', { name: 'Version and updates' }).click()
  await expect(page.locator('#version')).toBeFocused()
  await expect(page.locator('.settings-nav button').first()).toBeInViewport({ ratio: 1 })
})

test('session filters release space and switching metrics keeps the controls in view', async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 600 })
  await desktop(page, 'en', 'dark')
  await page.goto('/#/sessions')
  const workspace = page.locator('.session-workspace')
  const height = await workspace.evaluate(el => el.clientHeight)
  await page.getByRole('button', { name: 'Hide filters' }).click()
  expect(await workspace.evaluate(el => el.clientHeight)).toBeGreaterThan(height)
  const performance = page.getByRole('button', { name: 'Performance', exact: true })
  await performance.click()
  await expect(page.locator('.performance-records')).toBeAttached()
  await expect(performance).toBeInViewport({ ratio: 1 })
  await expect(performance).toBeFocused()
})

test('cancelling a jump from Skills keeps the unsaved editor intact', async ({ page }) => {
  await desktop(page, 'en', 'light')
  await page.goto('/#/skills')
  await page.getByRole('button', { name: 'Edit', exact: true }).click()
  const draft = page.locator('textarea')
  await draft.fill('Local unsaved changes')
  await page.keyboard.press('Control+k')
  page.once('dialog', dialog => dialog.dismiss())
  await page.getByRole('dialog').getByRole('option', { name: 'Overview' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(draft).toHaveValue('Local unsaved changes')
  await expect(draft).toBeFocused()
})

test('toolbar menus dismiss when tabbing past them and restore focus on Escape', async ({ page }) => {
  await desktop(page, 'en', 'dark')
  await page.setViewportSize({ width: 800, height: 600 })
  for (const [path, selector] of [['skills', '.scan-actions details'], ['skills', '.add-skill'], ['analytics', '.maintenance']]) {
    await page.goto('/#/' + path)
    const menu = page.locator(selector)
    const trigger = menu.locator('summary')
    await trigger.press('Enter')
    await page.keyboard.press('Tab')
    await expect(menu.locator('button').first()).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(trigger).toBeFocused()
    await expect(menu).not.toHaveAttribute('open')
    await trigger.press('Enter')
    await menu.locator('button:enabled').last().focus()
    await page.keyboard.press('Tab')
    await expect(menu).not.toHaveAttribute('open')
  }
})

test('wrapped library tools leave the focused batch controls visible', async ({ page }) => {
  await desktop(page, 'en', 'dark')
  await page.setViewportSize({ width: 800, height: 600 })
  await page.goto('/#/skills?library=')
  await page.getByRole('separator').press('End')
  await page.getByRole('button', { name: 'Batch actions' }).click()
  const detail = page.locator('.split > section').last()
  await detail.evaluate(el => { el.scrollTop = el.scrollHeight })
  await detail.getByRole('button', { name: 'Load native Skills' }).focus()
  for (let i = 0; i < 4; ++i) {
    await page.keyboard.press('Shift+Tab')
    const focused = detail.locator(':focus')
    await expect(focused).toBeVisible()
    expect(await focused.evaluate(el => {
      const rect = el.getBoundingClientRect()
      return el.contains(document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2))
    })).toBe(true)
  }
})

test('reduced transparency disables glass blur without changing the preference', async ({ page }) => {
  await desktop(page, 'en', 'light')
  await page.goto('/#/settings')
  const header = page.locator('main > header')
  await expect(header).toHaveCSS('backdrop-filter', /blur/)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-transparency', value: 'reduce' }] })
  await expect(header).toHaveCSS('backdrop-filter', 'none')
  await expect(page.getByRole('switch')).toHaveAttribute('aria-checked', 'true')
  await expect(page.locator('#glass-description span')).toBeVisible()
})
