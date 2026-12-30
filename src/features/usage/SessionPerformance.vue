<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { commands, type SessionPerformance_Serialize, type UsageQuery_Deserialize, type UsageUpdated_Serialize } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import { useRefreshQueue } from '../../shared/useRefreshQueue'
import { localTime } from '../../shared/display'

const { sessionId, query, refresh } = defineProps<{ sessionId: string; query: UsageQuery_Deserialize; refresh: UsageUpdated_Serialize | undefined }>()
const ui = usePreferences()
const t = computed(() => ui.t.performance)
const full = ref(false)
const result = ref<SessionPerformance_Serialize>()
const error = ref('')
const loading = ref(false)
const offset = ref(0)
let revision = 0
const number = computed(() => new Intl.NumberFormat(ui.locale, { maximumFractionDigits: 2 }))
const missingTiming = computed(() => {
  const summary = result.value?.summary
  return summary && summary.unavailable === summary.requests && !summary.ttft_samples && !summary.duration_samples
})
const percentage = computed(() => new Intl.NumberFormat(ui.locale, { style: 'percent', maximumFractionDigits: 1 }))
const show = (value: number | null) => value === null ? '—' : number.value.format(value)
const seconds = (value: number | null) => value === null ? '—' : number.value.format(value / 1000)

const queue = useRefreshQueue(async ({page, background}: {page:number; background:boolean}, isCurrent) => {
  const request = ++revision
  offset.value = page
  if (!background) {
    loading.value = true
    result.value = undefined
  }
  error.value = ''
  try {
    const response = await commands.listSessionPerformance(sessionId, full.value ? null : query, page)
    if (!isCurrent() || request !== revision) return
    if (response.status === 'error') error.value = ui.t.usageUi.errors[response.error]
    else result.value = response.data
  } catch {
    if (isCurrent() && request === revision) error.value = ui.t.ReadFailed
  } finally {
    if (isCurrent() && request === revision) loading.value = false
  }
})
function load(page: number) {
  return queue.start({page, background:false})
}
watch([() => sessionId, () => query, full], () => void load(0), { immediate: true })
watch(() => refresh, () => queue.refresh({page:offset.value, background:true}))
</script>

