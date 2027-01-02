<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import { isTauri } from '@tauri-apps/api/core'
import { useRoute, useRouter } from 'vue-router'
import { ArrowLeft, ArrowRight, ArrowUpRight, CalendarDays, Copy, Check, ListFilter, MessagesSquare, RefreshCw, ChevronLeft, ChevronRight, X } from 'lucide-vue-next'
import { antigravity, antigravityClients, clientOf, instanceLabel, localTime, manualSources, projectLabel as distinguishProject, recordedSessionId, shortSessionId, usageSourceNames, workbuddy, workbuddyClients, zcode, clientFamilies, usageClientLabel, clientInstanceKey, distinctPathLabels } from '../../shared/display'
import { summaryTokens, tokenParts } from '../overview/useSummary'
import { dismissMenu } from '../../shared/menu'
import ChooseDirectory from '../../shared/ChooseDirectory.vue'
import DeckSelect from '../../shared/DeckSelect.vue'
import TrendChart from './TrendChart.vue'
import MetricSwitch from './MetricSwitch.vue'
import UsageTable from './UsageTable.vue'
import SessionPerformance from './SessionPerformance.vue'
import RecentPerformance from './RecentPerformance.vue'
import {
  bucketStart, cacheStats, clipBucket, formatLocalRange, localPeriod, localTimezoneLabel,
  percent, periodLabel, sumKnown, timeWindow, utcInput, useInsightView, vDrill,
  performanceValue, performanceSamples, requestMetrics, turnMetrics, allTimeBounds, type PerformanceMetric,
} from './insights'
import { useRefreshQueue } from '../../shared/useRefreshQueue'
import { useDesktop } from '../../app/desktop'
import { savedText, usePreferences } from '../../app/preferences'
import {
  commands, type Agent, type Project,
  type LocalUsageSource, type RefreshUsage, type UsageError, type UsageGroup_Serialize, type UsageQuery_Deserialize,
} from '../../generated/bindings'

const { page } = defineProps<{ page: 'analytics' | 'sessions' }>()
const ui = usePreferences()
const t = computed(() => ui.t.usageUi)
const words = computed(() => ui.t.insights)
const perf = computed(() => ui.t.performance)
const desktop = isTauri()
const route = useRoute()
const router = useRouter()
const state = useDesktop()
const key = 'usage.' + page
const queryValue = (name: string) => {
  const value = route.query[name]
  return typeof value === 'string' ? value : undefined
}
const dimensions = ['Client', 'Model', 'Project', 'Trend', 'Heatmap', 'Agent'] as const
type Dimension = typeof dimensions[number]
type Scene = 'Trend' | 'Distribution' | 'Heatmap'
type Group = UsageGroup_Serialize
const counters = ['scanned_files', 'inserted', 'unsupported_files', 'unreadable_sessions', 'skipped_lines', 'unsafe_entries', 'ambiguous_files', 'quota_updates'] as const
const unassigned = 'unassigned'
const filters = {
  start: savedText(key + '.start'), end: savedText(key + '.end'),
  agent: savedText(key + '.agent'), family: savedText(key + '.family'), instance: savedText(key + '.instance'), model: savedText(key + '.model'), project: savedText(key + '.project'),
}
const { start, end, agent, family, instance, model, project } = filters
const unknown = savedText(key + '.unknown')
const weekdayHour = ref('')
const viewState = useInsightView()
const { grain, chartPage } = storeToRefs(viewState)
const metricView = page === 'analytics' ? storeToRefs(viewState).metric : ref<'tokens' | 'cache' | 'performance'>('tokens')
const order = savedText(key + '.order', 'recent')
const initialDim = dimensions.find(value => value === localStorage.getItem(key + '.dimension')) ?? 'Client'
const dimension = ref<Dimension>(initialDim)
const scene = computed<Scene>(() => dimension.value === 'Trend' ? 'Trend' : dimension.value === 'Heatmap' ? 'Heatmap' : 'Distribution')
const visibleDimensions = computed(() => dimension.value === 'Agent' ? dimensions : dimensions.filter(item=>item!=='Agent'))
const grainLabels = { Hour: 'hourly', Trend: 'daily', Month: 'monthly' } as const
const origin = computed(() => queryValue('from'))
const workspace = computed(() => queryValue('workspace'))
const workspaceTab = computed(() => queryValue('workspaceTab'))
const clientOrigin = computed(() => queryValue('client'))
const previousView = computed(() => {
  if (origin.value === 'analytics' && workspace.value) {
    return { name: 'analytics', query: { from: 'projects', workspace: workspace.value, workspaceTab: workspaceTab.value } }
  }
  if (origin.value === 'analytics' && clientOrigin.value) {
    return { name:'analytics', query:{ from:'clients', client:clientOrigin.value } }
  }
  return { name: origin.value }
})
watch(dimension, value => {
  localStorage.setItem(key + '.dimension', value)
})
watch(metricView, value => {
  if (page !== 'analytics') return
  viewState.analyticsSortKey = ''
  viewState.analyticsSortAsc = false
  if (value === 'cache') {
    viewState.analytics = 'cacheTrend'
  } else if (viewState.analytics === 'cacheTrend') {
    viewState.analytics = 'total'
  }
})
watch(() => route.query, () => {
  // An explicit identity scope (including an empty value) replaces the
  // previous page's identity scope, rather than inheriting a stale filter.
  if (['agent','family','instance'].some(field=>queryValue(field)!==undefined)) {
    agent.value=queryValue('agent')??''
    family.value=queryValue('family')??''
    instance.value=queryValue('instance')??''
  }
  for (const field of ['start', 'end', 'agent', 'family', 'instance', 'model', 'project'] as const) {
    const value = queryValue(field)
    if (value !== undefined) filters[field].value = value
  }
  if (queryValue('model') !== undefined) unknown.value = queryValue('unknown') === '1' ? '1' : ''
  const requestedMetric = queryValue('metric')
  if (page === 'sessions' && (requestedMetric === 'tokens' || requestedMetric === 'cache' || requestedMetric === 'performance')) {
    metricView.value = requestedMetric
  }
  const requested = dimensions.find(d => d === queryValue('dimension'))
  if (requested) {
    dimension.value = requested
    chartPage.value = 0
    if (queryValue('grain') === 'Trend') grain.value = 'Trend'
  }
  const slot = queryValue('slot')
  weekdayHour.value = slot && /^[0-6]-(?:[01][0-9]|2[0-3])$/.test(slot) ? slot : ''
  if (queryValue('sort') === 'tokens') order.value = 'tokens'
  if (queryValue('sort') === 'recent') order.value = 'recent'
}, { immediate: true })

const agents = ref<Agent[]>([])
const projects = ref<Project[]>([])
const optionsError = ref('')
const rows = ref<Group[]>([])
const clientInstances = ref<Group[]>([])
const observedFamilies = ref<string[]>([])
const loadedDimension = ref<UsageQuery_Deserialize['dimension']>()
const rowsReady = computed(() => rows.value.length > 0 && loadedDimension.value === query.value.dimension)
const session = ref<Group>()
const sessionId = ref('')
const detailFull = ref(false)
const detailLoading = ref(false)
const compactSessionDetail = ref(false)
let restoreFiltersOnBack=false
const detailBack = ref<HTMLButtonElement>()
const sessionPane = ref<HTMLElement>()
async function returnToSessionList(){
  compactSessionDetail.value=false
  if(restoreFiltersOnBack)filtersOpen.value=true
  restoreFiltersOnBack=false
  await nextTick()
  const pane=sessionPane.value
  const selected=pane?.querySelector<HTMLButtonElement>('button[aria-pressed=true]')??pane?.querySelector<HTMLButtonElement>('.session-list button')
  if(selected){selected.focus({preventScroll:true});selected.scrollIntoView({block:'nearest'})}
  else pane?.focus({preventScroll:true})
}
const copiedId = ref('')
const copyError = ref(false)
const heatCell = savedText(key + '.heatCell')
let restoreSession = queryValue('session') ?? localStorage.getItem(key + '.session')
let restoreHeatCell = heatCell.value
const missing = ref(false)
const report = ref<RefreshUsage>()
const error = ref<UsageError>()
const loading = ref(false)
const action = ref<'clear' | 'rebuild' | 'import'>()
const importRoot = ref('')
const importSource = ref<LocalUsageSource>('KimiCode')
watch(importSource, () => { importRoot.value = '' })
const busy = ref(false)
const cleared = ref(false)
const storedOffset = savedText(key + '.offset', '0')
const offset = ref(Number(storedOffset.value))
watch(offset, value => { storedOffset.value = String(value) })
const more = ref(false)
let revision = 0
let detailRevision = 0
let active = true
const rootEl = ref<HTMLElement>()

const bounds = computed(() => ({
  start_ms: start.value ? Date.parse(start.value + 'Z') : allTimeBounds.start_ms,
  end_ms: end.value ? Date.parse(end.value + 'Z') : allTimeBounds.end_ms,
}))
const validRange = computed(() => Number.isFinite(bounds.value.start_ms) && Number.isFinite(bounds.value.end_ms)
  && bounds.value.start_ms < bounds.value.end_ms)
