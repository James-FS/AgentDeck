<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import type { RouteLocationRaw } from 'vue-router'
import { ArrowDown, ArrowUp, ArrowUpDown, ChartNoAxesCombined, Check, ChevronDown, ChevronRight, Copy, Info } from 'lucide-vue-next'
import { CollapsibleContent, CollapsibleRoot, CollapsibleTrigger } from 'reka-ui'
import type { UsageGroup_Serialize as Group } from '../../generated/bindings'
import MetricSwitch from './MetricSwitch.vue'
import { usePreferences } from '../../app/preferences'
import { clientInstanceKey } from '../../shared/display'
import { summaryTokens, tokenParts } from '../overview/useSummary'
import { percent, ratio, rowExpandKey, sumKnown, useInsightView, vDrill } from './insights'

const props = defineProps<{
  rows: Group[]
  label: (row: Group) => string
  drill: (row: Group) => RouteLocationRaw
  title: string
  selected?: string
  ranking?: 'Model' | 'Agent' | 'Project' | 'Client'
  clientInstances?: Group[]
  hideSwitch?: boolean
}>()
defineEmits<{ trend: [row: Group]; backToTrend: [] }>()
const ui = usePreferences()
const t = computed(() => ui.t.usageUi)
const words = computed(() => ui.t.insights)
const perf = computed(() => ui.t.performance)
const mode = defineModel<'tokens' | 'cache' | 'performance'>({ required: true })
const viewState = useInsightView()
const { estimated } = storeToRefs(viewState)
const { performanceRequests:requestView } = storeToRefs(viewState)
const hasTurns = computed(() => props.rows.some(r => r.turn_samples > 0))
const turns = computed(() => mode.value === 'performance' && hasTurns.value && !requestView.value)
const noTiming = computed(() => mode.value === 'performance' && !turns.value &&
  !props.rows.some(r => r.measured_samples || r.estimated_samples || r.ttft_samples || r.duration_samples))
const note = computed(() => mode.value === 'tokens' ? t.value.reasoningNote : mode.value === 'cache' ? words.value.cacheHelp : turns.value ? perf.value.turnHelp : words.value.speedHelp)
const tokenKeys = [...tokenParts, 'reasoning'] as const
const samples = {
  avg_turn_ms: 'turn_samples', avg_turn_ttft_ms: 'turn_ttft_samples', turn_tps: 'turn_samples',
  measured_tps: 'measured_samples', estimated_tps: 'estimated_samples',
  avg_ttft_ms: 'ttft_samples', avg_request_ms: 'duration_samples',
} as const
const speeds = computed(() => turns.value
  ? ['avg_turn_ttft_ms', 'avg_turn_ms', 'turn_tps'] as const
  : ['measured_tps', 'estimated_tps', 'avg_ttft_ms', 'avg_request_ms'] as const)

type SortKey = 'total' | 'requests' | 'hitRate' | 'turn_samples'
  | 'avg_turn_ttft_ms' | 'avg_turn_ms' | 'turn_tps'
  | 'measured_tps' | 'estimated_tps' | 'avg_ttft_ms' | 'avg_request_ms'

const allSortKeys = new Set<string>([
  'total', 'requests', 'hitRate', 'turn_samples',
  'avg_turn_ttft_ms', 'avg_turn_ms', 'turn_tps',
  'measured_tps', 'estimated_tps', 'avg_ttft_ms', 'avg_request_ms',
])

const defaultSortKey = computed<SortKey | undefined>(() => {
  if (!props.ranking) return undefined
  if (mode.value === 'tokens') return 'total'
  if (mode.value === 'cache') return 'hitRate'
  if (turns.value) return 'turn_tps'
  return estimated.value ? 'estimated_tps' : 'measured_tps'
})

const validSortKeys = computed<Set<string>>(() => {
  const keys = new Set<string>(['total', 'requests'])
  if (mode.value === 'cache') keys.add('hitRate')
  if (mode.value === 'performance') {
    if (turns.value) keys.add('turn_samples')
    for (const key of speeds.value) keys.add(key)
  }
  return keys
})

const activeSort = computed<SortKey | undefined>(() => {
  const saved = viewState.analyticsSortKey
  if (saved && allSortKeys.has(saved) && validSortKeys.value.has(saved)) return saved as SortKey
  return defaultSortKey.value
})

