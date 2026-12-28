import { ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { commands, type DesktopError, type OverviewSummary_Serialize, type UsageGroup_Serialize } from '../../generated/bindings'
import { useDesktop } from '../../app/desktop'

export const tokenParts = ['input_uncached', 'cache_read', 'cache_write', 'output_total'] as const

export function summaryTokens(group: UsageGroup_Serialize) {
  const parts = tokenParts.map(key => group[key])
    .filter(value => value !== null)
  return parts.length ? parts.reduce((total, part) => total + part, 0) : null
}

export function useSummary(tray = false) {
  const desktop = useDesktop()
  const summary = ref<OverviewSummary_Serialize>()
  const error = ref<DesktopError>()
  const loading = ref(false)
  let request = 0
  async function read() {
    const current = ++request
    loading.value = true
    error.value = undefined
    try {
      const result = await (tray ? commands.getTraySummary() : commands.getOverviewSummary())
      if (current !== request) return
      if (result.status === 'ok') summary.value = result.data
      else error.value = result.error
    } catch (failure) {
      console.error(failure)
      if (current === request) error.value = 'Event'
    } finally {
      if (current === request) loading.value = false
    }
  }
  if (isTauri()) watch(() => desktop.summary, read, { immediate: true })
  return { summary, error, loading, read }
}
