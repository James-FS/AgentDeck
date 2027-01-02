<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import { ChartColumn, ChartLine } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { usageClientLabel } from '../../shared/display'
import { commands, type UsageQuery_Deserialize as Query, type ModelBucket_Serialize as ModelBucket, type ClientBucket_Serialize as ClientBucket, type UsageGroup_Serialize as Group } from '../../generated/bindings'
import { useRefreshQueue } from '../../shared/useRefreshQueue'
import { tokenParts, summaryTokens } from '../overview/useSummary'
import { chartModes, modelSeries, clientSeries, percent, periodLabel, seriesColor, ratio, useInsightView, performanceSamples, performanceValue, type PerformanceMetric } from './insights'

const emit = defineEmits<{ legend: [names: string[]] }>()
const selected = defineModel<string>('selected', { required:true })
const props = defineProps<{
  rows: Group[]
  query: Query
  dates: string[]
  title: string
  current?: string
  availableModes?: readonly typeof chartModes[number][]
  performanceMetric?: PerformanceMetric
}>()
const shownModes = computed(() => props.performanceMetric ? [] : props.availableModes ?? chartModes.filter(option=>option!=='byClient'))
const ui = usePreferences()
const t = computed(() => ui.t.insights)
const viewState = useInsightView()
const section = props.current ? 'overview' : 'analytics'
const mode = computed({
  get: () => viewState[section],
  set: (choice: typeof chartModes[number]) => { viewState[section] = choice },
})
const mix = ref<ModelBucket[]>([])
const clientMix = ref<ClientBucket[]>([])
const loading = ref(false)
const error = ref('')
const cacheOnly = computed(() => !props.performanceMetric && mode.value === 'cacheTrend')
const clientLayer = computed(()=>clientSeries(clientMix.value,viewState.clientSeries))
const splitMode = computed(()=>mode.value==='byClient'||mode.value==='byModel')
const layer = computed(() => mode.value==='byClient' ? clientLayer.value : modelSeries(mix.value))
watch(layer, value => emit('legend', value.series))
function seriesName(id: string) {
  if(mode.value==='byClient')return id==='*'?t.value.otherClients:usageClientLabel(id,t.value.unknownClient)
  return id === '*' ? t.value.others : id || t.value.unknown
}
function toggleClient(id:string){
  const chosen=clientLayer.value.chosen
  if(chosen.includes(id)) viewState.clientSeries=chosen.filter(name=>name!==id)
  else if(chosen.length<3) viewState.clientSeries=[...chosen,id]
}
type BreakdownRequest={query:Query,byClient:boolean}
const modelQueue = useRefreshQueue(async ({query,byClient}: BreakdownRequest, isCurrent) => {
  error.value = ''
  try {
    if(byClient){
      const result=await commands.getTrendClients(query)
      if(!isCurrent())return
      if(result.status==='ok')clientMix.value=result.data
      else error.value=ui.t.usageUi.errors[result.error]
    }else{
      const result=await commands.getTrendModels(query)
      if(!isCurrent())return
      if(result.status==='ok')mix.value=result.data
      else error.value=ui.t.usageUi.errors[result.error]
    }
  } catch (failure) {
    console.error(failure)
    if (isCurrent()) error.value = ui.t.usageUi.errors.ReadFailed
  } finally {
    if (isCurrent()) loading.value = false
  }
})
watch([mode, () => props.query, () => props.rows, () => props.performanceMetric], ([view, query, rows, performance], [previousView, previousQuery, previousRows]) => {
  if (performance || (view !== 'byModel'&&view!=='byClient') || !rows.length) {
    modelQueue.cancel()
    error.value = ''
    loading.value = false
    mix.value = []
    clientMix.value = []
    return
  }
  const request={query,byClient:view==='byClient'}
  if (section !== 'overview' || view !== previousView || query !== previousQuery || !previousRows?.length) {
    loading.value = true
    mix.value = []
    clientMix.value = []
    return modelQueue.start(request)
  }
  return modelQueue.refresh(request)
}, { immediate:true })
function refreshModels() {
  if (splitMode.value && props.rows.length) return modelQueue.start({query:props.query,byClient:mode.value==='byClient'})
}
defineExpose({ refreshModels })
const number = computed(() => new Intl.NumberFormat(ui.locale))
const precise = computed(() => new Intl.NumberFormat(ui.locale, { maximumFractionDigits:3 }))
function metricAmount(value: number | null) {
  if (value === null) return ui.t.usageUi.unavailable
  if (!props.performanceMetric) return cacheOnly.value ? percent(value) : number.value.format(value) + ' Token'
  const key = props.performanceMetric
  const unit = key.endsWith('_tps') ? t.value.speedUnit : key === 'avg_turn_ms' ? t.value.secondsUnit : t.value.millisecondsUnit
  return precise.value.format(value) + ' ' + unit
}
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
    if (props.performanceMetric) {
      const metric = props.performanceMetric
      const value = row ? performanceValue(row, metric) : null
      const preview = row ? metricAmount(value) : t.value.noBucket
      const samples = row?.[performanceSamples[metric]] ?? 0
      const readout = [periodLabel(key), ui.t.usageUi.perf[metric], preview,
        samples + ' ' + (metric.startsWith('turn_') || metric.startsWith('avg_turn_') ? ui.t.performance.turnUnit : t.value.samples)].join(' · ')
      return { key, row, value, segments:[] as Segment[], readout, preview }
    }
    const total = row ? summaryTokens(row) : null
    const hit = row ? ratio(row.cache_hits, row.cache_input) : null
    const value = cacheOnly.value ? hit : total
    const date = periodLabel(key)
    const amount = total === null ? ui.t.usageUi.unavailable : number.value.format(total) + ' Token'
    const details = [date, row ? amount : t.value.noBucket]
    const segments: Segment[] = []
    if (row && splitMode.value) {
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
const peak = computed(() => Math.max(0, ...points.value.map(p => p.value ?? 0)))
const top = computed(() => points.value.findIndex(p => p.value === peak.value))
const canPlotLine = computed(() => section === 'overview' && !props.performanceMetric && mode.value === 'total')
const line = computed(() => canPlotLine.value && viewState.overviewLine)
const fade = useId()
function height(value: number) {
  if (!value) return 0
  return (cacheOnly.value ? value : value / peak.value) * 100
}
// One unit per day, with marks at slot centers. Never interpolate across missing readings.
const curves = computed(() => {
  const strokes: string[] = []
  const areas: string[] = []
  for (let i = 1; i < points.value.length; i++) {
    const from = points.value[i - 1].value
    const to = points.value[i].value
    if (from === null || to === null) continue
    const y1 = 100 - height(from)
    const y2 = 100 - height(to)
    const arc = `M${i - .5} ${y1} C${i - .12} ${y1} ${i + .12} ${y2} ${i + .5} ${y2}`
    strokes.push(arc)
    areas.push(arc + ` V100 H${i - .5} Z`)
  }
  return { stroke: strokes.join(' '), fill: areas.join(' ') }
})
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
      <div v-if="canPlotLine" class="segmented pair plot-choice">
        <button :title="t.lineChart" :aria-label="t.lineChart" :aria-pressed="line" @click="viewState.overviewLine = true"><ChartLine :size="15" aria-hidden="true"/></button>
        <button :title="t.barChart" :aria-label="t.barChart" :aria-pressed="!line" @click="viewState.overviewLine = false"><ChartColumn :size="15" aria-hidden="true"/></button>
      </div>
      <div v-if="shownModes.length > 1" class="segmented">
        <button v-for="option in shownModes" :key="option" :aria-pressed="mode === option"
          @click="mode = option">{{ t[option] }}</button>
      </div>
    </div>
    <div v-if="!performanceMetric && mode === 'parts'" class="chart-key">
      <span v-for="key in tokenParts" :key="key" :data-kind="key">{{ ui.t.usageUi.tokens[key] }}</span>
    </div>
    <div v-if="!performanceMetric && splitMode" class="chart-key">
      <span v-for="id in layer.series" :key="id" :data-series="seriesColor(id,layer.series)" :title="seriesName(id)">{{ seriesName(id) }}</span>
    </div>
    <details v-if="!performanceMetric && mode==='byClient' && clientLayer.names.length" class="client-series">
      <summary>{{ t.clientSeries }}</summary>
      <div class="series-options" role="group" :aria-label="t.clientSeries">
        <button v-for="id in clientLayer.names" :key="id" :aria-pressed="clientLayer.chosen.includes(id)"
          :disabled="clientLayer.chosen.length>=3&&!clientLayer.chosen.includes(id)" @click="toggleClient(id)">{{ usageClientLabel(id,t.unknownClient) }}</button>
      </div>
    </details>
    <small v-if="cacheOnly" class="chart-key">{{ t.cacheScale }}</small>
    <p v-if="loading" class="empty-state" role="status">{{ ui.t.usageUi.read }}</p>
    <p v-else-if="error" class="empty-state" role="alert">{{ error }}</p>
    <div v-else ref="timeline" class="timeline" :class="{ dense: points.length > 8, line }" role="group" :aria-label="title">
      <svg v-if="line && curves.stroke" class="curve" :viewBox="'0 0 ' + points.length + ' 100'" preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <linearGradient :id="fade" x1="0" x2="0" y1="0" y2="1">
            <stop stop-color="currentColor" stop-opacity=".22"/>
            <stop offset="1" stop-color="currentColor" stop-opacity=".02"/>
          </linearGradient>
        </defs>
        <path :d="curves.fill" :fill="'url(#' + fade + ')'"/>
        <path :d="curves.stroke" vector-effect="non-scaling-stroke" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>
      </svg>
      <span v-if="!rows.length" class="chart-empty">{{ ui.t.usageUi.noData }}</span>
      <div v-for="({key, row, value, readout}, index) in points" :key="key" class="slot">
        <button type="button" :tabindex="selected === key ? 0 : -1" :aria-pressed="selected === key"
          :aria-label="readout" :data-bucket="key" class="chart-point"
          :class="{maximum: peak > 0 && peak === value}"
          @click="selected = key" @keydown="moveSelection($event, index)">
          <span class="chart-readout" aria-hidden="true">{{ readout }}</span>
          <span v-if="points.length > 1 && peak > 0 && index === top" class="peak-value" aria-hidden="true"
            :style="{ '--center': (index + .5) / points.length * 100 + 'cqw' }">
            {{ t.peak }}{{ key === current ? '' : ' · ' + (performanceMetric ? metricAmount(peak) : cacheOnly ? percent(peak) : number.format(peak)) }}
          </span>
          <span v-if="line && value !== null" class="point-marker" :style="{bottom:height(value) + '%'}">
            <span v-if="value === 0" class="zero">0</span>
          </span>
          <span v-else-if="row && value" class="column" :style="{height:height(value) + '%'}">
            <template v-if="!performanceMetric && splitMode">
              <i v-for="id in layer.series" :key="id" :data-series="seriesColor(id,layer.series)" :style="{flexGrow:layer.amounts.get(key)?.get(id) ?? 0}"/>
            </template>
            <template v-else-if="!performanceMetric && mode === 'parts'">
              <i v-for="part in tokenParts" :key="part" :data-kind="part" :style="{flexGrow:row[part] ?? 0}"/>
            </template>
            <i v-else class="solid"/>
          </span>
          <span v-else-if="row" class="zero">{{ value === null ? '—' : cacheOnly ? '0%' : '0' }}</span>
          <span v-else class="absent"/>
          <span v-if="tick(key,index)" class="tick">{{ tick(key,index) }}</span>
        </button>
      </div>
    </div>
    <slot name="selection" :segments="selectedPoint?.segments" :row="selectedPoint?.row" :preview="selectedPoint?.preview"/>
  </div>
</template>

<style scoped>
.trend-chart { min-width:0; container-type:inline-size }
.chart-heading,.chart-key { display:flex; align-items:center; flex-wrap:wrap; gap:8px 12px }
.chart-heading h2 { font-size:var(--body); font-weight:600; color:var(--ink); margin:0 auto 0 0 }
.chart-key { font-size:var(--small); color:var(--quiet); margin-top:8px; gap:4px 14px }
.client-series { margin-top:var(--s-2); font-size:var(--small); color:var(--quiet) }
.client-series summary { cursor:pointer; min-height:24px }
.series-options { display:flex; flex-wrap:wrap; gap:var(--s-2); margin-block:var(--s-2) }
.series-options button { font-size:var(--small); min-height:24px }
.series-options button[aria-pressed=true] { background:var(--active); color:var(--accent); border-color:var(--accent) }
.chart-key span { max-width:min(215px,46%); overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
.chart-key span::before { content:""; display:inline-block; width:7px; height:7px; background:var(--part); border-radius:50%; margin-inline-end:5px }
.timeline { --headroom:32px; position:relative; isolation:isolate; display:flex; align-items:end; height:164px; gap:6px; padding-top:var(--headroom); margin:0 0 28px; border-bottom:1px solid var(--line) }
.timeline::before { content:""; position:absolute; inset:var(--headroom) 0 0; z-index:-1; background:repeating-linear-gradient(to bottom,var(--line) 0 1px,transparent 1px 33.33%) }
.plot-choice button { padding-inline:7px }
.timeline.line { gap:0 }
.curve { position:absolute; inset:var(--headroom) 0 0; width:100%; height:calc(100% - var(--headroom)); pointer-events:none; color:var(--plot) }
.point-marker { position:relative; flex:none; width:6px; height:6px; transform:translateY(50%); border-radius:50%; background:var(--plot) }
.point-marker .zero { position:absolute; bottom:100%; left:50%; transform:translateX(-50%) }
.chart-point:is([aria-pressed=true],:hover,:focus-visible) .point-marker { width:9px; height:9px; box-shadow:0 0 0 2px var(--surface) }
.chart-empty { pointer-events:none; position:absolute; inset: 48% auto auto 50%; transform:translate(-50%,-50%); color:var(--quiet); background:var(--surface); padding:4px 12px; font-size:var(--meta); z-index:1 }
.slot { flex:1; min-width:0; height:100%; text-align:center }
.timeline .chart-point { display:flex; flex-direction:column; align-items:center; justify-content:flex-end; width:100%; height:100%; min-height:0; padding:0; border:0; background:transparent; color:inherit; border-radius:4px 4px 0 0 }
.timeline .chart-point:is(:hover,:focus-visible) { background:color-mix(in srgb,var(--active) 55%,transparent) }
.dense .chart-point[aria-pressed=true] { box-shadow:inset 0 -2px var(--accent) }
.tick { position:absolute; top:100%; margin-top:4px; padding:2px 5px; border-radius:4px; color:var(--quiet); font-size:var(--small); font-weight:450; white-space:nowrap }
[aria-pressed=true] .tick { color:var(--accent); font-weight:700; text-decoration:underline; text-underline-offset:3px }
.column { display:flex; flex-direction:column-reverse; width:min(60%,52px); flex:none; min-height:2px; overflow:hidden; border-radius:var(--r-bar) var(--r-bar) 0 0 }
.dense .column { width:72% }
.column i { background:var(--part) }
.column .solid { flex:1; background:var(--plot-soft) }
.chart-point[aria-pressed=true] .solid { background:var(--plot) }
.absent { width:4px; height:4px; margin-bottom:4px; border-radius:50%; background:var(--quiet) }
.peak-value,.zero { font-size:var(--small); color:var(--quiet); font-weight:500; white-space:nowrap; margin-bottom:4px }
.peak-value {
  position:absolute; top:6px; left:0; pointer-events:none;
  transform:translateX(clamp(0px, var(--center) - 50%, 100cqw - 100%));
}
.dense .slot:first-child .tick { align-self:start }
.dense .slot:last-child .tick { align-self:end }
.chart-readout { display:none; position:absolute; top:5px; left:50%; transform:translateX(-50%); z-index:1; width:max-content; max-width:100%; overflow-wrap:anywhere; background:var(--ink); color:var(--surface); padding:4px 10px; font-size:var(--small); border-radius:var(--r-sm); pointer-events:none }
.chart-point:is(:hover,:focus-visible) .chart-readout { display:block }
.timeline:has(.chart-point:is(:hover,:focus-visible)) .peak-value { visibility:hidden }
.timeline:has(.chart-point:hover) .chart-point:not(:hover) .chart-readout { display:none }
@media (forced-colors:active) {
  .curve { color:CanvasText }
  .point-marker { background:CanvasText; forced-color-adjust:none }
  .column { border: 1px solid ButtonText }
  .chart-point[aria-pressed=true] { outline:2px solid Highlight; outline-offset:-2px }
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
  .peak-value { display:none }
  .chart-heading { gap:6px }
  .timeline { --headroom:56px; height:180px }
  .dense .tick { display:none }
  .dense .slot:is(:first-child,:last-child) .tick { display:block }
}
</style>
