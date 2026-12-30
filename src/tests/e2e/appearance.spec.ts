import { expect, test } from '@playwright/test'

test.beforeEach(async ({ page }) => {
  await page.clock.setFixedTime(new Date(2026, 11, 26, 12))
  await page.addInitScript(() => {
    localStorage.setItem('ui.language', 'en')
    const trend = [0, 400, null, 800, 1200, 600, 1000].map((output, index) => ({
      bucket: '2026-12-' + (20 + index), requests: 1, models: ['fixture'], complete_tokens: output === null ? 0 : 1,
      input_uncached:null, cache_write:null, cache_read:null, output_total:output, reasoning:null,
      cache_hits:null, cache_input:null, cache_samples:0,
    }))
    const today = trend[6]
    const quotas = ['Available', 'Expired'].map((status, index) => ({
      account_id:null, instance_id:'codex:sample-' + index, status,
      state: { snapshot: { source:'Official', fetched_at_ms:1798268400000, expires_at_ms:null,
        windows:[{period_ms:18000000, used_ratio:index ? .56 : .93, reset_at_ms:null}] } },
    }))
    const callbacks = new Map<number, (event: {event:string, payload:unknown}) => void>()
    Object.assign(window, {
      isTauri:true,
      __TAURI_EVENT_PLUGIN_INTERNALS__:{ unregisterListener() {} },
      __TAURI_INTERNALS__:{
        metadata:{ currentWindow:{label:'main'}, currentWebview:{label:'main'} },
        transformCallback: (callback: (event: {event:string, payload:unknown}) => void) => {
          const id = callbacks.size + 1
          callbacks.set(id, callback)
          return id
        },
        invoke: async (command:string, args: {event:string, handler:number, query?:{dimension:string,start_ms?:number,end_ms?:number}}) => {
          if (command === 'plugin:event|listen') {
            window.addEventListener(args.event, event => callbacks.get(args.handler)!({
              event:args.event, payload: (event as CustomEvent).detail ?? {
                source:'fixture', range_start:null, range_end:null, records_changed:true, quota_changed:false,
              },
            }))
            return args.handler
          }
          if (command.startsWith('plugin:event|')) return 1
          switch (command) {
            case 'plugin:window|is_maximized': return false
            case 'set_tray_language': return
            case 'get_desktop_state': return {collection_paused:false,extensions:[],watcher_sources:[],tray_ready:true}
            case 'list_agents': return []
            case 'get_overview_summary': {
              const state = document.documentElement.dataset
              state.summaryReads = String(Number(state.summaryReads ?? 0) + 1)
              const result = structuredClone({
                today:{...today, output_total:Number(state.todayTotal ?? today.output_total)}, local_day:today.bucket,
                trend:trend.filter((_,i) => i !== 5), quotas, attention:[],
                resources:{ skills:1, plugins:0, mcp:0, managed:0, abnormal:0 },
              })
              if (state.holdSummary) await new Promise<void>(resolve => window.addEventListener('release-summary', () => resolve(), {once:true}))
              return result
            }
            case 'get_overview_quotas': {
              const state = document.documentElement.dataset
              state.quotaReads = String(Number(state.quotaReads ?? 0) + 1)
              if (state.holdQuotas) await new Promise<void>(resolve => window.addEventListener('release-quotas', () => resolve(), {once:true}))
              const updated = structuredClone(quotas)
              updated[0].state.snapshot.windows[0].used_ratio = .42
              return updated
            }
            case 'get_usage_summary': {
              const state = document.documentElement.dataset
              const start = new Date(2026, 11, 20).getTime()
              const end = new Date(2026, 11, 27).getTime()
              if (args.query?.dimension === 'LocalDay' && args.query.start_ms === start && args.query.end_ms === end) {
                state.trendReads = String(Number(state.trendReads ?? 0) + 1)
                const result = structuredClone(trend.filter((_,i) => i !== 5))
                result[result.length - 1].output_total = Number(state.todayTotal ?? today.output_total)
                if (state.holdSummary) await new Promise<void>(resolve => window.addEventListener('release-summary', () => resolve(), {once:true}))
                return result
              }
              state.usageReads = String(Number(state.usageReads ?? 0) + 1)
              if (state.holdBreakdown === 'true' || state.holdBreakdown === args.query?.dimension) {
                state.breakdownPending = 'true'
                await new Promise<void>(resolve => window.addEventListener('release-breakdown', () => resolve(), {once:true}))
                delete state.breakdownPending
              }
              if (args.query?.dimension === 'LocalDay') return [{...today, bucket:'2026-12-19'}]
              return [{...today, bucket:state.breakdownBucket ?? 'fixture'}]
            }
            default: throw Error(command)
          }
        },
      },
    })
  })
  await page.goto('/#/overview')
  await expect(page.locator('.hero-link')).toContainText('1,000')
})

