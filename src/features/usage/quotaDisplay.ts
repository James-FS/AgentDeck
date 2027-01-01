import { ref, watch } from 'vue'
import { defineStore } from 'pinia'
import type { Agent, QuotaSummary_Serialize, QuotaState_Serialize } from '../../generated/bindings'

export type QuotaDisplayMode = 'auto' | 'custom'

export interface QuotaDisplayTarget {
  instance_id: string
  account_id: string | null
}

export interface QuotaDisplayPrefs {
  mode: QuotaDisplayMode
  items: QuotaDisplayTarget[]
}

export interface OverviewQuotaEntry {
  key: string
  quota: QuotaSummary_Serialize
  offline: boolean
}

export interface QuotaOption extends QuotaDisplayTarget {
  key: string
  status: string
  offline: boolean
  hasSnapshot: boolean
  measured: boolean
  discovered: boolean
}

export const QUOTA_DISPLAY_STORAGE_KEY = 'ui.overview.quotas'

export function normalizeAccountId(accountId: string | null | undefined): string | null {
  return accountId ? accountId : null
}

export function quotaKey(instanceId: string, accountId: string | null | undefined): string {
  return JSON.stringify([instanceId, normalizeAccountId(accountId)])
}

export function hasMeasuredWindow(quota: QuotaSummary_Serialize): boolean {
  return !!quota.state.snapshot?.windows.some(window => window.used_ratio !== null || window.remaining_amount !== undefined || window.spent_credits != null)
}

// A single local reread invalidates the visible snapshot even on an idle desktop.
export function watchQuotaExpiry(state: () => QuotaState_Serialize | undefined, reread: () => void) {
  watch(() => {
    const current = state()
    return current?.status === 'Available' ? current.snapshot?.expires_at_ms : null
  }, (expiry, _, cleanup) => {
    if (expiry == null) return
    const timer = window.setTimeout(reread, Math.max(0, expiry - Date.now()))
    cleanup(() => window.clearTimeout(timer))
  }, { immediate:true })
}

export function quotaNeedsExpiryUpdate(state:QuotaState_Serialize, now = Date.now()): boolean {
  const expiry = state.snapshot?.expires_at_ms
  return state.status !== 'Expired' && expiry != null && expiry <= now
}

export function hasQuotaSnapshot(quota: QuotaSummary_Serialize): boolean {
  return quota.state.snapshot !== null
}

function defaultPrefs(): QuotaDisplayPrefs {
  return { mode: 'auto', items: [] }
}

export function parseQuotaDisplayPrefs(raw: string | null): QuotaDisplayPrefs {
  if (!raw) return defaultPrefs()
  let parsed: unknown
  try {
    parsed = JSON.parse(raw)
  } catch {
    return defaultPrefs()
  }
  if (!parsed || typeof parsed !== 'object') return defaultPrefs()
  const record = parsed as Record<string, unknown>
  const mode: QuotaDisplayMode = record.mode === 'custom' ? 'custom' : 'auto'
  const items: QuotaDisplayTarget[] = []
  const seen = new Set<string>()
  if (Array.isArray(record.items)) {
    for (const item of record.items) {
      if (!item || typeof item !== 'object') continue
      const candidate = item as Record<string, unknown>
      if (typeof candidate.instance_id !== 'string' || !candidate.instance_id) continue
      if (candidate.account_id !== null && candidate.account_id !== undefined && typeof candidate.account_id !== 'string') continue
      const account_id = normalizeAccountId(candidate.account_id)
      const key = quotaKey(candidate.instance_id, account_id)
      if (seen.has(key)) continue
      seen.add(key)
      items.push({ instance_id: candidate.instance_id, account_id })
    }
  }
  return { mode, items }
}

export function selectOverviewQuotas(
  quotas: QuotaSummary_Serialize[],
  prefs: QuotaDisplayPrefs,
): OverviewQuotaEntry[] {
  if (prefs.mode === 'custom') {
    const byKey = new Map<string, QuotaSummary_Serialize>()
    for (const quota of quotas) {
      byKey.set(quotaKey(quota.instance_id, quota.account_id), quota)
    }
    return prefs.items.map(target => {
      const key = quotaKey(target.instance_id, target.account_id)
      const existing = byKey.get(key)
      if (existing) return { key, quota: existing, offline: false }
      return {
        key,
        offline: true,
        quota: {
          instance_id: target.instance_id,
          account_id: target.account_id,
          status: 'Unavailable',
          state: { authorized: false, snapshot: null, status: 'Unavailable' },
        },
      }
    })
  }
  return quotas
    .filter(quota => quota.status === 'Available' || quota.status === 'Expired')
    .sort((a, b) => Number(b.status === 'Available') - Number(a.status === 'Available'))
    .map(quota => ({ key: quotaKey(quota.instance_id, quota.account_id), quota, offline: false }))
}

