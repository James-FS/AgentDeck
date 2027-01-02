<script setup lang="ts">
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { AlertTriangle, ArrowRight, ArrowUpRight, Blocks, BookOpen, ChevronLeft, ChevronRight, Database, Plug, RefreshCw } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { useDesktop } from '../../app/desktop'
import { locateTarget, type DesktopTarget } from '../../app/targets'
import { commands, type UsageGroup_Serialize as Group, type UsageQuery_Deserialize as Query } from '../../generated/bindings'
import { clientOf, usageClientLabel } from '../../shared/display'
import { useRefreshQueue } from '../../shared/useRefreshQueue'
import { summaryTokens, useSummary } from './useSummary'
import { localDay, percent, ranked, ratio, seriesColor, sumKnown, timeWindow, utcInput, useInsightView, vDrill } from '../usage/insights'
import { selectOverviewQuotas, useQuotaDisplay } from '../usage/quotaDisplay'
import TrendChart from '../usage/TrendChart.vue'
import QuotaSummary from './QuotaSummary.vue'

const ui = usePreferences()
const router = useRouter()
const desktop = isTauri()
const app = useDesktop()
const quotaDisplay = useQuotaDisplay()
const { summary, quotas, error, quotaError, planMessages, loading, read } = useSummary()
const visibleQuotaEntries = computed(() => selectOverviewQuotas(quotas.value, quotaDisplay))
const visibleQuotas = computed(() => visibleQuotaEntries.value.map(entry => entry.quota))
const offlineQuotaKeys = computed(() => new Set(visibleQuotaEntries.value.filter(entry => entry.offline).map(entry => entry.key)))
const quotaEmptyText = computed(() => quotaDisplay.mode === 'custom' ? ui.t.usageUi.quotaEmptyCustom : ui.t.usageUi.quotaEmptyAuto)
const icons = { skills: BookOpen, plugins: Blocks, mcp: Plug }
const linkError = ref('')
const breakdown = ref<Group[]>([])
const legend = ref<string[]>([])
const breakdownError = ref('')
const t = computed(() => ui.t.insights)
const today = computed(() => summary.value?.today)
const todayTokens = computed(() => today.value ? summaryTokens(today.value) : null)
const date = computed(() => summary.value!.local_day)
const viewState = useInsightView()
const chart = ref<InstanceType<typeof TrendChart>>()
const windowEnd = computed(() => viewState.overviewEnd || date.value)
const endPicker = ref<HTMLInputElement>()
const dayMs = 86_400_000
const dates = computed(() => {
  const last = Date.parse(windowEnd.value + 'T00:00Z')
  return timeWindow(last - 6 * dayMs, last, 'Trend', 0).keys
})
const chartQuery = computed(() => ({
  start_ms: localDay(dates.value[0]).start_ms, end_ms: localDay(windowEnd.value).end_ms,
  dimension: 'LocalDay' as const, utc_offset_minutes: 0,
}))
const history = ref<Group[]>([])
const historyLoading = ref(false)
const historyError = ref('')
const historyQueue = useRefreshQueue(async (query: Query, isCurrent) => {
  historyError.value = ''
  try {
    const result = await commands.getUsageSummary(query)
    if (!isCurrent()) return
    if (result.status === 'ok') history.value = result.data
    else historyError.value = ui.t.usageUi.errors[result.error]
  } catch (failure) {
    console.error(failure)
    if (isCurrent()) historyError.value = ui.t.usageUi.errors.ReadFailed
  } finally {
    if (isCurrent()) historyLoading.value = false
  }
})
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
  const next = new Date(ms).toISOString().slice(0, 10)
  selectWindow(next > date.value ? date.value : next)
}
function pickDate(event: Event) {
  const input = event.target as HTMLInputElement
  if (input.value && input.validity.valid) selectWindow(input.value)
  else input.value = windowEnd.value
}
const summaryDay = computed(() => summary.value?.local_day)
watch([summaryDay, () => viewState.overviewEnd], ([current, end], [previous, previousEnd]) => {
  if (end !== previousEnd) {
    history.value = []
    legend.value = []
  }
  historyError.value = ''
  if (!current || windowEnd.value === date.value) {
    historyQueue.cancel()
    historyLoading.value = false
    return
  }
  if (!previous || end !== previousEnd) historyLoading.value = true
  return historyQueue.start(chartQuery.value)
})
const selectedRow = computed(() => summary.value && trend.value.find(row => row.bucket === selected.value))
const selectedBucket = computed(() => selectedRow.value?.bucket)
const isToday = computed(() => selected.value === date.value)
const dimension = computed(() => selectedRow.value?.models.length ? viewState.distribution : 'Client')
const breakdownLoading = ref(false)
const breakdownQuery = computed(() => {
  const day = selectedBucket.value
  return day ? { ...localDay(day), dimension: dimension.value, utc_offset_minutes: 0 } : null
})
const breakdownQueue = useRefreshQueue(async (query: Query, isCurrent) => {
  breakdownError.value = ''
  try {
    const result = await commands.getUsageSummary(query)
    if (!isCurrent()) return
    if (result.status === 'ok') breakdown.value = result.data
    else breakdownError.value = ui.t.usageUi.errors[result.error]
  } catch (failure) {
    console.error(failure)
    if (isCurrent()) breakdownError.value = ui.t.usageUi.errors.ReadFailed
  } finally {
    if (isCurrent()) breakdownLoading.value = false
  }
})
const dayCache = computed(() => today.value ? percent(ratio(today.value.cache_hits, today.value.cache_input)) : '—')
const showParts = computed(() => viewState.overview === 'parts')
function during(first: string, last: string) {
  return { start: utcInput(localDay(first).start_ms), end: utcInput(localDay(last).end_ms), agent: '', model: '', project: '' }
}
function analytics(first: string, dim: 'Trend' | 'Model' | 'Client', last = date.value) {
  return { name: 'analytics', query: { ...during(first, last), dimension: dim, grain: 'Trend', from: 'overview' } }
}
function daySessions(row: Group) {
  return { name: 'sessions', query: { ...during(row.bucket!, row.bucket!), from: 'overview', sort: 'tokens' } }
}
function amount(value: number | null) {
  return value === null ? '—' : value.toLocaleString(ui.locale)
}
const weekTokens = computed(() => trend.value.length > 1 ? sumKnown(trend.value.map(summaryTokens)) : null)
const shares = computed(() => {
  const items = ranked(breakdown.value)
  if (dimension.value === 'Client') return { shown: items.slice(0, 5) }
  const known = items.filter(item => item.row.bucket !== null)
  const shown = known.slice(0, 3)
  const other = known.slice(3)
  const unknown = items.find(item => item.row.bucket === null)
  if (unknown) shown.push(unknown)
  return {
    shown,
    other: other.length ? {
      models: other.map(({ row }) => row.bucket),
      value: sumKnown(other.map(item => item.value)),
      share: sumKnown(other.map(item => item.share)),
    } : undefined,
  }
})
const singleModel = computed(() => {
  if (dimension.value !== 'Model' || breakdown.value.length !== 1) return false
  const { row, share, value } = shares.value.shown[0]
  const day = selectedRow.value!
  return row.bucket !== null && share === 1 && row.complete_tokens === row.requests
    && day.complete_tokens === day.requests && value === summaryTokens(day)
})
function shareColor(model: string | null) {
  if (dimension.value !== 'Model') return
  const leaders = shares.value.shown.flatMap(({ row }) => row.bucket === null ? [] : [row.bucket])
  if (!legend.value.length) return seriesColor(model ?? '', leaders)
  if (model === '*' && (!legend.value.includes('*') ||
    leaders.some(name => !legend.value.includes(name)) ||
    shares.value.other?.models.some(name => name !== null && legend.value.includes(name)))) return
  return seriesColor(model ?? '', legend.value)
}
function shareTarget(row: Group) {
  const query = { ...during(selected.value, selected.value), from: 'overview', sort: 'tokens' }
  if (dimension.value === 'Client') return { name: 'sessions', query: { ...query, family: row.bucket! } }
  return { name: 'sessions', query: row.bucket === null ? { ...query, unknown: '1' } : { ...query, model: row.bucket } }
}
watch(() => app.usageChange, change => {
  if (!change || !summary.value) return
  const { range_start, range_end } = change
  const overlaps = ({ start_ms, end_ms }: ReturnType<typeof localDay>) =>
    (range_start === null || range_start < end_ms) && (range_end === null || range_end > start_ms)
  if (viewState.overviewEnd && overlaps(chartQuery.value)) void historyQueue.refresh(chartQuery.value)
  const query = breakdownQuery.value
  if (query && overlaps(query)) void breakdownQueue.refresh(query)
}, { flush:'sync' })
watch(breakdownQuery, query => {
  breakdown.value = []
  breakdownLoading.value = !!query
  breakdownError.value = ''
  if (!query) return breakdownQueue.cancel()
  return breakdownQueue.start(query)
})
function refreshOverview() {
  void read(true)
  if (!summary.value) return
  if (viewState.overviewEnd) void historyQueue.start(chartQuery.value)
  const query = breakdownQuery.value
  if (query) void breakdownQueue.start(query)
  chart.value?.refreshModels()
}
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
  <header class="overview-header" data-tauri-drag-region="deep">
    <h1>{{ ui.t.overview }}</h1>
    <small v-if="desktop"><time v-if="summary">{{ date }} · </time>{{ ui.t.layout.localDay }}</small>
    <button v-if="desktop" class="toolbar-button refresh" :title="ui.t.desktop.refresh" :aria-label="ui.t.desktop.refresh" :disabled="loading" @click="refreshOverview">
      <RefreshCw :size="15" aria-hidden="true"/>
    </button>
  </header>
  <article class="overview">
    <p v-if="!desktop">{{ ui.t.desktop.desktopOnly }}</p>
    <p v-else-if="loading && !summary" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-if="error" role="alert">{{ ui.t.desktop.errors[error] }}</p>
    <template v-if="summary">
      <div class="overview-body">
        <div class="usage-column">
          <div class="totals">
            <div class="kpi-hero">
              <h2>{{ ui.t.today }}</h2>
              <RouterLink v-if="today" v-drill="'today'" :to="analytics(date, 'Trend')" class="hero-link">
                <b :class="{ 'long-total': todayTokens !== null && todayTokens >= 100_000_000 }">{{ amount(todayTokens) }}</b>
                <ArrowUpRight :size="16" aria-hidden="true"/>
              </RouterLink>
              <span v-else class="kpi-empty">—</span>
              <small v-if="!today" class="kpi-note">
                {{ ui.t.desktop.noRecord }}<template v-if="app.state?.collection_paused"> · {{ ui.t.desktop.paused }}</template>
              </small>
              <small v-else-if="todayTokens === null" class="kpi-note">{{ ui.t.usageUi.unavailable }}</small>
              <small v-else-if="today.complete_tokens < today.requests" class="kpi-note">{{ t.partial }}</small>
            </div>
            <div :title="t.requestHelp">
              <h2>{{ ui.t.layout.todayRequests }}</h2>
              <strong>{{ today ? amount(today.requests) : '—' }}</strong>
            </div>
            <div :title="t.cacheHelp">
              <h2>{{ t.hitRate }}</h2>
              <strong>{{ dayCache }}</strong>
              <small v-if="today" class="kpi-note">{{ t.coverage }} {{ amount(today.cache_samples) }}/{{ amount(today.requests) }}</small>
            </div>
            <div>
              <h2>{{ ui.t.usageUi.tokens.output_total }}</h2>
              <strong>{{ today ? amount(today.output_total) : '—' }}</strong>
              <small v-if="today && today.reasoning !== null" class="kpi-note">{{ ui.t.usageUi.tokens.reasoning }} {{ amount(today.reasoning) }}</small>
            </div>
          </div>

          <section class="trend-panel">
            <p v-if="historyLoading" class="empty-state" role="status">{{ ui.t.usageUi.read }}</p>
            <p v-else-if="historyError" class="empty-state" role="alert">{{ historyError }}</p>
            <TrendChart v-else ref="chart" v-model:selected="selected" class="trend" :title="t.trend" :rows="trend"
              :dates="dates" :query="chartQuery" :current="date" @legend="legend = $event">
              <div class="trend-controls">
                <small v-if="weekTokens !== null" class="week-tokens">{{ t.weekTotal }} · {{ amount(weekTokens) }} Token</small>
                <div class="trend-dates">
                  <time :datetime="dates[0]">{{ dates[0] }}</time><span aria-hidden="true">–</span>
                  <input ref="endPicker" type="date" :aria-label="t.overviewEnd" :title="t.overviewEnd" :max="date" :value="windowEnd" @change="pickDate">
                </div>
                <div class="trend-paging">
                  <button v-if="!isToday" type="button" class="toolbar-button compact-btn" @click="selectWindow(date); endPicker!.focus()">{{ t.backToToday }}</button>
                  <button type="button" class="toolbar-button icon-btn" :aria-label="t.previousWeek" :title="t.previousWeek" @click="moveWindow(-7)"><ChevronLeft :size="14" aria-hidden="true"/></button>
                  <button type="button" class="toolbar-button icon-btn" :aria-label="t.nextWeek" :title="t.nextWeek" :disabled="windowEnd === date" @click="moveWindow(7)"><ChevronRight :size="14" aria-hidden="true"/></button>
                </div>
              </div>
              <template #selection="{ segments }">
                <div class="day-readout" aria-live="polite">
                  <div class="day-inline">
                    <time class="day-date" :datetime="selected">{{ isToday ? ui.t.layout.day : selected }}</time>
                    <small v-if="!selectedRow">{{ t.noBucket }}</small>
                    <template v-else-if="!isToday">
                      <strong>{{ amount(summaryTokens(selectedRow)) }} Token</strong>
                      <small>{{ ui.t.usageUi.requests }} {{ amount(selectedRow.requests) }}</small>
                      <small>{{ t.hitRate }} {{ percent(ratio(selectedRow.cache_hits, selectedRow.cache_input)) }}</small>
                    </template>
                  </div>
                  <div class="day-actions">
                    <RouterLink v-if="selectedRow" v-drill="'selected-day'" class="day-sessions" :to="daySessions(selectedRow)">
                      {{ t.viewSessions }} <ArrowRight :size="14" aria-hidden="true"/>
                    </RouterLink>
                    <RouterLink v-drill="'analysis'" class="day-analysis" :to="analytics(dates[0], 'Trend', windowEnd)">
                      {{ ui.t.analytics }} <ArrowRight :size="14" aria-hidden="true"/>
                    </RouterLink>
                  </div>
                  <dl v-if="showParts && segments?.length" class="day-breakdown">
                    <div v-for="segment in segments" :key="segment.kind ?? segment.series" :data-kind="segment.kind" :data-series="segment.series">
                      <dt :title="segment.label">{{ segment.label }}</dt>
                      <dd :aria-label="segment.value === null ? ui.t.usageUi.unavailable : undefined">{{ amount(segment.value) }}</dd>
                    </div>
                  </dl>
                </div>
              </template>
            </TrendChart>
          </section>

          <section v-if="selectedRow || historyLoading || breakdownLoading || breakdownError" class="distribution">
            <div class="panel-head">
              <h2>{{ t.dayShare(selected, isToday) }} <small v-if="dimension === 'Client' && breakdown.length > 5">{{ t.topFive }}</small></h2>
              <div v-if="selectedRow" class="segmented pair">
                <button :aria-pressed="dimension === 'Model'" :disabled="!selectedRow.models.length" @click="viewState.distribution = 'Model'">{{ t.models }}</button>
                <button :aria-pressed="dimension === 'Client'" @click="viewState.distribution = 'Client'">{{ t.clients }}</button>
              </div>
            </div>
            <p v-if="breakdownError" role="alert">{{ breakdownError }}</p>
            <p v-else-if="breakdownLoading || historyLoading" class="panel-empty" role="status">{{ ui.t.usageUi.read }}</p>
            <small v-else-if="selectedRow && !selectedRow.models.length" class="panel-note">{{ t.noModels }}</small>
            <div v-if="shares.shown.length" class="share-list" :class="{ 'single-model':singleModel, 'by-series':viewState.overview === 'byModel' && dimension === 'Model' }">
              <RouterLink v-drill="'share'" v-for="{ row, value, share } in shares.shown" :key="row.bucket ?? ''" class="share"
                :data-client="dimension === 'Client' ? clientOf(row.bucket!) : undefined" :data-series="shareColor(row.bucket)" :to="shareTarget(row)">
                <span v-if="dimension === 'Client'" class="share-label" :title="row.bucket!">
                  <ClientIcon v-if="clientOf(row.bucket!)" :client="clientOf(row.bucket!)" :label="usageClientLabel(row.bucket!,t.unknownClient)"/><Database v-else :size="14" aria-hidden="true"/><span>{{ usageClientLabel(row.bucket!,t.unknownClient) }}</span>
                </span>
                <span v-else class="share-label" :title="row.bucket ?? t.unknown">
                  <i v-if="viewState.overview === 'byModel'" class="swatch" aria-hidden="true"/><span>{{ row.bucket ?? t.unknown }}</span>
                </span>
                <span v-if="singleModel">100%</span>
                <template v-else>
                  <span class="share-values"><small>{{ amount(value) }}</small><span>{{ percent(share) }}</span></span>
                  <div class="share-track"><i v-if="share !== null" :style="{ width: share * 100 + '%' }"/></div>
                </template>
              </RouterLink>
              <RouterLink v-if="shares.other" v-drill="'more'" class="share" :data-series="shareColor('*')" :to="analytics(selected, 'Model', selected)">
                <span class="share-label"><i v-if="viewState.overview === 'byModel'" class="swatch" aria-hidden="true"/><span>{{ t.others }}</span></span>
                <span class="share-values"><small>{{ amount(shares.other.value) }}</small><span>{{ percent(shares.other.share) }}</span></span>
                <div class="share-track"><i v-if="shares.other.share !== null" :style="{ width: shares.other.share * 100 + '%' }"/></div>
              </RouterLink>
            </div>
            <RouterLink v-if="selectedRow" v-drill="'all'" class="panel-link" :to="analytics(selected, dimension, selected)">{{ t.more }} <ArrowRight :size="14" aria-hidden="true"/></RouterLink>
          </section>
        </div>
        <aside class="overview-side">
          <section class="quota-panel">
            <p v-if="quotaError" role="alert">{{ ui.t.desktop.errors[quotaError] }}</p>
            <p v-for="message in planMessages" :key="message" role="alert">{{ message }}</p>
            <QuotaSummary :quotas="visibleQuotas" preserve-order :group-accounts="quotaDisplay.mode === 'auto'" :offline-keys="offlineQuotaKeys" :empty-text="quotaEmptyText">
              <RouterLink class="panel-head-link" :to="{ name: 'settings', hash: '#quota' }">{{ ui.t.layout.quotaSourcesLink }} <ChevronRight :size="14" aria-hidden="true"/></RouterLink>
            </QuotaSummary>
          </section>

          <section class="resources-panel">
            <div class="panel-head">
              <h2>{{ ui.t.summary }} <small>{{ summary.resources.skills + summary.resources.plugins + summary.resources.mcp }}</small></h2>
              <RouterLink class="panel-head-link" :to="{ name: 'skills', query: { library: '' } }">{{ ui.t.desktop.managed }} · {{ summary.resources.managed }}</RouterLink>
            </div>
            <div class="resource-rows">
              <RouterLink v-for="(icon, key) in icons" :key="key" class="summary" :to="{ name: key }">
                <component :is="icon" :size="14" aria-hidden="true"/><span>{{ ui.t[key] }}</span><strong>{{ summary.resources[key] }}</strong><ChevronRight :size="14" aria-hidden="true"/>
              </RouterLink>
            </div>
            <small class="resource-foot" :class="{ warn: summary.resources.abnormal > 0 }">{{ ui.t.desktop.abnormal }} · {{ summary.resources.abnormal }}</small>
            <div v-if="summary.attention.length" class="attention-inline">
              <div class="attention-head">
                <AlertTriangle :size="14" aria-hidden="true"/>
                <span>{{ ui.t.desktop.attention }} · {{ summary.attention.length }}</span>
              </div>
              <p v-if="linkError" role="alert">{{ linkError }}</p>
              <button v-for="item in summary.attention.slice(0, 3)" :key="item.target_kind + item.target_id + item.reason" class="attention-item" @click="open(item)">
                <span class="att-text" :title="ui.t.desktop.reasons[item.reason] + ' · ' + (item.target_id || ui.t.desktop.targets[item.target_kind])">
                  <span class="att-reason">{{ ui.t.desktop.reasons[item.reason] }} · </span>{{ item.target_id || ui.t.desktop.targets[item.target_kind] }}
                </span>
                <ChevronRight :size="14" aria-hidden="true"/>
              </button>
            </div>
          </section>
        </aside>
      </div>
    </template>
  </article>