test('background bursts leave one follow-up per in-flight summary, quota and breakdown query', async ({ page }) => {
  const html = page.locator('html')
  const list = page.locator('.share-list')
  await expect(list).toBeVisible()
  const hits = (kind: string) => html.getAttribute(`data-${kind}-reads`).then(Number)
  const summary = await hits('summary')
  const usage = await hits('usage')
  const burst = () => page.evaluate(async () => {
    window.dispatchEvent(new Event('usage-updated'))
    window.dispatchEvent(new CustomEvent('quota-updated', {
      detail:{instance_id:'codex:sample-0',snapshot_at:null,status:'Available'},
    }))
    await new Promise(resolve => requestAnimationFrame(resolve))
  })
  await page.evaluate(() => {
    Object.assign(document.documentElement.dataset,{holdSummary:'true',holdQuotas:'true',holdBreakdown:'true'})
  })
  for (let i = 0; i < 4; i++) await burst()
  await expect(html).toHaveAttribute('data-summary-reads', String(summary))
  await expect(html).toHaveAttribute('data-trend-reads','1')
  await expect(html).toHaveAttribute('data-usage-reads', String(usage + 1))
  await expect(html).toHaveAttribute('data-quota-reads','1')
  await expect(list).toContainText('fixture')
  await expect(page.locator('.distribution .panel-empty')).toHaveCount(0)

  await page.evaluate(() => {
    const state = document.documentElement.dataset
    delete state.holdSummary
    delete state.holdQuotas
    delete state.holdBreakdown
    state.todayTotal = '1250'
    state.breakdownBucket = 'follow-up'
    for (const event of ['release-summary','release-quotas','release-breakdown']) window.dispatchEvent(new Event(event))
  })
  await expect(page.locator('.hero-link')).toContainText('1,250')
  await expect(page.locator('.quota-row').first()).toContainText('42%')
  await expect(list).toContainText('follow-up')
  await expect(html).toHaveAttribute('data-summary-reads', String(summary))
  await expect(html).toHaveAttribute('data-trend-reads','2')
  await expect(html).toHaveAttribute('data-usage-reads', String(usage + 2))
  await expect(html).toHaveAttribute('data-quota-reads','2')
})

