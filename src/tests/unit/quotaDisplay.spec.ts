import { afterEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import QuotaSummary from '../../features/overview/QuotaSummary.vue'
import QuotaControls from '../../features/usage/QuotaControls.vue'
import {
  discoverQuotaOptions,
  parseQuotaDisplayPrefs,
  QUOTA_DISPLAY_STORAGE_KEY,
  quotaKey,
  quotaNeedsExpiryUpdate,
  selectOverviewQuotas,
  useQuotaDisplay,
} from '../../features/usage/quotaDisplay'
import type { Agent, QuotaSummary_Serialize } from '../../generated/bindings'

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
  localStorage.clear()
})

const now = Date.UTC(2026, 11, 26, 12)

function makeQuota(
  instance_id: string,
  account_id: string | null,
  status: 'Available' | 'Expired' | 'Unavailable',
  windows?: Array<{ used_ratio: number | null; period_ms?: number | null; reset_at_ms?: number | null }>,
  source: 'Official' | 'Local' = 'Official',
): QuotaSummary_Serialize {
  const snapshot = windows === undefined ? null : {
    source,
    fetched_at_ms: now - 60_000,
    expires_at_ms: status === 'Expired' ? now - 1000 : now + 60_000,
    windows: windows.map(window => ({
      used_ratio: window.used_ratio,
      period_ms: window.period_ms ?? 18_000_000,
      reset_at_ms: window.reset_at_ms ?? null,
    })),
  }
  return {
    instance_id,
    account_id,
    status,
    state: { authorized: false, status, snapshot },
  }
}

const sampleAgents: Agent[] = [
  { id: 'codex:D:/a/.codex', name: 'Codex', client: 'Codex', root: 'D:/a/.codex', discovery: 'Manual', capabilities: [] },
  { id: 'codex:D:/b/.codex', name: 'Codex', client: 'Codex', root: 'D:/b/.codex', discovery: 'Manual', capabilities: [] },
  { id: 'claude-code:D:/a/.claude', name: 'Claude Code', client: 'ClaudeCode', root: 'D:/a/.claude', discovery: 'Manual', capabilities: [] },
]

it('hides unknown entries without measured data in Auto mode while keeping Available (including 0%) and Expired', () => {
  const quotas = [
    makeQuota('claude-code:D:/a/.claude', null, 'Unavailable'),
    makeQuota('deepseek-harness:D:/a/.dsh', null, 'Unavailable', [{ used_ratio: null }]),
    makeQuota('codex:D:/b/.codex', null, 'Expired', [{ used_ratio: 0.5 }]),
    makeQuota('codex:D:/a/.codex', null, 'Available', [{ used_ratio: 0 }, { used_ratio: null }]),
  ]
  const selected = selectOverviewQuotas(quotas, { mode: 'auto', items: [] })
  expect(selected.map(entry => [entry.quota.instance_id, entry.quota.status, entry.offline])).toEqual([
    ['codex:D:/a/.codex', 'Available', false],
    ['codex:D:/b/.codex', 'Expired', false],
  ])
})

it('uses collision-free instance and account keys and preserves offline custom pins', () => {
  expect(quotaKey('a:b', 'c')).not.toBe(quotaKey('a', 'b:c'))
  expect(quotaKey('codex:1', '')).toBe(quotaKey('codex:1', null))

  const quotas = [
    makeQuota('codex:D:/a/.codex', 'acct-b', 'Available', [{ used_ratio: 0.2 }]),
    makeQuota('codex:D:/a/.codex', 'acct-a', 'Available', [{ used_ratio: 0.8 }]),
    makeQuota('codex:D:/b/.codex', null, 'Unavailable'),
    makeQuota('codex:D:/new/.codex', null, 'Available', [{ used_ratio: 0.1 }]),
  ]
  const selected = selectOverviewQuotas(quotas, {
    mode: 'custom',
    items: [
      { instance_id: 'codex:D:/offline/.codex', account_id: 'gone' },
      { instance_id: 'codex:D:/b/.codex', account_id: null },
      { instance_id: 'codex:D:/a/.codex', account_id: 'acct-b' },
      { instance_id: 'codex:D:/a/.codex', account_id: 'acct-a' },
    ],
  })
  expect(selected.map(entry => [entry.quota.instance_id, entry.quota.account_id, entry.offline])).toEqual([
    ['codex:D:/offline/.codex', 'gone', true],
    ['codex:D:/b/.codex', null, false],
    ['codex:D:/a/.codex', 'acct-b', false],
    ['codex:D:/a/.codex', 'acct-a', false],
  ])
  // Does not silently insert newly discovered Available item in custom mode.
  expect(selected.some(entry => entry.quota.instance_id === 'codex:D:/new/.codex')).toBe(false)
})