const hourAllowed = computed(() => bounds.value.end_ms - bounds.value.start_ms <= 7 * 86_400_000)
const interval = computed(() => grain.value === 'Hour' && !hourAllowed.value ? 'Trend' : grain.value)
const modelOptions = ref<string[]>([])
const narrowed = computed(() => !!(agent.value || family.value || instance.value || model.value || unknown.value || project.value || weekdayHour.value))
const activeFilterCount = computed(() => {
  let count = 0
  if (agent.value || instance.value) count++
  if (family.value) count++
  if (model.value.trim() || unknown.value) count++
  if (project.value) count++
  if (weekdayHour.value) count++
  return count
})
function clearFilters() {
  agent.value = family.value = instance.value = model.value = unknown.value = project.value = weekdayHour.value = ''
}
const query = computed<UsageQuery_Deserialize>(() => ({
  ...bounds.value,
  dimension: page === 'sessions' ? 'Session' : dimension.value === 'Trend' ? interval.value : dimension.value,
  instance_id: agent.value || null,
  client_family: family.value || null,
  client_instance: instance.value || null,
  model: unknown.value ? '' : model.value.trim() || null,
  order_by_tokens: page === 'sessions' && order.value === 'tokens',
  weekday_hour: page === 'sessions' && weekdayHour.value ? weekdayHour.value : null,
  project_id: project.value || null,
  utc_offset_minutes: 0,
}))
const filtersOpen = ref(page === 'sessions' || route.hash === '#usage-controls')
const filterToggle = ref<HTMLButtonElement>()
const firstDate = ref<HTMLInputElement>()
const filtersVisible = computed(() => filtersOpen.value || !validRange.value)
async function showDates() {
  restoreFiltersOnBack=false
  filtersOpen.value = true
  await nextTick()
  firstDate.value?.focus()
}
function closeFilters() {
  if (!validRange.value) return
  restoreFiltersOnBack=false
  filtersOpen.value = false
  filterToggle.value?.focus()
}
function toggleFilters(){
  restoreFiltersOnBack=false
  filtersOpen.value=!filtersOpen.value
}
const timezoneLabel = computed(() => localTimezoneLabel())
const rangeLabel = computed(() => {
  if (!start.value && !end.value) return ui.t.layout.all
  if (!validRange.value) return words.value.customDates
  const startMs = start.value ? bounds.value.start_ms : null
  const endMs = end.value ? bounds.value.end_ms : null
  return formatLocalRange(startMs, endMs)
})
const utcRangeSummary = computed(() => {
  const stamp = (value: string) => value.replace('T', ' ').replace(/:00\.000$/, '')
  return start.value || end.value
    ? (start.value ? stamp(start.value) : '…') + ' → ' + (end.value ? stamp(end.value) : '…') + ' UTC'
    : ui.t.layout.all
})
const selectedLegacyInstance = computed({
  get: () => instance.value ? '@observed-client-instance' : agent.value,
  set: (value:string) => { if(value!=='@observed-client-instance'){instance.value='';family.value='';agent.value=value} },
})
const legacyOptions = computed(() => {
  const options=[
    { value: '', label: t.value.allAgents },
    ...agents.value.map(entry=>({value:entry.id,label:entry.name,title:entry.root})),
    antigravity, ...antigravityClients, zcode, workbuddy, ...workbuddyClients,
  ] as {value:string,label:string,title?:string}[]
  if(instance.value) options.push({value:'@observed-client-instance',label:agentName(instance.value),title:instance.value})
  if(agent.value && !usageSourceNames.has(agent.value) && !options.some(item=>item.value===agent.value))
    options.push({value:agent.value,label:agentName(agent.value),title:agent.value})
  return options
})
const familyOptions = computed(() => {
  const ids=[...new Set([...clientFamilies.map(item=>item.value), ...observedFamilies.value, ...(family.value?[family.value]:[])])]
  return [{value:'',label:words.value.allClients},...ids.map(id=>({value:id,label:usageClientLabel(id,words.value.unknownClient),title:id}))]
})
const activeFilters = computed(() => [
  { key: 'family', name: words.value.familyFilter, value: family.value && usageClientLabel(family.value,words.value.unknownClient) },
  { key: 'agent', name: instance.value ? words.value.instanceFilter : t.value.agent, value: (instance.value || agent.value) && agentName(instance.value || agent.value) },
  { key: 'model', name: t.value.model, value: unknown.value ? words.value.unknown : model.value.trim() },
  { key: 'project', name: t.value.project, value: project.value === unassigned ? t.value.unassigned : project.value && projectName(project.value) },
] as const)
function removeFilter(filterKey: 'family' | 'agent' | 'model' | 'project') {
  filters[filterKey].value = ''
  if(filterKey==='agent') instance.value=''
  if (filterKey === 'model') unknown.value = ''
  filterToggle.value?.focus()
}
const presets = [['day', 1], ['week', 7], ['month', 30], ['all', 0]] as const
const maintenance = ref<HTMLDetailsElement>()
watch(action, next => {
  if (next && maintenance.value) maintenance.value.open = false
  if (next !== 'import') importRoot.value = ''
})
function period(days: number) {
  return localPeriod(days)
}
function choosePeriod(days: number) {
  const range = period(days)
  start.value = range.start
  end.value = range.end
}
function matchesPeriod(days: number) {
  const range = period(days)
  return start.value === range.start && end.value === range.end
}

const rowsByBucket = computed(() => new Map(rows.value.map(row => [row.bucket, row])))
// Range KPIs in analytics ALWAYS reflect the full filtered query range, never shrunk by
// trend bucket or heatmap cell selection.
const scopedSession = computed(() => rows.value.find(row => row.bucket === sessionId.value))
const fullSession = computed(() => detailFull.value || !scopedSession.value)
const sessionDetails = computed(() => session.value ? (fullSession.value ? session.value : scopedSession.value) : undefined)
const scopeTimeDiffers=computed(()=>!!scopedSession.value&&!!session.value
  &&(scopedSession.value.start_ms!==session.value.start_ms||scopedSession.value.end_ms!==session.value.end_ms))
const scopeCompareKeys=['requests','input_uncached','output_total','cache_read','cache_write','reasoning','cache_samples','cache_hits','cache_input',
  'complete_tokens','measured_samples','estimated_samples','ttft_samples','duration_samples','turn_samples','avg_ttft_ms','avg_request_ms','measured_tps','estimated_tps','avg_turn_ms','avg_turn_ttft_ms','turn_tps'] as const
const scopeDiffers=computed(()=>!!scopedSession.value&&!!session.value&&(scopeTimeDiffers.value
  ||scopeCompareKeys.some(key=>scopedSession.value![key]!==session.value![key])))
function recordRange(row:Group){
  const stamp=(ms:number|null)=>ms===null?t.value.unavailable:new Date(ms).toISOString().replace('T',' ').replace(/(?:\.000)?Z$/,'')
  const first=stamp(row.start_ms),last=stamp(row.end_ms)
  return first+' → '+(row.start_ms!==null&&row.end_ms!==null&&first.slice(0,10)===last.slice(0,10)?last.slice(11):last)+' UTC'
}
function recordSpan(row:Group){
  if(row.start_ms===null||row.end_ms===null||row.end_ms<row.start_ms)return t.value.unavailable
  const seconds=(row.end_ms-row.start_ms)/1000
  const unit=seconds>=3600?'hour':seconds>=60?'minute':'second'
  const scale={hour:3600,minute:60,second:1}[unit]
  return new Intl.NumberFormat(ui.locale,{style:'unit',unit,unitDisplay:'short',maximumFractionDigits:1}).format(seconds/scale)
}
const kpiRows = computed(() => page === 'sessions'
  ? (sessionDetails.value ? [sessionDetails.value] : [])
  : rows.value)
const detailRows = computed(() => dimension.value==='Heatmap'&&heatCell.value ? rows.value.filter(row => row.bucket === heatCell.value) : rows.value)
const detailMetric = computed({get:()=>scene.value==='Heatmap'?'tokens' as const:metricView.value,set:(value:typeof metricView.value)=>{if(scene.value!=='Heatmap')metricView.value=value}})
const selectedHeatRow = computed(() => dimension.value === 'Heatmap' && heatCell.value ? rowsByBucket.value.get(heatCell.value) : undefined)
const rangeTokens = computed(() => sumKnown(kpiRows.value.map(summaryTokens)))
const cache = computed(() => cacheStats(kpiRows.value))
const requests = computed(() => kpiRows.value.reduce((sum, row) => sum + row.requests, 0))
const turnTotal = computed(() => kpiRows.value.reduce((sum, row) => sum + row.turn_samples, 0))
const measuredTotal = computed(() => kpiRows.value.reduce((sum, row) => sum + row.measured_samples, 0))
const unavailableTotal = computed(() => kpiRows.value.reduce((sum, row) => sum + row.unavailable, 0))
const partial = computed(() => kpiRows.value.some(row => row.complete_tokens < row.requests))
const timeline = computed(() => {
  const first = start.value ? bounds.value.start_ms : bucketStart(rows.value[0].bucket!, interval.value)
  const last = end.value ? bounds.value.end_ms - 1 : bucketStart(rows.value[rows.value.length - 1].bucket!, interval.value)
  return timeWindow(first, last, interval.value, chartPage.value)
})
const selectedBucket = computed({
  get() {
    const keys = timeline.value.keys
    if (keys.includes(viewState.analyticsBucket)) return viewState.analyticsBucket
    // A paged chart window can consist entirely of gaps.
    return keys.filter(k => rowsByBucket.value.has(k)).at(-1) ?? keys[keys.length - 1]
  },
  set(k: string) { viewState.analyticsBucket = k },
})
const trendPanel = ref<HTMLElement>()
const detailPanel = ref<HTMLElement>()
function jumpTo(panel: HTMLElement) {
  panel.focus({ preventScroll: true })
  panel.scrollIntoView({ block: 'start' })
}
const chartQuery = computed(() => {
  const keys = timeline.value.keys
  return {
    ...query.value,
    start_ms: clipBucket(keys[0], interval.value, bounds.value).start_ms,
    end_ms: clipBucket(keys[keys.length - 1], interval.value, bounds.value).end_ms,
  }
})
const requestPeak = computed(() => rows.value.reduce((max, row) => Math.max(max, row.requests), 0))

const calendar = computed(() => {
  if (!viewState.calendarOpen || !rows.value.length) return []
  const lastBucket = rows.value[rows.value.length - 1].bucket
  const last = lastBucket ? Date.parse(lastBucket + 'T00:00Z') : NaN
  if (!Number.isFinite(last)) return []
  const monday = last - (new Date(last).getUTCDay() + 6) % 7 * 86400000
  const first = monday - 84 * 86400000
  return Array.from({ length: (last - first) / 86400000 + 1 }, (_, i) => {
    const date = new Date(first + i * 86400000).toISOString().slice(0, 10)
    const row = rowsByBucket.value.get(date)
    const cellLabel = date + ' · ' + (row ? t.value.requests + ' ' + display(row.requests) : ui.t.noRecord)
    const stamp = first + i * 86400000
    return { date, row, label: cellLabel, outside: stamp + 86400000 <= bounds.value.start_ms || stamp >= bounds.value.end_ms }
  })
})
const ranking = computed(() => {
  const d = dimension.value
  return page === 'analytics' && d !== 'Trend' && d !== 'Heatmap' ? d : undefined
})
function groupTrend(row: Group) {
  if (dimension.value === 'Model') {
    model.value = row.bucket ?? ''
    unknown.value = row.bucket === null ? '1' : ''
  } else if (dimension.value === 'Client') {
    const child = clientInstances.value.includes(row)
    if(child){const key=clientInstanceKey(row.bucket!);family.value=key.family;instance.value=key.instance}
    else family.value=row.bucket!
    if(metricView.value==='tokens')viewState.analytics='total'
  } else if (dimension.value === 'Agent') {
    if (!antigravityClients.some(item => item.value === agent.value)) agent.value = row.bucket ?? ''
  } else if (dimension.value === 'Project') {
    project.value = row.bucket ?? unassigned
  }
  dimension.value = 'Trend'
}
const chartSubModes = computed(() => metricView.value === 'cache'
  ? ['cacheTrend'] as const
  : ['total', 'parts', 'byModel', 'byClient'] as const)
