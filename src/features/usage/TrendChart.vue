<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { RouteLocationRaw } from 'vue-router'
import { usePreferences } from '../../app/preferences'
import { commands, type UsageQuery_Deserialize as Query, type ModelBucket_Serialize as ModelBucket, type UsageGroup_Serialize as Group } from '../../generated/bindings'
import { tokenParts, summaryTokens } from '../overview/useSummary'
import { chartModes, modelSeries, percent, periodLabel, seriesColor, ratio, useInsightView, vDrill } from './insights'

const emit = defineEmits<{ legend: [names: string[]] }>()
const selected = defineModel<string>('selected')
const props = defineProps<{
  rows: Group[]
  query: Query
  dates: string[]
  target: (row: Group) => RouteLocationRaw
  title: string
  current?: string
}>()
const ui = usePreferences()
const t = computed(() => ui.t.insights)
const viewState = useInsightView()
const section = props.current ? 'overview' : 'analytics'
const mode = computed({
  get: () => viewState[section],
  set: (choice: typeof chartModes[number]) => { viewState[section] = choice },
})
const mix = ref<ModelBucket[]>([])
const loading = ref(false)
const error = ref('')
const cacheOnly = computed(() => mode.value === 'cacheTrend')
const layer = computed(() => modelSeries(mix.value))
watch(layer, value => emit('legend', value.series))
function seriesName(id: string) {
  return id === '*' ? t.value.others : id || t.value.unknown
}
watch([mode, () => props.query, () => props.rows], async ([view,query],_,onCleanup) => {
  error.value = ''
  loading.value = view === 'byModel' && props.rows.length > 0
  mix.value = []
  if (!loading.value) return
  let active = true
  onCleanup(() => { active = false })
  const result = await commands.getTrendModels(query)
  if (!active) return
  loading.value = false
  if (result.status === 'ok') mix.value = result.data
  else error.value = ui.t.usageUi.errors[result.error]
}, { immediate:true })
const number = computed(() => new Intl.NumberFormat(ui.locale))
type Segment = {
  label: string
  value: number | null
  kind?: typeof tokenParts[number]
  series?: number
}
const points = computed(() => {
  const byKey = new Map(props.rows.map(row => [row.bucket, row]))
  return props.dates.map(key => {
    const row = byKey.get(key)
    const total = row ? summaryTokens(row) : null
    const hit = row ? ratio(row.cache_hits, row.cache_input) : null
    const value = cacheOnly.value ? hit : total
    const date = periodLabel(key)
    const amount = total === null ? ui.t.usageUi.unavailable : number.value.format(total) + ' Token'
    const details = [date, row ? amount : t.value.noBucket]
    const segments: Segment[] = []
    if (row && mode.value === 'byModel') {
      const amounts = layer.value.amounts.get(key)
      for (const id of layer.value.series) {
        const value = amounts?.get(id)
        if (value !== undefined) segments.push({ label:seriesName(id), value, series:seriesColor(id,layer.value.series) })
      }
    } else if (row && mode.value === 'parts') {
      for (const part of tokenParts) {
        segments.push({ label:ui.t.usageUi.tokens[part], value:row[part], kind:part })
      }
    } else if (row) {
      details.push(number.value.format(row.requests) + ' ' + ui.t.usageUi.requests, t.value.hitRate + ' ' + percent(hit))
      if (cacheOnly.value) {
        if (row.cache_hits !== null && row.cache_input !== null) {
          details.push(number.value.format(row.cache_hits) + ' / ' + number.value.format(row.cache_input) + ' Token')
        }
        details.push(t.value.coverage + ' ' + row.cache_samples + '/' + row.requests)
      }
    }
    for (const segment of segments) {
      if (segment.value !== null) details.push(segment.label + ' ' + number.value.format(segment.value))
    }
    const preview = cacheOnly.value ? percent(value) : amount
    return { key, row, value, segments, readout:details.join(' · '), preview: row ? preview : t.value.noBucket }
  })
})
const selectedPoint = computed(() => points.value.find(point => point.key === selected.value))
const compact = computed(() => new Intl.NumberFormat(ui.locale, { notation: 'compact', maximumFractionDigits: 1 }))
const peak = computed(() => Math.max(0, ...points.value.map(p => p.value ?? 0)))
const top = computed(() => points.value.findIndex(p => p.value === peak.value))
const timeline = ref<HTMLElement>()
function moveSelection(event: KeyboardEvent, index: number) {
  const last = props.dates.length - 1
  const positions: Record<string, number> = {
    ArrowLeft: Math.max(0, index - 1), ArrowRight: Math.min(last, index + 1), Home: 0, End: last,
  }
  if (!Object.hasOwn(positions, event.key)) return
  event.preventDefault()
  const next = positions[event.key]
  selected.value = props.dates[next]
  timeline.value!.querySelectorAll('button')[next].focus()
}
function tick(key: string, index: number) {
  const length = points.value.length
  if (length > 8 && index !== length - 1 && (index % Math.ceil(length / 6) || length - 1 - index < 3)) return ''
  if (key.includes('T')) return key.slice(-2) + ':00'
  return key.length === 7 ? key.slice(2) : key.slice(5).replace('-', '/')
}
</script>

