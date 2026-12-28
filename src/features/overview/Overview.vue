<script setup lang="ts">
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { ArrowRight, Activity, Database, FolderCheck, Hash, ArrowUpRight, Blocks, BookOpen, ChevronLeft, ChevronRight, Plug, RefreshCw, Cpu } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { locateTarget, type DesktopTarget } from '../../app/targets'
import { commands, type UsageGroup_Serialize as Group } from '../../generated/bindings'
import { clientOf, instanceLabel } from '../../shared/display'
import { summaryTokens, useSummary } from './useSummary'
import { localDay, percent, ranked, ratio, seriesColor, sumKnown, timeWindow, utcInput, useInsightView, vDrill } from '../usage/insights'
import TrendChart from '../usage/TrendChart.vue'
import QuotaSummary from './QuotaSummary.vue'

const ui = usePreferences()
const router = useRouter()
const desktop = isTauri()
const { summary, error, loading, read } = useSummary()
const icons = { skills:BookOpen, plugins:Blocks, mcp:Plug }
const linkError = ref('')
const breakdown = ref<Group[]>([])
const legend = ref<string[]>([])
const breakdownError = ref('')
const t = computed(() => ui.t.insights)
const today = computed(() => summary.value?.today)
const date = computed(() => summary.value!.local_day)
const viewState = useInsightView()
const windowEnd = computed(() => viewState.overviewEnd || date.value)
const dayMs = 86_400_000
const dates = computed(() => {
  const last = Date.parse(windowEnd.value + 'T00:00Z')
  return timeWindow(last - 6 * dayMs, last, 'Trend', 0).keys
})
const startLabel = computed(() => new Intl.DateTimeFormat(ui.locale, {
  year:'numeric', month:'2-digit', day:'2-digit', timeZone:'UTC',
}).format(Date.parse(dates.value[0] + 'T00:00Z')))
const chartQuery = computed(() => ({
  start_ms:localDay(dates.value[0]).start_ms, end_ms:localDay(windowEnd.value).end_ms,
  dimension:'LocalDay' as const, utc_offset_minutes:0,
}))
const history = ref<Group[]>([])
const historyLoading = ref(false)
const historyError = ref('')
const trend = computed(() => windowEnd.value === date.value ? summary.value!.trend : history.value)
const selected = computed({
  get: () => dates.value.includes(viewState.overviewDay) ? viewState.overviewDay : windowEnd.value,
  set: day => { viewState.overviewDay = day },
})
function selectWindow(day: string) {
  viewState.overviewEnd = day === date.value ? '' : day
  selected.value = day
}
function moveWindow(days: number) {
  const ms = Date.parse(windowEnd.value + 'T00:00Z') + days * dayMs
  const next = new Date(ms).toISOString().slice(0,10)
  selectWindow(next > date.value ? date.value : next)
}
function pickDate(event: Event) {
  const input = event.target as HTMLInputElement
  if (input.value && input.validity.valid) selectWindow(input.value)
  else input.value = windowEnd.value
}
watch([summary, () => viewState.overviewEnd], async ([current], _, onCleanup) => {
  history.value = []
  historyError.value = ''
  legend.value = []
  historyLoading.value = !!current && windowEnd.value !== date.value
  if (!historyLoading.value) return
  let active = true
  onCleanup(() => { active = false })
  const result = await commands.getUsageSummary(chartQuery.value)
  if (!active) return
  historyLoading.value = false
  if (result.status === 'ok') history.value = result.data
  else historyError.value = ui.t.usageUi.errors[result.error]
})
const selectedRow = computed(() => summary.value && trend.value.find(row => row.bucket === selected.value))
const dimension = computed(() => selectedRow.value?.models.length ? viewState.distribution : 'Agent')
const breakdownLoading = ref(false)
const dayCache = computed(() => today.value ? percent(ratio(today.value.cache_hits, today.value.cache_input)) : '—')
function during(first: string, last: string) {
  return { start: utcInput(localDay(first).start_ms), end: utcInput(localDay(last).end_ms), agent:'', model:'', project:'' }
}
function analytics(first: string, dimension: 'Trend' | 'Model' | 'Agent', last = date.value) {
  return { name:'analytics', query:{ ...during(first, last), dimension, grain:'Trend', from:'overview' } }
}
function daySessions(row: Group) {
  return { name:'sessions', query: { ...during(row.bucket!, row.bucket!), from:'overview', sort:'tokens' } }
}
function amount(value: number | null) {
  return value === null ? '—' : value.toLocaleString(ui.locale)
}
const weekTokens = computed(() => sumKnown(trend.value.map(summaryTokens)))
const shares = computed(() => {
  const items = ranked(breakdown.value)
  if (dimension.value === 'Agent') return { shown:items.slice(0,5) }
  const known = items.filter(item => item.row.bucket !== null)
  const shown = known.slice(0,3)
  const other = known.slice(3)
  const unknown = items.find(item => item.row.bucket === null)
  if (unknown) shown.push(unknown)
  return { shown, other: other.length ? {
    models:other.map(({row}) => row.bucket),
    value:sumKnown(other.map(item => item.value)),
    share:sumKnown(other.map(item => item.share)),
  } : undefined }
})
function shareColor(model: string | null) {
  if (dimension.value !== 'Model') return
  const leaders = shares.value.shown.flatMap(({row}) => row.bucket === null ? [] : [row.bucket])
  if (!legend.value.length) return seriesColor(model ?? '', leaders)
  // The selected day's leaders can differ from the chart's weekly leaders.
  if (model === '*' && (!legend.value.includes('*') ||
    leaders.some(name => !legend.value.includes(name)) ||
    shares.value.other?.models.some(name => name !== null && legend.value.includes(name)))) return
  return seriesColor(model ?? '', legend.value)
}
function shareTarget(row: Group) {
  const query = { ...during(selected.value, selected.value), from:'overview', sort:'tokens' }
  if (dimension.value === 'Agent') return { name:'sessions', query:{ ...query, agent:row.bucket! } }
  return { name:'sessions', query: row.bucket === null ? { ...query, unknown:'1' } : { ...query, model:row.bucket } }
}
watch([selectedRow,dimension], async ([day, group], _, onCleanup) => {
  breakdown.value = []
  breakdownError.value = ''
  breakdownLoading.value = !!day
  if (!day?.bucket) return
  let active = true
  onCleanup(() => { active = false })
  const result = await commands.getUsageSummary({ ...localDay(day.bucket), dimension:group, utc_offset_minutes:0 })
  if (!active) return
  breakdownLoading.value = false
  if (result.status === 'error') breakdownError.value = ui.t.usageUi.errors[result.error]
  else breakdown.value = result.data
})
async function open(target: DesktopTarget) {
  linkError.value = ''
  try {
    if (!await locateTarget(router, target)) linkError.value = ui.t.desktop.missingTarget
  } catch (failure) {
    console.error(failure)
    linkError.value = ui.t.error
  }
}
</script>

