import { expect, test, type Page } from '@playwright/test'

const locales = [
  {
    id: 'zh', browser: 'zh-CN', lang: 'zh-CN', search: '搜索资源', empty: '没有匹配的资源',
    inventoryDesktop: '请在桌面应用中查看本地库存。', demoOnly: '仅用于交互演示', overview: '总览', settings: '设置',
  },
  {
    id: 'en', browser: 'en-US', lang: 'en', search: 'Search resources', empty: 'No matching resources',
    inventoryDesktop: 'Open the desktop app to view local inventory.', demoOnly: 'For interaction only', overview: 'Overview', settings: 'Settings',
  },
] as const
const themes = ['light', 'dark'] as const
const widths = [1440, 1280, 1024, 800, 640] as const
type Locale = typeof locales[number]
type Theme = typeof themes[number]

async function assertAppearance(page: Page, locale: Locale, theme: Theme) {
  expect(await page.evaluate(() => document.documentElement.lang)).toBe(locale.lang)
  await expect(page.locator('html')).toHaveAttribute('data-theme', theme)

  const appearance = await page.evaluate(() => {
    const root = document.documentElement
    const main = document.querySelector<HTMLElement>('main')!
    const visible = [...document.querySelectorAll<HTMLElement>('body *')]
      .filter(element => element.getClientRects().length > 0)
    const iconSizes = [...document.querySelectorAll<SVGSVGElement>('svg')]
      .map(icon => Math.round(icon.getBoundingClientRect().width))
      .filter(size => size > 0)
    return {
      background: getComputedStyle(root).backgroundColor,
      documentWidth: root.clientWidth,
      documentScrollWidth: root.scrollWidth,
      mainWidth: main.clientWidth,
      mainScrollWidth: main.scrollWidth,
      fontSizes: visible.map(element => getComputedStyle(element).fontSize),
      iconSizes, settings:!!main.querySelector('.settings-layout'),
    }
  })

  expect(appearance.background).toBe(theme === 'light' ? 'rgb(255, 255, 255)' : 'rgb(27, 29, 32)')
  expect(appearance.documentScrollWidth).toBeLessThanOrEqual(appearance.documentWidth)
  expect(appearance.mainScrollWidth).toBeLessThanOrEqual(appearance.mainWidth)
  const fontSizes = [...new Set(appearance.fontSizes)].map(size => Number.parseFloat(size))
  expect(fontSizes.length).toBeLessThanOrEqual(5)
  expect(Math.max(...fontSizes) / Math.min(...fontSizes)).toBeLessThanOrEqual(2)
  // Settings uses row icons (20), category/control icons (16), and inline help (14) in addition to the rail.
  expect(new Set(appearance.iconSizes).size).toBeLessThanOrEqual(appearance.settings ? 4 : 3)
}

async function splitWidths(page: Page) {
  return page.locator('.split').evaluate(split => {
    const [list, detail] = [...split.querySelectorAll<HTMLElement>(':scope > section')]
    return {
      split: split.getBoundingClientRect().width,
      list: list.getBoundingClientRect().width,
      detail: detail.getBoundingClientRect().width,
    }
  })
}

async function dragDividerTo(page: Page, targetX: number) {
  const divider = page.locator('.divider')
  const box = await divider.boundingBox()
  if (!box) throw new Error('Split divider is missing')
  const y = box.y + box.height / 2
  await page.mouse.move(box.x + box.width / 2, y)
  await page.mouse.down()
  await page.mouse.move(targetX, y)
  await page.mouse.up()
}

async function waitForResizeObserver(page: Page) {
  await page.evaluate(() => new Promise<void>(resolve => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
  }))
}

