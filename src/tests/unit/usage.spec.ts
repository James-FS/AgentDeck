import { afterEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { useDesktop } from '../../app/desktop'
import { createMemoryHistory, createRouter } from 'vue-router'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import Usage from '../../features/usage/Usage.vue'
import QuotaControls from '../../features/usage/QuotaControls.vue'
import { localDay, localDayKey, clientSeries } from '../../features/usage/insights'
import type { Agent, UsageGroup_Serialize, UsageQuery_Deserialize } from '../../generated/bindings'
import { chooseSelectOption } from './selectHelper'

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
  localStorage.clear()
  document.body.innerHTML = ''
})

const timestamp = Date.UTC(2026, 11, 20, 10)
const metrics: UsageGroup_Serialize = {
  bucket: '2026-12-20', models: ['fixture-model'], instance_id: 'fixture-agent', account_id: null, project_id: null,
  start_ms: timestamp, end_ms: timestamp + 1000, requests: 2, input_uncached: null, output_total: 17,
  cache_read: 0, cache_write: null, reasoning: 6, measured_tps: 10, estimated_tps: null, unavailable: 1,
  avg_ttft_ms: 100, avg_request_ms: null, measured_samples: 1, estimated_samples: 0,
  turn_samples: 0, turn_ttft_samples: 0, avg_turn_ttft_ms: null, avg_turn_ms: null, turn_tps: null,
  ttft_samples: 1, duration_samples: 0, cache_samples: 0, cache_input: null, cache_hits: null, complete_tokens: 0,
}
const agents: Agent[] = [{ id: 'fixture-agent', name: 'Fixture agent', client: 'Codex', root: '/fixture', discovery: 'Manual', capabilities: [] }]
const projects = [{ id: 'project:one', name: 'Fixture project', root: '/fixture/project', proof: 'Registered' }]

async function open(page: 'analytics' | 'sessions', desktop = true, hash = '', fresh=false) {
  vi.stubGlobal('isTauri', desktop)
  localStorage.setItem('ui.language', 'en')
  // Existing trend-specific scenarios represent a saved choice. New-client tests
  // pass fresh=true and exercise the actual first-visit default.
  if(page==='analytics'&&!fresh&&!localStorage.getItem('usage.analytics.dimension'))localStorage.setItem('usage.analytics.dimension','Trend')
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { name: 'analytics', path: '/analytics', component: Usage },
      { name: 'sessions', path: '/sessions', component: Usage },
      { name: 'settings', path: '/settings', component: { template: '<section id="background" /><section id="quota" />' } },
    ],
  })
  await router.push({ name: page, hash })
  const pinia = createPinia()
  const view = mount(Usage, { props: { page }, global: { plugins: [pinia, router] } })
  await flushPromises()
  const buttons = (label: string) => view.findAll('button').filter(button => button.text() === label)
  const click = async (label: string, index = 0) => {
    await buttons(label)[index].trigger('click')
    await flushPromises()
  }
  return { view, buttons, click, router, store:useDesktop(pinia) }
}

async function openQuota() {
  vi.stubGlobal('isTauri', true)
  localStorage.setItem('ui.language', 'en')
  const view = mount(QuotaControls, {
    props: { agents },
    global: { plugins: [createPinia()] },
  })
  await flushPromises()
  const buttons = (label: string) => view.findAll('button').filter(button => button.text() === label)
  const click = async (label: string, index = 0) => {
    await buttons(label)[index].trigger('click')
    await flushPromises()
  }
  return { view, buttons, click }
}

it('offers collection settings for an empty index and resets an empty filtered range', async () => {
  mockIPC(command => {
    if (['list_agents', 'list_projects', 'get_usage_summary'].includes(command)) return []
    throw Error(command)
  })
  const { view, click } = await open('analytics')
  expect(view.get('.empty-state a').attributes('href')).toBe('/settings#background')
  await click('Today')
  expect(view.get<HTMLInputElement>('input[type=datetime-local]').element.value).not.toBe('')
  await click('Clear filters and show all time')
  expect(view.get<HTMLInputElement>('input[type=datetime-local]').element.value).toBe('')
  expect(view.get('.empty-state a').attributes('href')).toBe('/settings#background')
  view.unmount()
})

it('shows desktop guidance without querying IPC in the browser', async () => {
  const calls = vi.fn()
  mockIPC(calls)
  const { view } = await open('analytics', false)
  expect(view.text()).toContain('Open the desktop app')
  expect(calls).not.toHaveBeenCalled()
  view.unmount()
})