</template>

<style scoped>
.overview-header { border-bottom-color: transparent }
.overview-header h1 { margin-right: 6px }
.overview-header small { margin-right: auto }
.refresh { width: 32px; height: 32px; margin-left: auto; padding: 0 }
.overview {
  container-type: inline-size;
  max-width: 1560px;
  padding: 18px var(--gutter) 20px;
}
.overview-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr) clamp(300px, 32%, 400px);
  gap: var(--gutter);
}
.usage-column { min-width: 0; container-type: inline-size }
.overview-side { border-left: 1px solid var(--line); padding-left: var(--gutter); min-width: 0 }
.resources-panel { margin-top: 20px; border-top: 1px solid var(--line); padding-top: var(--s-4) }
.totals {
  display: grid;
  grid-template-columns: minmax(max-content, 1.6fr) minmax(max-content, .85fr) minmax(106px, 1.13fr) minmax(max-content, 1fr);
  align-items: flex-start;
  gap: 14px 12px;
  padding-bottom: 22px;
  border-bottom: 1px solid var(--line);
}
.totals > div { min-width: 0; max-width: 100% }
.totals > div:not(.kpi-hero) { padding-top: 4px }
.totals h2 { margin: 0 0 5px; font-size: var(--small); font-weight: 450; color: var(--quiet) }
.totals .kpi-hero h2 { font-size: var(--meta) }
.totals .hero-link {
  display: inline-flex;
  align-items: baseline;
  gap: 6px;
  color: var(--ink);
  text-decoration: none;
}
.totals .hero-link svg { align-self: center; color: var(--quiet) }
.totals .hero-link:hover { text-decoration: none }
.totals .hero-link:hover svg { color: var(--accent) }
.totals b {
  font: 700 clamp(32px, 7.5cqi, var(--hero))/1.12 "Segoe UI Variable Display", "Segoe UI", sans-serif;
  font-variant-numeric: tabular-nums;
  letter-spacing: -.05em;
  color: var(--accent);
}
.totals b.long-total { font-size: clamp(30px, 5.8cqi, 42px) }
.totals strong, .kpi-empty {
  display: block;
  font-size: var(--kpi);
  line-height: 1.32;
  font-weight: 600;
  letter-spacing: -.025em;
  color: var(--ink);
}
.kpi-empty { color: var(--quiet); font-size: var(--hero); line-height: 1.2 }
.kpi-note { display: block; contain:inline-size; margin-top: 4px; font-size: var(--small); color: var(--quiet) }