test('manual refresh and dimension changes supersede queued background work immediately', async ({ page }) => {
  const html = page.locator('html')
  const list = page.locator('.share-list')
  const refresh = page.locator('.overview-header .refresh')
  await expect(list).toBeVisible()
  const summary = Number(await html.getAttribute('data-summary-reads'))
  const usage = Number(await html.getAttribute('data-usage-reads'))
  await page.evaluate(() => {
    Object.assign(document.documentElement.dataset,{holdSummary:'true',holdBreakdown:'Model'})
    window.dispatchEvent(new Event('usage-updated'))
  })
  await expect(html).toHaveAttribute('data-summary-reads', String(summary))
  await expect(html).toHaveAttribute('data-trend-reads','1')
  await expect(html).toHaveAttribute('data-usage-reads', String(usage + 1))
  await page.evaluate(async () => {
    window.dispatchEvent(new Event('usage-updated'))
    await new Promise(resolve => requestAnimationFrame(resolve))
    const state = document.documentElement.dataset
    delete state.holdSummary
    state.todayTotal = '1500'
  })
  await refresh.click()
  await expect(page.locator('.hero-link')).toContainText('1,500')
  await expect(html).toHaveAttribute('data-usage-reads', String(usage + 2))
  await page.evaluate(() => { document.documentElement.dataset.breakdownBucket = 'codex:new-scope' })
  await page.locator('.distribution .segmented button').last().click()
  await expect(list).toContainText('new-scope')
  await expect(html).toHaveAttribute('data-usage-reads', String(usage + 3))
  await page.evaluate(async () => {
    document.documentElement.dataset.breakdownBucket = 'obsolete'
    window.dispatchEvent(new Event('release-summary'))
    window.dispatchEvent(new Event('release-breakdown'))
    await new Promise(resolve => requestAnimationFrame(resolve))
  })
  await expect(page.locator('.hero-link')).toContainText('1,500')
  await expect(list).toContainText('new-scope')
  await expect(html).toHaveAttribute('data-summary-reads', String(summary + 1))
  await expect(html).toHaveAttribute('data-trend-reads','1')
  await expect(html).toHaveAttribute('data-usage-reads', String(usage + 3))
})

test('quota events and out-of-range usage events leave the selected breakdown alone', async ({ page }) => {
  const html = page.locator('html')
  const list = page.locator('.share-list')
  await expect(list).toBeVisible()
  const summaryReads = await html.getAttribute('data-summary-reads')
  const usageReads = await html.getAttribute('data-usage-reads')
  await page.evaluate(() => window.dispatchEvent(new CustomEvent('quota-updated', {
    detail:{instance_id:'codex:sample-0',snapshot_at:null,status:'Available'},
  })))
  await expect(page.locator('.quota-row').first()).toContainText('42%')
  await expect(html).toHaveAttribute('data-summary-reads', summaryReads!)
  await expect(html).toHaveAttribute('data-usage-reads', usageReads!)

  await page.evaluate(() => {
    document.documentElement.dataset.todayTotal = '1200'
    window.dispatchEvent(new CustomEvent('usage-updated', {detail:{
      source:'fixture', range_start:new Date('2026-12-25T00:00:00').getTime(),
      range_end:new Date('2026-12-26T00:00:00').getTime(), records_changed:true, quota_changed:false,
    }}))
  })
  await expect(page.locator('.hero-link')).toContainText('1,200')
  await expect(html).toHaveAttribute('data-summary-reads', summaryReads!)
  await expect(html).toHaveAttribute('data-trend-reads','1')
  await expect(html).toHaveAttribute('data-usage-reads', usageReads!)
  await expect(list).toBeVisible()
})

test('background refresh updates the share list in place and date or dimension changes show loading', async ({ page }) => {
  const html = page.locator('html')
  const list = page.locator('.share-list')
  const loading = page.locator('.distribution .panel-empty')
  const release = () => page.evaluate(() => window.dispatchEvent(new Event('release-breakdown')))
  await expect(list).toContainText('fixture')
  await page.evaluate(() => {
    document.documentElement.dataset.holdBreakdown = 'true'
    const start = new Date('2026-12-26T00:00:00').getTime()
    window.dispatchEvent(new CustomEvent('usage-updated', {detail:{
      source:'fixture', range_start:start, range_end:start + 1, records_changed:true, quota_changed:false,
    }}))
  })
  await expect(html).toHaveAttribute('data-breakdown-pending','true')
  await expect(list).toContainText('fixture')
  await expect(loading).toHaveCount(0)
  await list.evaluate(node => node.setAttribute('data-test-preserved','true'))
  await page.evaluate(() => { document.documentElement.dataset.breakdownBucket = 'updated-model' })
  await release()
  await expect(list).toContainText('updated-model')
  await expect(list).toHaveAttribute('data-test-preserved','true')

  await page.locator('.timeline [data-bucket="2026-12-24"]').click()
  await expect(loading).toBeVisible()
  await expect(list).toHaveCount(0)
  await release()
  await expect(list).toBeVisible()

  await page.locator('.distribution .segmented button').last().click()
  await expect(loading).toBeVisible()
  await expect(list).toHaveCount(0)
  await release()
  await expect(list).toBeVisible()

  await page.evaluate(() => { delete document.documentElement.dataset.holdBreakdown })
  await page.getByRole('button',{name:'Previous seven days'}).click()
  await expect(list).toBeVisible()
  await page.evaluate(() => {
    document.documentElement.dataset.holdBreakdown = 'true'
    window.dispatchEvent(new Event('usage-updated'))
  })
  await expect(html).toHaveAttribute('data-breakdown-pending','true')
  await expect(list).toBeVisible()
  await expect(loading).toHaveCount(0)
  await page.evaluate(() => { delete document.documentElement.dataset.holdBreakdown })
  await release()
  await expect(list).toBeVisible()
})