<template>
  <header class="overview-header"><h1>{{ ui.t.overview }}</h1><small v-if="desktop"><time v-if="summary">{{ date }} · </time>{{ ui.t.layout.localDay }}</small>
    <button v-if="desktop" class="toolbar-button" :disabled="loading" @click="read"><RefreshCw :size="14"/>{{ ui.t.desktop.refresh }}</button>
  </header>
  <article class="overview">
    <p v-if="!desktop">{{ ui.t.desktop.desktopOnly }}</p>
    <p v-else-if="loading && !summary" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-if="error" role="alert">{{ ui.t.desktop.errors[error] }}</p>
    <template v-if="summary">
      <div class="totals">
        <div>
          <h2><Activity :size="16" aria-hidden="true"/>{{ ui.t.today }}</h2>
          <RouterLink v-if="today" v-drill="'today'" :to="analytics(date,'Trend')"><b>{{ amount(summaryTokens(today)) }}</b><ArrowUpRight :size="16"/></RouterLink>
          <p v-else>{{ ui.t.desktop.noRecord }}</p>
          <small v-if="today && today.complete_tokens < today.requests">{{ t.partial }}</small>
        </div>
        <div :title="t.requestHelp">
          <h2><Hash :size="16" aria-hidden="true"/>{{ ui.t.layout.todayRequests }}</h2>
          <strong>{{ today ? amount(today.requests) : '—' }}</strong>
        </div>
        <div :title="t.cacheHelp">
          <h2><Database :size="16" aria-hidden="true"/>{{ t.hitRate }}</h2>
          <strong>{{ dayCache }}</strong>
          <small v-if="today">{{ t.coverage }} · {{ amount(today.cache_samples) }} / {{ amount(today.requests) }}</small>
        </div>
        <div>
          <h2><ArrowUpRight :size="16" aria-hidden="true"/>{{ ui.t.usageUi.tokens.output_total }}</h2>
          <strong>{{ today ? amount(today.output_total) : '—' }}</strong>
          <small v-if="today && today.reasoning !== null">{{ ui.t.usageUi.tokens.reasoning }} · {{ amount(today.reasoning) }}</small>
        </div>
      </div>
      <div class="overview-grid">
        <section>
          <div class="trend-period">
            <div class="trend-dates">
              <time :datetime="dates[0]">{{ startLabel }}</time><span aria-hidden="true">–</span>
              <input type="date" :aria-label="t.overviewEnd" :title="t.overviewEnd" :max="date" :value="windowEnd" @change="pickDate">
            </div>
            <div class="trend-paging">
              <button type="button" class="toolbar-button" @click="selectWindow(date)">{{ t.backToToday }}</button>
              <button type="button" class="toolbar-button" :aria-label="t.previousWeek" :title="t.previousWeek" @click="moveWindow(-7)"><ChevronLeft :size="16" aria-hidden="true"/></button>
              <button type="button" class="toolbar-button" :aria-label="t.nextWeek" :title="t.nextWeek" :disabled="windowEnd === date" @click="moveWindow(7)"><ChevronRight :size="16" aria-hidden="true"/></button>
            </div>
          </div>
          <p v-if="historyLoading" class="empty-state" role="status">{{ ui.t.usageUi.read }}</p>
          <p v-else-if="historyError" class="empty-state" role="alert">{{ historyError }}</p>
          <TrendChart v-else v-model:selected="selected" class="trend" :title="t.trend" :rows="trend"
            :dates="dates" :query="chartQuery" :target="daySessions" :current="date" @legend="legend = $event">
            <small v-if="weekTokens !== null" class="week-tokens">{{ amount(weekTokens) }} Token</small>
            <template #selection="{ segments }">
              <div class="day-readout">
                <div class="day-values" aria-live="polite">
                  <small><time :datetime="selected">{{ selected }}</time> · {{ ui.t.layout.localDay }}</small>
                  <strong v-if="selectedRow">{{ amount(summaryTokens(selectedRow)) }} Token</strong>
                  <strong v-else>{{ t.noBucket }}</strong>
                  <small v-if="selectedRow">{{ ui.t.usageUi.requests }} {{ amount(selectedRow.requests) }} · {{ t.hitRate }} {{ percent(ratio(selectedRow.cache_hits, selectedRow.cache_input)) }}</small>
                </div>
                <RouterLink v-if="selectedRow" v-drill="'selected-day'" class="day-sessions" :to="daySessions(selectedRow)">
                  {{ t.viewSessions }} <ArrowRight :size="14" aria-hidden="true"/>
                </RouterLink>
                <dl v-if="segments?.length" class="day-breakdown">
                  <div v-for="segment in segments" :key="segment.kind ?? segment.series" :data-kind="segment.kind" :data-series="segment.series">
                    <dt :title="segment.label">{{ segment.label }}</dt>
                    <dd :aria-label="segment.value === null ? ui.t.usageUi.unavailable : undefined">{{ amount(segment.value) }}</dd>
                  </div>
                </dl>
              </div>
            </template>
          </TrendChart>
          <div class="heading-line chart-footer">
            <small v-if="!historyLoading && !historyError">{{ t.selectTrendDay }}</small>
            <RouterLink v-drill="'analysis'" :to="analytics(dates[0],'Trend',windowEnd)">{{ ui.t.analytics }} <ArrowRight :size="14" aria-hidden="true"/></RouterLink>
          </div>
        </section>
        <section class="distribution">
          <div class="heading-line">
            <h2>{{ t.dayShare }}</h2>
            <div v-if="selectedRow" class="segmented">
              <button :aria-pressed="dimension === 'Model'" :disabled="!selectedRow.models.length" @click="viewState.distribution = 'Model'">{{ t.models }}</button>
              <button :aria-pressed="dimension === 'Agent'" @click="viewState.distribution = 'Agent'">{{ t.clients }}</button>
            </div>
          </div>
          <small class="share-date"><time :datetime="selected">{{ selected }}</time><template v-if="dimension === 'Agent' && breakdown.length > 5"> · {{ t.topFive }}</template></small>
          <p v-if="breakdownError" role="alert">{{ breakdownError }}</p>
          <p v-else-if="breakdownLoading || historyLoading" class="empty-state" role="status">{{ ui.t.usageUi.read }}</p>
          <p v-else-if="!historyError && !selectedRow" class="empty-state">{{ t.noBucket }}</p>
          <small v-else-if="selectedRow && !selectedRow.models.length">{{ t.noModels }}</small>
          <RouterLink v-drill="'share'" v-for="{row,value,share} in shares.shown" :key="row.bucket ?? ''" class="share"
            :data-client="dimension === 'Agent' ? clientOf(row.bucket!) : undefined" :data-series="shareColor(row.bucket)" :to="shareTarget(row)">
            <span v-if="dimension === 'Agent'" class="share-label" :title="row.bucket!">
              <ClientIcon v-if="clientOf(row.bucket!)" :client="clientOf(row.bucket!)" :label="instanceLabel(row.bucket!)"/><Database v-else :size="14"/><span>{{ instanceLabel(row.bucket!) }}</span>
            </span>
            <span v-else class="share-label" :title="row.bucket ?? t.unknown"><Cpu :size="14"/><span>{{ row.bucket ?? t.unknown }}</span></span>
            <span class="share-values"><small>{{ amount(value) }}</small><span>{{ percent(share) }}</span><ChevronRight :size="13" aria-hidden="true"/></span>
            <div><i v-if="share !== null" :style="{width:share*100+'%'}"/></div>
          </RouterLink>
          <RouterLink v-if="shares.other" v-drill="'more'" class="share" :data-series="shareColor('*')" :to="analytics(selected,'Model',selected)">
            <span class="share-label"><Blocks :size="14"/><span>{{ t.others }}</span></span><span class="share-values"><small>{{ amount(shares.other.value) }}</small><span>{{ percent(shares.other.share) }}</span><ChevronRight :size="13" aria-hidden="true"/></span>
            <div><i v-if="shares.other.share !== null" :style="{width:shares.other.share*100+'%'}"/></div>
          </RouterLink>
          <RouterLink v-if="selectedRow" v-drill="'all'" class="all-rows" :to="analytics(selected,dimension,selected)">{{ t.more }} <ArrowRight :size="14"/></RouterLink>
        </section>
        <section>
          <div class="heading-line">
            <h2>{{ ui.t.summary }} <small>{{ summary.resources.skills + summary.resources.plugins + summary.resources.mcp }}</small></h2>
            <RouterLink :to="{ name:'skills', query:{ library:'' } }"><FolderCheck :size="15"/>{{ ui.t.desktop.managed }} · {{ summary.resources.managed }}</RouterLink>
          </div>
          <RouterLink v-for="(icon,key) in icons" :key="key" class="summary" :to="{name:key}">
            <component :is="icon" :size="16"/>{{ ui.t[key] }}<strong>{{ summary.resources[key] }}</strong><ChevronRight :size="14"/>
          </RouterLink>
          <small>{{ ui.t.desktop.abnormal }} · {{ summary.resources.abnormal }}</small>
        </section>
        <section class="quota-panel">
          <QuotaSummary :quotas="summary.quotas">
            <RouterLink :to="{ name:'analytics', hash:'#quota' }">{{ ui.t.layout.quotaSourcesLink }} <ArrowRight :size="14" aria-hidden="true"/></RouterLink>
          </QuotaSummary>
        </section>
      </div>
      <section v-if="summary.attention.length" class="attention">
        <h2>{{ ui.t.desktop.attention }}</h2>
        <p v-if="linkError" role="alert">{{ linkError }}</p>
        <button v-for="item in summary.attention" :key="item.target_kind + item.target_id + item.reason" class="summary" @click="open(item)">
          {{ ui.t.desktop.reasons[item.reason] }} · {{ ui.t.desktop.targets[item.target_kind] }}<template v-if="item.target_id"> · {{ item.target_id }}</template>
        </button>
      </section>
    </template>
  </article>
