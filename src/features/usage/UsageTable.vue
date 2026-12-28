<script setup lang="ts">
import { computed, ref } from 'vue'
import type { RouteLocationRaw } from 'vue-router'
import { ArrowDown, ArrowUp, ArrowUpDown, ChevronRight } from 'lucide-vue-next'
import type { UsageGroup_Serialize as Group } from '../../generated/bindings'
import UsageRanking from './UsageRanking.vue'
import { usePreferences } from '../../app/preferences'
import { summaryTokens, tokenParts } from '../overview/useSummary'
import { cacheStats, percent, ratio, sumKnown, vDrill } from './insights'

const props = defineProps<{
  rows: Group[]
  label: (row: Group) => string
  drill: (row: Group) => RouteLocationRaw
  title: string
  sessions: boolean
  ranking?: 'Model' | 'Agent' | 'Project'
}>()
defineEmits<{trend:[row:Group]}>()
const ui = usePreferences()
const t = computed(() => ui.t.usageUi)
const words = computed(() => ui.t.insights)
const mode = defineModel<'tokens' | 'cache' | 'performance'>({required:true})
const tokenKeys = [...tokenParts, 'reasoning'] as const
const samples = {
  measured_tps: 'measured_samples', estimated_tps: 'estimated_samples',
  avg_ttft_ms: 'ttft_samples', avg_request_ms: 'duration_samples',
} as const
const speeds = ['measured_tps','estimated_tps','avg_ttft_ms','avg_request_ms'] as const
type SortKey = 'total' | 'requests' | 'hitRate' | typeof speeds[number]
const sort = ref<SortKey>()
const ascending = ref(false)
const number = computed(() => new Intl.NumberFormat(ui.locale, {maximumFractionDigits: 3}))
const aggregate = computed(() => cacheStats(props.rows))
const total = computed(() => sumKnown(props.rows.map(summaryTokens)))
const items = computed(() => {
  const entries = props.rows.map(row => ({
    row, total: summaryTokens(row), hitRate: ratio(row.cache_hits, row.cache_input),
  }))
  const key = sort.value
  if (!key || props.sessions) return entries
  const value = (item: typeof entries[number]) => key === 'total' || key === 'hitRate' ? item[key] : item.row[key]
  return entries.sort((a,b) => {
    const x = value(a), y = value(b)
    if (x === null) return y === null ? 0 : 1
    if (y === null) return -1
    return ascending.value ? x-y : y-x
  })
})
function display(value: number | null) {
  return value === null ? t.value.unavailable : number.value.format(value)
}
function toggle(key: SortKey) {
  ascending.value = sort.value === key && !ascending.value
  sort.value = key
}
function order(key: SortKey) {
  return sort.value === key ? ascending.value ? 'ascending' : 'descending' : undefined
}
function change(value: typeof mode.value) {
  mode.value = value
  sort.value = undefined
}
const sortable = computed(() => [
  { key:'requests', label:t.value.requests },
  { key:'total', label:ui.t.layout.tokens },
  ...(mode.value === 'cache' ? [{key:'hitRate' as const,label:words.value.hitRate}] : []),
] as const satisfies readonly {key:SortKey;label:string}[])
</script>