test('appearance controls live in Settings and preserve Overview layout', async ({ page }) => {
  const overview = page.getByRole('link', {name:'Overview',exact:true})
  const settings = page.getByRole('link', {name:'Settings',exact:true})
  const glass = page.getByRole('switch',{name:'Liquid Glass'})
  const refresh = page.getByRole('button',{name:'Refresh',exact:true})
  const geometry = () => page.locator('.overview-header .refresh, .totals, .timeline, .share-list').evaluateAll(nodes =>
    nodes.map(el => [el.getBoundingClientRect().x, el.getBoundingClientRect().y, el.clientWidth, el.clientHeight]))
  await expect(glass).toHaveCount(0)
  await expect(page.getByRole('combobox',{name:'Theme'})).toHaveCount(0)
  await expect(page.getByRole('radiogroup',{name:'Theme'})).toHaveCount(0)
  await expect(page.locator('.share-list')).toBeVisible()
  const plain = await geometry()
  await expect(refresh).toHaveCSS('box-shadow','none')
  await settings.click()
  await glass.press('Space')
  await expect(glass).toBeFocused()
  await expect(glass).toHaveAttribute('aria-checked','true')
  await overview.click()
  await expect(page.locator('.share-list')).toBeVisible()
  await expect(refresh).toHaveCSS('box-shadow',/inset/)
  await expect(refresh).toHaveCSS('background-image',/gradient/)
  expect(await geometry()).toEqual(plain)
  await settings.click()
  await page.getByRole('radio',{name:'Dark',exact:true}).click()
  await page.reload()
  await expect(glass).toHaveAttribute('aria-checked','true')
  await expect(page.locator('html')).toHaveAttribute('data-theme','dark')
  await overview.click()
  await page.emulateMedia({forcedColors:'active'})
  await expect(refresh).toHaveCSS('box-shadow','none')
  await expect(refresh).toHaveCSS('background-image','none')
  await page.emulateMedia({forcedColors:'none'})
  await settings.click()
  await glass.click()
  await overview.click()
  await expect(refresh).toHaveCSS('box-shadow','none')
})

test('search and collection popovers keep their shadows with either material', async ({ page }) => {
  for (const glass of [false, true]) {
    if (glass) {
      await page.getByRole('link', {name:'Settings',exact:true}).click()
      await page.getByRole('switch', {name:'Liquid Glass'}).click()
      await page.getByRole('link', {name:'Overview',exact:true}).click()
    }
    await page.keyboard.press('Control+k')
    const search = page.getByRole('dialog')
    await expect(search).toHaveCSS('box-shadow', /0px 20px 56px/)
    await page.keyboard.press('Escape')
    await expect(search).toBeHidden()
    await page.locator('.activity-toggle').press('Enter')
    const details = page.locator('#collection-details')
    await expect(details).toBeVisible()
    await expect(details).toHaveCSS('box-shadow', /0px 8px 24px/)
    await page.keyboard.press('Escape')
  }
})