</template>

<style scoped>
.overview-header { padding-inline:clamp(16px, 3vw, 32px) }
.overview-header h1 { margin-right:4px }
.overview-header small { margin-right:auto; font-variant-numeric:tabular-nums }
.overview { max-width:1320px; padding:16px clamp(16px, 3vw, 32px); font-variant-numeric:tabular-nums; container-type:inline-size }
.totals { display:grid; grid-template-columns:1.15fr 1fr 1fr 1fr; row-gap:16px; padding:0 0 14px }
.totals > div + div { border-left:1px solid var(--line); padding-left:24px }
.totals h2 { display:flex; align-items:center; gap:7px; margin:0 0 6px; font-size:var(--meta) }
.totals a { display:inline-flex; gap:8px; align-items:center }
.totals strong, .totals b { font-size:var(--kpi); line-height:1.35; font-weight:650; letter-spacing:-.03em }
.overview-grid { display:grid; grid-template-columns:minmax(0,1.5fr) minmax(316px,1fr) }
.overview-grid > section, .attention { border-top:1px solid var(--line); padding-block:14px; min-width:0 }
.overview-grid > section:nth-child(odd) { padding-right:28px }
.overview-grid > section:nth-child(even) { border-left:1px solid var(--line); padding-left:28px }
.overview section h2 { margin:0 0 12px; font-size:var(--body); font-weight:600; color:var(--ink) }
.overview section p { margin-bottom:16px }
.overview-grid section > .heading-line { justify-content:space-between; align-items:baseline; font-size:var(--meta) }
.overview-grid h2 small { margin-left:4px; font-weight:400 }
.overview-grid .heading-line a, .overview-grid :deep(.quota-heading a) { display:inline-flex; align-items:center; gap:5px; min-height:24px }
.totals small { display:block; margin-top:4px }
.totals h2 svg,.share-label svg { color:var(--quiet) }
.overview .distribution > .heading-line { align-items:center; margin-bottom:4px }
.overview .distribution h2 { margin:0 auto 0 0 }
.share-date { display:block; margin-bottom:7px }
.share-label { min-width:0; display:flex; align-items:center; gap:7px }
.share-label span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
.overview .all-rows { display:inline-flex; align-items:center; gap:6px; font-size:var(--meta) }
.overview .chart-footer { margin-top:8px; column-gap:10px; flex-wrap:wrap }
.trend-period,.trend-dates,.trend-paging { display:flex; align-items:center; gap:6px }
.trend-period { justify-content:space-between; flex-wrap:wrap; margin-bottom:10px }
.trend-dates { font-size:var(--meta); color:var(--quiet) }
.trend-dates input { min-width:0; min-height:28px; padding:2px 4px; border:1px solid var(--line); border-radius:5px; background:var(--panel); color:var(--ink); font:inherit }
.trend-paging button { min-height:28px }
.day-readout { display:flex; align-items:center; justify-content:space-between; gap:8px 14px; flex-wrap:wrap; min-height:76px; padding:9px 12px; border:1px solid var(--line); border-radius:8px; background:color-mix(in srgb,var(--panel) 70%,transparent) }
.day-values { display:grid; gap:2px }
.day-values strong { font-size:var(--body); color:var(--ink) }
.day-sessions { display:inline-flex; align-items:center; gap:6px; min-height:28px; padding:0 8px; border-radius:5px; background:var(--active); color:var(--accent); font-size:var(--meta); font-weight:600 }
.day-breakdown { flex-basis:100%; display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:6px 16px; margin:0; padding:8px 0 0; border-block-end:0; font-size:var(--meta) }
.day-breakdown div { display:grid; grid-template-columns:minmax(0,1fr) auto; align-items:baseline; gap:6px }
.day-breakdown dt { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:var(--quiet) }
.day-breakdown dt::before { content:""; display:inline-block; width:6px; height:6px; margin-inline-end:5px; border-radius:50%; background:var(--part) }
.day-breakdown dd { margin:0; color:var(--ink) }
.share-values { display:grid; grid-template-columns:auto minmax(5ch,auto) 13px; align-items:center; column-gap:8px; text-align:right }
.share-values svg { color:var(--quiet) }
.share-values small { font-weight:400 }
.overview-grid .share { display:grid; grid-template-columns:minmax(0,1fr) auto; align-items:center; gap:6px 8px; margin-inline:-6px; padding:6px; border-radius:6px; color:var(--ink); font-weight:600; font-size:var(--meta); text-decoration:none }
.share:hover,.share:focus-visible { background:var(--panel) }
.share div { grid-column:1/-1; height:5px; border-radius:4px; background:var(--hover) }
.share i { display:block; height:100%; background:var(--part,var(--agent-color,var(--solid))); border-radius:inherit }
.summary { display:flex; align-items:center; width:100%; gap:12px; padding:8px 4px; color:var(--ink); border:0; border-bottom:1px solid var(--line); border-radius:0; margin-bottom:4px }
.summary strong { margin-left:auto }
.summary > svg { color:var(--quiet) }
.summary:hover { background:var(--panel); text-decoration:none }
.summary + small { display:block; margin-top:10px }
.overview .quota-panel :deep(.quota-row) { padding-block:6px }
.overview .quota-panel :deep(.quota-heading) { margin-bottom:6px }
.week-tokens { font-variant-numeric:tabular-nums; color:var(--quiet) }
.overview .trend :deep(.timeline) { height:148px }
.overview-grid .share-label svg { flex-shrink:0 }
@container (max-width:360px) {
  .overview-grid .share { grid-template-columns:1fr }
  .share-values { grid-template-columns:1fr auto 13px }
  .day-breakdown { grid-template-columns:1fr }
}
@container (max-width:760px) {
  .overview-grid { grid-template-columns:1fr }
  .overview-grid > section:nth-child(n) { padding-inline:0; border-left:0 }
  .totals > div + div { padding-left:12px }
}
@container (max-width:620px) {
  .totals { grid-template-columns:1fr 1fr }
  .totals > div:nth-child(odd) { padding-left:0; border-left:0 }
}
</style>
