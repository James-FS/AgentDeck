import { ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { commands, type DesktopError, type OverviewSummary_Serialize, type QuotaSummary_Serialize, type UsageGroup_Serialize } from '../../generated/bindings'
import { useDesktop } from '../../app/desktop'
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
  const loading = ref(false)
  let quotaRequest = 0
  const summaryQueue = useRefreshQueue(async (manual: boolean, isCurrent) => {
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
      summary.value = result.data
      if (currentQuota === quotaRequest) {
        quotas.value = result.data.quotas
        quotaError.value = undefined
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
      }
    } catch (failure) {
      console.error(failure)
      if (isCurrent() && current === quotaRequest) quotaError.value = 'Event'
    }
  })
  function read() {
    quotaQueue.cancel()
    return summaryQueue.start(true)
  }
  if (isTauri()) {
    watch([() => desktop.summary, () => desktop.usageChange,
      () => desktop.state?.watcher_error, () => desktop.state?.refresh_error], () => summaryQueue.refresh(false), { immediate:true })
    watch(() => desktop.quota, () => quotaQueue.refresh())
  }
  return { summary, quotas, error, quotaError, loading, read }
}