const ascending = computed(() => {
  const saved = viewState.analyticsSortKey
  if (saved && allSortKeys.has(saved) && validSortKeys.value.has(saved)) return viewState.analyticsSortAsc
  return false
})

const number = computed(() => new Intl.NumberFormat(ui.locale, { maximumFractionDigits: 3 }))
const exactNumber = computed(() => new Intl.NumberFormat(ui.locale, { maximumFractionDigits: 0 }))
const total = computed(() => sumKnown(props.rows.map(summaryTokens)))

function entry(row:Group, child=false, count=0){
  return {
    row, child, count,
    key: props.ranking==='Client' ? (child?'instance:':'client:')+rowExpandKey(row.bucket) : rowExpandKey(row.bucket),
    total:summaryTokens(row), hitRate:ratio(row.cache_hits,row.cache_input),
  }
}
type Entry=ReturnType<typeof entry>
function sortEntries(entries:Entry[]){
  const key=activeSort.value
  if(!key)return props.selected?entries.reverse():entries
  const value=(item:Entry)=>key==='total'||key==='hitRate'?item[key]:item.row[key]
  return entries.sort((a,b)=>{
    const x=value(a),y=value(b)
    if(x===null)return y===null?0:1
    if(y===null)return -1
    if(x===y)return (b.total??-1)-(a.total??-1)
    return ascending.value?x-y:y-x
  })
}
const instancesByClient=computed(()=>{
  const map=new Map<string,Group[]>()
  for(const row of props.clientInstances??[]){
    const {family}=clientInstanceKey(row.bucket!)
    const peers=map.get(family)??[]
    peers.push(row);map.set(family,peers)
  }
  return map
})
const items=computed(()=>{
  const count=(row:Group)=>props.ranking==='Client'?(instancesByClient.value.get(row.bucket!)?.length??0):0
  const parents=sortEntries(props.rows.map(row=>entry(row,false,count(row))))
  if(props.ranking!=='Client')return parents
  return parents.flatMap(item=>item.count>1&&isExpanded(item.key)
    ? [item,...sortEntries(instancesByClient.value.get(item.row.bucket!)!.map(row=>entry(row,true)))]
    : [item])
})

const maxSpeed = computed(() => {
  const field = turns.value ? 'turn_tps' : estimated.value ? 'estimated_tps' : 'measured_tps'
  return [...props.rows,...(props.clientInstances??[])].reduce((max,row)=>Math.max(max,row[field]??0),0)
})

function display(value: number | null) {
  return value === null ? t.value.unavailable : number.value.format(value)
}
function displayExact(value: number | null) {
  return value === null ? t.value.unavailable : exactNumber.value.format(value)
}
function toggle(key: SortKey) {
  const current = activeSort.value
  const nextAsc = current === key ? !ascending.value : false
  viewState.analyticsSortKey = key
  viewState.analyticsSortAsc = nextAsc
}
function order(key: SortKey) {
  return activeSort.value === key ? (ascending.value ? 'ascending' : 'descending') : undefined
}
function change(value: typeof mode.value) {
  mode.value = value
  viewState.analyticsSortKey = ''
  viewState.analyticsSortAsc = false
}
function isExpanded(rowKey: string) {
  return viewState.analyticsExpanded.includes(rowKey)
}
function toggleExpand(rowKey: string) {
  const current = viewState.analyticsExpanded
  if (current.includes(rowKey)) {
    viewState.analyticsExpanded = current.filter(k => k !== rowKey)
  } else {
    viewState.analyticsExpanded = [...current, rowKey]
  }
}

const copiedKey = ref('')
let copiedTimer: number | undefined
async function copyValue(rowKey: string, value: number | null) {
  if (value === null) return
  try {
    await navigator.clipboard.writeText(String(value))
    copiedKey.value = rowKey
    window.clearTimeout(copiedTimer)
    copiedTimer = window.setTimeout(() => { copiedKey.value = '' }, 1600)
  } catch {
    copiedKey.value = ''
  }
}