test('daily line stops at unknown and absent data, plots actual zero, and keeps selection when switching charts', async ({ page }) => {
  const chart = page.locator('.timeline')
  await expect(chart.locator('.point-marker')).toHaveCount(5)
  await expect(chart.locator('[data-bucket="2026-12-20"] .zero')).toHaveText('0')
  await expect(chart.locator('[data-bucket="2026-12-22"] .zero')).toHaveText('—')
  await expect(chart.locator('[data-bucket="2026-12-25"] .absent')).toHaveCount(1)
  const curve = chart.locator('.curve path[fill="none"]')
  const spans = await curve.evaluate(path => path.getAttribute('d')!.match(/M[0-9.]+/g))
  expect(spans).toEqual(['M0.5','M3.5'])
  await chart.locator('[aria-pressed=true]').press('ArrowLeft')
  await expect(page.locator('.day-sessions')).toHaveCount(0)
  await page.getByRole('button',{name:'Bar chart'}).click()
  await expect(chart.locator('.column')).toHaveCount(4)
  await expect(curve).toHaveCount(0)
  await page.getByRole('button',{name:'Line chart'}).click()
  await expect(chart.locator('[aria-pressed=true]')).toHaveAttribute('data-bucket','2026-12-25')
  await expect(page.locator('.hero-link')).toContainText('1,000')
})

test('expired quota stays labelled and its proportions require expanding the snapshot', async ({ page }) => {
  const rows = page.locator('.quota-row')
  await expect(rows.first().locator('.window.high')).toContainText('93%')
  const expired = rows.last()
  await expect(expired.locator('.quota-state')).toHaveText('Expired')
  await expect(expired.locator('.meter')).toBeHidden()
  await expired.locator('summary').press('Enter')
  await expect(expired.locator('.meter')).toBeVisible()
  await expect(expired.locator('.window')).toContainText('56%')
  await expired.locator('summary').press('Enter')
  await expect(expired.locator('.meter')).toBeHidden()
})