.trend-panel {
  min-width: 0;
  padding-block: var(--s-4);
  border-bottom: 1px solid var(--line);
}
.trend-controls {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--s-2);
  order: 1;
  flex-basis: 100%;
}
.week-tokens { font-variant-numeric: tabular-nums; color: var(--quiet); font-size: var(--small); margin-right: auto }
.trend-dates { display: flex; align-items: center; gap: 4px; font-size: var(--small); color: var(--quiet) }
.trend-dates time { font-variant-numeric: tabular-nums; white-space: nowrap }
.trend-dates input {
  min-width: 0;
  height: 26px;
  padding: 0 6px;
  border: 1px solid transparent;
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font-size: var(--small);
  font-variant-numeric: tabular-nums;
}
.trend-dates input:hover { background: var(--hover); border-color: var(--line) }
.trend-paging { display: flex; align-items: center; gap: 6px }
.compact-btn { min-height: 26px; padding: 2px 8px; font-size: var(--small) }
.icon-btn { min-height: 26px; width: 26px; padding: 0 }

.overview .trend :deep(.timeline) { height: clamp(148px, 22vh, 238px); margin-bottom: 32px }
.overview .trend :deep(.chart-heading) { gap: var(--s-2) var(--s-3) }

/* Selected day inline strip — flat, zero nested box border */
.day-readout {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 6px 16px;
  padding: 3px 0 0;
  font-size: var(--small);
}
.day-inline { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 12px; min-width: 0 }
.day-date { color: var(--quiet); font-variant-numeric: tabular-nums }
.day-inline strong { font-size: var(--meta); font-weight: 600; color: var(--ink) }
.day-inline small { color: var(--quiet); font-size: var(--small) }
.day-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 12px }
.day-sessions, .day-analysis {
  display: inline-flex;
  min-height: 26px;
  align-items: center;
  gap: 4px;
  font-size: var(--small);
  font-weight: 550;
  color: var(--accent);
  text-decoration: none;
}
.day-sessions:hover, .day-analysis:hover { text-decoration: underline }
.day-analysis { color: var(--quiet); font-weight: 500 }
.day-analysis:hover { color: var(--ink) }
.day-breakdown {
  flex-basis: 100%;
  display: flex;
  flex-wrap: wrap;
  gap: 6px 20px;
  margin: 0;
  padding: 6px 0 0;
  border: 0;
  border-top: 1px solid var(--line);
  font-size: var(--small);
}
.day-breakdown div { display: inline-flex; align-items: baseline; gap: 6px }
.day-breakdown dt { color: var(--quiet) }
.day-breakdown dt::before {
  content: "";
  display: inline-block;
  width: 6px;
  height: 6px;
  margin-inline-end: 5px;
  border-radius: 50%;
  background: var(--part);
  vertical-align: middle;
}
.day-breakdown dd { margin: 0; color: var(--ink); font-weight: 550 }

