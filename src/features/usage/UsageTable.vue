<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { RouteLocationRaw } from 'vue-router'
import { ArrowDown, ArrowUp, ArrowUpDown, ChevronRight, Info } from 'lucide-vue-next'
import { CollapsibleContent, CollapsibleRoot, CollapsibleTrigger } from 'reka-ui'
import type { UsageGroup_Serialize as Group } from '../../generated/bindings'
import MetricSwitch from './MetricSwitch.vue'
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
  selected?: string
  ranking?: 'Model' | 'Agent' | 'Project'
}>()
defineEmits<{trend:[row:Group]; backToTrend:[]}>()
const ui = usePreferences()
const t = computed(() => ui.t.usageUi)
const words = computed(() => ui.t.insights)
const mode = defineModel<'tokens' | 'cache' | 'performance'>({required:true})
const perf = computed(() => ui.t.performance)
const requestView = ref(false)
const hasTurns = computed(() => props.rows.some(r => r.turn_samples > 0))
const turns = computed(() => mode.value === 'performance' && hasTurns.value && !requestView.value)
const noTiming = computed(() => mode.value === 'performance' && !turns.value &&
  !props.rows.some(r => r.measured_samples || r.estimated_samples || r.ttft_samples || r.duration_samples))
const note = computed(() => mode.value === 'tokens' ? t.value.reasoningNote : mode.value === 'cache' ? words.value.cacheHelp : turns.value ? perf.value.turnHelp : words.value.speedHelp)
const tokenKeys = [...tokenParts, 'reasoning'] as const
const samples = {
  avg_turn_ms:'turn_samples', avg_turn_ttft_ms:'turn_ttft_samples', turn_tps:'turn_samples',
  measured_tps: 'measured_samples', estimated_tps: 'estimated_samples',
  avg_ttft_ms: 'ttft_samples', avg_request_ms: 'duration_samples',
} as const
const speeds = computed(() => turns.value
  ? ['avg_turn_ttft_ms','avg_turn_ms','turn_tps'] as const
  : ['measured_tps','estimated_tps','avg_ttft_ms','avg_request_ms'] as const)
type SortKey = 'total' | 'requests' | 'hitRate' | 'turn_samples' | typeof speeds.value[number]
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
  if (!key || props.sessions) return props.selected ? entries.reverse() : entries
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
watch(turns, () => { sort.value = undefined })
function toggle(key: SortKey) {
  ascending.value = sort.value === key && !ascending.value
  sort.value = key
}
function order(key: SortKey) {
  return sort.value === key ? ascending.value ? 'ascending' : 'descending' : undefined
}
// Keep the chosen period in the table viewport without moving the chart or focus.
const scroller = ref<HTMLElement>()
watch([scroller, () => props.selected, mode], ([pane, selected]) => {
  if (!pane || !selected) return
  const row = pane.querySelector('tr[aria-current]')?.getBoundingClientRect()
  if (!row) return
  const top = pane.querySelector('thead th')!.getBoundingClientRect().bottom
  const bottom = pane.getBoundingClientRect().top + pane.clientHeight
  if (row.top < top) pane.scrollTop += row.top - top
  else if (row.bottom > bottom) pane.scrollTop += row.bottom - bottom
}, { flush:'post' })
function change(value: typeof mode.value) {
  mode.value = value
  sort.value = undefined
}
const sortable = computed(() => [
  { key:'requests', label:mode.value === 'performance' ? ui.t.performance.records : t.value.requests },
  { key:'total', label:ui.t.layout.tokens },
  ...(turns.value ? [{key:'turn_samples' as const,label:perf.value.turnCount}] : []),
  ...(mode.value === 'cache' ? [{key:'hitRate' as const,label:words.value.hitRate}] : []),
] as const satisfies readonly {key:SortKey;label:string}[])
</script>