<template>
  <section :aria-label="t.records" class="performance-records">
    <div class="heading-line">
      <h2>{{ t.records }}</h2>
      <div class="segmented" role="group" :aria-label="ui.t.insights.scope">
        <button :aria-pressed="!full" @click="full = false">{{ ui.t.insights.scoped }}</button>
        <button :aria-pressed="full" @click="full = true">{{ ui.t.insights.full }}</button>
      </div>
    </div>
    <p v-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-else-if="error" role="alert">{{ error }}</p>
    <p v-else-if="result && !result.summary" class="empty-state">{{ ui.t.insights.noSample }}</p>
    <template v-else-if="result?.summary">
      <small v-if="result.summary.turn_samples">{{ t.turnHint }}</small>
      <dl v-if="result.summary.turn_samples" class="record-metrics">
        <div><dt>{{ t.turnCount }}</dt><dd>{{ result.summary.turn_samples }}</dd></div>
        <div><dt>{{ ui.t.usageUi.perf.avg_turn_ttft_ms }}</dt><dd>{{ show(result.summary.avg_turn_ttft_ms) }} <small>· {{ result.summary.turn_ttft_samples }} {{ t.turnUnit }}</small></dd></div>
        <div><dt>{{ ui.t.usageUi.perf.avg_turn_ms }}</dt><dd>{{ seconds(result.summary.avg_turn_ms) }}</dd></div>
        <div><dt>{{ ui.t.usageUi.perf.turn_tps }}</dt><dd>{{ show(result.summary.turn_tps) }}</dd></div>
      </dl>
      <small v-if="missingTiming">{{ t.noRequest }}</small>
      <dl v-else class="record-metrics">
        <div><dt>{{ t.coverage }}</dt><dd>{{ percentage.format(result.summary.measured_samples / result.summary.requests) }} · {{ result.summary.measured_samples }} / {{ result.summary.requests }}</dd></div>
        <div><dt>{{ ui.t.usageUi.perf.measured_tps }}</dt><dd>{{ show(result.summary.measured_tps) }} <small>{{ ui.t.insights.speedUnit }}</small></dd></div>
        <div><dt>{{ ui.t.usageUi.perf.estimated_tps }}</dt><dd>{{ show(result.summary.estimated_tps) }} <small>{{ ui.t.insights.speedUnit }}</small></dd></div>
        <div><dt>{{ t.unavailable }}</dt><dd>{{ result.summary.unavailable }}</dd></div>
      </dl>
      <div class="record-scroll" role="region" :aria-label="t.evidence" tabindex="0">
        <table>
          <thead><tr>
            <th scope="col">{{ t.recordTime }}</th><th scope="col">{{ ui.t.insights.models }}</th>
            <th scope="col">{{ ui.t.usageUi.tokens.output_total }}</th>
            <template v-if="!missingTiming">
              <th scope="col">{{ t.interval }}</th>
              <th scope="col">{{ ui.t.usageUi.perf.avg_ttft_ms }}</th><th scope="col">{{ ui.t.usageUi.perf.avg_request_ms }}</th>
              <th scope="col">{{ ui.t.insights.speedUnit }}</th>
            </template>
            <th scope="col">{{ t.evidence }}</th>
          </tr></thead>
          <tbody><tr v-for="row in result.records" :key="row.record_key">
            <th scope="row">{{ row.occurred_at_ms === null ? '—' : localTime(row.occurred_at_ms, ui.locale) }}</th>
            <td>{{ row.model ?? ui.t.insights.unknown }}</td><td>{{ show(row.output_tokens) }}</td>
            <template v-if="!missingTiming">
              <td>{{ seconds(row.effective_ms) }}</td>
              <td>{{ show(row.ttft_ms) }}</td><td>{{ show(row.request_duration_ms) }}</td><td>{{ show(row.speed) }}</td>
            </template>
            <td>{{ t.qualities[row.evidence] }}</td>
          </tr></tbody>
        </table>
      </div>
      <div v-if="offset || result.next !== null" class="heading-line">
        <button v-if="offset" @click="load(offset - 50)">{{ ui.t.inventoryPrevious }}</button>
        <button v-if="result.next !== null" @click="load(result.next)">{{ ui.t.inventoryNext }}</button>
      </div>
    </template>
  </section>
</template>

<style scoped>
.performance-records { display: grid; grid-template-columns: minmax(0,1fr); min-width: 0; gap: var(--s-2); padding-block: var(--s-3); border-top: 1px solid var(--line); font-size: var(--meta) }
h2 { margin: 0; font-size: var(--body); font-weight: 600 }
.heading-line { flex-wrap: wrap; gap: var(--s-2); justify-content: space-between }
.record-metrics { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(160px, 100%), 1fr)); gap: 12px 16px; margin: 0; padding-block: 12px; border-bottom: 0 }
.record-metrics dt, small { color: var(--quiet); font-size: var(--small) }
.record-metrics dd { margin: 3px 0 0; font-weight: 600; font-size: var(--body) }
.record-scroll { overflow: auto; max-height: 420px }
table { width: 100%; border-collapse: collapse; font-variant-numeric: tabular-nums }
:is(td, th) { padding: var(--s-2); text-align: right; white-space: nowrap; border-bottom: 1px solid var(--line) }
thead th { position: sticky; top: 0; background: var(--panel); color: var(--quiet); font-size: var(--small); font-weight: 500 }
tbody th { font-weight: 500 }
tbody tr:hover { background: var(--panel) }
td:last-child { min-width: 144px; white-space: normal; color: var(--quiet); font-size: var(--small) }
:is(td, th):is(:first-child, :nth-child(2), :last-child) { text-align: left }
</style>
