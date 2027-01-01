import { computed, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { commands, type DesktopError, type OverviewSummary_Serialize, type QuotaError, type QuotaSummary_Serialize, type UsageGroup_Serialize } from '../../generated/bindings'
import { useDesktop } from '../../app/desktop'
import { localDayKey } from '../usage/insights'
import { quotaNeedsExpiryUpdate, selectOverviewQuotas, useQuotaDisplay, watchQuotaExpiry } from '../usage/quotaDisplay'
import { antigravity, instanceLabel, planSources } from '../../shared/display'
import { usePreferences } from '../../app/preferences'
import { useRefreshQueue } from '../../shared/useRefreshQueue'

export const tokenParts = ['input_uncached', 'cache_read', 'cache_write', 'output_total'] as const

export function summaryTokens(group: UsageGroup_Serialize) {
  const parts = tokenParts.map(key => group[key])
    .filter(value => value !== null)
  return parts.length ? parts.reduce((total, part) => total + part, 0) : null
}

export function useSummary(tray = false) {
  const desktop = useDesktop()
  const summary = ref<OverviewSummary_Serialize>()
  const quotas = ref<QuotaSummary_Serialize[]>([])
  const error = ref<DesktopError>()
  const quotaError = ref<DesktopError>()
  const ui = usePreferences()
  const planErrors = ref(new Map<string, QuotaError>())
  const display = useQuotaDisplay()
  const visiblePlans = computed(() => selectOverviewQuotas(quotas.value, display)
    .map(entry => entry.quota)
    .filter(quota => planSources.some(plan => plan.value === quota.instance_id)))
  const planMessages = computed(() => visiblePlans.value.flatMap(item => {
    const error = planErrors.value.get(item.instance_id)
    if (!error) return []
    const t = ui.t.usageUi
    return [item.instance_id === antigravity.value && error === 'ProviderUnavailable'
      ? t.agyUnavailable : instanceLabel(item.instance_id) + ' · ' + t.quotaErrors[error]]
  }))
  const querying = new Set<string>()
  async function refreshVisibleQuota(manual: boolean) {
    await Promise.all(visiblePlans.value.map(async quota => {
      const id = quota.instance_id
      if (querying.has(id) || !quota.state.authorized || (!manual && quota.status !== 'Expired')) return
      querying.add(id)
      planErrors.value.delete(id)
      try {
        const result = await commands.refreshQuota(id, null)
        if (result.status === 'error') planErrors.value.set(id, result.error)
      } catch {
        quotaError.value = 'Event'
      } finally {
        querying.delete(id)
      }
    }))
  }
  const loading = ref(false)
  let quotaRequest = 0
  let needsFull = true
  const summaryQueue = useRefreshQueue(async (manual: boolean, isCurrent) => {
    // Resource/health changes and manual refresh have priority over usage-only
    // refreshes. Do not repeat disk health checks for each token update.
    const full = manual || needsFull || !summary.value
    needsFull = false
    if (!full) {
      try {
        const now = new Date()
        const day = localDayKey(now)
        const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 6)
        const end = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1)
        const result = await commands.getUsageSummary({
          start_ms: start.getTime(), end_ms: end.getTime(), dimension:'LocalDay', utc_offset_minutes:0,
        })
        if (!isCurrent()) return
        if (result.status === 'ok' && summary.value) {
          summary.value = {
            ...summary.value, local_day:day, trend:result.data,
            today:result.data.find(row => row.bucket === day) ?? null,
          }
          error.value = undefined
        } else if (result.status === 'error') {
          // Keep the previously visible resource and usage snapshot. The next
          // successful update can replace it without hiding the workbench.
          error.value = 'Database'
        }
      } catch (failure) {
        console.error(failure)
        if (isCurrent()) error.value = 'Event'
      }
      return
    }
    const currentQuota = ++quotaRequest
    loading.value = manual || !summary.value
    error.value = undefined
    try {
      const result = await (tray ? commands.getTraySummary() : commands.getOverviewSummary())
      if (!isCurrent()) return
      if (result.status === 'error') {
        error.value = result.error
        return
      }
      const firstView = !summary.value
      summary.value = result.data
      if (currentQuota === quotaRequest) {
        quotas.value = result.data.quotas
        quotaError.value = undefined
        if (firstView && !manual) await refreshVisibleQuota(false)
      }
    } catch (failure) {
      console.error(failure)
      if (isCurrent()) error.value = 'Event'
    } finally {
      if (isCurrent()) loading.value = false
    }
  })
  const quotaQueue = useRefreshQueue(async (_: void, isCurrent) => {
    const current = ++quotaRequest
    try {
      const result = await commands.getOverviewQuotas()
      if (!isCurrent() || current !== quotaRequest) return
      if (result.status === 'error') quotaError.value = result.error
      else {
        quotas.value = result.data
        quotaError.value = undefined
        for (const id of planErrors.value.keys()) {
          if (!quotas.value.some(q => q.instance_id === id && q.status !== 'Available')) planErrors.value.delete(id)
        }
      }
    } catch (failure) {
      console.error(failure)
      if (isCurrent() && current === quotaRequest) quotaError.value = 'Event'
    }
  })
  async function read(refreshQuota = false) {
    quotaQueue.cancel()
    await summaryQueue.start(true)
    if (refreshQuota && !error.value) await refreshVisibleQuota(true)
  }
  if (isTauri()) {
    for (const plan of planSources) {
      watchQuotaExpiry(() => quotas.value.find(q => q.instance_id === plan.value)?.state, () => quotaQueue.refresh())
    }
    watch([() => desktop.summary,
      () => desktop.state?.watcher_error, () => desktop.state?.refresh_error], () => {
      needsFull = true
      void summaryQueue.refresh(false)
    }, { immediate:true })
    watch(() => desktop.usageChange, change => {
      const now = new Date()
      const start = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 6).getTime()
      const end = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1).getTime()
      if (change && summary.value?.local_day === localDayKey(now) &&
          ((change.range_start !== null && change.range_start >= end) ||
           (change.range_end !== null && change.range_end <= start))) return
      void summaryQueue.refresh(false)
    }, { flush:'sync' })
    watch(() => desktop.usage, () => {
      if (quotas.value.some(q => quotaNeedsExpiryUpdate(q.state))) void quotaQueue.refresh()
    })
    watch(() => desktop.quota, () => quotaQueue.refresh())
  }
  return { summary, quotas, error, quotaError, planMessages, loading, read }
}