it('switches scenes, filters using the registered root, preserves unavailable metrics, and keeps range KPIs intact on heatmap selection', async () => {
  const calls = vi.fn((command, args) => {
    if (command === 'list_agents') return agents
    if (command === 'list_projects') return projects
    if (command === 'get_usage_summary') {
      const type = args.query.dimension
      const project = args.query.project_id === 'unassigned' ? null : args.query.project_id
      if (type === 'Heatmap') {
        return [
          { ...metrics, bucket: '0-10', requests: 2, output_total: 17, project_id: project },
          { ...metrics, bucket: '1-14', requests: 3, output_total: 33, project_id: project },
        ]
      }
      return [{ ...metrics, bucket: ({ Trend: '2026-12-20', Model: 'fixture-model', Agent: 'fixture-agent',
        Project: project } as Record<string, string | null>)[type], project_id: project }]
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, router } = await open('analytics')
  for (const [metric, text] of [['input_uncached', 'Unavailable'], ['cache_read', '0'],
    ['cache_write', 'Unavailable'], ['output_total', '17'], ['reasoning', '6'], ['measured_tps', '10'],
    ['estimated_tps', 'Unavailable'], ['avg_ttft_ms', '100'], ['avg_request_ms', 'Unavailable']]) {
    expect(view.get('[data-metric="' + metric + '"]').text()).toBe(text)
  }
  expect(view.text()).toContain('Reasoning is included in total output.')
  expect(view.get('.calendar-toggle').attributes('aria-expanded')).toBe('false')
  await click('Activity calendar')
  expect(view.get('.calendar-toggle').attributes('aria-expanded')).toBe('true')
  expect(view.findAll('.days > span, .days > a')).toHaveLength(91)
  expect(view.findAll('.days a')).toHaveLength(1)
  expect(view.get('.days a').attributes('href')).toContain('2026-12-20')
  await click('Model')
  expect(view.get('tbody th').text()).toBe('fixture-model')
  await router.replace({name:'analytics',query:{dimension:'Agent'}})
  await flushPromises()
  expect(view.get('tbody th').text()).toBe('Fixture agent')
  await click('Project')
  await click('More filters')
  await chooseSelectOption(view, 'Project', 'Fixture project')
  await chooseSelectOption(view, 'Agent', 'Antigravity')
  expect(calls).toHaveBeenCalledWith('get_usage_summary', { query: expect.objectContaining({
    project_id: '/fixture/project', instance_id: 'antigravity', dimension: 'Project',
  }) })
  for (const [label, id] of [['Antigravity CLI','antigravity:cli'], ['Antigravity Desktop','antigravity:desktop'], ['ZCode','zcode'],
    ['WorkBuddy','workbuddy'], ['WorkBuddy · CN','workbuddy:cn'], ['WorkBuddy AI','workbuddy:ai']]) {
    await chooseSelectOption(view, 'Agent', label)
    expect(calls).toHaveBeenCalledWith('get_usage_summary', { query: expect.objectContaining({
      instance_id: id, dimension: 'Project',
    }) })
  }
  await chooseSelectOption(view, 'Agent', 'Fixture agent')
  await view.get('input[aria-label="Model"]').setValue('fixture-model')
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('get_usage_summary', { query: expect.objectContaining({
    project_id: '/fixture/project', model: 'fixture-model', instance_id: 'fixture-agent', dimension: 'Project',
  }) })
  expect(view.get('tbody th').text()).toBe('Fixture project')
  await click('Performance')
  await click('Request heatmap')
  expect(view.get('table[aria-label="Requests by weekday and hour (UTC)"]').findAll('tbody td')).toHaveLength(168)
  expect(view.find('.metric-control').exists()).toBe(false)
  expect(view.get('.total-tokens strong').text()).toBe('5')
  expect(view.get('.metrics-head').text()).toContain('Recorded slots')
  await view.get('button.heat').trigger('click')
  await flushPromises()
  expect(view.get('button.heat').attributes('aria-label')).toBe('Sun 10 · Requests · 2')
  expect(view.get('.heat-summary').text()).toContain('Sun 10:00 UTC')
  expect(view.get('.heat-summary').text()).toContain('17')
  expect(view.get('.total-tokens strong').text()).toBe('5')
  await chooseSelectOption(view, 'Project', 'Unassigned')
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('get_usage_summary', { query: expect.objectContaining({ dimension: 'Project', project_id: 'unassigned' }) })
  expect(view.get('tbody th').text()).toBe('Unassigned')
  await click('Model')
  expect(calls).toHaveBeenLastCalledWith('get_usage_summary', { query: expect.objectContaining({ dimension: 'Model', project_id: 'unassigned' }) })
  await click('Clear filters')
  expect(calls).toHaveBeenLastCalledWith('get_usage_summary', { query: expect.objectContaining({ dimension: 'Model', project_id: null, model: null, instance_id: null }) })
  expect(view.get('#usage-models option').attributes('value')).toBe('fixture-model')
  view.unmount()
})

it('does not query quota on analytics navigation and redirects legacy #quota hash to settings', async () => {
  const calls = vi.fn(command => {
    if (command === 'list_agents' || command === 'list_projects' || command === 'get_usage_summary') return []
    throw Error(command)
  })
  mockIPC(calls)
  const { view, router } = await open('analytics', true, '#quota')
  await flushPromises()
  expect(calls.mock.calls.some(([command]) => command === 'get_quota' || command === 'refresh_quota')).toBe(false)
  expect(router.currentRoute.value.name).toBe('settings')
  expect(router.currentRoute.value.hash).toBe('#quota')
  view.unmount()
})

it('requires confirmation for a rebuild and a bounded half-open clear', async () => {
  const calls = vi.fn((command) => {
    if (command === 'list_agents' || command === 'list_projects' || command === 'get_usage_summary') return []
    if (command === 'refresh_usage') return { scanned_files: 3, unreadable_sessions: 0, inserted: 2, unsupported_files: 1, skipped_lines: 5, unsafe_entries: 0, ambiguous_files: 1, quota_updates: 1 }
    if (command === 'clear_usage_range') return null
    throw Error(command)
  })
  mockIPC(calls)
  const { view, buttons, click } = await open('analytics')
  await click('Incremental refresh')
  expect(calls).toHaveBeenCalledWith('refresh_usage', { fullRescan: false })
  expect(view.get('.counters').text()).toContain('Unsupported files · 1')
  expect(view.get('.counters').text()).toContain('Files with ambiguous ownership · 1')
  expect(view.get('.counters').text()).toContain('Local quota updates · 1')
  await click('Full rebuild')
  expect(calls).not.toHaveBeenCalledWith('refresh_usage', { fullRescan: true })
  await click('Full rebuild', 1)
  expect(calls).toHaveBeenCalledWith('refresh_usage', { fullRescan: true })
  expect(buttons('Clear usage range')[0].attributes('disabled')).toBeDefined()
  await view.get('input[aria-label="From (UTC, inclusive)"]').setValue('2026-12-20T10:00')
  await view.get('input[aria-label="Until (UTC, exclusive)"]').setValue('2026-12-21T10:00')
  await click('Clear usage range')
  expect(view.text()).toContain('Old records stay excluded')
  expect(calls.mock.calls.some(([name]) => name === 'clear_usage_range')).toBe(false)
  await click('Confirm clear range')
  expect(calls).toHaveBeenCalledWith('clear_usage_range', { scope: { start_ms: timestamp, end_ms: timestamp + 86400000 } })
  expect(view.text()).toContain('The selected usage range was cleared.')
  view.unmount()
})

it('isolates ZCode provider keys, clears the form and never saves a secret in preferences', async () => {
  let approved = false
  const calls = vi.fn((command, args) => {
    if (command === 'get_quota') return {authorized:approved,snapshot:null,status:'Unavailable'}
    if (command === 'set_quota_authorization') { approved=args.authorized; return null }
    if (command === 'refresh_quota') return {authorized:true,status:'Available',snapshot:{
      source:'Official',fetched_at_ms:Date.now(),expires_at_ms:Date.now()+300000,
      windows:[{model_group:'Tokens',used_ratio:.25,period_ms:18000000,reset_at_ms:null}],
    }}
    throw Error(command)
  })
  mockIPC(calls)
  const {view,click,buttons}=await openQuota()
  await chooseSelectOption(view,'Quota instance','ZCode · BigModel')
  expect(view.text()).toContain('open.bigmodel.cn')
  expect(buttons('Save key and authorize')[0].attributes('disabled')).toBeDefined()
  await view.get('input[type=password]').setValue('PRIVATE_SENTINEL')
  await chooseSelectOption(view,'Quota instance','ZCode · Z.ai')
  expect(view.text()).toContain('api.z.ai')
  expect(view.get<HTMLInputElement>('input[type=password]').element.value).toBe('')
  await view.get('input[type=password]').setValue('SYNTHETIC_KEY')
  await click('Save key and authorize')
  expect(calls).toHaveBeenCalledWith('set_quota_authorization',{instanceId:'zcode:zai',authorized:true,apiKey:'SYNTHETIC_KEY'})
  expect(view.find('input[type=password]').exists()).toBe(false)
  expect(calls.mock.calls.some(([cmd])=>cmd==='refresh_quota')).toBe(false)
  await click('Refresh official quota')
  expect(view.text()).toContain('Remaining 75%')
  expect(view.text()).not.toContain('CLI account')
  await click('Revoke and remove key')
  expect(calls).toHaveBeenCalledWith('set_quota_authorization',{instanceId:'zcode:zai',authorized:false,apiKey:null})
  expect(view.get<HTMLInputElement>('input[type=password]').element.value).toBe('')
  expect(JSON.stringify(localStorage)).not.toMatch(/PRIVATE_SENTINEL|SYNTHETIC_KEY/)
  view.unmount()
})

it('keeps Antigravity independent of resource clients and refreshes only with permission', async () => {
  let approved = false
  let refreshes = 0
  const snapshot = { source:'Official', fetched_at_ms:timestamp, expires_at_ms:timestamp+60000,
    windows:[{ model_group:'Gemini Models', used_ratio:.25, period_ms:18000000, reset_at_ms:null }] }
  const calls = vi.fn((command, args) => {
    expect(args.instanceId).toBe('antigravity')
    if (command === 'get_quota') return { authorized:approved, snapshot, status:'Expired' }
    if (command === 'set_quota_authorization') { approved = args.authorized; return null }
    if (command === 'refresh_quota') {
      refreshes++
      return Promise.reject('ProviderUnavailable')
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openQuota()
  await chooseSelectOption(view, 'Quota instance', 'Antigravity')
  await flushPromises()
  expect(buttons('Refresh official quota')[0].attributes('disabled')).toBeDefined()
  expect(view.text()).toContain('agy usage --json')
  await click('Allow official quota requests')
  expect(refreshes).toBe(0)
  await click('Refresh official quota')
  expect(refreshes).toBe(1)
  expect(view.get('[role="alert"]').text()).toContain('Antigravity quota unavailable')
  expect(view.text()).toContain('Remaining 75%')
  expect(view.text()).toContain('Expired')
  view.unmount()
  const reopened = await openQuota()
  expect(refreshes).toBe(2)
  await reopened.click('Revoke access')
  expect(approved).toBe(false)
  reopened.view.unmount()
  const revoked = await openQuota()
  expect(refreshes).toBe(2)
  revoked.view.unmount()
})

it('requires quota authorization and keeps the pre-existing snapshot when refresh fails', async () => {
  let approved = false
  const snapshot = { source: 'Official', windows: [{ used_ratio: 0.25, reset_at_ms: null, period_ms: 60000 }],
    fetched_at_ms: timestamp, expires_at_ms: null }
  const calls = vi.fn((command, args) => {
    if (command === 'get_quota') return { authorized: approved, snapshot, status: 'Available' }
    if (command === 'set_quota_authorization') { approved = args.authorized; return null }
    if (command === 'refresh_quota') return Promise.reject(approved ? 'ProviderUnavailable' : 'AuthorizationRequired')
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openQuota()
  await chooseSelectOption(view, 'Quota instance', 'Fixture agent')
  await flushPromises()
  await click('Refresh official quota')
  expect(view.get('[role="alert"]').text()).toContain('Authorization is required')
  await click('Allow official quota requests')
  expect(buttons('Allow official quota requests')[0].attributes('aria-pressed')).toBe('true')
  expect(calls).toHaveBeenCalledWith('set_quota_authorization', { instanceId: 'fixture-agent', authorized: true, apiKey: null })
  await click('Refresh official quota')
  expect(view.get('[role="alert"]').text()).toContain('provider is unavailable')
  expect(view.get('[aria-label="Subscription quota"]').text()).toContain('2026-12-20T10:00:00.000Z')
  expect(view.get('[aria-label="Subscription quota"]').text()).toContain('25%')
  view.unmount()
})

it('pages sessions and ignores an out-of-order detail response', async () => {
  const id = (name: string) => JSON.stringify(['source', name])
  const first = Array.from({ length: 50 }, (_, index) => ({ ...metrics, bucket: id('session-' + index) }))
  const second = { ...metrics, bucket: id('latest-detail'), account_id: 'account', project_id: '/fixture/project' }
  let resolveOld!: (value: UsageGroup_Serialize) => void
  const calls = vi.fn((command, args) => {
    if (command === 'list_agents') return agents
    if (command === 'list_projects') return projects
    if (command === 'list_sessions') return args.offset === 50 ? [second] : first
    if (command === 'get_session') return args.sessionId === second.bucket ? second : new Promise(resolve => { resolveOld = resolve })
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await open('sessions')
  await view.get('.session-list button[title="session-0"]').trigger('click')
  await flushPromises()
  await click('Next')
  expect(calls).toHaveBeenLastCalledWith('list_sessions', { query: expect.objectContaining({ dimension: 'Session' }), offset: 50 })
  await view.get('.session-list button[title="latest-detail"]').trigger('click')
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('get_session', { sessionId: second.bucket })
  resolveOld(first[0])
  await flushPromises()
  expect(view.get('.session-total strong').text()).toBe('17')
  expect(view.findAll('.segments i')).toHaveLength(4)
  expect(view.get('.legend').text()).toContain('Uncached input')
  expect(view.get('section[aria-label="Session details"]').text()).toContain('Fixture project')
  expect(view.get('section[aria-label="Session details"]').text()).toContain('latest-detail')
  expect(view.get('section[aria-label="Session details"]').text()).not.toContain('session-0')
  await click('Previous')
  expect(calls).toHaveBeenLastCalledWith('list_sessions', { query: expect.any(Object), offset: 0 })
  view.unmount()
})

it('uses local natural day presets matching Overview and drills into the selected UTC bucket', async () => {
  const calls = vi.fn((command, _args) => {
    if (command === 'list_agents' || command === 'list_projects') return []
    if (command === 'get_usage_summary') return [metrics, { ...metrics, bucket: '2026-12-21' }]
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await open('analytics')
  await click('Last 7 days')
  const now = new Date()
  const todayKey = localDayKey(now)
  const startKey = localDayKey(new Date(now.getFullYear(), now.getMonth(), now.getDate() - 6))
  const { query } = calls.mock.lastCall![1] as { query: { start_ms: number; end_ms: number } }
  expect(query.start_ms).toBe(localDay(startKey).start_ms)
  expect(query.end_ms).toBe(localDay(todayKey).end_ms)
  await click('All time')
  await click('Performance')
  expect(view.get('table.metrics').classes()).toContain('performance')
  await click('Tokens')
  expect(view.get('table.metrics').classes()).not.toContain('performance')
  expect(view.get('.total-tokens strong').text()).toBe('34')
  expect(view.findAll('.timeline .maximum')).toHaveLength(2)
  expect(view.findAll('.peak-value')).toHaveLength(1)
  expect(view.get('.chart-point').attributes('aria-label')).toBe(view.get('.chart-readout').text())
  expect(view.find('.timeline a').exists()).toBe(false)
  expect(view.get('tr[aria-current] th').text()).toBe('2026-12-21')
  const reads = calls.mock.calls.length
  await view.get('[data-bucket="2026-12-20"]').trigger('click')
  expect(view.get('tr[aria-current] th').text()).toBe('2026-12-20')
  expect(view.get('.chart-point').attributes('aria-pressed')).toBe('true')
  expect(view.get('.period-sessions').attributes('href')).toContain('2026-12-20')
  expect(view.get('.period-sessions').attributes('href')).toContain('2026-12-21')
  expect(view.get('.total-tokens strong').text()).toBe('34')
  expect(calls).toHaveBeenCalledTimes(reads)
  view.unmount()
})

it('labels an expired local quota without requiring authorization or inventing an account', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_quota') return {
      authorized: false, status: 'Expired', snapshot: {
        source: 'Local', fetched_at_ms: timestamp, expires_at_ms: timestamp + 60_000,
        windows: [{ used_ratio: 0.5, reset_at_ms: timestamp + 60_000, period_ms: 18_000_000 }],
      },
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view } = await openQuota()
  await chooseSelectOption(view, 'Quota instance', 'Fixture agent')
  await flushPromises()
  const quota = view.get('[aria-label="Subscription quota"]').text()
  expect(quota).toContain('Expired')
  expect(quota).toContain('The account is unverified')
  expect(quota).toContain('50%')
  expect(view.get('.quota-meta').text()).toContain('2026-12-20T10:01:00.000Z')
  expect(calls.mock.calls.some(([command]) => command === 'refresh_quota')).toBe(false)
  view.unmount()
})

it('refreshes an authorized expired Codex window once when viewing the saved selection', async () => {
  localStorage.setItem('usage.analytics.quotaAgent', 'fixture-agent')
  const calls = vi.fn(command => {
    if (command === 'get_quota' || command === 'refresh_quota') return {
      authorized: true, status: command === 'get_quota' ? 'Expired' : 'Available',
      snapshot: { source: 'Official', fetched_at_ms: timestamp, expires_at_ms: timestamp + 60000,
        windows: [{ used_ratio: command === 'get_quota' ? 0.2 : 0.4, reset_at_ms: timestamp + 60000, period_ms: 18000000 }] },
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view } = await openQuota()
  expect(calls.mock.calls.filter(([key]) => key === 'refresh_quota')).toHaveLength(1)
  expect(view.get('[aria-label="Subscription quota"]').text()).toContain('40%')
  view.unmount()
})

it('merges ranking and table into one sortable comparison table with progressive row expansion and group trend action', async () => {
  const rows = [
    { ...metrics, bucket: 'a', input_uncached: 200, cache_read: 800, output_total: 100,
      cache_samples: 1, cache_input: 1000, cache_hits: 800, measured_tps: 30 },
    { ...metrics, bucket: 'b', input_uncached: 100, cache_read: 200, cache_write: 200, output_total: 50,
      cache_samples: 1, cache_input: 500, cache_hits: 200, measured_tps: 80 },
    { ...metrics, bucket: null, output_total: 550, measured_samples: 0, measured_tps: null },
  ]
  localStorage.setItem('usage.analytics.dimension', 'Model')
  mockIPC((command, args) => {
    if (command === 'list_agents' || command === 'list_projects') return []
    if (command === 'get_usage_summary') {
      const dim = (args as { query: { dimension: string } }).query.dimension
      return dim === 'Trend' ? [metrics] : rows
    }
    throw Error(command)
  })
  const { view, click } = await open('analytics')
  // No duplicate ranking panel
  expect(view.find('.ranking').exists()).toBe(false)
  expect(view.get('.total-tokens strong').text()).toBe('2,200')
  // Cache hit rate moved out of tokens KPI header
  expect(view.get('.metrics-head').text()).not.toContain('66.7%')
  // Default sorted by total tokens DESC (b and Unknown tie at 550, preserving stable order)
  expect(view.findAll('tbody tr.summary-row th').map(th => th.text())).toEqual(['a', 'b', 'Unknown model'])
  const unknownLink = view.findAll('tbody tr.summary-row a').find(a => a.attributes('href')?.includes('unknown=1'))!
  expect(unknownLink.attributes('href')).toContain('unknown=1')
  // Expand row to see slim token breakdown, exact copy and group trend action (no duplicate request count or session link)
  await view.find('tbody tr.summary-row').trigger('click')
  await flushPromises()
  expect(view.get('.detail-row').text()).toContain('Uncached input')
  expect(view.get('.detail-row').text()).toContain('800')
  expect(view.get('.detail-row .copy-btn').text()).toContain('Copy exact')
  // Switch to Cache: KPI moves to cache hit rate, table sorts by hitRate DESC with null last
  await click('Cache')
  expect(view.get('.metrics-head').text()).toContain('66.7%')
  expect(view.get('.metrics-head').text()).toContain('1,000')
  expect(view.get('.metrics-head').text()).toContain('1,500')
  expect(view.findAll('tbody tr.summary-row th').map(th => th.text())).toEqual(['a', 'b', 'Unknown model'])
  expect(view.get('.detail-row').text()).toContain('Cache read of total')
  expect(view.get('.detail-row').text()).toContain('72.7%')
  // Switch to Performance: sorted by measured_tps DESC with null last
  await click('Performance')
  expect(view.findAll('tbody tr.summary-row th').map(th => th.text())).toEqual(['b', 'a', 'Unknown model'])
  await view.get('th.perf button').trigger('click')
  expect(view.findAll('tbody tr.summary-row th').map(th => th.text())).toEqual(['a', 'b', 'Unknown model'])
  // Trigger group trend action from expanded row
  await view.get('.trend-btn').trigger('click')
  await flushPromises()
  expect(view.get('.applied-filter').text()).toContain('Model · a')
  view.unmount()
})

it('preserves unknown-model and weekday hour restrictions and lets the user clear both', async () => {
  const calls = vi.fn((command, _args) => {
    if (command === 'list_agents' || command === 'list_projects' || command === 'list_sessions') return []
    throw Error(command)
  })
  mockIPC(calls)
  const { view, router } = await open('sessions')
  await router.push({ name: 'sessions', query: { unknown: '1', model: '', slot: '2-08', sort: 'tokens' } })
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('list_sessions', { query: expect.objectContaining({
    model: '', weekday_hour: '2-08', order_by_tokens: true,
  }), offset: 0 })
  await view.get('[aria-label="Clear weekday and hour filter"]').trigger('click')
  await view.get('[aria-label="Clear unknown model filter"]').trigger('click')
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('list_sessions', { query: expect.objectContaining({
    model: null, weekday_hour: null,
  }), offset: 0 })
  view.unmount()
})

it('requires a confirmed path for local Kimi usage and reports incomplete sessions', async () => {
  const calls = vi.fn((command, _args) => {
    if (command === 'list_agents' || command === 'list_projects' || command === 'get_usage_summary') return []
    if (command === 'import_local_usage') return { scanned_files: 1, unreadable_sessions: 1, inserted: 2, unsupported_files: 0, skipped_lines: 0, unsafe_entries: 0, ambiguous_files: 0, quota_updates: 0 }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await open('analytics')
  await click('Import local usage')
  await view.get('.usage-import input').setValue('/fixture/kimi')
  await click('Cancel')
  expect(calls.mock.calls.map(([command]) => command)).not.toContain('import_local_usage')
  await click('Import local usage')
  expect(view.get('.usage-import button[type=submit]').attributes('disabled')).toBeDefined()
  await view.get('.usage-import input').setValue('/fixture/kimi')
  await view.get('.usage-import').trigger('submit')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('import_local_usage', { source: 'KimiCode', root: '/fixture/kimi' })
  expect(view.get('.counters .issue').text()).toContain('Unreadable or incomplete sessions · 1')
  expect(JSON.stringify(localStorage)).not.toContain('/fixture/kimi')
  view.unmount()
})

it('keeps missing days distinct from real zero days and drills into bounded hours', async () => {
  const calls = vi.fn((command, args) => {
    if (command === 'list_agents' || command === 'list_projects') return []
    if (command === 'get_usage_summary') return args.query.dimension === 'Hour'
      ? [{ ...metrics, bucket: '2026-12-20T10' }]
      : [{ ...metrics, output_total: 0 }, { ...metrics, bucket: '2026-12-22' }]
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await open('analytics')
  expect(view.findAll('.timeline .absent')).toHaveLength(1)
  expect(view.get('.timeline .zero').text()).toBe('0')
  await view.get('[data-bucket="2026-12-21"]').trigger('click')
  expect(view.get('.period-summary').text()).toContain('No records for this interval')
  expect(view.find('.period-sessions').exists()).toBe(false)
  await view.get('[data-bucket="2026-12-20"]').trigger('click')
  expect(view.get('.period-summary').text()).toContain('0 Token')
  expect(view.get('.period-sessions').attributes('href')).toContain('2026-12-20')
  await click('Breakdown')
  expect(view.findAll('.timeline .column i')).toHaveLength(4)
  await click('More filters')
  await view.get('[aria-label="From (UTC, inclusive)"]').setValue('2026-12-20T10:10')
  await view.get('[aria-label="Until (UTC, exclusive)"]').setValue('2026-12-20T10:40')
  await flushPromises()
  await click('Hourly')
  expect(view.get('.period-sessions').text()).toContain('View hour')
  const href = decodeURIComponent(view.get<HTMLAnchorElement>('.period-sessions').element.href)
  expect(href).toContain('2026-12-20T10:10')
  expect(href).toContain('2026-12-20T10:40')
  view.unmount()
})

it('clips monthly session ranges and keeps explicit filters when removing one criterion', async () => {
  const calls = vi.fn((command, args) => {
    if (command === 'list_agents') return agents
    if (command === 'list_projects') return projects
    if (command === 'get_usage_summary') return args.query.dimension === 'Month'
      ? [{ ...metrics, bucket: '2026-12' }, { ...metrics, bucket: '2027-01' }] : [metrics]
    throw Error(command)
  })
  mockIPC(calls)
  const { view, router, click } = await open('analytics')
  const start = '2026-12-20T10:10:00.125', end = '2027-01-09T14:23:12.345'
  await router.replace({ name: 'analytics', query: { start, end, project: '/fixture/project', agent: 'fixture-agent', model: '', unknown: '1' } })
  await flushPromises()
  await click('Monthly')
  expect(view.get('.filter-toggle').attributes('aria-expanded')).toBe('false')
  expect(view.findAll('.applied-filter').map(button => button.text())).toEqual([
    'Agent · Fixture agent', 'Model · Unknown model', 'Project · Fixture project',
  ])
  const query = () => router.resolve(view.get('.period-sessions').attributes('href')!).query
  expect(view.get('.period-sessions').text()).toContain('View month')
  expect(query()).toMatchObject({ start: '2027-01-01T00:00:00.000', end, agent: 'fixture-agent', project: '/fixture/project', unknown: '1' })
  await view.get('[data-bucket="2026-12"]').trigger('click')
  expect(query()).toMatchObject({ start, end: '2027-01-01T00:00:00.000' })
  await click('Model · Unknown model')
  expect(query()).toMatchObject({ start, agent: 'fixture-agent', project: '/fixture/project', unknown: '', model: '' })
  await click('Clear filters')
  expect(query()).toMatchObject({ start, agent: '', project: '', model: '' })
  // Local display shows converted local time with milliseconds; exact UTC stays in title attribute
  expect(view.get('.date-range').text()).toContain('23:12.345')
  expect(view.get('.date-range').attributes('title')).toContain('14:23:12.345')
  view.unmount()
})

it('requests only one bounded model breakdown and discards it after the chart mode changes', async () => {
  let finish!: (rows: unknown[]) => void
  const calls = vi.fn((command, _args) => {
    if (command === 'list_agents' || command === 'list_projects') return []
    if (command === 'get_usage_summary') return [metrics]
    if (command === 'get_trend_models') return new Promise(resolve => { finish = resolve })
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await open('analytics')
  expect(calls.mock.calls.some(([command]) => command === 'get_trend_models')).toBe(false)
  await click('By model')
  expect(calls).toHaveBeenLastCalledWith('get_trend_models', { query: expect.objectContaining({
    start_ms: Date.UTC(2026, 11, 20), end_ms: Date.UTC(2026, 11, 21),
  }) })
  await click('Cache')
  finish([{ bucket: '2026-12-20', model: 'stale', tokens: 99 }])
  await flushPromises()
  expect(view.findAll('[data-series]')).toHaveLength(0)
  expect(view.get('.timeline .zero').text()).toBe('—')
  expect(calls.mock.calls.filter(([command]) => command === 'get_trend_models')).toHaveLength(1)
  view.unmount()
})

it('keeps complete turns distinct from request timing and preserves session links without request samples', async () => {
  mockIPC(command => {
    if (command === 'list_agents' || command === 'list_projects') return []
    if (command === 'get_usage_summary') return [{ ...metrics, turn_samples: 2, turn_ttft_samples: 1,
      avg_turn_ms: 12500, avg_turn_ttft_ms: 210, turn_tps: 8, measured_samples: 0, measured_tps: null, ttft_samples: 0,
      avg_ttft_ms: null, unavailable: 2 }]
    throw Error(command)
  })
  const { view, click } = await open('analytics')
  await click('Performance')
  expect(view.get('[data-metric="avg_turn_ms"]').text()).toBe('12.5')
  expect(view.get('[data-metric="avg_turn_ttft_ms"]').text()).toBe('210')
  expect(view.get('[data-metric="turn_tps"]').text()).toBe('8')
  expect(view.get('.performance-plot-select').text()).toContain('Turn throughput')
  await chooseSelectOption(view,'Performance trend metric','Output speed · Measured (tokens/s)')
  await flushPromises()
  expect(view.get('.timing-line').text()).toContain('No per-request timing')
  expect(view.get('.missing-trend').text()).toContain('No valid timing samples')
  expect(view.get('.metrics tbody a').attributes('href')).toContain('sessions')
  await click('Task turns')
  expect(view.get('.metrics').classes()).toContain('turns')
  expect(view.get('.performance-plot-select').text()).toContain('Turn throughput')
  view.unmount()
})

it('coalesces usage-only background refresh, skips disjoint ranges and keeps the current table', async () => {
  localStorage.setItem('usage.analytics.start', '2026-12-20T00:00')
  localStorage.setItem('usage.analytics.end', '2026-12-21T00:00')
  let release: ((rows:UsageGroup_Serialize[]) => void) | undefined
  let calls = 0
  mockIPC(command => {
    if (command === 'list_agents') return agents
    if (command === 'list_projects') return projects
    if (command === 'get_usage_summary') {
      calls++
      if (calls === 1) return [metrics]
      if (calls === 2) return new Promise<UsageGroup_Serialize[]>(resolve => { release = resolve })
      return [{ ...metrics, output_total: 23 }]
    }
    throw Error(command)
  })
  const { view, store } = await open('analytics')
  const event = { source:'fixture-agent', records_changed:true, quota_changed:false,
    range_start:timestamp, range_end:timestamp + 1 }
  expect(calls).toBe(1)
  store.usage++
  await flushPromises()
  expect(calls).toBe(1)
  store.usageChange = { ...event, range_start:Date.UTC(2026,11,21), range_end:Date.UTC(2026,11,22) }
  await flushPromises()
  expect(calls).toBe(1)
  store.usageChange = event
  await flushPromises()
  expect(calls).toBe(2)
  expect(view.find('[data-metric="output_total"]').text()).toBe('17')
  store.usageChange = { ...event }
  store.usageChange = { ...event }
  await flushPromises()
  expect(calls).toBe(2)
  release!([{ ...metrics, output_total:19 }])
  await flushPromises()
  expect(calls).toBe(3)
  expect(view.find('[data-metric="output_total"]').text()).toBe('23')
  view.unmount()
})


it('shows exact UTC dates and disambiguates same-name paths without changing the project filter', async () => {
  const duplicate = { ...projects[0], id:'project:two', root:'/different/project' }
  const calls = vi.fn((command, _args) => {
    if (command === 'list_agents') return agents
    if (command === 'list_projects') return [...projects,duplicate]
    if (command === 'list_sessions') return []
    throw Error(command)
  })
  mockIPC(calls)
  const { view, router, click } = await open('sessions')
  const start = '2026-12-20T00:00:00.000', end = '2026-12-21T00:00:00.000'
  await router.replace({ name:'sessions', query:{ start, end, project:projects[0].root } })
  await flushPromises()
  const options = view.get('#usage-controls [aria-label="Project"]')
  expect(options.text()).toContain('Fixture project · fixture/project')
  await chooseSelectOption(view,'Project','Fixture project · different/project')
  await flushPromises()
  await view.get('.filter-toggle').trigger('click')
  await flushPromises()
  expect(view.get('.date-range').text()).toContain('2026-12-20 00:00 → 2026-12-21 00:00 UTC')
  expect(view.get('.applied-filter').text()).toContain('different/project')
  expect(view.get('.applied-filter').attributes('title')).toBe('/different/project')
  expect(calls).toHaveBeenLastCalledWith('list_sessions', { query:expect.objectContaining({
    project_id:duplicate.root,start_ms:Date.parse(start+'Z'),end_ms:Date.parse(end+'Z'),
  }),offset:0 })
  view.unmount()
})

it('keeps performance and cache charts aligned to the selected metric without inventing timing values', async () => {
  const calls = vi.fn((command) => {
    if (command === 'list_agents' || command === 'list_projects') return []
    if (command === 'get_usage_summary') return [
      { ...metrics, cache_samples:2, cache_hits:20, cache_input:100 },
      { ...metrics,bucket:'2026-12-21',measured_samples:0,measured_tps:null,ttft_samples:0,avg_ttft_ms:null,cache_samples:0,cache_hits:null,cache_input:null },
    ]
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await open('analytics')
  await click('Performance')
  expect(view.get('.chart-heading h2').text()).toBe('Performance trend')
  expect(view.get('.performance-plot-select').text()).toContain('Measured')
  expect(view.get('[data-bucket="2026-12-20"]').attributes('aria-label')).toContain('10 tok/s')
  expect(view.get('[data-bucket="2026-12-21"] .zero').text()).toBe('—')
  expect(view.find('[data-bucket="2026-12-21"] .column').exists()).toBe(false)
  expect(view.findAll('.chart-heading .segmented button')).toHaveLength(0)
  expect(view.get('.period-sessions').attributes('href')).toContain('2026-12-21')
  expect(view.get('.period-sessions').attributes('href')).toContain('metric=performance')
  await click('Cache')
  expect(view.get('.chart-heading h2').text()).toBe('Cache hit rate trend')
  expect(view.get('[data-bucket="2026-12-20"]').attributes('aria-label')).toContain('20.0%')
  expect(view.get('.period-sessions').attributes('href')).toContain('metric=cache')
  expect(calls.mock.calls.some(([command]) => command === 'get_trend_models')).toBe(false)
  view.unmount()
})

it('keeps session scope consistent across Token, cache and performance detail and preserves the full ID', async () => {
  const bucket = JSON.stringify(['fixture-agent','019b-long-session-1234'])
  const scoped = { ...metrics, bucket, project_id:projects[0].root, output_total:17, cache_input:100, cache_hits:20, cache_samples:2 }
  const full = { ...scoped, requests:5, output_total:70, cache_input:200, cache_hits:80, cache_samples:5 }
  const calls = vi.fn((command, args) => {
    if (command === 'list_agents') return agents
    if (command === 'list_projects') return projects
    if (command === 'list_sessions') return [scoped]
    if (command === 'get_session') return full
    if (command === 'list_session_performance') return { summary:args.query === null ? full : scoped, records:[], next:null }
    if (command === 'get_recent_performance') return null
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await open('sessions')
  await view.get('.session-list button').trigger('click')
  await flushPromises()
  expect(view.get('.session-list button').text()).toBe('019b-lon…n-1234')
  expect(view.get('.session-project').text()).toContain('Fixture project')
  expect(view.get('.session-id code').text()).toBe('019b-long-session-1234')
  expect(view.find('[aria-label="Copy session ID"]').exists()).toBe(true)
  expect(view.get('.session-total strong').text()).toBe('17')
  expect(view.get('.scope-compare').text()).toContain('70')
  await click('Cache')
  expect(view.get('.session-total strong').text()).toBe('20.0%')
  expect(view.find('.composition').exists()).toBe(false)
  await click('Full session')
  expect(view.get('.session-total strong').text()).toBe('40.0%')
  await click('Performance')
  expect(calls.mock.calls).toContainEqual(['list_session_performance', { sessionId:bucket, query:null, offset:0 }])
  await click('In range')
  expect(calls.mock.calls).toContainEqual(['list_session_performance', { sessionId:bucket, query:expect.objectContaining({dimension:'Session'}), offset:0 }])
  expect(view.get('.session-total strong').text()).toBe('2')
  view.unmount()
})

it('honors same-route session deep links without selecting an unrelated row, even if requests are equal', async()=>{
  const one=JSON.stringify(['fixture-agent','session-one']),two=JSON.stringify(['fixture-agent','session-two'])
  const first={...metrics,bucket:one,project_id:projects[0].root,output_total:17}
  const second={...first,bucket:two,output_total:23}
  const full={...first,output_total:70,start_ms:timestamp-60000,end_ms:timestamp+60000}
  const missing=JSON.stringify(['fixture-agent','missing-session'])
  const calls=vi.fn((command,args)=>{
    if(command==='list_agents')return agents
    if(command==='list_projects')return projects
    if(command==='list_sessions')return [first,second]
    if(command==='get_session')return args.sessionId===one?full:args.sessionId===two?second:null
    throw Error(command)
  })
  mockIPC(calls)
  const {view,router}=await open('sessions')
  const filters={project:projects[0].root,start:'2026-12-20T00:00:00.000',end:'2026-12-21T00:00:00.000',agent:agents[0].id}
  let before=calls.mock.calls.length
  await router.replace({name:'sessions',query:{...filters,session:one}});await flushPromises()
  expect(view.get('.session-id code').text()).toBe('session-one')
  expect(view.get('.scope-compare').text()).toContain('17')
  expect(view.get('.scope-compare').text()).toContain('70')
  expect(view.get('.scope-compare').text()).toContain('2026-12-20 09:59:00')
  expect(view.get('.session-evidence').text()).toContain('/fixture/project')
  expect(calls.mock.calls.slice(before).filter(([c])=>c==='list_sessions')).toHaveLength(1)
  expect(calls.mock.calls.slice(before).filter(([c])=>c==='get_session')).toEqual([['get_session',{sessionId:one}]])
  before=calls.mock.calls.length
  await router.replace({name:'sessions',query:{...filters,session:two}});await flushPromises()
  expect(view.get('.session-id code').text()).toBe('session-two')
  expect(calls.mock.calls.slice(before).filter(([c])=>c==='get_session')).toEqual([['get_session',{sessionId:two}]])
  expect(calls.mock.calls.slice(before).filter(([c])=>c==='list_sessions')).toHaveLength(1)
  await router.replace({name:'sessions',query:{...filters,session:missing}});await flushPromises()
  expect(view.text()).toContain('This session is no longer available.')
  expect(view.find('.session-heading').exists()).toBe(false)
  expect(view.find('.session-list button[aria-pressed=true]').exists()).toBe(false)
  expect(calls).toHaveBeenLastCalledWith('get_session',{sessionId:missing})
  expect(calls.mock.calls.filter(([c])=>c==='list_sessions').at(-1)?.[1]).toEqual({query:expect.objectContaining({project_id:projects[0].root,instance_id:agents[0].id,start_ms:Date.parse(filters.start+'Z'),end_ms:Date.parse(filters.end+'Z')}),offset:0})
  view.unmount()
})

it('retains a scene switch when a filtered heatmap is empty and restores the chosen metric',async()=>{
  mockIPC((command,args)=>{
    if(command==='list_agents'||command==='list_projects')return []
    if(command==='get_usage_summary')return (args as {query:UsageQuery_Deserialize}).query.dimension==='Heatmap'?[]:[metrics]
    throw Error(command)
  })
  const {view,click}=await open('analytics')
  await click('Cache')
  await click('Request heatmap')
  expect(view.find('.heatmap').exists()).toBe(false)
  expect(view.get('.empty-state').text()).toContain('No usage in this range.')
  expect(view.find('.metric-control').exists()).toBe(false)
  await click('Trend')
  expect(view.get('.metric-control button[aria-pressed=true]').text()).toBe('Cache')
  expect(view.get('.chart-heading h2').text()).toBe('Cache hit rate trend')
  view.unmount()
})

it('fresh analytics compares recorded client families and drills to exact historical instances', async()=>{
  const codex={...metrics,bucket:'codex',output_total:100,requests:4,complete_tokens:4}
  const claude={...metrics,bucket:'claude-code',output_total:60}
  const instances=[
    {...metrics,bucket:JSON.stringify(['codex','codex:old-work']),output_total:70,requests:2,complete_tokens:2},
    {...metrics,bucket:JSON.stringify(['codex','codex:personal']),output_total:30,requests:2,complete_tokens:2},
    {...metrics,bucket:JSON.stringify(['claude-code','claude-code:team']),output_total:60},
  ]
  const calls=vi.fn((command,args)=>{
    if(command==='list_agents'||command==='list_projects')return []
    if(command==='get_client_usage_summary')return {clients:[claude,codex],instances}
    if(command==='get_usage_summary')return [metrics]
    if(command==='get_trend_clients')return [{bucket:'2026-12-20',client:'codex',tokens:100},{bucket:'2026-12-20',client:'claude-code',tokens:60}]
    throw Error(command)
  })
  mockIPC(calls)
  const {view,click}=await open('analytics',true,'',true)
  expect(view.get('.scene-switch button[aria-pressed=true]').text()).toBe('Clients')
  expect(view.get('.total-tokens strong').text()).toBe('160')
  const parent=view.get('tr[data-family=codex]')
  expect(parent.text()).toContain('62.5%')
  expect(parent.text()).toContain('2 instances')
  expect(parent.get('a').attributes('href')).toContain('family=codex')
  await parent.get('.expand-trigger').trigger('click')
  expect(view.findAll('tr[data-instance]')).toHaveLength(2)
  const child=view.get('tr[data-instance="codex:old-work"]')
  expect(child.text()).toContain('43.8%')
  expect(child.get('a').attributes('href')).toContain('instance=codex:old-work')
  expect(view.get('.total-tokens strong').text()).toBe('160')
  await click('Trend')
  await click('By client')
  expect(calls.mock.calls.filter(call=>call[0]==='get_trend_clients')).toHaveLength(1)
  expect(view.get('.chart-key').text()).toContain('Codex')
  view.unmount()
})

it('compares selected clients without discarding other or fabricating missing Token data',()=>{
  const rows=[
    {bucket:'day',client:'codex',tokens:60},
    {bucket:'day',client:'claude-code',tokens:30},
    {bucket:'day',client:'workbuddy',tokens:10},
    {bucket:'day',client:'instance:removed',tokens:null},
    {bucket:'next',client:'codex',tokens:0},
  ]
  const selected=clientSeries(rows,['claude-code'])
  expect(selected.series).toEqual(['claude-code','*'])
  expect(selected.amounts.get('day')).toEqual(new Map([['*',70],['claude-code',30]]))
  expect(selected.amounts.get('next')).toEqual(new Map([['*',0]]))
  const unknown=clientSeries(rows,['instance:removed'])
  expect(unknown.amounts.get('day')?.has('instance:removed')).toBe(false)
  expect(unknown.amounts.get('day')?.get('*')).toBe(100)
})