<template>
  <div class="trend-chart">
    <div class="chart-heading">
      <h2>{{ title }}</h2>
      <slot/>
      <div class="segmented">
        <button v-for="option in chartModes" :key="option" :aria-pressed="mode === option"
          @click="mode = option">{{ t[option] }}</button>
      </div>
    </div>
    <div v-if="mode === 'parts'" class="chart-key">
      <span v-for="key in tokenParts" :key="key" :data-kind="key">{{ ui.t.usageUi.tokens[key] }}</span>
    </div>
    <div v-if="mode === 'byModel'" class="chart-key">
      <span v-for="id in layer.series" :key="id" :data-series="seriesColor(id,layer.series)" :title="seriesName(id)">{{ seriesName(id) }}</span>
    </div>
    <small v-if="cacheOnly" class="chart-key">{{ t.cacheScale }}</small>
    <p v-if="loading" class="empty-state" role="status">{{ ui.t.usageUi.read }}</p>
    <p v-else-if="error" class="empty-state" role="alert">{{ error }}</p>
    <div v-else ref="timeline" class="timeline" :class="{ dense: points.length > 8, selectable: selected !== undefined }">
      <span v-if="!rows.length" class="chart-empty">{{ ui.t.usageUi.noData }}</span>
      <div v-for="({key, row, value, readout, preview}, index) in points" :key="key" class="slot" :class="{current: key === current}">
        <component v-if="row || selected !== undefined" :is="selected === undefined ? 'RouterLink' : 'button'"
          v-drill="selected === undefined ? 'column' : null"
          v-bind="selected === undefined ? { to: target(row!) } : { type: 'button', tabindex: selected === key ? 0 : -1, 'aria-pressed': selected === key }"
          :aria-label="selected === undefined ? readout : undefined"
          :aria-description="selected !== undefined ? readout : undefined" :data-bucket="key" class="chart-point"
          :class="{maximum: peak > 0 && peak === value}"
          @click="selected !== undefined && (selected = key)" @keydown="selected !== undefined && moveSelection($event, index)">
          <span class="chart-readout" aria-hidden="true">{{ selected === undefined ? readout : key + ' · ' + preview }}</span>
          <span v-if="selected === undefined && peak > 0 && index === top" class="peak-value" aria-hidden="true">{{ cacheOnly ? percent(peak) : number.format(peak) }}</span>
          <span v-if="selected !== undefined && value" class="bar-value">
            {{ cacheOnly ? percent(value) : compact.format(value) }}
          </span>
          <span v-if="row && value" class="column" :style="{height:(cacheOnly ? value * 100 : value / peak * 100) + '%'}">
            <template v-if="mode === 'byModel'">
              <i v-for="id in layer.series" :key="id" :data-series="seriesColor(id,layer.series)" :style="{flexGrow:layer.amounts.get(key)?.get(id) ?? 0}"/>
            </template>
            <template v-else-if="mode === 'parts'">
              <i v-for="part in tokenParts" :key="part" :data-kind="part" :style="{flexGrow:row[part] ?? 0}"/>
            </template>
            <i v-else class="solid"/>
          </span>
          <span v-else-if="row" class="zero">{{ value === null ? '—' : cacheOnly ? '0%' : '0' }}</span>
          <span v-else class="absent"/>
          <span v-if="selected !== undefined" class="tick">{{ tick(key,index) }}</span>
        </component>
        <span v-else class="absent" role="img" :title="key + ' · ' + t.noBucket" :aria-label="key + ' · ' + t.noBucket"></span>
        <small v-if="selected === undefined" class="tick">{{ tick(key,index) }}</small>
      </div>
    </div>
    <slot name="selection" :segments="selectedPoint?.segments"/>
  </div>
</template>