.distribution { padding-top: var(--s-4) }
.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: var(--s-2);
  margin-bottom: var(--s-2);
  min-height: 28px;
}
.panel-head h2 { margin: 0; font-size: var(--body); font-weight: 600; color: var(--ink) }
.panel-head h2 small { margin-left: 4px; font-weight: 400; font-size: var(--small); color: var(--quiet) }
.panel-head-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: var(--small);
  font-weight: 500;
  color: var(--quiet);
  text-decoration: none;
  white-space: nowrap;
}
.panel-head-link:hover { color: var(--accent); text-decoration: none }

/* Distribution rows */
.single-model .share { display:flex; gap:10px; color:var(--accent); width:fit-content; max-width:100%; min-width:0 }
.single-model .share-label { color:var(--ink) }
.share-list.single-model { display:inline-grid; max-width:100%; vertical-align:middle }
.distribution:has(.single-model) .panel-link { margin:0 0 0 12px; vertical-align:middle }
.panel-empty { padding: var(--s-4) 0; color: var(--quiet); font-size: var(--meta) }
.panel-note { display: block; margin-bottom: var(--s-2); color: var(--quiet) }
.share-list { display: grid; gap: 2px }
.share {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(60px, 34%) minmax(130px, auto);
  align-items: center;
  gap: 4px 18px;
  padding: 6px 4px;
  border-radius: var(--r-sm);
  color: var(--ink);
  font-size: var(--meta);
  font-weight: 500;
  text-decoration: none;
}
.share:hover, .share:focus-visible { background: var(--hover); text-decoration: none }
.share-label { min-width: 0; display: flex; align-items: center; gap: 7px }
.share-label span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.share-label .swatch {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--part, var(--quiet));
  flex: none;
}
.share-values {
  display: grid;
  grid-template-columns: 1fr 6ch;
  grid-column: 3;
  align-items: baseline;
  column-gap: 8px;
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.share-values small { color: var(--quiet); font-size: var(--small); font-weight: 400 }
.share-values span { font-size: var(--meta); font-weight: 600; color: var(--ink) }
.share-track { grid-column: 2; grid-row: 1; height: 4px; border-radius: var(--r-bar); background: var(--track); overflow: hidden }
.share-track i { display: block; height: 100%; background: color-mix(in srgb, var(--plot) 60%, var(--surface)); border-radius: inherit }
.share:first-child .share-track i { background: var(--plot) }
.by-series .share .share-track i { background: var(--part, var(--quiet)) }
.panel-link {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-top: 5px;
  font-size: var(--small);
  font-weight: 500;
  color: var(--quiet);
  text-decoration: none;
  align-self: flex-start;
}
.panel-link:hover { color: var(--accent); text-decoration: none }

/* Quota panel tweaks */
.overview .quota-panel :deep(.quota-heading) { min-height: 28px; align-items: center; margin-bottom: var(--s-2) }
.overview .quota-panel :deep(.quota-row) { padding-block: 7px }

/* Resources & Attention */
.resource-rows { display: grid }
.summary {
  display: flex;
  align-items: center;
  width: 100%;
  gap: 10px;
  padding: 8px 4px;
  color: var(--ink);
  font-size: var(--meta);
  border-radius: var(--r-sm);
  text-decoration: none;
}
.summary strong { margin-left: auto; font-weight: 600; font-variant-numeric: tabular-nums }
.summary > svg:first-child { color: var(--quiet) }
.summary > svg:last-child { color: var(--quiet) }
.summary:hover { background: var(--hover); text-decoration: none }
.resource-foot { display: block; margin-top: 8px }
.resource-foot.warn { font-weight: 500 }
.attention-inline {
  margin-top: var(--s-4);
  padding-top: var(--s-3);
  border-top: 1px solid var(--line);
  display: grid;
  gap: 4px;
}
.attention-head {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--body);
  font-weight: 600;
  color: var(--ink);
}
.attention-head svg { color: var(--warn) }
.attention-item {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  align-items: center;
  gap: 0 6px;
  width: 100%;
  min-height: 30px;
  padding: 3px 4px;
  border: 0;
  border-radius: var(--r-xs);
  background: transparent;
  color: var(--ink);
  font-size: var(--small);
  text-align: left;
  line-height: 1.35;
}
.attention-item:hover { background: color-mix(in srgb, var(--warn) 10%, transparent) }
.att-text { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.att-reason { color: var(--quiet) }
.attention-item svg { color: var(--quiet) }

@container (max-width: 910px) {
  .overview-body { grid-template-columns: minmax(0, 1fr) }
  .overview-side { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s-5); padding: var(--s-4) 0 0; border: 0; border-top: 1px solid var(--line) }
  .resources-panel { margin: 0; padding: 0; border: 0 }
}
@container (max-width: 650px) {
  .totals { grid-template-columns: repeat(2, minmax(0, 1fr)) }
  .totals .hero-link { max-width: 100% }
}
@container (max-width: 515px) {
  .totals { grid-template-columns: .8fr 1fr minmax(max-content, 1fr) }
  .totals .kpi-hero { grid-column: 1 / -1 }
}
@container (max-width: 590px) {
  .overview-side { grid-template-columns: minmax(0, 1fr) }
  .share { grid-template-columns: minmax(0, 1fr) auto; gap: 4px 8px }
  .share-values { grid-column: 2 }
  .share-track { grid-column: 1 / -1; grid-row: 2 }
}
</style>