export function discoverQuotaOptions(
  agents: Agent[],
  quotas: QuotaSummary_Serialize[],
  prefs: QuotaDisplayPrefs,
): { watched: QuotaOption[]; available: QuotaOption[] } {
  const byKey = new Map<string, QuotaOption>()
  const instancesWithQuota = new Set<string>()
  for (const quota of quotas) {
    instancesWithQuota.add(quota.instance_id)
    const account_id = normalizeAccountId(quota.account_id)
    const key = quotaKey(quota.instance_id, account_id)
    byKey.set(key, {
      key,
      instance_id: quota.instance_id,
      account_id,
      status: quota.status,
      offline: false,
      hasSnapshot: hasQuotaSnapshot(quota),
      measured: hasMeasuredWindow(quota),
      discovered: true,
    })
  }
  for (const agent of agents) {
    if (instancesWithQuota.has(agent.id)) continue
    const key = quotaKey(agent.id, null)
    byKey.set(key, {
      key,
      instance_id: agent.id,
      account_id: null,
      status: 'Unavailable',
      offline: false,
      hasSnapshot: false,
      measured: false,
      discovered: true,
    })
  }
  const watchedKeys = new Set<string>()
  const watched: QuotaOption[] = prefs.items.map(target => {
    const account_id = normalizeAccountId(target.account_id)
    const key = quotaKey(target.instance_id, account_id)
    watchedKeys.add(key)
    const found = byKey.get(key)
    if (found) return found
    return {
      key,
      instance_id: target.instance_id,
      account_id,
      status: 'Unavailable',
      offline: true,
      hasSnapshot: false,
      measured: false,
      discovered: false,
    }
  })
  const available = [...byKey.values()]
    .filter(option => !watchedKeys.has(option.key))
    .sort((a, b) => {
      const rank = (item: QuotaOption) => item.status === 'Available' ? 0 : item.status === 'Expired' ? 1 : 2
      const byStatus = rank(a) - rank(b)
      if (byStatus !== 0) return byStatus
      return a.instance_id.localeCompare(b.instance_id) || (a.account_id ?? '').localeCompare(b.account_id ?? '')
    })
  return { watched, available }
}

export const useQuotaDisplay = defineStore('quotaDisplay', () => {
  const initial = parseQuotaDisplayPrefs(localStorage.getItem(QUOTA_DISPLAY_STORAGE_KEY))
  const mode = ref<QuotaDisplayMode>(initial.mode)
  const items = ref<QuotaDisplayTarget[]>(initial.items)

  function persist() {
    localStorage.setItem(QUOTA_DISPLAY_STORAGE_KEY, JSON.stringify({ mode: mode.value, items: items.value }))
  }

  function apply(raw: string | null) {
    const next = parseQuotaDisplayPrefs(raw)
    mode.value = next.mode
    items.value = next.items
  }

  window.addEventListener('storage', event => {
    if (event.key === QUOTA_DISPLAY_STORAGE_KEY || event.key === null) apply(event.newValue)
  })

  function setMode(next: QuotaDisplayMode) {
    if (mode.value === next) return
    mode.value = next
    persist()
  }

  function toggleTarget(target: QuotaDisplayTarget, enabled: boolean) {
    const normalized: QuotaDisplayTarget = {
      instance_id: target.instance_id,
      account_id: normalizeAccountId(target.account_id),
    }
    const key = quotaKey(normalized.instance_id, normalized.account_id)
    const index = items.value.findIndex(item => quotaKey(item.instance_id, item.account_id) === key)
    if (enabled && index === -1) {
      items.value = [...items.value, normalized]
      persist()
    } else if (!enabled && index !== -1) {
      items.value = items.value.filter((_, i) => i !== index)
      persist()
    }
  }

  function moveTarget(key: string, direction: -1 | 1) {
    const index = items.value.findIndex(item => quotaKey(item.instance_id, item.account_id) === key)
    const nextIndex = index + direction
    if (index === -1 || nextIndex < 0 || nextIndex >= items.value.length) return
    const next = [...items.value]
    const [moved] = next.splice(index, 1)
    next.splice(nextIndex, 0, moved)
    items.value = next
    persist()
  }

  function clearTargets() {
    if (!items.value.length) return
    items.value = []
    persist()
  }

  return { mode, items, setMode, toggleTarget, moveTarget, clearTargets }
})