function speedBarWidth(row: Group, field: 'turn_tps' | 'measured_tps' | 'estimated_tps') {
  const value = row[field]
  if (value === null || !maxSpeed.value) return 0
  return Math.max(0, Math.min(100, (value / maxSpeed.value) * 100))
}

function cacheReadShare(row: Group) {
  return ratio(row.cache_read, summaryTokens(row))
}

watch(turns, () => {
  if (mode.value === 'performance') {
    viewState.analyticsSortKey = ''
    viewState.analyticsSortAsc = false
  }
})

// Keep the chosen period in the table viewport without moving the chart or focus.
const scroller = ref<HTMLElement>()
const restoreTableScroll=viewState.returning
onMounted(()=>{if(restoreTableScroll&&scroller.value)scroller.value.scrollTop=viewState.analyticsTableScrollTop})
function saveTableScroll(){if(scroller.value)viewState.analyticsTableScrollTop=scroller.value.scrollTop}
watch([scroller, () => props.selected, mode], ([pane, selected]) => {
  if (!pane || !selected) return
  const row = pane.querySelector('tr[aria-current]')?.getBoundingClientRect()
  if (!row) return
  const top = pane.querySelector('thead th')!.getBoundingClientRect().bottom
  const bottom = pane.getBoundingClientRect().top + pane.clientHeight
  if (row.top < top) pane.scrollTop += row.top - top
  else if (row.bottom > bottom) pane.scrollTop += row.bottom - bottom
}, { flush: 'post' })

const distColCount = computed(() => {
  if (mode.value === 'tokens') return 5
  if (mode.value === 'cache') return 5
  return turns.value ? 6 : 6
})

const sortable = computed(() => [
  { key: 'requests', label: mode.value === 'performance' ? ui.t.performance.records : t.value.requests },
  { key: 'total', label: ui.t.layout.tokens },
  ...(turns.value ? [{ key: 'turn_samples' as const, label: perf.value.turnCount }] : []),
  ...(mode.value === 'cache' ? [{ key: 'hitRate' as const, label: words.value.hitRate }] : []),
] as const satisfies readonly { key: SortKey; label: string }[])
</script>

