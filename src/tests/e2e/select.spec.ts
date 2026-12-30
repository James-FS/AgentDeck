import { expect, test, type Page } from '@playwright/test'

async function installDesktopMock(page: Page, options: {
  language: 'zh' | 'en'
  theme: 'light' | 'dark'
  material: 'plain' | 'glass'
}) {
  await page.addInitScript(({ language, theme, material }) => {
    localStorage.setItem('ui.language', language)
    localStorage.setItem('ui.theme', theme)
    localStorage.setItem('ui.material', material)

    const agents = [
      { id: 'codex:alpha', client: 'Codex', name: 'Codex', root: 'D:\\workspaces\\very-long-directory-name-for-codex-alpha\\.codex', discovery: 'Manual', capabilities: [] },
      { id: 'codex:beta', client: 'Codex', name: 'Codex', root: 'D:\\workspaces\\beta\\.codex', discovery: 'Manual', capabilities: [] },
    ]
    const projects = Array.from({ length: 24 }, (_, index) => ({
      id: `project:${index + 1}`,
      name: index === 0 ? 'very-long-project-name-for-truncation-verification-alpha' : `project-${String(index + 1).padStart(2, '0')}`,
      root: `D:\\code\\repositories\\nested\\org\\project-${String(index + 1).padStart(2, '0')}`,
      proof: 'Registered',
    }))
    const skillPage = {
      items: [
        { name: 'fixture-skill', description: 'Sample skill for select testing', ids: ['skill:1'], clients: ['Codex'], status: 'Normal' },
      ],
      next: null,
    }
    const skillDetail = (id: string) => ({
      summary: { kind: 'Skill', id, path: `D:\\sample\\${id}\\SKILL.md`, name: 'fixture-skill', description: 'Sample skill for select testing', version: 'v1', status: 'Normal', favorite: false, authored: false },
      bindings: [{ id: 'b:1', instance_id: 'codex:alpha', target: 'D:\\sample\\target', scope: 'User', source: 'User', state: 'Enabled', management: 'Native', operations: ['Inspect'] }],
    })
    const inventoryEntry = {
      binding_id: 'inv:1', resource_id: 'res:1', kind: 'Mcp',
      definition: { Mcp: { key: 'sample-mcp', transport: 'Stdio' } },
      instance_id: 'codex:alpha', target: 'D:\\sample\\mcp.toml',
      scope: 'User', origin: 'User', state: 'Enabled',
      management: 'Native', operations: ['Inspect'], favorite: false, authored: false,
      owner_binding: null, evidence: [],
    }
    const journalEntry = {
      id: 'op:1', action: 'SaveResource', target: 'D:\\sample\\skill\\SKILL.md',
      created: '2026-12-30T10:00:00Z', availability: 'Available', backup_id: 'bk:1',
    }

    const calls: Array<{ command: string, args: unknown }> = []
    Object.assign(window, {
      __selectCalls: calls,
      isTauri: true,
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
      __TAURI_INTERNALS__: {
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        transformCallback: () => 1,
        invoke: async (command: string, args: Record<string, unknown>) => {
          calls.push({ command, args })
          if (command.startsWith('plugin:event|')) return 1
          switch (command) {
            case 'plugin:window|is_maximized': return false
            case 'set_tray_language': return
            case 'get_desktop_state': return { collection_paused: false, extensions: [], watcher_sources: [], tray_ready: true }
            case 'list_agents': return agents
            case 'list_projects': return projects
            case 'list_resources': return skillPage
            case 'get_resource': return skillDetail(String(args.id ?? 'skill:1'))
            case 'list_inventory': return { items: [inventoryEntry], next: null }
            case 'get_inventory_entry': return { entry: inventoryEntry, owner: null, components: [] }
            case 'list_operations': return [journalEntry]
            case 'preview_restore': return null
            default: return []
          }
        },
      },
    })
  }, options)
}

async function lastFilterCall(page: Page, command: string) {
  return page.evaluate(cmd => {
    const calls = (window as unknown as { __selectCalls: Array<{ command: string, args: Record<string, unknown> }> }).__selectCalls
    return [...calls].reverse().find(item => item.command === cmd)?.args
  }, command)
}