test.describe('glass segment dragging', () => {
  test.beforeEach(async ({ page }) => {
    await page.evaluate(() => localStorage.setItem('ui.material', 'glass'))
    await page.reload()
    await expect(page.locator('html')).toHaveAttribute('data-material', 'glass')
  })

  test('uses only the moving lens while holding and dragging the selected chart mode', async ({ page }, testInfo) => {
    const track = page.locator('.trend .segmented:not(.pair)')
    const selected = track.locator('button').first()
    const target = track.locator('button').nth(2)
    await expect(selected).toHaveAttribute('aria-pressed', 'true')
    await selected.hover()
    const destination = (await target.boundingBox())!
    await page.mouse.down()
    const stationaryShadow = await selected.evaluate(button => getComputedStyle(button).boxShadow)
    await page.mouse.move(destination.x + destination.width / 2, destination.y + destination.height / 2, { steps: 8 })
    await expect(track).toHaveAttribute('data-lens', 'dragging')
    await track.screenshot({ path: testInfo.outputPath('dragging.png') })
    await expect(track.locator('.glass-lens')).toHaveCount(1)
    await page.mouse.up()
    await expect(target).toHaveAttribute('aria-pressed', 'true')
    await expect(track.locator('.glass-lens')).toHaveCount(0)
    expect(stationaryShadow).toBe('none')
  })

  test('removes the previous lens when a second press interrupts its settling animation', async ({ page }, testInfo) => {
    const track = page.locator('.trend .segmented:not(.pair)')
    const lensCount = await track.evaluate(element => {
      const [first, , third] = element.querySelectorAll('button')
      function dispatch(button: HTMLButtonElement, type: string) {
        const { x, y, width, height } = button.getBoundingClientRect()
        button.dispatchEvent(new PointerEvent(type, {
          bubbles: true, pointerId: 1, clientX: x + width / 2, clientY: y + height / 2,
        }))
      }
      dispatch(first, 'pointerdown')
      dispatch(first, 'pointerup')
      dispatch(third, 'pointerdown')
      return element.querySelectorAll('.glass-lens').length
    })
    await track.screenshot({ path: testInfo.outputPath('second-press.png') })
    expect(lensCount).toBe(1)
  })

  test('clears the moving lens on pointercancel so the next click works cleanly', async ({ page }) => {
    const track = page.locator('.trend .segmented:not(.pair)')
    const selected = track.locator('button').first()
    const target = track.locator('button').nth(2)
    await expect(selected).toHaveAttribute('aria-pressed', 'true')
    const from = (await selected.boundingBox())!
    const to = (await target.boundingBox())!
    const during = await track.evaluate((el, [startX, startY, endX, endY]) => {
      const origin = document.elementFromPoint(startX, startY) as HTMLElement
      origin.dispatchEvent(new PointerEvent('pointerdown', {
        bubbles: true, button: 0, pointerId: 7, clientX: startX, clientY: startY,
      }))
      document.dispatchEvent(new PointerEvent('pointermove', {
        bubbles: true, pointerId: 7, clientX: endX, clientY: endY,
      }))
      const snapshot = {
        lensCount: el.querySelectorAll('.glass-lens').length,
        state: el.getAttribute('data-lens'),
      }
      document.dispatchEvent(new PointerEvent('pointercancel', {
        bubbles: true, pointerId: 7, clientX: endX, clientY: endY,
      }))
      return snapshot
    }, [from.x + from.width / 2, from.y + from.height / 2, to.x + to.width / 2, to.y + to.height / 2])
    expect(during).toEqual({ lensCount: 1, state: 'dragging' })
    await expect(track.locator('.glass-lens')).toHaveCount(0)
    await expect(track).not.toHaveAttribute('data-lens', /.+/)
    await expect(selected).toHaveAttribute('aria-pressed', 'true')
    await target.click()
    await expect(target).toHaveAttribute('aria-pressed', 'true')
  })

  test('clears the moving lens on lostpointercapture and window blur', async ({ page }) => {
    const track = page.locator('.trend .segmented:not(.pair)')
    const selected = track.locator('button').first()
    const target = track.locator('button').nth(2)
    await expect(selected).toHaveAttribute('aria-pressed', 'true')
    const from = (await selected.boundingBox())!
    const to = (await target.boundingBox())!
    for (const interruption of ['lostpointercapture', 'blur'] as const) {
      const during = await track.evaluate((el, [startX, startY, endX, endY, kind]) => {
        const origin = document.elementFromPoint(startX, startY) as HTMLElement
        origin.dispatchEvent(new PointerEvent('pointerdown', {
          bubbles: true, button: 0, pointerId: 9, clientX: startX, clientY: startY,
        }))
        document.dispatchEvent(new PointerEvent('pointermove', {
          bubbles: true, pointerId: 9, clientX: endX, clientY: endY,
        }))
        const snapshot = {
          lensCount: el.querySelectorAll('.glass-lens').length,
          state: el.getAttribute('data-lens'),
        }
        if (kind === 'lostpointercapture') {
          el.dispatchEvent(new PointerEvent('lostpointercapture', {
            bubbles: true, pointerId: 9, clientX: endX, clientY: endY,
          }))
        } else {
          window.dispatchEvent(new Event('blur'))
        }
        return snapshot
      }, [from.x + from.width / 2, from.y + from.height / 2, to.x + to.width / 2, to.y + to.height / 2, interruption] as const)
      expect(during, interruption).toEqual({ lensCount: 1, state: 'dragging' })
      await expect(track.locator('.glass-lens'), interruption).toHaveCount(0)
      await expect(track, interruption).not.toHaveAttribute('data-lens', /.+/)
    }
    await target.click()
    await expect(target).toHaveAttribute('aria-pressed', 'true')
  })
})