it('avoids inventing an unverified account row when an agent already has account-scoped quota snapshots', () => {
  const quotas = [
    makeQuota('codex:D:/a/.codex', 'work', 'Available', [{ used_ratio: 0.3 }]),
    makeQuota('codex:D:/b/.codex', null, 'Unavailable'),
  ]
  const discovered = discoverQuotaOptions(sampleAgents, quotas, {
    mode: 'custom',
    items: [{ instance_id: 'codex:D:/offline/.codex', account_id: null }],
  })
  expect(discovered.watched).toHaveLength(1)
  expect(discovered.watched[0].offline).toBe(true)
  expect(discovered.available.map(item => [item.instance_id, item.account_id])).toEqual([
    ['codex:D:/a/.codex', 'work'],
    ['claude-code:D:/a/.claude', null],
    ['codex:D:/b/.codex', null],
  ])
})

it('sanitizes malformed stored preferences safely', () => {
  expect(parseQuotaDisplayPrefs('not-json')).toEqual({ mode: 'auto', items: [] })
  expect(parseQuotaDisplayPrefs(JSON.stringify({
    mode: 'custom',
    items: [
      { instance_id: 'codex:1', account_id: '' },
      { instance_id: 'codex:1', account_id: null },
      { instance_id: '', account_id: null },
      { instance_id: 'codex:2', account_id: 123 },
      { instance_id: 'codex:3', account_id: 'acct' },
    ],
  }))).toEqual({
    mode: 'custom',
    items: [
      { instance_id: 'codex:1', account_id: null },
      { instance_id: 'codex:3', account_id: 'acct' },
    ],
  })
})

it('shows local WorkBuddy spending without inventing a remaining balance or reset time', () => {
  localStorage.setItem('ui.language','en')
  const quotas = ['workbuddy:cn', 'workbuddy:ai'].map((id, index) => {
    const quota = makeQuota(id, null, 'Available', [], 'Local')
    quota.state.snapshot!.windows = [{spent_credits:index ? 0 : 12.25, period_ms:null, used_ratio:null, reset_at_ms:null}]
    return quota
  })
  const view=mount(QuotaSummary,{props:{quotas},global:{plugins:[createPinia()]}})
  expect(view.text()).toContain('WorkBuddy · CN')
  expect(view.text()).toContain('WorkBuddy AI')
  expect(view.text()).toContain('12.25 credits spent')
  expect(view.text()).toContain('0 credits spent')
  expect(view.findAll('.meter')).toHaveLength(0)
  expect(view.text()).not.toContain('Remaining')
  expect(view.text()).not.toContain('Resets')
  view.unmount()
})

it('labels ZCode monthly MCP separately from weekly plan credits', () => {
  localStorage.setItem('ui.language','en')
  const quota=makeQuota('zcode:bigmodel',null,'Available',[])
  quota.state.snapshot!.windows=[
    {model_group:'Credits',period_ms:604800000,used_ratio:.02,reset_at_ms:null},
    {model_group:'MCP',period_ms:null,used_ratio:1,reset_at_ms:null},
  ]
  const view=mount(QuotaSummary,{props:{quotas:[quota]},global:{plugins:[createPinia()]}})
  expect(view.text()).toContain('ZCode · BigModel')
  expect(view.text()).toContain('MCP · Monthly')
  expect(view.text()).toContain('Remaining 98%')
  expect(view.text()).toContain('Remaining 0%')
  expect(view.text()).not.toContain('CLI account')
  view.unmount()
})

it('shows Antigravity model groups, remaining percentages and count-only windows without an invented meter', () => {
  localStorage.setItem('ui.language','en')
  const quota = makeQuota('antigravity', null, 'Available', [])
  quota.state.snapshot!.windows = [
    {model_group:'Gemini Models', used_ratio:.25, period_ms:18000000, reset_at_ms:Date.now()+3600000},
    {model_group:'Gemini Models', used_ratio:1, period_ms:604800000, reset_at_ms:null},
    {model_group:'Other models', window_label:'Requests', remaining_amount:0, used_ratio:null, period_ms:null, reset_at_ms:null},
  ]
  const view=mount(QuotaSummary,{ props:{ quotas:[quota], interactive:true },global:{plugins:[createPinia()]} })
  expect(view.findAll('.group').map(item=>item.text())).toEqual(['Gemini Models','Other models'])
  expect(view.findAll('.meter')).toHaveLength(2)
  expect(view.get('.meter i').attributes('style')).toContain('75%')
  expect(view.findAll('.low')).toHaveLength(2)
  expect(view.findAll('.bucket b').map(item=>item.text())).toEqual(['Remaining 75%','Remaining 0%','Remaining 0'])
  expect(view.findAll('time')).toHaveLength(1)
  view.unmount()
})