const selectedPerformance = ref<PerformanceMetric>('turn_tps')
const hasTurnTiming = computed(() => rows.value.some(row => row.turn_samples > 0))
const turnOptions = computed(() => turnMetrics.map(value => ({ value, label:t.value.perf[value] })))
const requestOptions = computed(() => requestMetrics.map(value => ({ value, label:t.value.perf[value] })))
const performanceGroups = computed(() => [
  ...(hasTurnTiming.value ? [{ label:perf.value.turns, options:turnOptions.value }] : []),
  { label:perf.value.requests, options:requestOptions.value },
])
const performanceMetric = computed({
  get() {
    const relevant: readonly PerformanceMetric[] = hasTurnTiming.value && !viewState.performanceRequests ? turnMetrics : requestMetrics
    if (relevant.includes(selectedPerformance.value)) return selectedPerformance.value
    return relevant.find(metric => rows.value.some(row => performanceValue(row, metric) !== null)) ?? relevant[0]
  },
  set(metric: PerformanceMetric) {
    selectedPerformance.value = metric
    viewState.performanceRequests = (requestMetrics as readonly PerformanceMetric[]).includes(metric)
  },
})
const turnMetric = computed(() => (turnMetrics as readonly PerformanceMetric[]).includes(performanceMetric.value))
const performanceMissing = computed(() => rows.value.every(row => performanceValue(row, performanceMetric.value) === null))
const chartTitle = computed(() => metricView.value === 'cache' ? words.value.cacheUsageTrend :
  metricView.value === 'performance' ? words.value.performanceTrend : words.value.trend)
const breakdownParts = computed(() => tokenParts.filter(part => part !== 'output_total'))
function total(part: typeof tokenParts[number]) {
  return sumKnown(kpiRows.value.map(r => r[part]))
}
const reasoningTotal = computed(() => sumKnown(kpiRows.value.map(r => r.reasoning)))
function resetDetail() {
  ++detailRevision
  session.value = undefined
  sessionId.value = ''
  detailFull.value = false
  detailLoading.value = false
  compactSessionDetail.value = false
  if(restoreFiltersOnBack)filtersOpen.value=true
  restoreFiltersOnBack=false
  copiedId.value = ''
  copyError.value = false
  heatCell.value = ''
  missing.value = false
}
function saveScroll() {
  if (page !== 'analytics') return
  const scroller = rootEl.value?.closest('main')
  if (scroller) viewState.analyticsScrollTop = scroller.scrollTop
}
async function restoreScroll() {
  if (page !== 'analytics' || !viewState.returning) return
  await nextTick()
  const scroller = rootEl.value?.closest('main')
  if (scroller && viewState.analyticsScrollTop > 0) {
    scroller.scrollTop = viewState.analyticsScrollTop
  }
}
type ReadRequest = { pageOffset: number; keepSelection: boolean; background: boolean }
const readQueue = useRefreshQueue(async ({ pageOffset, keepSelection, background }: ReadRequest, isCurrent) => {
  let preferredSession = keepSelection ? restoreSession || sessionId.value : null
  const explicitSession=page==='sessions'&&!!restoreSession&&queryValue('session')===restoreSession
  let preferredHeatCell = keepSelection ? heatCell.value || restoreHeatCell : ''
  const request = ++revision
  if (!background) {
    resetDetail()
    offset.value = pageOffset
    rows.value = []
    clientInstances.value = []
    loadedDimension.value = undefined
    more.value = false
  }
  error.value = undefined
  if (!validRange.value) {
    loading.value = false
    error.value = 'InvalidRange'
    return
  }
  const criteria = query.value
  if (!background) loading.value = true
  const result = await (page === 'analytics'
    ? (criteria.dimension==='Client'? commands.getClientUsageSummary(criteria):commands.getUsageSummary(criteria))
    : commands.listSessions(criteria, pageOffset))
  if (!isCurrent() || request !== revision) return
  if (background) {
    preferredSession = sessionId.value || restoreSession
    preferredHeatCell = heatCell.value || restoreHeatCell
  }
  loading.value = false
  if (result.status === 'error') error.value = result.error
  else {
    const data=Array.isArray(result.data)?result.data:result.data.clients
    if (pageOffset > 0 && !data.length && keepSelection) return read(0, true)
    more.value = page === 'sessions' && data.length === 50
    clientInstances.value=Array.isArray(result.data)?[]:result.data.instances
    if(criteria.dimension==='Client')observedFamilies.value=[...new Set([...observedFamilies.value,...data.map(row=>row.bucket!)])]
    rows.value = data
    loadedDimension.value = criteria.dimension
    if (criteria.model === null) {
      modelOptions.value = [...new Set(data.flatMap(row => row.models))].sort()
    }
    if (page === 'sessions' && preferredSession) {
      const match = rows.value.find(row => row.bucket === preferredSession)
      const target = match?.bucket ?? (origin.value === 'monitor'||explicitSession ? preferredSession : rows.value[0]?.bucket)
      localStorage.removeItem(key + '.session')
      if (target) void openSession(target, background && target === sessionId.value)
      else if (background) resetDetail()
    }
    if (preferredHeatCell && dimension.value === 'Heatmap') {
      heatCell.value = rows.value.find(row => row.bucket === preferredHeatCell)?.bucket ?? rows.value[0]?.bucket ?? ''
    }
    restoreSession = null
    restoreHeatCell = ''
    void restoreScroll()
  }
})
function read(pageOffset = 0, keepSelection = false): Promise<void> {
  return readQueue.start({ pageOffset, keepSelection, background:false })
}

function stepSession(event: KeyboardEvent, delta: number) {
  const current = event.currentTarget as HTMLButtonElement
  const buttons = Array.from(current.closest('ul')!.querySelectorAll('button'))
  const next = buttons[buttons.indexOf(current) + delta]
  if (next) {
    next.focus()
    next.click()
  }
}
async function openSession(id: string, background = false) {
  const request = ++detailRevision
  if (sessionId.value !== id) { detailFull.value = false; copiedId.value = ''; copyError.value = false }
  sessionId.value = id
  if (!background) {
    session.value=undefined
    detailLoading.value=true
    compactSessionDetail.value=true
    void nextTick(()=>{
      if(request===detailRevision&&detailBack.value?.offsetParent){
        if(filtersOpen.value&&validRange.value){restoreFiltersOnBack=true;filtersOpen.value=false}
        detailBack.value.focus({preventScroll:true})
      }
    })
  }
  error.value = undefined
  missing.value = false
  try{
    const result = await commands.getSession(id)
    if (request !== detailRevision || !active) return
    if (result.status === 'error') error.value = result.error
    else if (result.data === null) { session.value = undefined; missing.value = true; localStorage.removeItem(key+'.session') }
    else {
      session.value = result.data
      localStorage.setItem(key + '.session', id)
    }
  }catch(failure){
    console.error(failure)
    if(request===detailRevision&&active)error.value='ReadFailed'
  }finally{
    if(request===detailRevision&&active)detailLoading.value=false
  }
}
function uid(bucket: string | null) {
  return recordedSessionId(bucket)??t.value.unassigned
}
function agentName(id: string | null) {
  if (id && usageSourceNames.has(id)) return instanceLabel(id)
  return id === null ? t.value.unassigned : (agents.value.find(entry => entry.id === id)?.name ?? id)
}
function observedInstanceName(id:string){
  const entry=agents.value.find(item=>item.id===id)
  if(!entry)return agentName(id)
  const peers=agents.value.filter(item=>item.name===entry.name)
  return peers.length>1?entry.name+' · '+distinctPathLabels(peers.map(item=>item.root)).get(entry.root):entry.name
}
function projectLabel(entry:Project){ return distinguishProject(entry,projects.value) }
function projectName(root: string | null) {
  if (root === null) return t.value.unassigned
  const project = projects.value.find(entry => entry.root === root)
  return project ? projectLabel(project) : root
}
function sessionName(row: Group) {
  return row.bucket===null?t.value.session:shortSessionId(uid(row.bucket))
}
async function copySessionId() {
  if (!session.value) return
  const id = uid(session.value.bucket)
  copyError.value = false
  try {
    await navigator.clipboard.writeText(id)
    if (session.value && uid(session.value.bucket) === id) copiedId.value = id
  } catch {
    if (session.value && uid(session.value.bucket) === id) copyError.value = true
  }
}
function label(row: Group) {
  if (page === 'sessions') return uid(row.bucket)
  if (query.value.dimension === 'Model') return row.bucket ?? words.value.unknown
  if (query.value.dimension === 'Heatmap') return t.value.weekdays[Number(row.bucket![0])] + ' ' + row.bucket!.slice(2) + ':00 UTC'
  if (query.value.dimension === 'Client') return clientInstances.value.includes(row) ? observedInstanceName(clientInstanceKey(row.bucket!).instance) : usageClientLabel(row.bucket!,words.value.unknownClient)
  if (query.value.dimension === 'Agent') return agentName(row.bucket)
  if (query.value.dimension === 'Project') return projectName(row.bucket)
  return row.bucket ?? t.value.unassigned
}
function display(value: number | null) {
  return value == null ? t.value.unavailable : new Intl.NumberFormat(ui.locale, { maximumFractionDigits: 3 }).format(value)
}
function time(value: number | null) {
  return value == null ? t.value.unavailable : new Date(value).toISOString()
}
function cellKey(day: number, hour: number) {
  return day + '-' + String(hour).padStart(2, '0')
}
function heatLevel(row: Group | undefined) {
  return row ? Math.ceil(4 * row.requests / requestPeak.value) : 0
}
function drill(row: Group) {
  const next: Record<string, string> = {
    start: start.value, end: end.value, agent: agent.value, family: family.value, instance: instance.value,
    project: project.value, model: model.value, unknown: unknown.value, from: 'analytics', sort: 'tokens', metric:scene.value==='Heatmap'?'tokens':metricView.value,
  }
  if (origin.value === 'projects' && workspace.value) {
    next.workspace = workspace.value
    if (workspaceTab.value) next.workspaceTab = workspaceTab.value
  }
  if (origin.value === 'clients' && clientOrigin.value) next.client = clientOrigin.value
  if (query.value.dimension === 'Model') {
    next.model = row.bucket ?? ''
    next.unknown = row.bucket === null ? '1' : ''
  }
  if(query.value.dimension==='Client'){
    if(clientInstances.value.includes(row)){const key=clientInstanceKey(row.bucket!);next.family=key.family;next.instance=key.instance}
    else next.family=row.bucket!
  }
  if (query.value.dimension === 'Agent' && !agent.value) next.agent = row.bucket!
  if (query.value.dimension === 'Project') next.project = row.bucket ?? unassigned
  if (query.value.dimension === 'Heatmap') next.slot = row.bucket!
  if (dimension.value === 'Trend') {
    const range = clipBucket(row.bucket!, interval.value, bounds.value)
    next.start = utcInput(range.start_ms)
    next.end = utcInput(range.end_ms)
  }
  return { name: 'sessions', query: next }
}