<style scoped>
.trend-chart { min-width:0; container-type:inline-size }
.chart-heading,.chart-key { display:flex; align-items:center; flex-wrap:wrap; gap:8px 12px }
.chart-heading h2 { font-size:var(--body); font-weight:600; color:var(--ink); margin:0 auto 0 0 }
.chart-key { font-size:var(--small); color:var(--quiet); margin-top:8px; gap:4px 14px }
.chart-key span { max-width:min(215px,46%); overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
.chart-key span::before { content:""; display:inline-block; width:7px; height:7px; background:var(--part); border-radius:50%; margin-inline-end:5px }
.timeline { position:relative; isolation:isolate; display:flex; align-items:end; justify-content:space-around; height:164px; gap:6px; padding-top:32px; margin:0 0 28px; border-bottom:1px solid var(--line) }
.timeline::before { content:""; position:absolute; inset:32px 0 0; z-index:-1; background:repeating-linear-gradient(to bottom,var(--line) 0 1px,transparent 1px 33.33%) }
.chart-empty { pointer-events:none; position:absolute; inset: 48% auto auto 50%; transform:translate(-50%,-50%); color:var(--quiet); background:var(--surface); padding:4px 12px; font-size:var(--meta); z-index:1 }
.slot { flex:1; min-width:0; height:100%; text-align:center }
.timeline .chart-point { display:flex; flex-direction:column; align-items:center; justify-content:flex-end; height:100%; min-height:0; padding:0; border:0; background:transparent; color:inherit; text-decoration:none; border-radius:4px 4px 0 0 }
.timeline .chart-point:is(:hover,:focus-visible,[aria-pressed=true]) { background:color-mix(in srgb,var(--active) 55%,transparent) }
.bar-value { flex: none; margin-bottom: 4px; color: var(--quiet); font-size: var(--small); line-height: 1.25; white-space: nowrap }
[aria-pressed=true] .bar-value { color: var(--accent); font-weight: 600 }
.selectable .chart-point { width:100%; position:static; border:0; padding:0 }
.selectable .tick { position:absolute; top:100%; margin:4px 0 0; transform:none; padding:2px 6px; border-radius:4px; color:var(--quiet); font-size:var(--small); font-weight:450 }
.selectable [aria-pressed=true] .tick { color:var(--accent); background:var(--active); font-weight:600 }
.selectable .absent { width:100% }
.column { display:flex; flex-direction:column-reverse; width:min(60%,52px); flex:none; min-height:2px; overflow:hidden; border-radius:3px 3px 0 0 }
.dense .column { width:72% }
.column i { background:var(--part) }
.column .solid { flex:1; background:light-dark(#9ebcb6, #52736e) }
.chart-point:is(:hover,:focus-visible,[aria-pressed=true]) .solid { background:var(--solid) }
.timeline:not(.selectable) .maximum .solid, .timeline:not(.selectable) .current .solid { background:var(--solid) }
.absent { display:block; height:100%; background:radial-gradient(circle at 50% calc(100% - 4px),var(--quiet) 1.5px,transparent 2px) }
.tick { display:block; width:max-content; margin:6px 0 0 50%; transform:translateX(-50%); white-space:nowrap; font-variant-numeric:tabular-nums }
.dense .slot:first-child .tick { margin-left:0; transform:none }
.dense .slot:last-child .tick { margin-left:auto; transform:none }
.current .tick { color:var(--accent); font-weight:600 }
.peak-value,.zero { font-size:var(--small); color:var(--accent); font-weight:600; white-space:nowrap; margin-bottom:4px }
.dense .slot:first-child .peak-value { align-self:start }
.dense .slot:last-child .peak-value { align-self:end }
.chart-readout { display:none; position:absolute; top:5px; left:50%; transform:translateX(-50%); z-index:1; width:max-content; max-width:100%; overflow-wrap:anywhere; background:var(--ink); color:var(--surface); padding:4px 10px; font-size:var(--small); border-radius:6px; pointer-events:none }
.timeline a:is(:hover,:focus-visible) .chart-readout { display:block; box-shadow:0 2px 8px #0002 }
.timeline:has(a:is(:hover,:focus-visible)) .peak-value { visibility:hidden }
.timeline:has(a:hover) a:not(:hover) .chart-readout { display:none }
.selectable .chart-point:is(:hover,:focus-visible) .chart-readout { display:block }
.selectable:has(.chart-point:hover) .chart-point:not(:hover) .chart-readout { display:none }
@media (forced-colors:active) {
  .column { border: 1px solid ButtonText }
  .chart-point[aria-pressed=true] .column { background: Highlight }
}
@container (max-width:540px) {
  .chart-heading { justify-content:space-between }
  .chart-heading :deep(.week-tokens) { display:none }
}
@container (max-width:710px) {
  .dense .peak-value { display:none }
  .timeline { gap:2px }
}
@container (max-width:460px) {
  .peak-value, .bar-value { display:none }
  .chart-heading { gap:6px }
  .timeline { padding-top:56px; height:180px }
  .dense .tick { display:none }
  .dense .slot:is(:first-child,:last-child) .tick { display:block }
}
</style>