for (const locale of locales) {
  for (const theme of themes) {
    for (const width of widths) {
      test(`F9 matrix ${locale.id}-${theme}-${width}`, async ({ browser }, testInfo) => {
        const context = await browser.newContext({
          locale: locale.browser,
          colorScheme: theme,
          viewport: { width, height: 900 },
        })
        await context.addInitScript(({ language, color }) => {
          localStorage.setItem('ui.language', language)
          localStorage.setItem('ui.theme', color)
          localStorage.setItem('ui.page', 'skills')
        }, { language: locale.id, color: theme })
        const page = await context.newPage()

        try {
          const routes = [
            { path: 'skills', title: 'Skills', count: 12 },
            { path: 'plugins', title: 'Plugins' },
            { path: 'mcp', title: 'MCP' },
            { path: 'overview', title: locale.overview },
            { path: 'settings', title: locale.settings },
          ] as const

          for (const route of routes) {
            await page.goto(`/#/${route.path}`)
            await expect(page.locator('h1').first()).toHaveText(route.title)
            await waitForResizeObserver(page)
            await assertAppearance(page, locale, theme)

            if ('count' in route) {
              const rows = page.locator('.resource')
              await expect(rows).toHaveCount(route.count)
              await expect(page.locator('.split > section').first().locator('header'))
                .toContainText(locale.demoOnly)
              const rowHeights = await rows.evaluateAll(elements =>
                elements.slice(0, 10).map(element => element.getBoundingClientRect().height))
              expect(rowHeights.every(height => height >= 28 && height <= 44)).toBe(true)
              const widths = await splitWidths(page)
              expect(widths.list).toBeGreaterThanOrEqual(184)
              expect(widths.detail).toBeGreaterThanOrEqual(220)
            }

            if (route.path === 'plugins' || route.path === 'mcp') {
              await expect(page.locator('main')).toContainText(locale.inventoryDesktop)
              await expect(page.locator('.resource')).toHaveCount(0)
            }

            if (route.path === 'overview') {
              await expect(page.locator('header')).toContainText(locale.overview)
              await expect(page.locator('article.overview')).toContainText(
                locale.overview === '总览' ? '请在桌面应用中查看本地数据。' : 'Open the desktop app to view local data.',
              )
              await expect(page.locator('article.overview b')).toHaveCount(0)
            }

            if (route.path === 'settings') {
              await expect(page.getByRole('radio')).toHaveCount(3)
              await expect(page.getByRole('radiogroup', {name:locale.id==='zh'?'主题':'Theme'})).toBeVisible()
              await page.goto('/#/settings#general')
              await expect(page.getByRole('radio')).toHaveCount(3)
              await expect(page.getByRole('radiogroup', {name:locale.id==='zh'?'语言':'Language'})).toBeVisible()
            }

            await page.screenshot({ path: testInfo.outputPath(`${route.path}.png`) })
          }
        } finally {
          await context.close()
        }
      })
    }
  }
}

test('resource filters, selection, split drag, and browser reload preserve state', async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('ui.language', 'en')
    localStorage.setItem('ui.theme', 'light')
    localStorage.setItem('ui.page', 'skills')
  })
  await page.goto('/#/skills')

  const source = page.getByRole('combobox', { name: 'Source', exact: true })
  await source.click()
  await page.getByRole('option', { name: 'Managed', exact: true }).click()
  const search = page.getByRole('textbox', { name: 'Search resources' })
  await search.fill('query-plan')
  const row = page.locator('.resource')
  await expect(row).toHaveCount(1)
  await row.click()
  await expect(page.locator('.split > section').last().locator('h1')).toHaveText('query-plan')
  await expect(page).toHaveURL(/#\/skills$/)

  const listBefore = (await splitWidths(page)).list
  const divider = page.locator('.divider')
  const box = await divider.boundingBox()
  if (!box) throw new Error('Split divider is missing')
  await page.mouse.move(box.x + box.width / 2, box.y + 30)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width / 2 + 80, box.y + 30)
  await page.mouse.up()
  const listAfter = (await splitWidths(page)).list
  expect(listAfter).toBeGreaterThan(listBefore)

  await page.reload()
  await expect(page.getByRole('combobox', { name: 'Source', exact: true })).toHaveText('Managed')
  await expect(page.getByRole('textbox', { name: 'Search resources' })).toHaveValue('query-plan')
  await expect(page.locator('.split > section').last().locator('h1')).toHaveText('query-plan')
  expect(await page.evaluate(() => localStorage.getItem('ui.page'))).toBe('skills')
  expect(await page.evaluate(() => localStorage.getItem('ui.listWidth'))).not.toBeNull()
})

for (const locale of locales) {
  test(`empty resource filter keeps a visible detail state (${locale.id})`, async ({ browser }) => {
    const context = await browser.newContext({ locale: locale.browser })
    await context.addInitScript(({ language }) => localStorage.setItem('ui.language', language), { language: locale.id })
    const page = await context.newPage()
    await page.goto('/#/skills')
    await page.getByRole('textbox', { name: locale.search }).fill('no-such-resource')
    await expect(page.locator('.resource')).toHaveCount(0)
    await expect(page.locator('.split > section').last().getByRole('status')).toHaveText(locale.empty)
    await context.close()
  })
}