async function run(next: 'refresh' | 'rebuild' | 'clear' | 'import') {
  const root = importRoot.value.trim()
  report.value = undefined
  busy.value = true
  action.value = undefined
  cleared.value = false
  error.value = undefined
  try {
    if (next === 'clear') {
      const result = await commands.clearUsageRange(bounds.value)
      if (!active) return
      if (result.status === 'error') { error.value = result.error; return }
      cleared.value = true
    } else {
      const result = await (next === 'import' ? commands.importLocalUsage(importSource.value, root) : commands.refreshUsage(next === 'rebuild'))
      if (!active) return
      if (result.status === 'error') { error.value = result.error; return }
      report.value = result.data
    }
    await read()
  } finally {
    if (active) busy.value = false
  }
}

async function loadOptions() {
  const [instanceResult, projectResult] = await Promise.all([commands.listAgents(), commands.listProjects()])
  if (!active) return
  if (instanceResult.status === 'ok') {
    agents.value = instanceResult.data
  }
  if (projectResult.status === 'ok') {
    projects.value = projectResult.data
    if (project.value && project.value !== unassigned && !projects.value.some(item => item.root === project.value)) project.value = ''
  }
  const failures = [instanceResult, projectResult].flatMap(result => result.status === 'error'
    ? [ui.t[result.error.kind] + ' · ' + result.error.context] : [])
  optionsError.value = failures.join(' · ')
}
onBeforeUnmount(() => {
  active = false
  ++revision
  ++detailRevision
})
async function revealSection() {
  if (!desktop) return
  if (route.hash === '#quota') {
    void router.replace({ name: 'settings', hash: '#quota' })
    return
  }
  if (route.hash === '#usage-controls') {
    await showDates()
    document.getElementById('usage-controls')?.scrollIntoView({ block: 'start' })
  }
}
onMounted(revealSection)
watch(() => route.hash, revealSection, { flush: 'post' })
if (desktop) {
  watch([query,()=>page==='sessions'?route.query:undefined], ([criteria,location],[previousCriteria,previousLocation]) => {
    if(route.name!==page)return
    const target=location!==previousLocation&&typeof location?.session==='string'&&location.session?location.session:undefined
    if(criteria===previousCriteria&&!target)return
    if(target)restoreSession=target
    if (page === 'analytics') chartPage.value = 0
    action.value = undefined
    cleared.value = false
    void read(0,!!target)
  })
  void read(Object.keys(route.query).length ? 0 : offset.value, true)
  watch(() => state.usageChange, change => {
    if (!change || busy.value || action.value) return
    // Whole-session details may span dates outside the visible list filters.
    // Refresh them on any relevant record change, even outside the list scope.
    if (page !== 'sessions' && ((change.range_start !== null && change.range_start >= bounds.value.end_ms) ||
      (change.range_end !== null && change.range_end <= bounds.value.start_ms))) return
    void readQueue.refresh({ pageOffset:offset.value, keepSelection:true, background:true })
  }, { flush:'sync' })
  watch(() => state.resources, loadOptions, { immediate: true })
}
</script>