<template>
  <CollapsibleRoot v-if="!hideSwitch || mode !== 'tokens' || selected" class="heading-line metrics-switch">
    <h2 v-if="!hideSwitch || !ranking">{{ ranking ? title : words.details }}</h2>
    <small v-if="!hideSwitch && mode === 'tokens'" class="inline-note">{{ note }}</small>
    <template v-else-if="mode !== 'tokens'">
      <CollapsibleTrigger class="metric-info"><Info :size="14" aria-hidden="true"/>{{ words.metricHelp }}</CollapsibleTrigger>
      <CollapsibleContent class="metric-help"><small>{{ note }}</small></CollapsibleContent>
    </template>
    <button v-if="selected" class="back-to-trend" @click="$emit('backToTrend')">
      <ArrowUp :size="14" aria-hidden="true"/>{{ words.backToTrend }}
    </button>
    <MetricSwitch v-if="!hideSwitch" :model-value="mode" @update:model-value="change"/>
  </CollapsibleRoot>

  <div v-if="mode === 'performance' && (hasTurns || noTiming || ranking)" class="timing-line">
    <div v-if="hasTurns" class="segmented" role="group" :aria-label="perf.basis">
      <button :aria-pressed="turns" @click="requestView = false">{{ perf.turns }}</button>
      <button :aria-pressed="!turns" @click="requestView = true">{{ perf.requests }}</button>
    </div>
    <div v-if="ranking && !turns && !noTiming" class="segmented pair">
      <button :aria-pressed="!estimated" @click="estimated = false; toggle('measured_tps')">{{ words.measured }}</button>
      <button :aria-pressed="estimated" @click="estimated = true; toggle('estimated_tps')">{{ words.estimated }}</button>
    </div>
    <small v-if="turns">{{ perf.turnHint }}</small>
    <small v-else-if="noTiming">{{ perf.noRequest }}</small>
  </div>

  <!-- Unified sortable comparison table for Distribution (Model / Agent / Project) -->
  <div v-if="ranking" ref="scroller" class="scroll" tabindex="0" @scroll.passive="saveTableScroll" :aria-label="title" role="region">
    <table class="metrics comparison" :class="[mode, { turns, emptyTiming: noTiming }]" :aria-label="title">
      <thead>
        <tr>
          <th scope="col">{{ t.bucket }}</th>
          <template v-if="mode === 'tokens'">
            <th scope="col" :aria-sort="order('total')">
              <button :aria-label="words.changeSort + ' · ' + ui.t.layout.tokens" @click="toggle('total')">
                {{ ui.t.layout.tokens }}<component :is="activeSort !== 'total' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col" class="share-col">{{ ranking==='Client'?words.observedScope:words.shareOfTotal }}</th>
            <th scope="col" :aria-sort="order('requests')">
              <button :aria-label="words.changeSort + ' · ' + t.requests" @click="toggle('requests')">
                {{ t.requests }}<component :is="activeSort !== 'requests' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
          </template>
          <template v-else-if="mode === 'cache'">
            <th scope="col" :aria-sort="order('hitRate')">
              <button :aria-label="words.changeSort + ' · ' + words.hitRate" @click="toggle('hitRate')">
                {{ words.hitRate }}<component :is="activeSort !== 'hitRate' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col">{{ words.hits }} / {{ words.eligible }}</th>
            <th scope="col" :aria-sort="order('requests')">
              <button :aria-label="words.changeSort + ' · ' + words.coverage" @click="toggle('requests')">
                {{ words.coverage }}<component :is="activeSort !== 'requests' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
          </template>
          <template v-else-if="turns">
            <th scope="col" class="perf" :aria-sort="order('turn_tps')">
              <button :aria-label="words.changeSort + ' · ' + t.perf.turn_tps" @click="toggle('turn_tps')">
                {{ t.perf.turn_tps }}<component :is="activeSort !== 'turn_tps' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col" class="perf" :aria-sort="order('avg_turn_ttft_ms')">
              <button :aria-label="words.changeSort + ' · ' + t.perf.avg_turn_ttft_ms" @click="toggle('avg_turn_ttft_ms')">
                {{ t.perf.avg_turn_ttft_ms }}<component :is="activeSort !== 'avg_turn_ttft_ms' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col" class="perf" :aria-sort="order('avg_turn_ms')">
              <button :aria-label="words.changeSort + ' · ' + t.perf.avg_turn_ms" @click="toggle('avg_turn_ms')">
                {{ t.perf.avg_turn_ms }}<component :is="activeSort !== 'avg_turn_ms' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col" :aria-sort="order('turn_samples')">
              <button :aria-label="words.changeSort + ' · ' + perf.turnCount" @click="toggle('turn_samples')">
                {{ perf.turnCount }}<component :is="activeSort !== 'turn_samples' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
          </template>
          <template v-else>
            <th scope="col" class="perf" :aria-sort="order('measured_tps')">
              <button :aria-label="words.changeSort + ' · ' + t.perf.measured_tps" @click="toggle('measured_tps')">
                {{ t.perf.measured_tps }}<component :is="activeSort !== 'measured_tps' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col" class="perf" :aria-sort="order('estimated_tps')">
              <button :aria-label="words.changeSort + ' · ' + t.perf.estimated_tps" @click="toggle('estimated_tps')">
                {{ t.perf.estimated_tps }}<component :is="activeSort !== 'estimated_tps' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col" class="perf" :aria-sort="order('avg_ttft_ms')">
              <button :aria-label="words.changeSort + ' · ' + t.perf.avg_ttft_ms" @click="toggle('avg_ttft_ms')">
                {{ t.perf.avg_ttft_ms }}<component :is="activeSort !== 'avg_ttft_ms' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
            <th scope="col" class="perf" :aria-sort="order('avg_request_ms')">
              <button :aria-label="words.changeSort + ' · ' + t.perf.avg_request_ms" @click="toggle('avg_request_ms')">
                {{ t.perf.avg_request_ms }}<component :is="activeSort !== 'avg_request_ms' ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
              </button>
            </th>
          </template>
          <th scope="col">{{ ui.t.sessions }}</th>
        </tr>
      </thead>
      <tbody>
        <template v-for="item in items" :key="item.key">
          <tr class="summary-row" :class="{ expanded: isExpanded(item.key), 'client-instance':item.child }" :data-family="ranking==='Client'?(item.child?clientInstanceKey(item.row.bucket!).family:item.row.bucket):undefined" :data-instance="item.child?clientInstanceKey(item.row.bucket!).instance:undefined" @click="toggleExpand(item.key)">
            <th scope="row" :title="item.child?clientInstanceKey(item.row.bucket!).instance:ranking==='Client'?item.row.bucket!:label(item.row)">
              <button type="button" class="expand-trigger"
                :aria-expanded="isExpanded(item.key)"
                :aria-label="(isExpanded(item.key) ? words.collapseRow : words.expandRow) + ' · ' + label(item.row)"
                @click.stop="toggleExpand(item.key)">
                <component :is="isExpanded(item.key) ? ChevronDown : ChevronRight" :size="14" aria-hidden="true"/>
                <span class="group-name">{{ label(item.row) }}<small v-if="item.count>1" class="instance-count">{{ words.instanceCount(item.count) }}</small></span>
              </button>
            </th>
            <template v-if="mode === 'tokens'">
              <td :data-name="ui.t.layout.tokens" :title="item.row.complete_tokens < item.row.requests ? words.partial : undefined">
                <strong>{{ displayExact(item.total) }}</strong><small v-if="ranking==='Client' && item.row.complete_tokens < item.row.requests" :title="words.partial">{{ item.row.complete_tokens }}/{{ item.row.requests }} {{ words.partialCount }}</small>
              </td>
              <td class="share-cell" :data-name="words.shareOfTotal">
                <div class="share-meter">
                  <div class="share-track" aria-hidden="true">
                    <i v-if="total && item.total !== null && item.total > 0" :style="{ width: Math.min(100, 100 * item.total / total) + '%' }"/>
                  </div>
                  <span class="share-pct">{{ percent(ratio(item.total, total)) }}</span>
                </div>
              </td>
              <td :data-name="t.requests">{{ display(item.row.requests) }}</td>
            </template>
            <template v-else-if="mode === 'cache'">
              <td :data-name="words.hitRate">
                <div class="share-meter">
                  <div class="share-track" aria-hidden="true">
                    <i v-if="item.hitRate !== null && item.hitRate > 0" :style="{ width: Math.min(100, 100 * item.hitRate) + '%' }"/>
                  </div>
                  <strong>{{ percent(item.hitRate) }}</strong>
                </div>
              </td>
              <td :data-name="words.hits + ' / ' + words.eligible">
                <span v-if="item.row.cache_hits !== null || item.row.cache_input !== null">
                  {{ displayExact(item.row.cache_hits) }} / {{ displayExact(item.row.cache_input) }}
                </span>
                <span v-else class="missing">{{ t.unavailable }}</span>
              </td>
              <td :data-name="words.coverage">{{ display(item.row.cache_samples) }} / {{ display(item.row.requests) }}</td>
            </template>
            <template v-else-if="turns">
              <td class="perf" :data-name="t.perf.turn_tps">
                <div v-if="item.row.turn_samples && item.row.turn_tps !== null" class="share-meter">
                  <div class="share-track" aria-hidden="true">
                    <i :style="{ width: speedBarWidth(item.row, 'turn_tps') + '%' }"/>
                  </div>
                  <strong data-metric="turn_tps">{{ display(item.row.turn_tps) }}</strong>
                </div>
                <span v-else class="missing">—</span>
              </td>
              <td class="perf" :data-name="t.perf.avg_turn_ttft_ms">
                <span v-if="item.row.turn_samples" data-metric="avg_turn_ttft_ms">{{ display(item.row.avg_turn_ttft_ms) }}</span>
                <span v-else class="missing">{{ perf.noTurn }}</span>
                <small v-if="item.row.turn_samples && item.row.turn_ttft_samples !== item.row.turn_samples">{{ display(item.row.turn_ttft_samples) }} {{ perf.turnUnit }}</small>
              </td>
              <td class="perf" :data-name="t.perf.avg_turn_ms">
                <span v-if="item.row.turn_samples && item.row.avg_turn_ms !== null" data-metric="avg_turn_ms">{{ display(item.row.avg_turn_ms / 1000) }}</span>
                <span v-else class="missing">—</span>
              </td>
              <td :data-name="perf.turnCount">{{ display(item.row.turn_samples) }}</td>
            </template>
            <template v-else>
              <td class="perf" :data-name="t.perf.measured_tps">
                <span data-metric="measured_tps">{{ display(item.row.measured_tps) }}</span>
                <small v-if="item.row.measured_samples">{{ display(item.row.measured_samples) }} {{ words.samples }}</small>
              </td>
              <td class="perf" :data-name="t.perf.estimated_tps">
                <span data-metric="estimated_tps">{{ display(item.row.estimated_tps) }}</span>
                <small v-if="item.row.estimated_samples">{{ display(item.row.estimated_samples) }} {{ words.samples }}</small>
              </td>
              <td class="perf" :data-name="t.perf.avg_ttft_ms">
                <span data-metric="avg_ttft_ms">{{ display(item.row.avg_ttft_ms) }}</span>
                <small v-if="item.row.ttft_samples">{{ display(item.row.ttft_samples) }} {{ words.samples }}</small>
              </td>
              <td class="perf" :data-name="t.perf.avg_request_ms">
                <span data-metric="avg_request_ms">{{ display(item.row.avg_request_ms) }}</span>
                <small v-if="item.row.duration_samples">{{ display(item.row.duration_samples) }} {{ words.samples }}</small>
              </td>
            </template>
            <td @click.stop>
              <button v-if="item.count>1&&isExpanded(item.key)" type="button" class="client-trend" :title="words.showGroupTrend.Client" :aria-label="words.showGroupTrend.Client + ' · ' + label(item.row)" @click="$emit('trend',item.row)"><ChartNoAxesCombined :size="14" aria-hidden="true"/></button>
              <RouterLink v-drill="'detail'" :to="drill(item.row)" class="row-action" @click="saveTableScroll">{{ t.openSessions }}<ChevronRight :size="13" aria-hidden="true"/></RouterLink>
            </td>
          </tr>
          <tr v-if="isExpanded(item.key) && item.count<=1" class="detail-row">
            <td :colspan="distColCount">
              <div class="expanded-panel">
                <dl class="detail-inline">
                  <template v-if="mode === 'tokens'">
                    <div v-for="key in tokenKeys" :key="key">
                      <dt>{{ t.tokens[key] }}</dt>
                      <dd :data-metric="key">{{ displayExact(item.row[key]) }}</dd>
                    </div>
                  </template>
                  <template v-else-if="mode === 'cache'">
                    <div>
                      <dt>{{ words.cacheReadShare }}</dt>
                      <dd>{{ percent(cacheReadShare(item.row)) }}</dd>
                    </div>
                    <div>
                      <dt>{{ ui.t.layout.tokens }}</dt>
                      <dd>{{ displayExact(item.total) }}</dd>
                    </div>
                  </template>
                  <template v-else>
                    <div>
                      <dt>{{ perf.coverage }}</dt>
                      <dd>{{ item.row.requests ? percent(ratio(item.row.measured_samples, item.row.requests)) : t.unavailable }} ({{ display(item.row.measured_samples) }} / {{ display(item.row.requests) }})</dd>
                    </div>
                    <div>
                      <dt>{{ words.estimated }}</dt>
                      <dd>{{ display(item.row.estimated_samples) }}</dd>
                    </div>
                    <div>
                      <dt>{{ perf.unavailable }}</dt>
                      <dd>{{ display(item.row.unavailable) }}</dd>
                    </div>
                  </template>
                </dl>
                <div class="expanded-actions">
                  <button v-if="mode === 'tokens' && item.total !== null" type="button" class="copy-btn"
                    :aria-label="words.copyExact + ' · ' + label(item.row)"
                    @click="copyValue(item.key, item.total)">
                    <component :is="copiedKey === item.key ? Check : Copy" :size="12" aria-hidden="true"/>
                    {{ copiedKey === item.key ? words.copied : words.copyExact }}
                  </button>
                  <button type="button" class="trend-btn"
                    :aria-label="words.showGroupTrend[item.child?'ClientInstance':ranking] + ' · ' + label(item.row)"
                    @click="$emit('trend', item.row)">
                    <ChartNoAxesCombined :size="14" aria-hidden="true"/>
                    {{ words.showGroupTrend[item.child?'ClientInstance':ranking] }}
                  </button>
                </div>
              </div>
            </td>
          </tr>
        </template>
      </tbody>
    </table>
  </div>

  <!-- Trend / Heatmap table -->
  <div v-else ref="scroller" class="scroll" tabindex="0" :aria-label="title" role="region">
    <table class="metrics" :class="[mode, { turns, emptyTiming: noTiming }]" :aria-label="title">
      <thead>
        <tr>
          <th scope="col">{{ t.bucket }}</th>
          <th v-for="col in sortable" :key="col.key" scope="col" :aria-sort="order(col.key)">
            <button :aria-label="words.changeSort + ' · ' + col.label" @click="toggle(col.key)">
              {{ col.label }}<component :is="activeSort !== col.key ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
            </button>
          </th>
          <th v-if="mode === 'tokens'" scope="col">{{ words.share }}</th>
          <th v-for="key in tokenKeys" :key="key" class="token" scope="col">{{ t.tokens[key] }}</th>
          <template v-if="mode === 'cache'">
            <th scope="col">{{ words.hits }}</th>
            <th scope="col">{{ words.eligible }}</th>
            <th scope="col">{{ words.coverage }}</th>
          </template>
          <th v-for="key in speeds" :key="key" class="perf" scope="col" :aria-sort="order(key)">
            <button :aria-label="words.changeSort + ' · ' + t.perf[key]" @click="toggle(key)">
              {{ t.perf[key] }}<component :is="activeSort !== key ? ArrowUpDown : ascending ? ArrowUp : ArrowDown" :size="14" aria-hidden="true"/>
            </button>
          </th>
          <th v-if="!turns" class="perf" scope="col">{{ ui.t.performance.unavailable }}</th>
          <th v-if="!turns" class="perf" scope="col">{{ ui.t.performance.coverage }}</th>
          <th scope="col">{{ ui.t.sessions }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="item in items" :key="item.key" :aria-current="selected === item.row.bucket ? 'true' : undefined">
          <th scope="row" :title="label(item.row)">{{ label(item.row) }}</th>
          <td :data-name="mode === 'performance' ? ui.t.performance.records : t.requests">{{ display(item.row.requests) }}</td>
          <td :data-name="ui.t.layout.tokens" :title="item.row.complete_tokens < item.row.requests ? words.partial : undefined">
            <strong>{{ display(item.total) }}</strong>
          </td>
          <td v-if="turns" :data-name="perf.turnCount">{{ display(item.row.turn_samples) }}</td>
          <td v-if="mode === 'cache'" :data-name="words.hitRate">{{ percent(item.hitRate) }}</td>
          <td v-if="mode === 'tokens'">
            {{ percent(ratio(item.total, total)) }}
            <i v-if="total && item.total !== null" :style="{ width: 100 * item.total / total + '%' }"/>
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
          <td><RouterLink v-drill="'detail'" :to="drill(item.row)">{{ t.openSessions }}<ChevronRight :size="13" aria-hidden="true"/></RouterLink></td>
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
.timing-line { display:flex; align-items:center; flex-wrap:wrap; gap:6px 14px; margin:0 0 8px; font-size:var(--meta) }
.timing-line small, .missing { color:var(--quiet); font-size:var(--small) }
.scroll { overflow:auto; max-height: clamp(260px, 56vh, 680px); scroll-padding-top: 56px }
.metrics tr > th:first-child { position: sticky; left: 0; background: var(--surface); box-shadow: 1px 0 var(--line) }
.metrics thead tr > th:first-child { z-index: 2; background: var(--panel) }
.metrics tbody tr.summary-row:is(:hover,:focus-within) th:first-child,
.metrics tbody tr:not(.detail-row):is(:hover,:focus-within) th:first-child { background: var(--panel) }
.metrics { width:100%; border-collapse:separate; border-spacing:0; font-size:var(--meta); font-variant-numeric:tabular-nums }
.metrics :is(td, th) { text-align: right; padding: 8px 10px; border-bottom: 1px solid var(--line) }
.metrics th:first-child { text-align: left }
.metrics thead th { position: sticky; top: 0; z-index: 1; min-width: 68px; background: var(--panel); color: var(--quiet); font-size: var(--small); font-weight: 500; line-height: 1.4; overflow-wrap: normal }
.metrics thead button { min-height: 24px; font: inherit; padding: 0; color: inherit; border: none; background: transparent; text-align: right; justify-content: flex-end; gap: 4px; text-wrap: balance }
.metrics thead .perf { min-width:116px }
.metrics thead .perf:last-of-type { min-width:86px }
.metrics thead .share-col { min-width:160px; text-align:right }
.metrics thead th:nth-child(3) { min-width:98px }
.metrics thead button:hover { color:var(--ink) }
.metrics thead th[aria-sort] { color:var(--accent) }
.metrics tbody th { min-width:144px; max-width:260px; overflow-wrap:anywhere; font-weight:500 }
.metrics tbody tr.summary-row { cursor:pointer }
.client-instance .expand-trigger { padding-inline-start:var(--s-5); font-weight:400 }
.instance-count { color:var(--quiet); font-size:var(--small); font-weight:400 }
.client-trend { min-height:24px; margin-inline-end:var(--s-2); padding:2px; background:transparent; border-color:transparent }

.metrics tbody tr:not(.detail-row):is(:hover,:focus-within) { background:var(--panel) }
.metrics tbody tr.expanded,
.metrics tbody tr.expanded th:first-child { background:var(--panel) }
.metrics tbody tr[aria-current=true],
.metrics tbody tr[aria-current=true] th:first-child { background:color-mix(in srgb,var(--active) 60%,var(--surface)) }
.metrics tbody tr[aria-current=true] th:first-child { color:var(--accent); font-weight:600 }
.metrics a { display:inline-flex; align-items:center; gap:3px; white-space:nowrap }
.metrics td { white-space:nowrap }
.metrics td strong { font-weight:600 }
.metrics td i { display:block; height:3px; margin:3px 0 0 auto; background:var(--plot); border-radius:var(--r-bar) }
.metrics small { display:block }

/* Comparison table inline share bar & expand trigger */
.expand-trigger { display:flex; align-items:center; justify-content:flex-start; gap:6px; width:100%; min-height:24px; padding:0; border:0; background:transparent; color:inherit; font:inherit; text-align:left }
.expand-trigger:hover { color:var(--accent) }
.expand-trigger svg { flex:none; color:var(--quiet) }
.group-name { min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
.share-meter { display:flex; align-items:center; gap:10px; justify-content:flex-end }
.share-track { flex:1; min-width:56px; max-width:220px; height:5px; background:var(--track); border-radius:var(--r-bar); overflow:hidden }
.metrics .share-track i { display:block; height:100%; margin:0; background:var(--plot); border-radius:inherit }
.share-pct { min-width:46px; text-align:right; font-variant-numeric:tabular-nums; color:var(--ink) }

/* Expanded progressive disclosure strip */
.detail-row > td { text-align:left; white-space:normal; padding:0; background:color-mix(in srgb, var(--panel) 70%, var(--surface)) }
.expanded-panel { padding:10px 14px 10px 30px; display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:8px 20px }
.detail-inline { display:flex; flex-wrap:wrap; align-items:baseline; gap:6px 20px; margin:0 }
.detail-inline div { display:inline-flex; align-items:baseline; gap:6px }
.detail-inline dt { font-size:var(--small); color:var(--quiet) }
.detail-inline dd { margin:0; font-size:var(--meta); font-weight:600; color:var(--ink); font-variant-numeric:tabular-nums }
.copy-btn, .trend-btn { display:inline-flex; align-items:center; gap:4px; min-height:26px; padding:2px 8px; font-size:var(--small); border:1px solid var(--line); border-radius:var(--r-sm); background:var(--surface); color:var(--ink) }
.copy-btn:hover, .trend-btn:hover { background:var(--hover); border-color:var(--line-strong) }
.expanded-actions { display:flex; align-items:center; flex-wrap:wrap; gap:8px }

.metrics.emptyTiming .perf,.metrics:not(.performance) .perf,.metrics:not(.tokens) .token { display:none }
@media(max-width:960px) {
  .metrics :is(td,th) { padding:8px 6px }
  .expanded-panel { padding-left:14px }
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