<template>
  <div class="heading-line metrics-switch">
    <h2 v-if="!sessions">{{ ranking ? title : words.details }}</h2>
    <div class="segmented">
      <button :aria-pressed="mode === 'tokens'" @click="change('tokens')">{{ ui.t.layout.tokenView }}</button>
      <button :aria-pressed="mode === 'cache'" @click="change('cache')">{{ words.cache }}</button>
      <button :aria-pressed="mode === 'performance'" @click="change('performance')">{{ ui.t.layout.performance }}</button>
    </div>
  </div>
  <small class="metric-note">{{ mode === 'tokens' ? t.reasoningNote : mode === 'cache' ? words.cacheHelp : words.speedHelp }}</small>
  <div v-if="mode === 'cache' && !sessions" class="cache-overview">
    <span>{{ words.hitRate }} <strong>{{ percent(aggregate.rate) }}</strong></span>
    <span>{{ words.hits }} <strong>{{ display(aggregate.hits) }}</strong></span>
    <span>{{ words.eligible }} <strong>{{ display(aggregate.input) }}</strong></span>
    <span>{{ words.coverage }} <strong>{{ display(aggregate.samples) }} / {{ display(sumKnown(rows.map(r => r.requests))) }}</strong></span>
  </div>
  <UsageRanking v-if="ranking" :rows="rows" :dimension="ranking" :mode="mode" :label="label" :drill="drill" @trend="$emit('trend',$event)"/>
  <div class="scroll" :tabindex="sessions ? undefined : 0" :aria-label="sessions ? undefined : title" :role="sessions ? undefined : 'region'">
    <table class="metrics" :class="[mode, {session:sessions}]" :aria-label="title">
      <thead>
        <tr>
          <th scope="col">{{ t.bucket }}</th>
          <th v-for="col in sortable" :key="col.key" scope="col" :aria-sort="order(col.key)">
            <template v-if="sessions">{{ col.label }}</template>
            <button v-else :aria-label="words.changeSort + ' · ' + col.label" @click="toggle(col.key)">
              {{ col.label }}<component :is="sort !== col.key ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="12"/>
            </button>
          </th>
          <th v-if="!sessions && mode === 'tokens'" scope="col">{{ words.share }}</th>
          <th v-for="key in tokenKeys" :key="key" class="token" scope="col">{{ t.tokens[key] }}</th>
          <template v-if="mode === 'cache'">
            <th scope="col">{{ words.hits }}</th>
            <th scope="col">{{ words.eligible }}</th>
            <th scope="col">{{ words.coverage }}</th>
          </template>
          <th v-for="key in speeds" :key="key" class="perf" scope="col" :aria-sort="order(key)">
            <template v-if="sessions">{{ t.perf[key] }}</template>
            <button v-else :aria-label="words.changeSort + ' · ' + t.perf[key]" @click="toggle(key)">
              {{ t.perf[key] }}<component :is="sort !== key ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="12"/>
            </button>
          </th>
          <th class="perf" scope="col">{{ t.unavailableSpeed }}</th>
          <th v-if="!sessions" scope="col">{{ ui.t.sessions }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="item in items" :key="item.row.bucket ?? ''">
          <th scope="row" :title="label(item.row)">{{ label(item.row) }}</th>
          <td :data-name="t.requests">{{ display(item.row.requests) }}</td>
          <td :data-name="ui.t.layout.tokens" :title="item.row.complete_tokens < item.row.requests ? words.partial : undefined">
            <strong>{{ display(item.total) }}</strong>
          </td>
          <td v-if="mode === 'cache'" :data-name="words.hitRate">{{ percent(item.hitRate) }}</td>
          <td v-if="!sessions && mode === 'tokens'">
            {{ percent(ratio(item.total, total)) }}
            <i v-if="total && item.total !== null" :style="{width:100 * item.total / total + '%'}"/>
          </td>
          <td v-for="key in tokenKeys" :key="key" class="token" :data-name="t.tokens[key]" :data-metric="key">{{ display(item.row[key]) }}</td>
          <template v-if="mode === 'cache'">
            <td :data-name="words.hits">{{ display(item.row.cache_hits) }}</td>
            <td :data-name="words.eligible">{{ display(item.row.cache_input) }}</td>
            <td :data-name="words.coverage">{{ display(item.row.cache_samples) }} / {{ display(item.row.requests) }}</td>
          </template>
          <td v-for="key in speeds" :key="key" class="perf" :data-name="t.perf[key]">
            <span><span :data-metric="key">{{ display(item.row[key]) }}</span>
              <small>{{ display(item.row[samples[key]]) }} {{ words.samples }}</small></span>
          </td>
          <td class="perf" :data-name="t.unavailableSpeed">{{ display(item.row.unavailable) }}</td>
          <td v-if="!sessions"><RouterLink v-drill="'detail'" :to="drill(item.row)">{{ t.openSessions }}<ChevronRight :size="13" aria-hidden="true"/></RouterLink></td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.metrics-switch { justify-content:space-between; gap:10px; margin:18px 0 6px }
.metrics-switch h2 { margin:0; font-size:var(--body); font-weight:600; color:var(--ink) }
.metric-note { display:block; margin:6px 0 10px; line-height:1.6 }
.cache-overview { display:flex; flex-wrap:wrap; gap:6px 24px; padding-block:6px 14px; color:var(--quiet); font-size:var(--meta) }
.cache-overview strong { margin-left:6px; color:var(--ink); font-weight:600 }
.cache-overview span:first-child strong { color:var(--accent) }
.scroll { overflow:auto }
.metrics { width:100%; border-collapse:collapse; font-size:var(--meta); font-variant-numeric:tabular-nums }
.metrics :is(td,th) { text-align:right; padding:10px 8px; border-bottom:1px solid var(--line) }
.metrics th:first-child { text-align:left }
.metrics thead th { min-width:68px; background:var(--panel); color:var(--quiet); font-size:var(--small); font-weight:500; line-height:1.4; overflow-wrap:normal }
.metrics thead button { min-height:24px; font:inherit; padding:0; color:inherit; border:none; text-align:right; justify-content:flex-end; gap:4px }
.metrics thead .perf { min-width:116px }
.metrics thead .perf:last-of-type { min-width:86px }
.metrics thead th:nth-child(3) { min-width:98px }
.metrics thead button { text-wrap:balance }
.metrics thead th[aria-sort] { color:var(--accent) }
.metrics tbody th { min-width:144px; max-width:240px; overflow-wrap:anywhere; font-weight:500 }
.metrics tbody tr:is(:hover,:focus-within) { background:var(--panel) }
.metrics a { display:inline-flex; align-items:center; gap:3px }
.metrics td { white-space:nowrap }
.metrics td strong { font-weight:600 }
.metrics td i { display:block; height:3px; margin:3px 0 0 auto; background:var(--solid); border-radius:3px }
.metrics small { display:block }
.metrics:not(.performance) .perf,.metrics:not(.tokens) .token { display:none }
.session :is(tbody,tr) { display:block }
.session thead,.session tbody th { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%) }
.session td { display:flex; justify-content:space-between; gap:12px; white-space:normal }
.session td::before { content:attr(data-name); text-align:left; color:var(--quiet) }
@media(max-width:960px) {
  .metrics :is(td,th) { padding:8px 6px }
}
</style>