<template>
  <header class="usage-heading" data-tauri-drag-region="deep">
    <RouterLink v-if="origin === 'monitor'" :to="{name:'monitor'}" class="origin" :aria-label="words.previous" :title="words.previous"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <RouterLink v-else-if="origin === 'analytics' || origin === 'overview'" :to="previousView" class="origin" @click="viewState.returning = true" :aria-label="words.previous" :title="words.previous"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <RouterLink v-else-if="origin === 'projects' && workspace" :to="{name:'projects', query:{ workspace, tab:workspaceTab }}" class="origin" :aria-label="ui.t.documents.workspace" :title="ui.t.documents.workspace"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <RouterLink v-else-if="origin === 'clients' && clientOrigin" :to="{ name:'clients', query:{ target:clientOrigin } }" class="origin" :aria-label="words.previous" :title="words.previous"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <h1>{{ ui.t[page] }}</h1>
    <template v-if="desktop && page === 'analytics'">
      <button class="toolbar-button" :disabled="busy || !!action" @click="run('refresh')"><RefreshCw :size="14" aria-hidden="true"/>{{ t.refresh }}</button>
      <details class="maintenance" ref="maintenance" @focusout="dismissMenu" @keydown.esc.prevent="dismissMenu">
        <summary class="control">{{ ui.t.layout.maintenance }}</summary>
        <div>
          <button :disabled="busy || !!action" @click="action = 'import'">{{ words.importUsage }}</button>
          <button :disabled="busy || !!action" @click="action = 'rebuild'">{{ t.rebuild }}</button>
          <button class="destructive" :disabled="busy || !!action || !validRange || !start || !end" @click="action = 'clear'">{{ t.clear }}</button>
          <small>{{ t.dateHelp }}</small>
        </div>
      </details>
    </template>
  </header>
  <article v-if="!desktop"><p>{{ t.desktop }}</p></article>
  <article v-else ref="rootEl" class="usage" :class="{ sessions: page === 'sessions', 'show-session-detail':page==='sessions'&&compactSessionDetail }" @click="saveScroll">
    <div class="periods">
      <button v-for="[presetKey, days] in presets" :key="presetKey" :aria-pressed="matchesPeriod(days)" :disabled="busy" @click="choosePeriod(days)">{{ ui.t.layout[presetKey] }}</button>
      <button class="date-range"
        :title="words.rangeUtc + ': ' + utcRangeSummary" :disabled="busy" @click="showDates">
        <CalendarDays :size="14" aria-hidden="true"/>{{ page === 'analytics' ? rangeLabel + ' · ' + timezoneLabel : (start || end ? utcRangeSummary : ui.t.layout.all + ' · UTC') }}
      </button>
      <button ref="filterToggle" class="filter-toggle control" :aria-expanded="filtersVisible" :disabled="!validRange" aria-controls="usage-controls" @click="toggleFilters">
        <ListFilter :size="14" aria-hidden="true"/>{{ filtersVisible ? ui.t.layout.hideFilters : ui.t.layout.filters }}<template v-if="activeFilterCount"> ({{ activeFilterCount }})</template>
      </button>
      <template v-if="narrowed && !filtersVisible">
        <template v-for="item in activeFilters" :key="item.key">
          <button v-if="item.value" class="applied-filter" :title="item.key === 'project' && project !== unassigned ? project : item.name + ' · ' + item.value" :disabled="busy"
            :aria-label="words.removeFilter + ' · ' + item.name + ' · ' + item.value" @click="removeFilter(item.key)">
            <span>{{ item.name }} · {{ item.value }}</span><X :size="14" aria-hidden="true"/>
          </button>
        </template>
      </template>
      <button v-if="narrowed" class="clear-filters" :disabled="busy" @click="clearFilters(); filterToggle?.focus()">{{ words.clearFilters }}</button>
      <div v-if="page === 'sessions'" class="segmented session-order">
        <button :aria-pressed="order === 'recent'" @click="order = 'recent'">{{ words.recent }}</button>
        <button :aria-pressed="order === 'tokens'" @click="order = 'tokens'">{{ words.largest }}</button>
      </div>
    </div>
    <fieldset v-show="filtersVisible" id="usage-controls" class="controls" :disabled="busy" @keydown.esc="closeFilters">
      <label>{{ t.start }}<input ref="firstDate" v-model="start" type="datetime-local" step="0.001" :aria-label="t.start"></label>
      <label>{{ t.end }}<input v-model="end" type="datetime-local" step="0.001" :aria-label="t.end"></label>
      <label>{{ words.familyFilter }}
        <DeckSelect v-model="family" :label="words.familyFilter" :options="familyOptions" @change="agent=instance=''"/>
      </label>
      <label>{{ t.agent }}
        <DeckSelect
          v-model="selectedLegacyInstance"
          :label="t.agent"
          :options="legacyOptions"
          :groups="[{
            label: words.manual,
            options: Object.values(manualSources).map(source => ({ value: source.id, label: source.name })),
          }]"
        />
      </label>
      <label>{{ t.model }}
        <button v-if="unknown" class="unknown-model" :aria-label="words.modelFilter" @click="unknown = ''">{{ words.unknown }}<X :size="14" aria-hidden="true"/></button>
        <input v-else v-model="model" list="usage-models" autocomplete="off" :placeholder="t.allModels" :aria-label="t.model">
        <datalist id="usage-models"><option v-for="name in modelOptions" :key="name" :value="name"/></datalist>
      </label>
      <label>{{ t.project }}
        <DeckSelect
          v-model="project"
          :label="t.project"
          :options="[
            { value: '', label: t.allProjects },
            { value: unassigned, label: t.unassigned },
            ...projects.map(entry => ({ value: entry.root, label: projectLabel(entry), title: entry.root })),
          ]"
          @change="project === unassigned && page === 'analytics' && (dimension = 'Project')"
        />
      </label>
      <small v-if="page === 'analytics'" class="range-note">{{ words.localRangeNote }} · {{ utcRangeSummary }} · {{ words.utcBucketNote }}</small>
    </fieldset>

    <button v-if="page === 'sessions' && weekdayHour" class="unknown-model" :aria-label="words.clearHour" @click="weekdayHour = ''">
      {{ t.weekdays[Number(weekdayHour[0])] }} {{ weekdayHour.slice(2) }}:00 UTC <X :size="14" aria-hidden="true"/>
    </button>
    <p v-if="project === unassigned">{{ t.unassignedNote }}</p>
    <p v-if="optionsError" role="alert">{{ optionsError }}</p>

    <template v-if="page === 'analytics'">
      <form v-if="action === 'import'" class="usage-import" @submit.prevent="run('import')">
        <div class="heading-line">
          <h2>{{ words.importUsage }}</h2>
          <DeckSelect
            v-model="importSource"
            :label="words.importSource"
            trigger-class="usage-import-select"
            :options="(Object.entries(manualSources) as [LocalUsageSource, { id: string; name: string }][]).map(([id, source]) => ({ value: id, label: source.name }))"
          />
        </div>
        <p>{{ words.folderHelp[importSource] }} {{ words.importHelp }}</p>
        <div class="heading-line">
          <input v-model="importRoot" :placeholder="words.usageFolder" :aria-label="words.usageFolder" required>
          <ChooseDirectory :disabled="busy" @selected="importRoot = $event"/>
          <button class="primary" type="submit" :disabled="busy || !importRoot.trim()">{{ words.confirmUsage }}</button>
          <button type="button" @click="action = undefined">{{ ui.t.cancel }}</button>
        </div>
        <code v-if="importRoot">{{ importRoot }}</code>
      </form>
      <div v-else-if="action" class="confirmation">
        <p>{{ action === 'clear' ? t.clearImpact : t.rebuildImpact }}</p>
        <p v-if="action === 'clear'">{{ time(bounds.start_ms) }} → {{ time(bounds.end_ms) }}</p>
        <button :class="{ destructive: action === 'clear' }" @click="run(action)">{{ action === 'clear' ? t.clearConfirm : t.rebuild }}</button>
        <button @click="action = undefined">{{ ui.t.cancel }}</button>
      </div>
      <p v-if="cleared" role="status">{{ t.cleared }}</p>
      <p v-if="busy" role="status">{{ t.read }}</p>
      <ul v-if="report" class="counters" role="status" :aria-label="words.results">
        <li v-for="counter in counters" :key="counter" :class="{ issue: counter === 'unreadable_sessions' && report[counter] }">{{ t.stats[counter] }} · <strong>{{ report[counter] }}</strong></li>
        <li><button :aria-label="words.dismiss" @click="report = undefined"><X :size="14" aria-hidden="true"/></button></li>
      </ul>
    </template>

    <p v-if="loading" role="status">{{ t.read }}</p>
    <p v-if="error" role="alert">{{ t.errors[error] }}</p>

    <template v-if="page === 'analytics'">
      <div class="analytics-metrics">
        <div v-if="scene!=='Heatmap'" class="metric-control"><MetricSwitch v-model="metricView"/></div>
        <div v-if="rowsReady" class="metrics-head" :class="scene==='Heatmap'?'activity':metricView">
          <template v-if="scene==='Heatmap'">
            <div class="total-tokens" :title="words.requestHelp"><small>{{t.requests}}</small><strong>{{display(requests)}}</strong></div>
            <div><small>{{words.heatmapSlots}}</small><strong>{{display(rows.filter(row=>row.requests>0).length)}}</strong></div>
            <div><small>{{words.heatmapPeak}}</small><strong>{{display(requestPeak)}}</strong></div>
          </template>
          <template v-else-if="metricView === 'tokens'">
            <div class="total-tokens">
              <small>{{ ui.t.layout.tokens }}</small>
              <strong>{{ display(rangeTokens) }}</strong>
            </div>
            <div :title="words.requestHelp"><small>{{ t.requests }}</small><strong>{{ display(requests) }}</strong></div>
            <div><small>{{ t.tokens.output_total }}</small><strong>{{ display(total('output_total')) }}</strong></div>
          </template>
          <template v-else-if="metricView === 'cache'">
            <div class="total-tokens" :title="words.cacheHelp">
              <small>{{ words.hitRate }}</small>
              <strong>{{ percent(cache.rate) }}</strong>
            </div>
            <div><small>{{ words.hits }}</small><strong>{{ display(cache.hits) }}</strong></div>
            <div><small>{{ words.eligible }}</small><strong>{{ display(cache.input) }}</strong></div>
            <div><small>{{ words.coverage }}</small><strong>{{ display(cache.samples) }} / {{ display(requests) }}</strong></div>
          </template>
          <template v-else>
            <div class="total-tokens"><small>{{ perf.records }}</small><strong>{{ display(requests) }}</strong></div>
            <div v-if="turnTotal"><small>{{ perf.turnCount }}</small><strong>{{ display(turnTotal) }}</strong></div>
            <div><small>{{ perf.coverage }}</small><strong>{{ requests ? percent(measuredTotal / requests) : t.unavailable }}</strong></div>
            <div><small>{{ perf.unavailable }}</small><strong>{{ display(unavailableTotal) }}</strong></div>
          </template>
        </div>
      </div>
      <div v-if="rowsReady && scene!=='Heatmap' && metricView === 'tokens'" class="breakdown-strip" :class="{ 'with-legend': scene === 'Trend' && viewState.analytics === 'parts' }">
        <span v-for="part in breakdownParts" :key="part" :data-kind="part">{{ t.tokens[part] }} <strong>{{ display(total(part)) }}</strong></span>
        <span v-if="reasoningTotal !== null">{{ t.tokens.reasoning }} <strong>{{ display(reasoningTotal) }}</strong></span>
        <small>{{ t.reasoningNote }}</small>
        <small v-if="partial">{{ words.partial }}</small>
      </div>

      <!-- Compare clients directly; the old Agent dimension remains reachable
           from an explicit saved view or legacy deep link. -->
      <div class="controls view-tabs">
        <div class="scene-switch" role="group" :aria-label="ui.t.analytics">
          <button v-for="dim in visibleDimensions" :key="dim"
            :aria-pressed="dimension === dim" :disabled="busy" @click="dimension=dim">
            {{ dim==='Heatmap'?words.heatmapShort:t.dimensions[dim] }}
          </button>
        </div>
        <div v-if="scene === 'Trend'" class="segmented grain">
          <button v-for="(word, unit) in grainLabels" :key="unit" :disabled="busy || (unit === 'Hour' && !hourAllowed)"
            :title="unit === 'Hour' && !hourAllowed ? words.hourHint : undefined" :aria-pressed="interval === unit" @click="grain = unit">{{ words[word] }}</button>
        </div>
      </div>

      <div v-if="scene === 'Trend' && rowsReady" class="trend-layout" :class="{ 'with-calendar': query.dimension === 'Trend' && viewState.calendarOpen }">
        <section ref="trendPanel" tabindex="-1" class="trend-panel" :aria-label="chartTitle">
          <TrendChart v-model:selected="selectedBucket" :rows="rows" :dates="timeline.keys" :query="chartQuery" :title="chartTitle"
            :available-modes="chartSubModes" :performance-metric="metricView === 'performance' ? performanceMetric : undefined">
            <DeckSelect v-if="metricView === 'performance'" v-model="performanceMetric" :label="words.performanceMetric"
              :groups="performanceGroups" trigger-class="performance-plot-select"/>
            <button v-if="interval === 'Trend'" class="calendar-toggle" :aria-expanded="viewState.calendarOpen"
              aria-controls="usage-calendar" @click="viewState.calendarOpen = !viewState.calendarOpen">
              <CalendarDays :size="14" aria-hidden="true"/>{{ ui.t.calendar }}
            </button>
            <div v-if="timeline.older || timeline.newer" class="chart-pager">
              <button :disabled="!timeline.older" :aria-label="words.older" @click="chartPage++"><ChevronLeft :size="14" aria-hidden="true"/></button>
              <button :disabled="!timeline.newer" :aria-label="words.newer" @click="chartPage--"><ChevronRight :size="14" aria-hidden="true"/></button>
            </div>
            <template #selection="{ row, preview }">
              <div class="period-summary">
                <span aria-live="polite">
                  <small>{{ words.selectedPeriod }} ·</small>
                  <time :datetime="selectedBucket">{{ periodLabel(selectedBucket) }} UTC</time>
                  <strong>{{ preview }}</strong>
                  <small v-if="row && metricView === 'performance'">{{ display(row[performanceSamples[performanceMetric]]) }} {{ turnMetric ? perf.turnUnit : words.samples }}</small>
                  <small v-if="row">{{ t.requests }} {{ display(row.requests) }}</small>
                </span>
                <RouterLink v-if="row" class="period-sessions" v-drill="'selected-period'" :to="drill(row)">
                  {{ interval === 'Hour' ? words.viewHour : interval === 'Month' ? words.viewMonth : words.viewSessions }}
                  <ArrowRight :size="14" aria-hidden="true"/>
                </RouterLink>
              </div>
            </template>
          </TrendChart>
          <small v-if="metricView === 'performance' && performanceMissing" class="missing-trend" role="status">{{ words.noTimingTrend }}</small>
          <div v-if="timeline.older || timeline.newer" class="axis">
            <small>{{ periodLabel(timeline.keys[0]) }} – {{ periodLabel(timeline.keys.at(-1)!) }} · UTC</small>
            <small>{{ words.trendScope }}</small>
          </div>
        </section>
        <section v-if="query.dimension === 'Trend' && viewState.calendarOpen && calendar.length" class="activity-calendar" id="usage-calendar" :aria-label="ui.t.calendar">
          <h2>{{ ui.t.calendar }}</h2>
          <small>{{ ui.t.calendarScope }}</small>
          <div class="days">
            <small v-for="name in t.weekdays.slice(1).concat(t.weekdays[0])" :key="name">{{ name }}</small>
            <template v-for="day in calendar" :key="day.date">
              <RouterLink v-if="day.row" v-drill="'calendar'" :to="drill(day.row)" :title="day.label" :aria-label="day.label"
                :style="{ '--level': (20 + 80 * day.row.requests / requestPeak) + '%' }" />
              <span v-else :class="{ outside: day.outside }" :title="day.outside ? day.date : day.label"/>
            </template>
          </div>
          <div class="axis"><small>{{ calendar[0].date }}</small><small>{{ calendar[calendar.length - 1].date }}</small></div>
        </section>
      </div>
    </template>

    <div v-if="!loading && !error && !rows.length" class="empty-state">
      <p role="status">{{ t.noData }}</p>
      <button v-if="start || end || narrowed" class="ghost" @click="choosePeriod(0); clearFilters()">{{ ui.t.layout.resetRange }}</button>
      <RouterLink v-else :to="{ name: 'settings', hash: '#background' }">{{ ui.t.desktop.background }}</RouterLink>
    </div>

    <div v-if="page === 'analytics' && query.dimension === 'Heatmap' && rowsReady" class="scroll" role="region" :aria-label="t.heatmapLabel" tabindex="0">
      <table class="heatmap" :aria-label="t.heatmapLabel">
        <caption>{{ t.heatmapLabel }}</caption>
        <thead><tr><th scope="col">{{ t.hour }}</th><th v-for="hour in 24" :key="hour" scope="col">{{ hour - 1 }}</th></tr></thead>
        <tbody>
          <tr v-for="(day, dayIndex) in t.weekdays" :key="day">
            <th scope="row">{{ day }}</th>
            <td v-for="hour in 24" :key="hour">
              <button v-if="rowsByBucket.has(cellKey(dayIndex, hour - 1))" class="heat"
                :data-level="heatLevel(rowsByBucket.get(cellKey(dayIndex, hour - 1)))"
                :aria-label="day + ' ' + (hour - 1) + ' · ' + t.requests + ' · ' + rowsByBucket.get(cellKey(dayIndex, hour - 1))!.requests"
                :aria-pressed="heatCell === cellKey(dayIndex, hour - 1)"
                @click="heatCell = cellKey(dayIndex, hour - 1)">{{ rowsByBucket.get(cellKey(dayIndex, hour - 1))!.requests }}</button>
              <span v-else class="heat empty-cell" aria-hidden="true">·</span>
            </td>
          </tr>
        </tbody>
      </table>
      <div v-if="selectedHeatRow" class="period-summary heat-summary" aria-live="polite">
        <span>
          <small>{{ words.selectedSlot }} ·</small>
          <strong>{{ label(selectedHeatRow) }}</strong>
          <small>{{ ui.t.layout.tokens }} {{ display(summaryTokens(selectedHeatRow)) }}</small>
          <small>{{ t.requests }} {{ display(selectedHeatRow.requests) }}</small>
        </span>
        <div class="heat-actions">
          <button type="button" class="ghost" @click="heatCell = ''">{{ words.clearSelection }}</button>
          <RouterLink class="period-sessions" v-drill="'heatmap'" :to="drill(selectedHeatRow)">
            {{ t.openSessions }}<ArrowRight :size="14" aria-hidden="true"/>
          </RouterLink>
        </div>
      </div>
    </div>

    <div :class="{ 'session-workspace': page === 'sessions' && (rows.length || sessionId || missing), 'detail-open':page==='sessions'&&compactSessionDetail }">
      <div v-if="page === 'sessions'" ref="sessionPane" class="session-pane" tabindex="-1">
        <small v-if="rows.length" class="scope-label">{{ words.listScope }}</small>
        <ul v-if="rows.length" class="session-list">
          <li v-for="row in rows" :key="row.bucket!">
            <button :title="uid(row.bucket)" :aria-label="uid(row.bucket) + ' · ' + projectName(row.project_id) + ' · ' + agentName(row.instance_id)"
              :aria-pressed="sessionId === row.bucket" @keydown.down.prevent="stepSession($event, 1)" @keydown.up.prevent="stepSession($event, -1)" @click="openSession(row.bucket!)">{{ sessionName(row) }}</button>
            <strong>{{ display(summaryTokens(row)) }} <small v-if="summaryTokens(row) !== null">Token</small></strong>
            <span class="session-project agent-mark" :title="(row.project_id??t.unassigned)+' · '+agentName(row.instance_id)" :data-client="row.instance_id ? clientOf(row.instance_id) : undefined">{{ projectName(row.project_id) }} · {{ agentName(row.instance_id) }}</span>
            <span class="session-models" :title="time(row.end_ms)+' · '+row.models.join(', ')">{{ row.end_ms===null?t.unavailable:localTime(row.end_ms,ui.locale) }} · {{ row.models.join(' · ')||words.unknown }}</span>
          </li>
        </ul>
        <div v-if="offset || more" class="controls">
          <button v-if="offset" :disabled="loading" @click="read(offset - 50)">{{ ui.t.inventoryPrevious }}</button>
          <button v-if="more" :disabled="loading" @click="read(offset + 50)">{{ ui.t.inventoryNext }}</button>
        </div>
      </div>
      <div ref="detailPanel" class="inspector" :key="sessionId" :tabindex="page === 'analytics' ? -1 : undefined">
        <template v-if="page === 'sessions'">
          <button ref="detailBack" type="button" class="session-back ghost" @click="returnToSessionList"><ArrowLeft :size="16" aria-hidden="true"/>{{ words.sessionListBack }}</button>
          <p v-if="detailLoading" role="status">{{ t.read }}</p>
          <p v-else-if="rows.length && !session && !missing && !error" class="empty-state session-empty"><MessagesSquare :size="20" aria-hidden="true"/>{{ ui.t.layout.choose }}</p>
          <p v-if="missing">{{ t.noSession }}</p>
          <section v-if="session && sessionDetails" :aria-label="t.sessionDetail">
            <div class="session-heading">
              <div>
                <small><MessagesSquare :size="14" aria-hidden="true"/>{{ t.sessionDetail }}</small>
                <h2>{{ sessionName(sessionDetails) }}</h2>
                <div class="session-context">
                  <span :title="sessionDetails.project_id??undefined">{{projectName(sessionDetails.project_id)}}</span>
                  <span>{{ agentName(sessionDetails.instance_id) }}</span>
                  <span>{{ sessionDetails.models.join(' · ') || words.unknown }}</span>
                  <span v-if="sessionDetails.account_id">{{ t.account }} · {{sessionDetails.account_id}}</span>
                  <span :title="recordRange(sessionDetails)">{{ words.recordSpan }} · {{recordSpan(sessionDetails)}}</span>
                  <span>{{ sessionDetails.end_ms === null ? t.unavailable : localTime(sessionDetails.end_ms, ui.locale) + ' · ' + timezoneLabel }}</span>
                </div>
                <div class="session-id">
                  <code :title="words.sessionId">{{ uid(session.bucket) }}</code>
                  <button class="ghost" :aria-label="words.copySessionId" :title="words.copySessionId" @click="copySessionId"><component :is="copiedId === uid(session.bucket) ? Check : Copy" :size="14" aria-hidden="true"/></button>
                  <small v-if="copiedId === uid(session.bucket)" role="status">{{ words.copied }}</small>
                </div>
                <small v-if="copyError" role="alert">{{ words.copyFailed }}</small>
              </div>
              <div class="session-total">
                <small>{{ metricView === 'cache' ? words.hitRate : metricView === 'performance' ? perf.records : ui.t.layout.tokens }}</small>
                <strong>{{ metricView === 'cache' ? percent(cache.rate) : metricView === 'performance' ? display(requests) : display(rangeTokens) }}</strong>
              </div>
            </div>
            <div class="session-view-controls">
              <div v-if="scopedSession" class="segmented pair" role="group" :aria-label="words.sessionScope">
                <button :aria-pressed="!fullSession" @click="detailFull = false">{{ words.scoped }}</button>
                <button :aria-pressed="fullSession" @click="detailFull = true">{{ words.full }}</button>
              </div>
              <small v-else>{{ words.outsideList }}</small>
              <div class="metrics-switch"><MetricSwitch v-model="metricView"/></div>
            </div>
            <div v-if="scopedSession && scopeDiffers" class="scope-compare">
              <div><span>{{ words.scoped }} <strong>{{ display(summaryTokens(scopedSession)) }}</strong> Token · {{ t.requests }} {{ display(scopedSession.requests) }}</span>
                <small v-if="scopeTimeDiffers">{{recordRange(scopedSession)}}</small>
              </div>
              <ArrowUpRight :size="14" aria-hidden="true"/>
              <div><span>{{ words.full }} <strong>{{ display(summaryTokens(session)) }}</strong> Token · {{ t.requests }} {{ display(session.requests) }}</span>
                <small v-if="scopeTimeDiffers">{{recordRange(session)}}</small>
              </div>
            </div>
            <template v-if="metricView === 'tokens'">
              <div class="composition">
                <div v-if="rangeTokens" class="segments" aria-hidden="true">
                  <i v-for="part in tokenParts" :key="part" :data-kind="part" :style="{ flexGrow: sessionDetails[part] ?? 0 }"/>
                </div>
                <div class="legend">
                  <span v-for="part in tokenParts" :key="part" :data-kind="part">{{ t.tokens[part] }} <strong>{{ display(sessionDetails[part]) }}</strong></span>
                </div>
              </div>
              <dl class="session-summary">
                <dt>{{ t.requests }}</dt><dd>{{ display(requests) }}</dd>
                <dt>{{ t.tokens.reasoning }}</dt><dd>{{ display(sessionDetails.reasoning) }}</dd>
              </dl>
              <small>{{ t.reasoningNote }}<template v-if="partial"> · {{ words.partial }}</template></small>
            </template>
            <template v-else-if="metricView === 'cache'">
              <div class="cache-meter" v-if="cache.rate !== null" role="meter" :aria-label="words.hitRate" :aria-valuenow="cache.rate * 100" aria-valuemin="0" aria-valuemax="100">
                <i :style="{width: Math.min(100, Math.max(0, cache.rate * 100)) + '%'}"/>
              </div>
              <dl class="session-summary">
                <dt>{{ words.hits }}</dt><dd>{{ display(cache.hits) }}</dd>
                <dt>{{ words.eligible }}</dt><dd>{{ display(cache.input) }}</dd>
                <dt>{{ words.coverage }}</dt><dd>{{ display(cache.samples) }} / {{ display(requests) }}</dd>
              </dl>
              <small>{{ words.cacheHelp }}</small>
            </template>
            <SessionPerformance v-if="metricView === 'performance' && sessionId" :key="sessionId"
              :session-id="sessionId" :query="query" :full="fullSession" :refresh="state.usageChange"/>
            <details class="session-evidence">
              <summary>{{ words.sessionEvidence }}</summary>
              <dl>
                <dt>{{ t.firstRecord }}</dt><dd :title="sessionDetails.start_ms === null ? undefined : localTime(sessionDetails.start_ms, ui.locale)">{{ time(sessionDetails.start_ms) }}</dd>
                <dt>{{ t.lastRecord }}</dt><dd :title="sessionDetails.end_ms === null ? undefined : localTime(sessionDetails.end_ms, ui.locale)">{{ time(sessionDetails.end_ms) }}</dd>
                <dt>{{ t.agent }}</dt><dd><code v-if="sessionDetails.instance_id">{{sessionDetails.instance_id}}</code><span v-else>{{t.unassigned}}</span></dd>
                <dt>{{ t.project }}</dt><dd><code v-if="sessionDetails.project_id">{{sessionDetails.project_id}}</code><span v-else>{{t.unassigned}}</span></dd>
                <dt>{{ t.account }}</dt><dd>{{ sessionDetails.account_id ?? t.unassigned }}</dd>
                <dt>{{ t.models }}</dt><dd>{{ sessionDetails.models.join(', ') || t.unavailable }}</dd>
              </dl>
            </details>
          </section>
        </template>
        <h2 v-if="page==='analytics'&&scene==='Heatmap'&&detailRows.length&&rowsReady" class="heatmap-detail-title">{{words.heatmapDetails}}</h2>
        <UsageTable v-if="page === 'analytics' && detailRows.length && rowsReady" v-model="detailMetric"
          :ranking="ranking" :client-instances="clientInstances" :hide-switch="page === 'analytics'" @trend="groupTrend"
          :rows="detailRows" :label="label" :drill="drill"
          :selected="page === 'analytics' && dimension === 'Trend' ? selectedBucket : undefined"
          @back-to-trend="jumpTo(trendPanel!)"
          :title="selectedHeatRow ? words.selectedSlot + ' · ' + label(selectedHeatRow) : t.dimensions[dimension]"/>
      </div>
    </div>
    <RecentPerformance v-if="page === 'sessions' && metricView === 'performance'"/>
  </article>