test('split drag clamps both edges and remains usable after resizing to 800 and 640 pixels', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/#/skills')
  await waitForResizeObserver(page)

  const divider = page.locator('.divider')
  const maxScreenX = 1439
  await dragDividerTo(page, 0)
  const minimum = await splitWidths(page)
  expect(Math.abs(minimum.list - 184)).toBeLessThanOrEqual(1)
  expect(minimum.detail).toBeGreaterThanOrEqual(220)

  await dragDividerTo(page, maxScreenX)
  const maximum = await splitWidths(page)
  expect(Math.abs(maximum.list - (maximum.split - 228))).toBeLessThanOrEqual(1)
  expect(maximum.detail).toBeGreaterThanOrEqual(220)

  for (const width of [800, 640]) {
    await page.setViewportSize({ width, height: 900 })
    await waitForResizeObserver(page)
    await expect(divider).toBeVisible()
    const hit = await divider.evaluate(element => {
      const rect = element.getBoundingClientRect()
      const target = document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2)
      return target === element || (target instanceof Node && element.contains(target))
    })
    expect(hit).toBe(true)

    await dragDividerTo(page, 0)
    const minAtWidth = await splitWidths(page)
    expect(Math.abs(minAtWidth.list - 184)).toBeLessThanOrEqual(1)
    expect(minAtWidth.detail).toBeGreaterThanOrEqual(220)

    const box = await divider.boundingBox()
    if (!box) throw new Error(`Split divider is missing at ${width}px`)
    const before = (await splitWidths(page)).list
    await dragDividerTo(page, box.x + box.width / 2 + 48)
    const after = await splitWidths(page)
    expect(after.list).toBeGreaterThan(before)
    expect(after.detail).toBeGreaterThanOrEqual(220)
  }

  await page.setViewportSize({ width: 1440, height: 900 })
  await waitForResizeObserver(page)
  const box = await divider.boundingBox()
  if (!box) throw new Error('Split divider is missing after widening')
  const before = (await splitWidths(page)).list
  await dragDividerTo(page, box.x + box.width / 2 + 48)
  const afterWidening = await splitWidths(page)
  expect(afterWidening.list).toBeGreaterThan(before)
  expect(afterWidening.detail).toBeGreaterThanOrEqual(220)
})

test('theme and language controls change the rendered page', async ({ page }) => {
  await page.goto('/#/settings')
  await page.getByRole('radio', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const darkBackground = await page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor)
  await page.getByRole('radio', { name: 'Light' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  const lightBackground = await page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor)
  expect(lightBackground).not.toBe(darkBackground)
  await page.goto('/#/settings#general')
  await page.getByRole('radio', { name: 'English' }).click()
  await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  await expect(page.locator('h1').first()).toHaveText('Settings')
  await page.getByRole('radio', { name: '简体中文' }).click()
  await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN')
  await expect(page.locator('h1').first()).toHaveText('设置')
})

test('theme radio arrow keys select immediately and preserve language radio selection', async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.clear()
    localStorage.setItem('ui.language', 'system')
    localStorage.setItem('ui.theme', 'system')
  })
  await page.goto('/#/settings')

  const themeGroup = page.getByRole('radiogroup', { name: 'Theme' })
  const system = themeGroup.getByRole('radio', { name: 'System' })
  const light = themeGroup.getByRole('radio', { name: 'Light' })
  await system.focus()
  await expect(system).toBeFocused()

  await page.keyboard.press('ArrowRight')
  await expect(light).toBeFocused()
  await expect(light).toHaveAttribute('aria-checked', 'true')
  await expect(system).toHaveAttribute('aria-checked', 'false')
  await expect.poll(() => page.evaluate(() => localStorage.getItem('ui.theme'))).toBe('light')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  await expect.poll(() => page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor))
    .toBe('rgb(255, 255, 255)')

  await page.keyboard.press('Tab')
  const material = page.getByRole('switch', { name: 'Liquid Glass' })
  await expect(material).toBeFocused()
  await expect(material).toHaveAttribute('aria-checked', 'false')
  await page.goto('/#/settings#general')
  const languageGroup = page.getByRole('radiogroup', { name: 'Language' })
  const systemLanguage = languageGroup.getByRole('radio', { name: 'System' })
  await systemLanguage.focus()
  await expect(systemLanguage).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await page.waitForTimeout(100)
  await expect.poll(() => page.evaluate(() => localStorage.getItem('ui.language'))).toBe('zh')
  const chinese = page.getByRole('radiogroup', { name: '语言' }).getByRole('radio', { name: '简体中文' })
  await expect(chinese).toHaveAttribute('aria-checked', 'true')
  await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN')
})