it('keeps valid 0% usage distinct from unknown windows and renders compact empty and offline states', () => {
  localStorage.setItem('ui.language', 'en')
  const zeroAndUnknown = makeQuota('codex:D:/a/.codex', null, 'Available', [
    { used_ratio: 0 },
    { used_ratio: null },
  ], 'Local')
  const view = mount(QuotaSummary, {
    props: { quotas: [zeroAndUnknown], preserveOrder: true },
    global: { plugins: [createPinia()] },
  })
  expect(view.text()).toContain('0%')
  expect(view.text()).toContain('Unknown')
  expect(view.findAll('.meter')).toHaveLength(1)
  expect(view.get('.meter i').attributes('style')).toContain('width: 0%')
  expect(view.get('details summary').text()).toContain('Account unverified')
  view.unmount()

  const empty = mount(QuotaSummary, {
    props: { quotas: [], preserveOrder: true, emptyText: 'Nothing pinned.' },
    slots: { empty: '<a href="#quota">Manage quota</a>' },
    global: { plugins: [createPinia()] },
  })
  expect(empty.text()).toContain('Nothing pinned.')
  expect(empty.text()).toContain('Manage quota')
  empty.unmount()

  const offline = makeQuota('codex:D:/gone/.codex', 'acct-1', 'Unavailable')
  const offlineView = mount(QuotaSummary, {
    props: { quotas: [offline], preserveOrder: true, offlineKeys: new Set([quotaKey(offline.instance_id, offline.account_id)]) },
    global: { plugins: [createPinia()] },
  })
  expect(offlineView.text()).toContain('Not currently detected')
  expect(offlineView.text()).toContain('acct-1')
  offlineView.unmount()
})

it('persists custom pins and order in QuotaControls without triggering quota IPC calls', async () => {
  vi.stubGlobal('isTauri', true)
  localStorage.setItem('ui.language', 'en')
  const calls = vi.fn(command => { throw Error('Unexpected IPC: ' + command) })
  mockIPC(calls)
  const quotas = [
    makeQuota('codex:D:/a/.codex', 'acct-1', 'Available', [{ used_ratio: 0.25 }]),
    makeQuota('codex:D:/b/.codex', null, 'Unavailable'),
  ]
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' } }] })
  const pinia = createPinia()
  const view = mount(QuotaControls, {
    props: { agents: sampleAgents, quotas },
    global: { plugins: [pinia, router] },
  })
  await flushPromises()
  const click = async (text: string) => {
    await view.findAll('button').find(button => button.text() === text)!.trigger('click')
    await flushPromises()
  }
  expect(view.text()).toContain('Showing 1 of 3')
  await click('Custom')
  expect(view.text()).toContain('Your custom list is empty')
  await view.get('button[aria-label="Add · Codex · acct-1"]').trigger('click')
  await view.get('button[aria-label="Add · Claude Code · Account unverified"]').trigger('click')
  await view.get('button[aria-label="Move up · Claude Code · Account unverified"]').trigger('click')
  const store = useQuotaDisplay(pinia)
  expect(store.items.map(item => [item.instance_id, item.account_id])).toEqual([
    ['claude-code:D:/a/.claude', null],
    ['codex:D:/a/.codex', 'acct-1'],
  ])
  // Switching back to Auto preserves custom list.
  await click('Use Auto')
  expect(store.mode).toBe('auto')
  expect(view.text()).toContain('2 custom items saved')
  expect(JSON.parse(localStorage.getItem(QUOTA_DISPLAY_STORAGE_KEY)!).items).toHaveLength(2)
  // Clearing empties the saved list only when explicitly clicked.
  await click('Custom')
  await click('Clear list')
  expect(store.items).toEqual([])
  expect(calls).not.toHaveBeenCalled()
  view.unmount()
})

it('rereads an observed quota only once its snapshot crosses expiry', () => {
  const available = makeQuota('a',null,'Available',[{used_ratio:0}])
  expect(quotaNeedsExpiryUpdate(available.state, now)).toBe(false)
  expect(quotaNeedsExpiryUpdate(available.state, now + 60_000)).toBe(true)
  expect(quotaNeedsExpiryUpdate(makeQuota('a',null,'Expired',[{used_ratio:0}]).state, now)).toBe(false)
  expect(quotaNeedsExpiryUpdate(makeQuota('a',null,'Unavailable').state, now)).toBe(false)
})