</template>

<style scoped>
.activity-calendar { padding:12px 0; border-bottom:1px solid var(--line) }
.activity-calendar h2 { margin:0 0 6px; font-size:var(--body); font-weight:600; color:var(--ink) }
@container (min-width:920px) {
  .with-calendar { display:grid; grid-template-columns:minmax(0,1fr) clamp(304px,31%,380px); gap:var(--gutter) }
  .with-calendar .activity-calendar { border-top:1px solid var(--line) }
}
@container (min-width:580px) and (max-width:919px) {
  .activity-calendar { display:grid; grid-template-columns:1fr minmax(300px,55%); gap:4px 20px }
  .activity-calendar h2 { margin:0; align-self:end }
  .activity-calendar .days { grid-area:1/2/3/3; margin:0 }
  .activity-calendar .axis { grid-column:2 }
}
.days { display:grid; grid-auto-flow:column; grid-template:repeat(7,16px) / auto repeat(13,1fr); gap:4px; margin:10px 0 }
.days small { line-height:16px; padding-right:4px }
.days span.outside { background:transparent; border:1px dashed var(--line) }
.days :is(span,a) { background:var(--hover); border-radius:var(--r-bar) }
.days a { background:color-mix(in srgb,var(--plot) var(--level),var(--surface)) }
.days a:hover { outline:2px solid var(--ink) }
.toolbar-button { display:inline-flex; align-items:center; gap:6px }
.usage { max-width: 1560px; padding: 12px var(--gutter) 24px; overflow-wrap: anywhere; container-type: inline-size; container-name:usage; font-variant-numeric: tabular-nums }
.controls, .counters { display: flex; flex-wrap: wrap; align-items: end; gap: 8px 12px; margin-block: 12px; }
.controls label { display:grid; gap:4px; font-size:var(--meta); color:var(--quiet); min-width:0 }
input { padding: 4px 8px; border: 1px solid var(--line-strong); border-radius: var(--r-sm) }
.usage-import { padding:14px 16px; background:var(--panel); margin-bottom:14px; border:1px solid var(--line); border-radius:8px }
.usage-import h2 { font-size:var(--body); margin:0; font-weight:600; color:var(--ink) }
.usage-import p { margin:6px 0 12px; font-size:var(--meta) }
.usage-import input { min-width:150px; flex:1 }
.usage-import code { display:block; font-size:var(--small); margin-top:8px; user-select:all }
.usage .counters { align-items:center; background:var(--panel); padding:10px 12px; font-size:var(--meta); border-radius:var(--r-sm) }
.counters .issue { color:var(--danger) }
.counters li:last-child { margin-left:auto }
.counters button { min-height:24px; border:none; padding:4px }
.confirmation { border-inline-start: 2px solid var(--accent); padding-inline-start: 8px; }
.confirmation button { margin: 8px 8px 0 0; }
.scroll { overflow-x: auto; }
table { border-collapse: collapse; width: 100%; }
.heatmap { width: 100%; margin-block: 12px; }
.heatmap caption { text-align: start; font-size: var(--meta); margin-block-end: 8px; }
.heatmap th, .heatmap td { padding: 2px; font-size: var(--small); text-align: center; }
.heat { display: inline-grid; place-items: center; min-width: 28px; width: 100%; min-height: 28px; padding: 2px; border: 0; border-radius: var(--r-xs); }
.heat[aria-pressed=true] { outline: 2px solid var(--ink); outline-offset: -2px }
.heatmap th { color: var(--quiet); font-weight: 500 }
.heatmap tbody th { position: sticky; left: 0; background: var(--surface); min-width: 48px }
.empty-cell { color: var(--quiet); background: var(--panel); }
.heat[data-level="1"] { background: color-mix(in srgb, var(--plot) 9%, var(--surface)) }
.heat[data-level="2"] { background: color-mix(in srgb, var(--plot) 21%, var(--surface)) }
.heat[data-level="3"] { background: color-mix(in srgb, var(--plot) 37%, var(--surface)) }
.heat[data-level="4"] { background: var(--signal); color:var(--surface) }
.heat-summary { margin: 8px 0 4px }
.heat-actions { display:flex; align-items:center; gap:8px }
.heat-actions button { min-height:26px; padding:2px 8px; font-size:var(--small) }

