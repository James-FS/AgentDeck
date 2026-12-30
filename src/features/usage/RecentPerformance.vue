<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { commands, type RecentPerformance_Serialize } from '../../generated/bindings'
import { useRefreshQueue } from '../../shared/useRefreshQueue'
import { useDesktop } from '../../app/desktop'
import { usePreferences } from '../../app/preferences'
import { instanceLabel, localTime } from '../../shared/display'

const ui = usePreferences()
const desktop = useDesktop()
const recent = ref<RecentPerformance_Serialize>()
const error = ref('')
const t = computed(() => ui.t.performance)
const queue = useRefreshQueue(async (_:void, isCurrent) => {
  try {
    const result = await commands.getRecentPerformance()
    if (!isCurrent()) return
    if (result.status === 'error') error.value = ui.t.usageUi.errors[result.error]
    else {
      recent.value = result.data ?? undefined
      error.value = ''
    }
  } catch {
    if (isCurrent()) error.value = ui.t.ReadFailed
  }
})
watch(() => desktop.usageChange, () => queue.refresh(), { immediate: true })
</script>

<template>
  <section v-if="recent || error" class="recent-performance" :aria-label="t.recent">
    <p v-if="error" role="alert">{{ error }}</p>
    <template v-else-if="recent">
      <strong>{{ recent.record.speed === null ? t.recentRecord : t.recent }}</strong>
      <span>{{ instanceLabel(recent.instance_id) }}</span>
      <time v-if="recent.record.occurred_at_ms !== null">{{ localTime(recent.record.occurred_at_ms, ui.locale) }}</time>
      <span v-if="recent.record.speed !== null">{{ new Intl.NumberFormat(ui.locale, { maximumFractionDigits: 2 }).format(recent.record.speed) }} {{ ui.t.insights.speedUnit }}</span>
      <span>{{ t.qualities[recent.record.evidence] }}</span>
    </template>
  </section>
</template>

<style scoped>
.recent-performance { display: flex; flex-wrap: wrap; align-items: baseline; gap: var(--s-1) var(--s-3); padding-block: var(--s-2); border-top: 1px solid var(--line); color: var(--quiet); font-size: var(--small); font-variant-numeric: tabular-nums }
strong { color: var(--ink); font-weight: 600 }
p { margin: 0 }
</style>