test.describe('overview quota display preferences', () => {
  test('hides unknown rows in Auto mode, pins and reorders in Custom mode, persists across reload, and keeps empty entry accessible', async ({ page }, testInfo) => {
    await page.addInitScript(() => {
      const agents = [
        { id: 'codex:D:/sample/.codex', client: 'Codex', name: 'Codex', root: 'D:/sample/.codex', discovery: 'Manual', capabilities: [] },
        { id: 'claude-code:D:/sample/.claude', client: 'ClaudeCode', name: 'Claude Code', root: 'D:/sample/.claude', discovery: 'Manual', capabilities: [] },
        { id: 'deepseek-harness:D:/sample/.dsh', client: 'DeepSeekHarness', name: 'DeepSeek Harness', root: 'D:/sample/.dsh', discovery: 'Manual', capabilities: [] },
      ]
      const quotas = [
        {
          instance_id: 'codex:D:/sample/.codex', account_id: null, status: 'Available',
          state: { authorized: false, status: 'Available', snapshot: {
            source: 'Official', fetched_at_ms: 1798268400000, expires_at_ms: null,
            windows: [
              { period_ms: 18000000, used_ratio: 0.28, reset_at_ms: 1798286400000 },
              { period_ms: 604800000, used_ratio: 0, reset_at_ms: null },
            ],
          } },
        },
        { instance_id: 'claude-code:D:/sample/.claude', account_id: null, status: 'Unavailable', state: { authorized: false, status: 'Unavailable', snapshot: null } },
        { instance_id: 'deepseek-harness:D:/sample/.dsh', account_id: null, status: 'Unavailable', state: { authorized: false, status: 'Unavailable', snapshot: null } },
      ]
      const api = (window as unknown as { __TAURI_INTERNALS__: { invoke: (cmd: string, args: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__
      const orig = api.invoke
      api.invoke = async (command: string, args: unknown) => {
        if (command === 'list_agents') return agents
        if (command === 'get_overview_quotas') return quotas
        if (command === 'get_quota' || command === 'refresh_quota' || command === 'set_quota_authorization') {
          throw Error('Unexpected quota source call: ' + command)
        }
        if (command === 'get_overview_summary') {
          const result = await orig(command, args) as Record<string, unknown>
          return { ...result, quotas }
        }
        return orig(command, args)
      }
    })
    await page.setViewportSize({ width: 1280, height: 800 })
    await page.reload()
    await page.getByRole('link', { name: 'Overview', exact: true }).click()
    const rows = page.locator('.quota-panel .quota-row')
    await expect(rows).toHaveCount(1)
    await expect(rows.first()).toContainText('Codex')
    await expect(rows.first()).toContainText('28%')
    await expect(rows.first()).toContainText('0%')
    await expect(page.locator('.quota-panel')).not.toContainText('Claude Code')
    await expect(page.locator('.quota-panel')).not.toContainText('DeepSeek Harness')
    await page.screenshot({ path: testInfo.outputPath('overview-quota-auto.png') })

    await page.locator('.quota-panel .quota-heading a').click()
    await expect(page.locator('#quota')).toBeVisible()
    await expect(page.locator('#quota')).toContainText('Showing 1 of 3')
    await page.getByRole('button', { name: 'Custom', exact: true }).click()
    await page.getByRole('button', { name: 'Add · Codex · Account unverified' }).click()
    await page.getByRole('button', { name: 'Add · Claude Code · Account unverified' }).click()
    await page.getByRole('button', { name: 'Move up · Claude Code · Account unverified' }).click()
    await page.locator('#quota').screenshot({ path: testInfo.outputPath('settings-quota-custom.png') })

    await page.reload()
    await page.getByRole('link', { name: 'Overview', exact: true }).click()
    await expect(rows).toHaveCount(2)
    await expect(rows.nth(0)).toContainText('Claude Code')
    await expect(rows.nth(0)).toContainText('No quota snapshot is available.')
    await expect(rows.nth(1)).toContainText('Codex')

    await page.locator('.quota-panel .quota-heading a').click()
    await page.getByRole('button', { name: 'Clear list', exact: true }).click()
    await page.getByRole('link', { name: 'Overview', exact: true }).click()
    await expect(rows).toHaveCount(0)
    await expect(page.locator('.quota-panel .quota-empty')).toContainText('No subscription quota items selected.')
    await expect(page.locator('.quota-panel .quota-heading a')).toContainText('Manage quota')
    await page.screenshot({ path: testInfo.outputPath('overview-quota-empty.png') })

    await page.locator('.quota-panel .quota-heading a').click()
    await page.getByRole('button', { name: 'Use Auto', exact: true }).click()
    await page.getByRole('link', { name: 'Overview', exact: true }).click()
    await expect(rows).toHaveCount(1)
    await expect(rows.first()).toContainText('Codex')
  })
})