#usage-controls { display:grid; grid-template-columns:repeat(2,minmax(194px,1.2fr)) repeat(3,minmax(0,1fr)); align-items:end; margin:8px 0 12px; min-width:0 }
#usage-controls label { font-size:var(--small) }
#usage-controls input, #usage-controls :deep(.deck-select-trigger) { height:30px; width:100%; min-width:0; color:var(--ink); font-size:var(--meta) }
.usage-import :deep(.usage-import-select) { width: auto; min-width: 140px }
#usage-controls { scroll-margin:72px }
.range-note { grid-column: 1 / -1; color: var(--quiet); font-size: var(--small); margin-top: 2px }
.maintenance { position:relative }
.maintenance summary { border:1px solid var(--line); padding:5px 10px; border-radius:var(--r-sm) }
.maintenance div { position:absolute; top:calc(100% + 4px); right:0; width:236px; display:grid; gap:4px; padding:6px; border-radius:var(--r-md); background:var(--elevated); border:1px solid var(--line); box-shadow:var(--shadow-popover) }
.maintenance div button { text-align:left; padding:6px 10px; font-size:var(--meta); border-radius:var(--r-xs) }
.maintenance div small { margin:4px 10px }
.maintenance div button:enabled:hover, .maintenance summary:hover { background:var(--hover) }
.periods, .periods small { display:flex; flex-wrap:wrap; align-items:center; gap:4px }
.periods small { margin-left:8px }
.periods > .clear-filters { color:var(--accent); font-size:var(--small) }
.periods > .applied-filter { background:var(--active); color:var(--accent); font-size:var(--small); max-width:min(100%,230px) }
.applied-filter span { white-space:nowrap; overflow:hidden; text-overflow:ellipsis }
.periods > .date-range { gap:6px; font-size:var(--small); text-align:start; font-variant-numeric:tabular-nums }
.periods > button { padding:4px 10px; font-size:var(--meta); font-weight:500 }
.periods > button[aria-pressed=true] { color:var(--accent); background:var(--active); font-weight:600 }
.controls input:focus-visible,.controls :deep(.deck-select-trigger:focus-visible) { outline:2px solid var(--accent) }
.periods > button,.scene-switch > button { background:transparent; border-color:transparent; color:var(--quiet) }
.periods > button:not(:disabled):hover,.scene-switch > button:not(:disabled):hover { color:var(--ink); background:var(--hover); border-color:transparent }
.periods .filter-toggle { margin-left:4px; font-size:var(--small); border-color:var(--line); color:var(--ink) }
.usage:not(.sessions) .filter-toggle { margin-left:auto }
.periods .filter-toggle[aria-expanded=true] { background:var(--panel) }

/* Unified scene & context toolbar */
.view-tabs { border-bottom:1px solid var(--line); align-items:center; gap:8px 16px; padding:0 0 6px; margin:8px 0 0; border-top:none }
.scene-switch { display:flex; flex-wrap:wrap; min-width:0; align-items:center; gap:2px }
.scene-switch > button { padding:8px 12px; border-radius:0; border-bottom:2px solid transparent; font-weight:500 }
.scene-switch > button[aria-pressed=true] { color:var(--accent); background:transparent; border-bottom-color:var(--solid); font-weight:600 }
.context-control, .metric-control { display:flex; align-items:center; gap:8px }
.context-control small, .metric-control small { font-size:var(--small); color:var(--quiet); white-space:nowrap }
.analytics-metrics { display:flex; flex-wrap:wrap; align-items:center; gap:var(--s-2) var(--s-4); margin-top:var(--s-2) }
.analytics-metrics .metric-control { flex:none }
.analytics-metrics .metrics-head { flex:1 1 420px }
.grain { margin:0 }