test('Skills uses DeckSelect with null default, keyboard navigation, focus restore, and distinct same-name instances', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await installDesktopMock(page, { language: 'zh', theme: 'light', material: 'plain' })
  await page.goto('/#/skills')

  const source = page.getByRole('combobox', { name: '来源', exact: true })
  await expect(source).toBeVisible()
  await expect(page.locator('.filters select:not([aria-hidden="true"])')).toHaveCount(0)
  await expect(source).toHaveText('排除内置')
  expect((await lastFilterCall(page, 'list_resources'))?.filter).toMatchObject({ source: null })

  // Keyboard open, ArrowDown, Enter confirm, focus restoration
  await source.focus()
  await page.keyboard.press('Enter')
  const listbox = page.getByRole('listbox')
  await expect(listbox).toBeVisible()
  await expect(page.locator('button[aria-label="来源"]')).toHaveAttribute('aria-expanded', 'true')
  const userOption = page.getByRole('option', { name: '用户安装', exact: true })
  await expect(page.getByRole('option', { name: '排除内置', exact: true })).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(userOption).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(listbox).toBeHidden()
  await expect(source).toBeFocused()
  await expect(source).toHaveText('用户安装')
  await expect.poll(async () => ((await lastFilterCall(page, 'list_resources'))?.filter as { source: string | null })?.source).toBe('User')

  // Escape closes and restores focus without changing selection
  await page.keyboard.press('ArrowDown')
  await expect(listbox).toBeVisible()
  await page.screenshot({ path: testInfo.outputPath('skills-source-open-light.png') })
  await page.keyboard.press('Escape')
  await expect(listbox).toBeHidden()
  await expect(source).toBeFocused()
  await expect(source).toHaveText('用户安装')

  // Switch back to null ("排除内置")
  await page.keyboard.press('Enter')
  await page.getByRole('option', { name: '排除内置', exact: true }).click()
  await expect(source).toHaveText('排除内置')
  await expect.poll(async () => ((await lastFilterCall(page, 'list_resources'))?.filter as { source: string | null })?.source).toBeNull()

  // Same-name instances remain distinct by underlying id
  const instance = page.getByRole('combobox', { name: '所有实例', exact: true })
  await instance.click()
  const beta = page.getByRole('option', { name: /beta\\\.codex/ })
  await expect(beta).toBeVisible()
  await beta.click()
  await expect.poll(async () => ((await lastFilterCall(page, 'list_resources'))?.filter as { instance: string | null })?.instance).toBe('codex:beta')

  // No horizontal overflow
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true)
})

test('Inventory scope handles empty-string all scope, long project list scrolling, and dark glass styling', async ({ page }, testInfo) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await installDesktopMock(page, { language: 'zh', theme: 'dark', material: 'glass' })
  await page.goto('/#/mcp')

  await expect(page.locator('.filters select:not([aria-hidden="true"])')).toHaveCount(0)
  const scope = page.getByRole('combobox', { name: '范围', exact: true })
  await expect(scope).toHaveText('所有范围')
  await scope.click()

  const content = page.locator('.deck-select-content')
  await expect(content).toBeVisible()
  await expect(content).toHaveCSS('backdrop-filter', /blur/)
  const box = (await content.boundingBox())!
  expect(box.x).toBeGreaterThanOrEqual(0)
  expect(box.y).toBeGreaterThanOrEqual(0)
  expect(box.x + box.width).toBeLessThanOrEqual(1280)
  expect(box.y + box.height).toBeLessThanOrEqual(800)

  const viewport = page.locator('.deck-select-viewport')
  const scrollable = await viewport.evaluate(el => el.scrollHeight > el.clientHeight)
  expect(scrollable).toBe(true)
  await page.screenshot({ path: testInfo.outputPath('mcp-scope-open-dark-glass.png') })

  await page.getByRole('option', { name: /project-24/ }).scrollIntoViewIfNeeded()
  await page.getByRole('option', { name: /project-24/ }).click()
  await expect.poll(async () => ((await lastFilterCall(page, 'list_inventory'))?.query as { scope: unknown })?.scope).toEqual({ Project: 'project:24' })

  await scope.click()
  await page.getByRole('option', { name: '所有范围', exact: true }).click()
  await expect.poll(async () => ((await lastFilterCall(page, 'list_inventory'))?.query as { scope: unknown })?.scope).toBeNull()
})

test('History availability and Skills select stay inside viewport at 800x600 and three DPRs', async ({ browser }, testInfo) => {
  for (const scale of [1, 1.25, 1.5]) {
    const context = await browser.newContext({
      viewport: { width: 800, height: 600 },
      deviceScaleFactor: scale,
    })
    const page = await context.newPage()
    try {
      await installDesktopMock(page, { language: 'en', theme: 'light', material: 'glass' })
      await page.goto('/#/history')
      await expect(page.locator('.filters select:not([aria-hidden="true"])')).toHaveCount(0)
      const availability = page.getByRole('combobox', { name: 'Backup availability', exact: true })
      await expect(availability).toHaveText('All backup states')
      await availability.click()
      const content = page.locator('.deck-select-content')
      await expect(content).toBeVisible()
      const box = (await content.boundingBox())!
      expect(box.x).toBeGreaterThanOrEqual(0)
      expect(box.y).toBeGreaterThanOrEqual(0)
      expect(box.x + box.width).toBeLessThanOrEqual(800)
      expect(box.y + box.height).toBeLessThanOrEqual(600)
      if (scale === 1.5) {
        await page.screenshot({ path: testInfo.outputPath('history-select-800x600-dpr150.png') })
      }
      await page.getByRole('option', { name: 'Backup available', exact: true }).click()
      await expect(availability).toHaveText('Backup available')
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true)
    } finally {
      await context.close()
    }
  }
})