test('Space still selects the focused theme radio', async ({ page }) => {
  await page.goto('/#/settings')
  const themeGroup = page.getByRole('radiogroup', { name: 'Theme' })
  const light = themeGroup.getByRole('radio', { name: 'Light' })
  const dark = themeGroup.getByRole('radio', { name: 'Dark' })
  await dark.focus()
  await page.keyboard.press('Space')
  await expect(dark).toHaveAttribute('aria-checked', 'true')
  await expect(light).toHaveAttribute('aria-checked', 'false')
  expect(await page.evaluate(() => localStorage.getItem('ui.theme'))).toBe('dark')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect.poll(() => page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor))
    .toBe('rgb(27, 29, 32)')
})

test('system theme and language follow browser preferences; first launch opens overview', async ({ browser }) => {
  for (const colorScheme of ['light', 'dark'] as const) {
    const context = await browser.newContext({ locale: 'zh-CN', colorScheme })
    const page = await context.newPage()
    await page.goto('/')
    await expect(page.locator('h1').first()).toHaveText('总览')
    await expect(page.locator('html')).toHaveAttribute('data-theme', 'system')
    await expect(page.locator('html')).toHaveAttribute('lang', 'zh-CN')
    const surface = await page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor)
    expect(surface).toBe(colorScheme === 'light' ? 'rgb(255, 255, 255)' : 'rgb(27, 29, 32)')
    await context.close()
  }

  const english = await browser.newContext({ locale: 'en-US', colorScheme: 'dark' })
  const page = await english.newPage()
  await page.goto('/')
  await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  await expect(page.locator('h1').first()).toHaveText('Overview')
  await english.close()
})

test('fixed theme overrides the opposite browser color scheme', async ({ browser }) => {
  const cases = [
    { system: 'dark', theme: 'light', prefersDark: true, background: 'rgb(255, 255, 255)' },
    { system: 'light', theme: 'dark', prefersDark: false, background: 'rgb(27, 29, 32)' },
  ] as const

  for (const scenario of cases) {
    const context = await browser.newContext({ colorScheme: scenario.system })
    await context.addInitScript(({ theme }) => localStorage.setItem('ui.theme', theme), { theme: scenario.theme })
    const page = await context.newPage()
    await page.goto('/')

    expect(await page.evaluate(() => matchMedia('(prefers-color-scheme: dark)').matches))
      .toBe(scenario.prefersDark)
    await expect(page.locator('html')).toHaveAttribute('data-theme', scenario.theme)

    const appearance = await page.evaluate(() => {
      const root = document.documentElement
      const probe = document.createElement('div')
      probe.style.backgroundColor = 'var(--surface)'
      document.body.append(probe)
      const result = {
        background: getComputedStyle(root).backgroundColor,
        surfaceToken: getComputedStyle(probe).backgroundColor,
      }
      probe.remove()
      return result
    })
    expect(appearance.background).toBe(scenario.background)
    expect(appearance.surfaceToken).toBe(scenario.background)
    await context.close()
  }
})

test('Liquid Glass is opt-in, keyboard accessible and independent of theme', async ({page}) => {
  await page.addInitScript(() => localStorage.setItem('ui.language','en'))
  await page.goto('/#/settings')
  const glass = page.getByRole('switch',{name:'Liquid Glass'})
  await expect(glass).toHaveAttribute('aria-checked','false')
  await glass.press('Space')
  await expect(page.locator('html')).toHaveAttribute('data-material','glass')
  await page.getByRole('radio',{name:'Dark',exact:true}).click()
  await page.reload()
  await expect(glass).toHaveAttribute('aria-checked','true')
  await expect(page.locator('html')).toHaveAttribute('data-theme','dark')
  await expect(page.locator('main > header')).toHaveCSS('backdrop-filter',/blur/)
  await page.emulateMedia({forcedColors:'active'})
  await expect(page.locator('main > header')).toHaveCSS('backdrop-filter','none')
  await page.emulateMedia({forcedColors:'none'})
  await glass.click()
  await expect(page.locator('html')).toHaveAttribute('data-material','plain')
  await expect(page.locator('main > header')).toHaveCSS('backdrop-filter','none')
  await expect(page.locator('html')).toHaveAttribute('data-theme','dark')
})