.metrics-head { display: flex; flex-wrap: wrap; align-items: baseline; gap: var(--s-2) var(--s-5); padding: var(--s-2) 0 var(--s-1) }
.metrics-head > div { min-width:0 }
.metrics-head small { display: flex; align-items: center; gap: 5px; font-size: var(--small); color: var(--quiet) }
.metrics-head strong { display: block; margin-top: 2px; line-height: 1.25; font-size: var(--kpi); font-weight: 600; letter-spacing: -.025em; overflow-wrap: anywhere; color: var(--ink) }
.metrics-head .total-tokens strong { font-size:var(--kpi-lg); line-height:1.15; font-weight:700; letter-spacing:-.04em; color:var(--accent) }
.breakdown-strip { display:flex; flex-wrap:wrap; align-items:baseline; gap:4px 16px; padding:4px 0 6px; font-size:var(--small); color:var(--quiet) }
.breakdown-strip strong { color:var(--ink); font-weight:600 }
.breakdown-strip small { color:var(--quiet); font-size:var(--small) }
.period-summary { display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:8px 16px; padding:8px 0 4px; font-size:var(--meta) }
.period-summary > span { display:flex; flex-wrap:wrap; align-items:baseline; gap:6px 10px }
.period-summary strong { font-weight:600; color:var(--ink) }
.period-summary small { color:var(--quiet); font-size:var(--small) }
.period-sessions { display:inline-flex; align-items:center; gap:4px; color:var(--accent); font-weight:550; font-size:var(--meta) }
.trend-panel { min-width:0; padding:10px 0 }
.axis { display:flex; justify-content:space-between; gap:8px; color:var(--quiet); font-size:var(--small) }
.calendar-toggle { display:inline-flex; align-items:center; gap:5px; min-height:26px; padding:3px 8px; font-size:var(--small) }
.chart-pager { display:inline-flex; align-items:center; gap:4px }
.chart-pager button { min-height:26px; width:26px; padding:0; justify-content:center }
.origin { display:inline-flex; align-items:center; justify-content:center; width:30px; height:30px; border-radius:var(--r-sm); color:var(--quiet) }
.origin:hover { background:var(--hover); color:var(--ink) }
.usage.sessions { display:flex; flex-direction:column; height:calc(100% - var(--bar-height)); max-width:none; padding-bottom:0 }
.sessions > * { flex:none }
.sessions .periods { margin-bottom: 8px }
.sessions #usage-controls { margin-top: 0 }
.sessions .session-workspace {
  display:grid;
  grid-template-columns:clamp(224px, 36%, 440px) minmax(0,1fr);
  border-top:1px solid var(--line);
  flex:1;
  min-height:268px;
  margin-inline:calc(-1 * var(--gutter));
}
.session-pane,.session-workspace .inspector { min-width:0; overflow:auto }
.session-pane { container-type:inline-size; border-right:1px solid var(--line); background:var(--panel); scroll-padding-top:40px }
.session-workspace .inspector { padding:16px var(--gutter); overflow-wrap:anywhere; container-type:inline-size }
.session-workspace h2 { margin:0; font-size:var(--title) }
.scope-label { display:block; margin:6px 12px; color:var(--quiet); font-size:var(--small) }
.session-list { list-style:none; margin:0; display:grid; gap:2px; padding:4px 6px }
.session-list li { display:grid; grid-template-columns:minmax(0,1fr) auto; position:relative; gap:3px 10px; align-items:center; padding:8px; margin-bottom:2px; border-radius:var(--r-sm) }
.session-list li:hover { background: var(--hover) }
.session-list li:has([aria-pressed=true]) { background: var(--active) }
.session-list li:has([aria-pressed=true]) button { color: var(--accent) }
.session-list li button { display:block; color:var(--ink); min-width:0; text-align:left; padding:0; border:none; background:none; min-height:0; font-weight:600 }
.session-list li button::after { position:absolute; content:""; inset:0 }
.session-list li button,.session-list li span { white-space:nowrap; overflow:hidden; text-overflow:ellipsis }
.session-list li span { display:block; font-weight:400; grid-column:1/-1; font-size:var(--small); color:var(--quiet) }
.session-list li .session-models { color:var(--quiet); font-size:var(--small) }
.session-list li span::before { display:inline-block; margin-right:6px }

.session-list li strong { font-weight:600; font-size:var(--meta); font-variant-numeric:tabular-nums }
.session-list li strong small { color:var(--quiet); font-weight:400; font-size:var(--small) }
.session-list button:focus-visible::after { outline:2px solid var(--accent); outline-offset:-2px }
@container (max-width:255px) {
  .session-list li { grid-template-columns:minmax(0,1fr); gap:2px }
  .session-list li strong { grid-row:4; color:var(--accent) }
}
.session-pane .controls { padding:0 8px }
.session-workspace .inspector > section > dl { margin:12px 0; padding:12px 0; gap:6px 16px }
.session-order { margin-left:auto }
.session-heading { display:flex; align-items:flex-start; justify-content:space-between; gap:12px; margin-bottom:8px }
.session-heading small { display:inline-flex; align-items:center; gap:5px; color:var(--quiet) }
.session-heading h2 { margin:2px 0 0; font-size:var(--title); font-weight:600; color:var(--ink); overflow-wrap:anywhere }
.session-heading > div:first-child { min-width: 0 }
.session-context { display:flex; flex-wrap:wrap; align-items:baseline; gap:var(--s-1) var(--s-2); color:var(--quiet); font-size:var(--small); margin-top:var(--s-1) }
.session-id { display:flex; flex-wrap:wrap; gap:var(--s-1); align-items:center; color:var(--quiet); font-size:var(--small); margin-top:var(--s-1) }
.session-id code { overflow-wrap:anywhere; user-select:all }
.session-id button { min-height:24px; width:24px; padding:0 }
.session-view-controls { display:flex; align-items:center; flex-wrap:wrap; gap:var(--s-2); margin-block:var(--s-2) var(--s-3) }
.session-view-controls .metrics-switch { margin-left:auto }
.session-evidence { margin-block:var(--s-3); border-top:1px solid var(--line); padding-top:var(--s-2); font-size:var(--meta); color:var(--quiet) }
.session-evidence dl { color:var(--ink) }
.session-evidence code { user-select:all; overflow-wrap:anywhere }
.session-summary { padding-block:var(--s-2); border-top:1px solid var(--line) }
.session-summary dd { text-align:end; font-weight:600 }
.cache-meter { height:8px; overflow:hidden; background:var(--track); border-radius:var(--r-bar); margin-block:var(--s-3) }
.cache-meter i { display:block; height:100%; background:var(--plot) }
.trend-panel :deep(.performance-plot-select) { width:auto; max-width:100%; min-height:28px; font-size:var(--small) }
.missing-trend { color:var(--quiet); display:block; margin-block:var(--s-1) }
.session-total { display:grid; justify-items:end; align-content:start; gap:var(--s-1); text-align:right; flex:none }
.session-total strong { font-size:var(--kpi); color:var(--accent) }
.scope-compare { display:flex; flex-wrap:wrap; align-items:flex-start; gap:var(--s-2); padding:var(--s-2) var(--s-3); margin-bottom:var(--s-2); background:var(--panel); border-radius:var(--r-sm); font-size:var(--small) }
.scope-compare > div { flex:1 1 190px; min-width:0; overflow-wrap:anywhere }
.scope-compare small { display:block; margin-top:var(--s-1); color:var(--quiet); font-size:var(--small) }
.session-back { display:none; align-items:center; gap:var(--s-1); margin-bottom:var(--s-2); padding-inline:0 }
.heatmap-detail-title { font-size:var(--body); font-weight:600; color:var(--ink); margin:var(--s-3) 0 var(--s-2) }
@container usage (max-width:740px) {
  .sessions.show-session-detail .session-order { display:none }
  .sessions .session-workspace { grid-template-columns:minmax(0,1fr) }
  .session-workspace.detail-open .session-pane,.session-workspace:not(.detail-open) .inspector { display:none }
  .session-workspace.detail-open .session-back { display:inline-flex }
  .session-pane { border-right:0 }
}

.composition { margin:10px 0 }
.segments { display:flex; height:8px; border-radius:4px; overflow:hidden; gap:1px; margin-bottom:6px }
.segments i { background:var(--part) }
.legend { display:flex; flex-wrap:wrap; gap:6px 16px; font-size:var(--small); color:var(--quiet) }
.legend span::before, .breakdown-strip.with-legend span::before { content:""; display:inline-block; width:7px; height:7px; border-radius:50%; background:var(--part); margin-inline-end:5px }
.inspector dl { display:grid; grid-template-columns:max-content minmax(0,1fr); gap:6px 16px; font-size:var(--meta); margin:10px 0 }
.inspector dt { color:var(--quiet) }
.inspector dd { margin:0; overflow-wrap:anywhere }
.session-empty { display:flex; flex-direction:column; align-items:center; gap:8px; padding:48px 16px; color:var(--quiet) }
.empty-state { padding:24px 0; text-align:center; color:var(--quiet) }
.unknown-model { display:inline-flex; align-items:center; gap:4px; height:30px; padding:0 8px; font-size:var(--meta) }
@container (max-width:860px) {
  #usage-controls { grid-template-columns:repeat(6,minmax(0,1fr)) }
  #usage-controls label { grid-column:span 2 }
  #usage-controls label:nth-child(-n+2) { grid-column:span 3 }
  .analytics-metrics .metrics-head { flex-basis:100% }
}
@container (max-width: 440px) {
  .session-workspace .inspector > section > dl { grid-template-columns:1fr; gap:2px }
  .session-workspace .inspector dd { margin-bottom:6px }
  .session-total { display:flex; align-items:baseline; gap:8px }
}
</style>