<template>
  <CollapsibleRoot v-if="!sessions" class="heading-line metrics-switch">
    <h2>{{ ranking ? title : words.details }}</h2>
    <small v-if="mode === 'tokens'" class="inline-note">{{ note }}</small>
    <template v-else>
      <CollapsibleTrigger class="metric-info"><Info :size="14" aria-hidden="true"/>{{ words.metricHelp }}</CollapsibleTrigger>
      <CollapsibleContent class="metric-help"><small>{{ note }}</small></CollapsibleContent>
    </template>
    <button v-if="selected" class="back-to-trend" @click="$emit('backToTrend')">
      <ArrowUp :size="14" aria-hidden="true"/>{{ words.backToTrend }}
    </button>
    <MetricSwitch :model-value="mode" @update:model-value="change"/>
  </CollapsibleRoot>
  <small v-else class="metric-note">{{ note }}</small>
  <div v-if="mode === 'cache' && !sessions" class="cache-overview">
    <span>{{ words.hitRate }} <strong>{{ percent(aggregate.rate) }}</strong></span>
    <span>{{ words.hits }} <strong>{{ display(aggregate.hits) }}</strong></span>
    <span>{{ words.eligible }} <strong>{{ display(aggregate.input) }}</strong></span>
    <span>{{ words.coverage }} <strong>{{ display(aggregate.samples) }} / {{ display(sumKnown(rows.map(r => r.requests))) }}</strong></span>
  </div>
  <div v-if="mode === 'performance' && (hasTurns || noTiming)" class="timing-line">
    <div v-if="hasTurns" class="segmented" role="group" :aria-label="perf.basis">
      <button :aria-pressed="turns" @click="requestView = false">{{ perf.turns }}</button>
      <button :aria-pressed="!turns" @click="requestView = true">{{ perf.requests }}</button>
    </div>
    <small v-if="turns && !sessions">{{ perf.turnHint }}</small>
    <small v-else-if="noTiming">{{ perf.noRequest }}</small>
  </div>
  <UsageRanking v-if="ranking && !noTiming" :turns="turns" :rows="rows" :dimension="ranking" :mode="mode" :label="label" :drill="drill" @trend="$emit('trend',$event)"/>
  <div ref="scroller" class="scroll" :tabindex="sessions ? undefined : 0" :aria-label="sessions ? undefined : title" :role="sessions ? undefined : 'region'">
    <table class="metrics" :class="[mode, {session:sessions, turns, emptyTiming:noTiming}]" :aria-label="title">
      <thead>
        <tr>
          <th scope="col">{{ t.bucket }}</th>
          <th v-for="col in sortable" :key="col.key" scope="col" :aria-sort="order(col.key)">
            <template v-if="sessions">{{ col.label }}</template>
            <button v-else :aria-label="words.changeSort + ' · ' + col.label" @click="toggle(col.key)">
              {{ col.label }}<component :is="sort !== col.key ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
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
              {{ t.perf[key] }}<component :is="sort !== key ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
            </button>
          </th>
          <th v-if="!turns" class="perf" scope="col">{{ ui.t.performance.unavailable }}</th>
          <th v-if="!turns" class="perf" scope="col">{{ ui.t.performance.coverage }}</th>
          <th v-if="!sessions" scope="col">{{ ui.t.sessions }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="item in items" :key="item.row.bucket ?? ''" :aria-current="selected === item.row.bucket ? 'true' : undefined">
          <th scope="row" :title="label(item.row)">{{ label(item.row) }}</th>
          <td :data-name="mode === 'performance' ? ui.t.performance.records : t.requests">{{ display(item.row.requests) }}</td>
          <td :data-name="ui.t.layout.tokens" :title="item.row.complete_tokens < item.row.requests ? words.partial : undefined">
            <strong>{{ display(item.total) }}</strong>
          </td>
          <td v-if="turns" :data-name="perf.turnCount">{{ display(item.row.turn_samples) }}</td>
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
            <span v-if="turns && !item.row.turn_samples" class="missing">{{ key === 'avg_turn_ttft_ms' ? perf.noTurn : '—' }}</span>
            <span v-else><span :data-metric="key">{{ display(key === 'avg_turn_ms' && item.row.avg_turn_ms !== null ? item.row.avg_turn_ms / 1000 : item.row[key]) }}</span>
              <small v-if="!turns || key === 'avg_turn_ttft_ms' && item.row.turn_ttft_samples !== item.row.turn_samples">{{ display(item.row[samples[key]]) }} {{ turns ? perf.turnUnit : words.samples }}</small></span>
          </td>
          <td v-if="!turns" class="perf" :data-name="ui.t.performance.unavailable">{{ display(item.row.unavailable) }}</td>
          <td v-if="!turns" class="perf" :data-name="ui.t.performance.coverage">
            {{ item.row.requests ? percent(ratio(item.row.measured_samples, item.row.requests)) : t.unavailable }}
            <small v-if="item.row.requests">{{ display(item.row.measured_samples) }} / {{ display(item.row.requests) }}</small>
          </td>
          <td v-if="!sessions"><RouterLink v-drill="'detail'" :to="drill(item.row)">{{ t.openSessions }}<ChevronRight :size="13" aria-hidden="true"/></RouterLink></td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.metrics-switch { gap:6px 10px; margin:12px 0 8px }
.metrics-switch h2 { margin:0; font-size:var(--body); font-weight:600; color:var(--ink) }
.metrics-switch .segmented { margin-inline-start:auto }
.metric-info, .back-to-trend { min-height:26px; padding:3px 6px; font-size:var(--small); color:var(--quiet); border-color:transparent; background:transparent }
.metric-help { order:1; flex-basis:100%; line-height:1.6 }
@media (min-height:761px) { .back-to-trend { display:none } }
.metric-note { display:block; margin:6px 0 10px; line-height:1.6 }
.timing-line { display:flex; align-items:center; flex-wrap:wrap; gap:6px 14px; margin:0 0 8px; font-size:var(--meta) }
.timing-line small, .missing { color:var(--quiet); font-size:var(--small) }
.cache-overview { display:flex; flex-wrap:wrap; gap:6px 24px; padding-block:6px 14px; color:var(--quiet); font-size:var(--meta) }
.cache-overview strong { margin-left:6px; color:var(--ink); font-weight:600 }
.cache-overview span:first-child strong { color:var(--accent) }
.scroll { overflow:auto; max-height: clamp(260px, 54vh, 680px); scroll-padding-top: 56px }
.scroll:has(.session) { max-height: none; overflow: visible }
.metrics:not(.session) tr > th:first-child { position: sticky; left: 0; background: var(--surface); box-shadow: 1px 0 var(--line) }
.metrics:not(.session) thead tr > th:first-child { z-index: 2; background: var(--panel) }
.metrics:not(.session) tbody tr:is(:hover,:focus-within) th:first-child { background: var(--panel) }
.metrics { width:100%; border-collapse:separate; border-spacing:0; font-size:var(--meta); font-variant-numeric:tabular-nums }
.metrics :is(td, th) { text-align: right; padding: 8px 10px; border-bottom: 1px solid var(--line) }
.metrics th:first-child { text-align: left }
.metrics thead th { position: sticky; top: 0; z-index: 1; min-width: 68px; background: var(--panel); color: var(--quiet); font-size: var(--small); font-weight: 500; line-height: 1.4; overflow-wrap: normal }
.metrics thead button { min-height: 24px; font: inherit; padding: 0; color: inherit; border: none; background: transparent; text-align: right; justify-content: flex-end; gap: 4px }
.metrics thead .perf { min-width:116px }
.metrics thead .perf:last-of-type { min-width:86px }
.metrics thead th:nth-child(3) { min-width:98px }
.metrics thead button { text-wrap:balance }
.metrics thead button:hover { color:var(--ink) }
.metrics thead th[aria-sort] { color:var(--accent) }
.metrics tbody th { min-width:144px; max-width:240px; overflow-wrap:anywhere; font-weight:500 }
.metrics tbody tr:is(:hover,:focus-within) { background:var(--panel) }
.metrics:not(.session) tbody tr[aria-current=true],
.metrics:not(.session) tbody tr[aria-current=true] th:first-child { background:color-mix(in srgb,var(--active) 60%,var(--surface)) }
.metrics tbody tr[aria-current=true] th:first-child { color:var(--accent); font-weight:600 }
.metrics a { display:inline-flex; align-items:center; gap:3px }
.metrics td { white-space:nowrap }
.metrics td strong { font-weight:600 }
.metrics td i { display:block; height:3px; margin:3px 0 0 auto; background:var(--solid); border-radius:3px }
.metrics small { display:block }
.metrics.emptyTiming .perf,.metrics:not(.performance) .perf,.metrics:not(.tokens) .token { display:none }
.session, .session :is(tbody,tr) { display:block; position:relative }
.session thead,.session tbody th { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%) }
.session td { display:flex; align-items:baseline; padding:6px 4px; justify-content:space-between; gap:12px; white-space:normal }
.session td > span { min-width:0 }
.session td::before { content:attr(data-name); text-align:left; color:var(--quiet) }
@media(max-width:960px) {
  .metrics :is(td,th) { padding:8px 6px }
}
@media(max-width:1100px) {
  .metrics.turns tbody th { min-width:96px }
  .metrics.turns thead .perf { min-width:90px }
  .metrics.turns thead th:nth-child(3) { min-width:76px }
  .metrics.turns :is(td,th) { padding-inline:4px }
  .metrics.turns a { white-space:normal; text-wrap:balance }
  .metrics.turns a svg { display:none }
}
</style>
