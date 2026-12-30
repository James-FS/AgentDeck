<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import { isTauri } from '@tauri-apps/api/core'
import { useRoute } from 'vue-router'
import { ArrowDown, ArrowLeft, ArrowRight, ArrowUpRight, CalendarDays, Clock3, ListFilter, MessagesSquare, RefreshCw, ChevronLeft, ChevronRight, X } from 'lucide-vue-next'
import { clientOf, instanceLabel, localTime, manualNames, manualSources } from '../../shared/display'
import { summaryTokens, tokenParts } from '../overview/useSummary'
import { dismissMenu } from '../../shared/menu'
import ChooseDirectory from '../../shared/ChooseDirectory.vue'
import TrendChart from './TrendChart.vue'
import MetricSwitch from './MetricSwitch.vue'
import UsageTable from './UsageTable.vue'
import SessionPerformance from './SessionPerformance.vue'
import RecentPerformance from './RecentPerformance.vue'
import { bucketStart, cacheStats, clipBucket, percent, periodLabel, sumKnown, timeWindow, utcInput, useInsightView, vDrill } from './insights'
import QuotaControls from './QuotaControls.vue'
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
const desktop = isTauri()
const route = useRoute()
const state = useDesktop()
const key = 'usage.' + page
const queryValue = (key: string) => {
  const value = route.query[key]
  return typeof value === 'string' ? value : undefined
}
const dimensions = ['Trend', 'Model', 'Agent', 'Project', 'Heatmap'] as const
type Dimension = typeof dimensions[number]
type Group = UsageGroup_Serialize
const counters = ['scanned_files', 'inserted', 'unsupported_files', 'unreadable_sessions', 'skipped_lines', 'unsafe_entries', 'ambiguous_files', 'quota_updates'] as const
const unassigned = 'unassigned'
const minTime = -8_640_000_000_000_000
const maxTime = 8_640_000_000_000_000
const filters = { start: savedText(key + '.start'), end: savedText(key + '.end'),
  agent: savedText(key + '.agent'), model: savedText(key + '.model'), project: savedText(key + '.project') }
const { start, end, agent, model, project } = filters
const unknown = savedText(key + '.unknown')
const weekdayHour = ref('')
const viewState = useInsightView()
const { grain, chartPage } = storeToRefs(viewState)
const metricView = page === 'analytics' ? storeToRefs(viewState).metric : ref<'tokens' | 'cache' | 'performance'>('tokens')
const order = savedText(key + '.order','recent')
const dimension = ref<Dimension>(dimensions.find(value => value === localStorage.getItem(key + '.dimension')) ?? 'Trend')
const grainLabels = { Hour:'hourly', Trend:'daily', Month:'monthly' } as const
const origin = computed(() => queryValue('from'))
const workspace = computed(() => queryValue('workspace'))
const workspaceTab = computed(() => queryValue('workspaceTab'))
const previousView = computed(() => {
  if (origin.value === 'analytics' && workspace.value) {
    return { name:'analytics', query:{ from:'projects', workspace:workspace.value, workspaceTab:workspaceTab.value } }
  }
  return { name:origin.value }
})
watch(dimension, value => localStorage.setItem(key + '.dimension', value))
watch(() => route.query, () => {
  for (const field of ['start', 'end', 'agent', 'model', 'project'] as const) {
    const value = queryValue(field)
    if (value !== undefined) filters[field].value = value
  }
  if (queryValue('model') !== undefined) unknown.value = queryValue('unknown') === '1' ? '1' : ''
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
const session = ref<Group>()
const sessionId = ref('')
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

const bounds = computed(() => ({
  start_ms: start.value ? Date.parse(start.value + 'Z') : minTime,
  end_ms: end.value ? Date.parse(end.value + 'Z') : maxTime,
}))
const validRange = computed(() => Number.isFinite(bounds.value.start_ms) && Number.isFinite(bounds.value.end_ms)
  && bounds.value.start_ms < bounds.value.end_ms)
const hourAllowed = computed(() => bounds.value.end_ms - bounds.value.start_ms <= 7 * 86_400_000)
const interval = computed(() => grain.value === 'Hour' && !hourAllowed.value ? 'Trend' : grain.value)
const modelOptions = ref<string[]>([])
const narrowed = computed(() => agent.value || model.value || unknown.value || project.value || weekdayHour.value)
function clearFilters() {
  agent.value = model.value = unknown.value = project.value = weekdayHour.value = ''
}
const query = computed<UsageQuery_Deserialize>(() => ({
  ...bounds.value, dimension: page === 'sessions' ? 'Session' : dimension.value === 'Trend' ? interval.value : dimension.value,
  instance_id: agent.value || null, model: unknown.value ? '' : model.value.trim() || null,
  order_by_tokens: page === 'sessions' && order.value === 'tokens',
  weekday_hour: page === 'sessions' && weekdayHour.value ? weekdayHour.value : null,
  project_id: project.value || null, utc_offset_minutes: 0,
}))
const filtersOpen = ref(page === 'sessions' || route.hash === '#usage-controls')
const filterToggle = ref<HTMLButtonElement>()
const firstDate = ref<HTMLInputElement>()
const filtersVisible = computed(() => filtersOpen.value || !validRange.value)
async function showDates() {
  filtersOpen.value = true
  await nextTick()
  firstDate.value!.focus()
}
function closeFilters() {
  if (!validRange.value) return
  filtersOpen.value = false
  filterToggle.value!.focus()
}
const rangeLabel = computed(() => {
  const stamp = (value:string) => value.replace('T',' ').replace(/:00\.000$/, '')
  return start.value || end.value
    ? (start.value ? stamp(start.value) : '…') + ' → ' + (end.value ? stamp(end.value) : '…')
    : words.value.customDates
})
const activeFilters = computed(() => [
  { key:'agent', name:t.value.agent, value:agent.value && agentName(agent.value) },
  { key:'model', name:t.value.model, value:unknown.value ? words.value.unknown : model.value.trim() },
  { key:'project', name:t.value.project, value:project.value === unassigned ? t.value.unassigned : project.value && projectName(project.value) },
] as const)
function removeFilter(key: 'agent' | 'model' | 'project') {
  filters[key].value = ''
  if (key === 'model') unknown.value = ''
  filterToggle.value!.focus()
}
const presets = [['day',1], ['week',7], ['month',30], ['all',0]] as const
const maintenance = ref<HTMLDetailsElement>()
watch(action, next => {
  if (next && maintenance.value) maintenance.value.open = false
  if (next !== 'import') importRoot.value = ''
})
function period(days: number) {
  if (!days) return {start:'', end:''}
  const utc = new Date()
  utc.setUTCHours(24,0,0,0)
  const end = utc.toISOString().slice(0,16)
  utc.setUTCDate(utc.getUTCDate() - days)
  return { start:utc.toISOString().slice(0,16), end }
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
const visibleRows = computed(() => page === 'sessions'
  ? session.value ? [session.value] : []
  : heatCell.value ? rows.value.filter(row => row.bucket === heatCell.value) : rows.value)
const scopedSession = computed(() => rows.value.find(row => row.bucket === sessionId.value))
const visibleTokens = computed(() => sumKnown(visibleRows.value.map(summaryTokens)))
const cache = computed(() => cacheStats(visibleRows.value))
const requests = computed(() => visibleRows.value.reduce((sum,row) => sum + row.requests, 0))
const partial = computed(() => visibleRows.value.some(row => row.complete_tokens < row.requests))
const timeline = computed(() => {
  const first = start.value ? bounds.value.start_ms : bucketStart(rows.value[0].bucket!,interval.value)
  const last = end.value ? bounds.value.end_ms - 1 : bucketStart(rows.value[rows.value.length - 1].bucket!,interval.value)
  return timeWindow(first, last, interval.value, chartPage.value)
})
const selectedBucket = computed({
  get() {
    const keys = timeline.value.keys
    if (keys.includes(viewState.analyticsBucket)) return viewState.analyticsBucket
    // A paged chart window can consist entirely of gaps.
    return keys.filter(key => rowsByBucket.value.has(key)).at(-1) ?? keys[keys.length - 1]
  },
  set(key: string) { viewState.analyticsBucket = key },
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
    start_ms:clipBucket(keys[0],interval.value,bounds.value).start_ms,
    end_ms:clipBucket(keys[keys.length-1],interval.value,bounds.value).end_ms,
  }
})
const requestPeak = computed(() => rows.value.reduce((max, row) => Math.max(max, row.requests), 0))

const calendar = computed(() => {
  const last = Date.parse(rows.value[rows.value.length - 1].bucket! + 'T00:00Z')
  const monday = last - (new Date(last).getUTCDay()+6)%7 * 86400000
  const first = monday - 84 * 86400000
  return Array.from({length: (last-first)/86400000 + 1}, (_,i) => {
    const date = new Date(first + i*86400000).toISOString().slice(0,10)
    const row = rowsByBucket.value.get(date)
    const label = date + ' · ' + (row ? t.value.requests + ' ' + display(row.requests) : ui.t.noRecord)
    const time = first + i * 86400000
    return { date, row, label, outside: time + 86400000 <= bounds.value.start_ms || time >= bounds.value.end_ms }
  })
})
const ranking = computed(() => {
  const d = dimension.value
  return page === 'analytics' && d !== 'Trend' && d !== 'Heatmap' ? d : undefined
})
function modelTrend(row: Group) {
  model.value = row.bucket ?? ''
  unknown.value = row.bucket === null ? '1' : ''
  dimension.value = 'Trend'
}
function total(key: typeof tokenParts[number]) {
  return sumKnown(visibleRows.value.map(r => r[key]))
}
function resetDetail() {
  ++detailRevision
  session.value = undefined
  sessionId.value = ''
  heatCell.value = ''
  missing.value = false
}
async function read(pageOffset = 0, keepSelection = false): Promise<void> {
  const preferredSession = keepSelection ? sessionId.value || restoreSession : null
  const preferredHeatCell = keepSelection ? heatCell.value || restoreHeatCell : ''
  const request = ++revision
  resetDetail()
  offset.value = pageOffset
  error.value = undefined
  rows.value = []
  more.value = false
  if (!validRange.value) {
    loading.value = false
    error.value = 'InvalidRange'
    return
  }
  const criteria = query.value
  loading.value = true
  const result = await (page === 'analytics' ? commands.getUsageSummary(criteria) : commands.listSessions(criteria, pageOffset))
  if (request !== revision) return
  loading.value = false
  if (result.status === 'error') error.value = result.error
  else {
    if (pageOffset > 0 && !result.data.length && keepSelection) return read(0, true)
    more.value = page === 'sessions' && result.data.length === 50
    rows.value = result.data
    if (criteria.model === null) {
      modelOptions.value = [...new Set(result.data.flatMap(row => row.models))].sort()
    }
    if (page === 'sessions' && preferredSession) {
      const match = rows.value.find(row => row.bucket === preferredSession)
      const target = match?.bucket ?? (origin.value === 'monitor' ? preferredSession : rows.value[0]?.bucket)
      localStorage.removeItem(key + '.session')
      if (target) void openSession(target)
    }
    if (preferredHeatCell && dimension.value === 'Heatmap') {
      heatCell.value = rows.value.find(row => row.bucket === preferredHeatCell)?.bucket ?? rows.value[0]?.bucket ?? ''
    }
    restoreSession = null
    restoreHeatCell = ''
  }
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
async function openSession(id: string) {
  const request = ++detailRevision
  sessionId.value = id
  session.value = undefined
  error.value = undefined
  missing.value = false
  const result = await commands.getSession(id)
  if (request !== detailRevision) return
  if (result.status === 'error') error.value = result.error
  else if (result.data === null) missing.value = true
  else {
    session.value = result.data
    localStorage.setItem(key + '.session', id)
  }
}
function uid(bucket: string | null) {
  if (bucket === null) return t.value.unassigned
  const [, id]: [string, string] = JSON.parse(bucket)
  return id
}
function agentName(id: string | null) {
  if (id && manualNames.has(id)) return instanceLabel(id)
  return id === null ? t.value.unassigned : (agents.value.find(entry => entry.id === id)?.name ?? id)
}
function projectName(root: string | null) {
  return root === null ? t.value.unassigned : (projects.value.find(entry => entry.root === root)?.name ?? root)
}
function label(row: Group) {
  if (page === 'sessions') return uid(row.bucket)
  if (query.value.dimension === 'Model') return row.bucket ?? words.value.unknown
  if (query.value.dimension === 'Heatmap') return t.value.weekdays[Number(row.bucket![0])] + ' ' + row.bucket!.slice(2) + ':00 UTC'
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
  const next: Record<string,string> = { start:start.value, end:end.value, agent:agent.value,
    project:project.value, model:model.value, unknown:unknown.value, from:'analytics', sort:'tokens' }
  if (origin.value === 'projects' && workspace.value) {
    next.workspace = workspace.value
    if (workspaceTab.value) next.workspaceTab = workspaceTab.value
  }
  if (query.value.dimension === 'Model') {
    next.model = row.bucket ?? ''
    next.unknown = row.bucket === null ? '1' : ''
  }
  if (query.value.dimension === 'Agent') next.agent = row.bucket!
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
    if (agent.value && !manualNames.has(agent.value) && !agents.value.some(item => item.id === agent.value)) agent.value = ''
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
  if (route.hash === '#usage-controls') await showDates()
  if (route.hash === '#quota' || route.hash === '#usage-controls') {
    document.getElementById(route.hash.slice(1))?.scrollIntoView({ block: 'start' })
  }
}
onMounted(revealSection)
watch(() => route.hash, revealSection, { flush: 'post' })
if (desktop) {
  watch(query, () => {
    if (page === 'analytics') chartPage.value = 0
    action.value = undefined
    cleared.value = false
    void read()
  })
  void read(Object.keys(route.query).length ? 0 : offset.value, true)
  watch(() => state.usage, () => { if (!busy.value && !action.value) void read(offset.value, true) })
  watch(() => state.resources, loadOptions, { immediate: true })
}
</script>

<template>
  <header class="usage-heading" data-tauri-drag-region="deep">
    <RouterLink v-if="origin === 'monitor'" :to="{name:'monitor'}" class="origin" :aria-label="words.previous" :title="words.previous"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <RouterLink v-else-if="origin === 'analytics' || origin === 'overview'" :to="previousView" class="origin" @click="viewState.returning = true" :aria-label="words.previous" :title="words.previous"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <RouterLink v-else-if="origin === 'projects' && workspace" :to="{name:'projects', query:{ workspace, tab:workspaceTab }}" class="origin" :aria-label="ui.t.documents.workspace" :title="ui.t.documents.workspace"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <h1>{{ ui.t[page] }}</h1>
    <template v-if="desktop && page === 'analytics'">
      <button class="toolbar-button" :disabled="busy || !!action" @click="run('refresh')"><RefreshCw :size="14" aria-hidden="true"/>{{ t.refresh }}</button>
      <details class="maintenance" ref="maintenance" @focusout="dismissMenu" @keydown.esc.prevent="dismissMenu">
        <summary>{{ ui.t.layout.maintenance }}</summary>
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
  <article v-else class="usage" :class="{ sessions: page === 'sessions' }">
    <div class="periods">
      <button v-for="[key,days] in presets" :key="key" :aria-pressed="matchesPeriod(days)" :disabled="busy" @click="choosePeriod(days)">{{ ui.t.layout[key] }}</button>
      <button v-if="page === 'analytics'" class="date-range"
        :title="t.start + ' → ' + t.end" :disabled="busy" @click="showDates">
        <CalendarDays :size="14" aria-hidden="true"/>{{ rangeLabel }} · UTC
      </button>
      <small v-else><Clock3 :size="14" aria-hidden="true"/> UTC</small>
      <button ref="filterToggle" class="filter-toggle" :aria-expanded="filtersVisible" :disabled="!validRange" aria-controls="usage-controls" @click="filtersOpen = !filtersOpen">
        <ListFilter :size="14" aria-hidden="true"/>{{ filtersVisible ? ui.t.layout.hideFilters : ui.t.layout.filters }}
      </button>
      <template v-if="narrowed && !filtersVisible">
        <template v-for="item in activeFilters" :key="item.key">
          <button v-if="item.value" class="applied-filter" :title="item.name + ' · ' + item.value" :disabled="busy"
            :aria-label="words.removeFilter + ' · ' + item.name + ' · ' + item.value" @click="removeFilter(item.key)">
            <span>{{ item.name }} · {{ item.value }}</span><X :size="14" aria-hidden="true"/>
          </button>
        </template>
      </template>
      <button v-if="narrowed" class="clear-filters" :disabled="busy" @click="clearFilters(); filterToggle!.focus()">{{ words.clearFilters }}</button>
      <div v-if="page === 'sessions'" class="segmented session-order">
        <button :aria-pressed="order === 'recent'" @click="order = 'recent'">{{ words.recent }}</button>
        <button :aria-pressed="order === 'tokens'" @click="order = 'tokens'">{{ words.largest }}</button>
      </div>
    </div>
    <fieldset v-show="filtersVisible" id="usage-controls" class="controls" :disabled="busy" @keydown.esc="closeFilters">
      <label>{{ t.start }}<input ref="firstDate" v-model="start" type="datetime-local" step="0.001" :aria-label="t.start"></label>
      <label>{{ t.end }}<input v-model="end" type="datetime-local" step="0.001" :aria-label="t.end"></label>
      <label>{{ t.agent }}
        <select v-model="agent" :aria-label="t.agent">
          <option value="">{{ t.allAgents }}</option>
          <option v-for="entry in agents" :key="entry.id" :value="entry.id">{{ entry.name }}</option>
          <optgroup :label="words.manual">
            <option v-for="source in manualSources" :key="source.id" :value="source.id">{{ source.name }}</option>
          </optgroup>
        </select>
      </label>
      <label>{{ t.model }}
        <button v-if="unknown" class="unknown-model" :aria-label="words.modelFilter" @click="unknown = ''">{{ words.unknown }}<X :size="14" aria-hidden="true"/></button>
        <input v-else v-model="model" list="usage-models" autocomplete="off" :placeholder="t.allModels" :aria-label="t.model">
        <datalist id="usage-models"><option v-for="name in modelOptions" :key="name" :value="name"/></datalist>
      </label>
      <label>{{ t.project }}
        <select v-model="project" :aria-label="t.project" @change="project === unassigned && page === 'analytics' && (dimension = 'Project')">
          <option value="">{{ t.allProjects }}</option><option :value="unassigned">{{ t.unassigned }}</option>
          <option v-for="entry in projects" :key="entry.id" :value="entry.root">{{ entry.name }}</option>
        </select>
      </label>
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
          <select v-model="importSource" :aria-label="words.importSource">
            <option v-for="(source,id) in manualSources" :key="id" :value="id">{{ source.name }}</option>
          </select>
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
        <li v-for="key in counters" :key="key" :class="{issue: key === 'unreadable_sessions' && report[key]}">{{ t.stats[key] }} · <strong>{{ report[key] }}</strong></li>
        <li><button :aria-label="words.dismiss" @click="report = undefined"><X :size="14" aria-hidden="true"/></button></li>
      </ul>
      <div class="controls view-tabs">
        <button v-for="view in dimensions" :key="view" :aria-pressed="dimension === view"
          :disabled="busy" @click="dimension = view">{{ t.dimensions[view] }}</button>
        <div v-if="dimension === 'Trend'" class="segmented grain">
          <button v-for="(word, unit) in grainLabels" :key="unit" :disabled="busy || (unit === 'Hour' && !hourAllowed)"
            :title="unit === 'Hour' && !hourAllowed ? words.hourHint : undefined" :aria-pressed="interval === unit" @click="grain = unit">{{ words[word] }}</button>
        </div>
      </div>
    </template>

    <p v-if="loading" role="status">{{ t.read }}</p>
    <p v-if="error" role="alert">{{ t.errors[error] }}</p>
    <div v-if="!loading && !error && !rows.length" class="empty-state">
      <p role="status">{{ t.noData }}</p>
      <button v-if="start || end || narrowed" class="ghost" @click="choosePeriod(0); clearFilters()">{{ ui.t.layout.resetRange }}</button>
      <RouterLink v-else :to="{ name: 'settings', hash: '#background' }">{{ ui.t.desktop.background }}</RouterLink>
    </div>

    <template v-if="page === 'analytics' && rows.length">
      <div class="metrics-head" :class="{ headline: dimension === 'Trend' }">
        <div class="total-tokens">
          <small>{{ ui.t.layout.tokens }}</small>
          <strong>{{ display(visibleTokens) }}</strong>
        </div>
        <div :title="words.requestHelp"><small>{{ t.requests }}</small><strong>{{ display(requests) }}</strong></div>
        <div :title="words.cacheHelp">
          <small>{{ words.hitRate }}</small><strong>{{ percent(cache.rate) }}</strong>
          <small class="sample-note">{{ words.coverage }} · {{ display(cache.samples) }} / {{ display(requests) }}</small>
        </div>
        <div v-if="dimension !== 'Trend'"><small>{{ t.tokens.output_total }}</small><strong>{{ display(total('output_total')) }}</strong></div>
      </div>
      <div class="breakdown-strip" :class="{ 'with-legend': dimension === 'Trend' && viewState.analytics === 'parts' }">
        <span v-for="part in tokenParts" :key="part" :data-kind="part">{{ t.tokens[part] }} <strong>{{ display(total(part)) }}</strong></span>
        <small v-if="partial">{{ words.partial }}</small>
      </div>
      <div v-if="dimension === 'Trend'" class="trend-layout" :class="{ 'with-calendar': query.dimension === 'Trend' && viewState.calendarOpen }">
        <section ref="trendPanel" tabindex="-1" class="trend-panel" :aria-label="words.trend">
          <TrendChart v-model:selected="selectedBucket" :rows="rows" :dates="timeline.keys" :query="chartQuery" :title="words.trend">
            <button class="jump-link" @click="jumpTo(detailPanel!)"><ArrowDown :size="14" aria-hidden="true"/>{{ words.jumpDetails }}</button>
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
                  <time :datetime="selectedBucket">{{ periodLabel(selectedBucket) }} UTC</time>
                  <strong>{{ preview }}</strong>
                  <small v-if="row">{{ t.requests }} {{ display(row.requests) }}</small>
                </span>
                <RouterLink v-if="row" class="period-sessions" v-drill="'selected-period'" :to="drill(row)">
                  {{ interval === 'Hour' ? words.viewHour : interval === 'Month' ? words.viewMonth : words.viewSessions }}
                  <ArrowRight :size="14" aria-hidden="true"/>
                </RouterLink>
              </div>
            </template>
          </TrendChart>
          <div v-if="timeline.older || timeline.newer" class="axis">
            <small>{{ periodLabel(timeline.keys[0]) }} – {{ periodLabel(timeline.keys.at(-1)!) }} · UTC</small>
            <small>{{ words.trendScope }}</small>
          </div>
        </section>
        <section v-if="query.dimension === 'Trend'" v-show="viewState.calendarOpen" class="activity-calendar" id="usage-calendar" :aria-label="ui.t.calendar">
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
          <div class="axis"><small>{{ calendar[0].date }}</small><small>{{ calendar[calendar.length-1].date }}</small></div>
        </section>
      </div>
    </template>
    <div v-if="page === 'analytics' && query.dimension === 'Heatmap' && rows.length" class="scroll" role="region" :aria-label="t.heatmapLabel" tabindex="0">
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
    </div>

    <div :class="{ 'session-workspace': page === 'sessions' && rows.length }">
      <div v-if="page === 'sessions'" class="session-pane">
          <small v-if="rows.length" class="scope-label">{{ words.listScope }}</small>
          <ul v-if="rows.length" class="session-list">
            <li v-for="row in rows" :key="row.bucket!">
              <button :title="uid(row.bucket)" :aria-pressed="sessionId === row.bucket" @keydown.down.prevent="stepSession($event, 1)" @keydown.up.prevent="stepSession($event, -1)" @click="openSession(row.bucket!)">{{ uid(row.bucket) }}</button>
              <strong>{{ display(summaryTokens(row)) }} <small v-if="summaryTokens(row) !== null">Token</small></strong>
              <span :title="agentName(row.instance_id) + ' · ' + projectName(row.project_id) + ' · ' + time(row.end_ms)" class="agent-mark" :data-client="row.instance_id ? clientOf(row.instance_id) : undefined">{{ row.instance_id ? instanceLabel(row.instance_id) : t.unassigned }} · {{ projectName(row.project_id) }} · {{ row.end_ms === null ? t.unavailable : localTime(row.end_ms, ui.locale) }}</span>
              <span class="session-models" :title="row.models.join(', ')">{{ row.models.join(' · ') || words.unknown }}</span>
            </li>
          </ul>
          <div v-if="offset || more" class="controls">
            <button v-if="offset" :disabled="loading" @click="read(offset - 50)">{{ ui.t.inventoryPrevious }}</button>
            <button v-if="more" :disabled="loading" @click="read(offset + 50)">{{ ui.t.inventoryNext }}</button>
          </div>
      </div>
      <div ref="detailPanel" class="inspector" :key="sessionId" :tabindex="page === 'analytics' ? -1 : undefined">
        <template v-if="page === 'sessions'">
          <p v-if="rows.length && !session && !missing && !error" class="empty-state session-empty"><MessagesSquare :size="20" aria-hidden="true"/>{{ ui.t.layout.choose }}</p>
          <p v-if="missing">{{ t.noSession }}</p>
          <section v-if="session" :aria-label="t.sessionDetail">
            <div class="session-heading">
              <div>
                <small><MessagesSquare :size="14" aria-hidden="true"/>{{ t.sessionDetail }}</small>
                <h2>{{ uid(session.bucket) }}</h2>
              </div>
              <div class="session-total">
                <small>{{ ui.t.layout.tokens }}</small>
                <strong>{{ display(visibleTokens) }}</strong>
              </div>
            </div>
            <div v-if="scopedSession && scopedSession.requests !== session.requests" class="scope-compare">
              <span>{{ words.scoped }} <strong>{{ display(summaryTokens(scopedSession)) }}</strong> Token · {{ t.requests }} {{ display(scopedSession.requests) }}</span>
              <ArrowUpRight :size="14" aria-hidden="true"/>
              <span>{{ words.full }} <strong>{{ display(visibleTokens) }}</strong> Token · {{ t.requests }} {{ display(session.requests) }}</span>
            </div>
            <small>{{ ui.t.layout.whole }}</small>
            <div class="metrics-switch"><MetricSwitch v-model="metricView"/></div>
            <div v-if="visibleTokens && metricView !== 'performance'" class="composition">
              <div class="segments" aria-hidden="true">
                <i v-for="key in tokenParts" :key="key" :data-kind="key" :style="{flexGrow: session[key] ?? 0}"/>
              </div>
              <div class="legend">
                <span v-for="key in tokenParts" :key="key" :data-kind="key">{{ t.tokens[key] }} <strong>{{ display(session[key]) }}</strong></span>
              </div>
            </div>
            <dl v-if="metricView !== 'performance'">
              <dt>{{ t.firstRecord }}</dt><dd>{{ time(session.start_ms) }}</dd>
              <dt>{{ t.lastRecord }}</dt><dd>{{ time(session.end_ms) }}</dd>
              <dt>{{ t.agent }}</dt><dd>{{ agentName(session.instance_id) }}</dd>
              <dt>{{ t.project }}</dt><dd>{{ projectName(session.project_id) }}</dd>
              <dt>{{ t.account }}</dt><dd>{{ session.account_id ?? t.unassigned }}</dd>
              <dt>{{ t.models }}</dt><dd>{{ session.models.join(', ') || t.unavailable }}</dd>
            </dl>
          </section>
        </template>
        <UsageTable v-if="visibleRows.length && (page === 'analytics' || metricView !== 'performance')" v-model="metricView" :ranking="ranking" @trend="modelTrend" :rows="visibleRows" :label="label" :drill="drill"
          :selected="page === 'analytics' && dimension === 'Trend' ? selectedBucket : undefined" @back-to-trend="jumpTo(trendPanel!)"
          :sessions="page === 'sessions'" :title="page === 'sessions' ? t.sessionDetail : t.dimensions[dimension]"/>
        <SessionPerformance v-if="page === 'sessions' && metricView === 'performance' && sessionId && session"
          :key="sessionId" :session-id="sessionId" :query="query" :refresh="state.usage"/>
      </div>
    </div>
    <RecentPerformance v-if="page === 'sessions' && metricView === 'performance'"/>
    <QuotaControls v-if="page === 'analytics'" :agents="agents"/>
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
.days :is(span,a) { background:var(--hover); border-radius:3px }
.days a { background:color-mix(in srgb,var(--plot) var(--level),var(--surface)) }
.days a:hover { outline:2px solid var(--ink) }
.toolbar-button { display:inline-flex; align-items:center; gap:6px }
.usage { max-width: 1560px; padding: 12px var(--gutter) 24px; overflow-wrap: anywhere; container-type: inline-size; font-variant-numeric: tabular-nums }
.controls, .counters { display: flex; flex-wrap: wrap; align-items: end; gap: 8px 12px; margin-block: 12px; }
.controls label { display:grid; gap:4px; font-size:var(--meta); color:var(--quiet); min-width:0 }
input { padding: 4px 8px; border: 1px solid var(--line-strong); border-radius: var(--r-sm) }
.usage-import { padding:14px 16px; background:var(--panel); margin-bottom:14px; border:1px solid var(--line); border-radius:8px }
.usage-import h2 { font-size:var(--body); margin:0; font-weight:600; color:var(--ink) }
.usage-import p { margin:6px 0 12px; font-size:var(--meta) }
.usage-import input { min-width:150px; flex:1 }
.usage-import code { display:block; font-size:var(--small); margin-top:8px; user-select:all }
.usage .counters { align-items:center; background:var(--panel); padding:10px 12px; font-size:var(--meta); border-radius:6px }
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

#usage-controls { display:grid; grid-template-columns:repeat(2,minmax(194px,1.2fr)) repeat(3,minmax(0,1fr)); align-items:end; margin:8px 0 12px; min-width:0 }
#usage-controls label { font-size:var(--small) }
#usage-controls input, #usage-controls select { height:30px; width:100%; min-width:0; color:var(--ink); font-size:var(--meta); text-overflow:ellipsis }
#usage-controls { scroll-margin:72px }
.maintenance { position:relative }
.maintenance summary { border:1px solid var(--line); padding:5px 10px; border-radius:6px }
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
.controls input:focus-visible,.controls select:focus-visible { outline:2px solid var(--accent) }
.view-tabs > button[aria-pressed=true] { color:var(--accent); font-weight:600 }
.periods > button,.view-tabs > button { background:transparent; border-color:transparent; color:var(--quiet) }
.periods > button:not(:disabled):hover,.view-tabs > button:not(:disabled):hover { color:var(--ink); background:var(--hover); border-color:transparent }
.periods .filter-toggle { margin-left:4px; font-size:var(--small); border-color:var(--line); color:var(--ink) }
.usage:not(.sessions) .filter-toggle { margin-left:auto }
.periods .filter-toggle[aria-expanded=true] { background:var(--panel) }
.view-tabs { border-bottom:1px solid var(--line); gap:4px; padding:0; margin:0; border-top:none }
.view-tabs > button { padding:8px 12px; border-radius:0; border-bottom:2px solid transparent }
.view-tabs > button[aria-pressed=true] { color:var(--accent); background:transparent; border-bottom-color:var(--solid) }
.metrics-head { display: grid; grid-template-columns: minmax(max-content, 1.4fr) minmax(max-content, .9fr) minmax(max-content, 1.1fr) minmax(max-content, 1fr); gap: 12px; padding: 10px 0 6px }
.metrics-head > div { min-width:0 }
.metrics-head small { display: flex; align-items: center; gap: 5px; font-size: var(--small); color: var(--quiet) }
.metrics-head strong { display: block; margin-top: 4px; line-height: 1.3; font-size: var(--kpi); font-weight: 600; letter-spacing: -.025em; overflow-wrap: anywhere; color: var(--ink) }
.metrics-head .total-tokens strong { font-size:32px; line-height:1.15; font-weight:700; letter-spacing:-.04em; color:var(--accent) }
.metrics-head.headline { display:flex; flex-wrap:wrap; justify-content:center; gap:5px 32px; padding:14px 0 10px }
.headline .total-tokens { width:100%; text-align:center }
.headline .total-tokens small { justify-content:center }
.headline .total-tokens strong { font-size:clamp(36px,4.5cqi,var(--hero)); letter-spacing:-.05em }
.headline > div:not(.total-tokens) { display:flex; align-items:baseline; gap:4px 8px; flex-wrap:wrap; justify-content:center }
.headline > div:not(.total-tokens) strong { font-size:17px; margin:0 }
.metrics-head.headline .sample-note { contain:none; margin:0 }
.headline + .breakdown-strip { justify-content:center }
.headline + .breakdown-strip small { margin:0 }
.origin { display:inline-flex; padding:6px; color:var(--quiet); border-radius:6px }
.origin:hover { color:var(--accent); background:var(--hover) }
.session-order,.grain { margin-left:auto }
.grain { margin-bottom:4px }
.usage .segmented button { min-height:25px; border-radius:6px; font-size:var(--small); padding:3px 10px; border-color:transparent }
.unknown-model { height:32px; color:var(--accent); background:var(--active) }
.metrics-head .sample-note { contain:inline-size; margin-top:2px; font-size:var(--small) }
.breakdown-strip { display:flex; align-items:center; gap:6px 20px; padding:0 0 16px; flex-wrap:wrap; font-size:var(--small); color:var(--quiet) }
.breakdown-strip.with-legend span::before { content:""; display:inline-block; height:6px; width:6px; margin-right:6px; border-radius:50%; background:var(--part) }
.breakdown-strip strong { color:var(--ink); font-weight:500; margin-left:4px }
.breakdown-strip small { margin-left:auto }
.usage :deep(.timeline) { height: clamp(140px, 18vh, 220px) }
.trend-panel { border-block:1px solid var(--line); padding:12px 0 8px }
.calendar-toggle, .jump-link { min-height:28px; padding:3px 8px; font-size:var(--small); color:var(--quiet); background:transparent; border-color:transparent }
.calendar-toggle[aria-expanded=true] { background:var(--active); color:var(--accent) }
.period-summary, .period-summary > span, .period-sessions { display:flex; align-items:center; flex-wrap:wrap; gap:4px 12px }
.period-summary { margin-top:8px; min-height:28px; justify-content:space-between; color:var(--quiet); font-size:var(--meta) }
.period-summary strong { color:var(--ink); font-weight:600 }
.period-sessions { min-height:28px; gap:4px; font-weight:550; font-size:var(--meta) }
@media (min-height:761px) { .jump-link { display:none } }
.chart-pager { display:flex; gap:4px }
.chart-pager button { padding:3px 6px; min-height:26px }
.axis { display:flex; justify-content:space-between; align-items:baseline; gap:4px 16px; margin-top:4px; flex-wrap:wrap }
.scope-label { display:block; position:sticky; top:0; z-index:1; background:var(--panel); padding:8px 12px; border-bottom:1px solid var(--line) }
.scope-compare { margin:10px 0; padding:8px 12px; display:flex; flex-wrap:wrap; align-items:center; gap:6px 12px; font-size:var(--meta); background:var(--active); color:var(--accent); border-radius:7px }
@container (max-width:635px) {
  .metrics-head { grid-template-columns:repeat(2,minmax(0,1fr)) }
  .breakdown-strip small { margin-left:0 }
}
.empty-state > p { margin-bottom: 8px }
.session-empty { display:grid; justify-items:center; gap:12px; padding-top:15% }
.session-heading { display:flex; align-items:start; justify-content:space-between; gap:8px; flex-wrap:wrap }
.session-heading h2 { color:var(--ink) }
.session-heading small { display:flex; align-items:center; gap:6px; color:var(--quiet); margin-bottom:4px }
.session-total strong { display:block; color:var(--accent); font-size:var(--kpi); line-height:1.1; font-weight:600 }
.metrics-switch { margin-top:12px }
.composition { margin:16px 0 }
.segments { display:flex; height:8px; border-radius:4px; overflow:hidden }
.segments i,.legend span::before { background:var(--part) }
.legend { display:flex; gap:6px 14px; flex-wrap:wrap; margin-top:10px; color:var(--quiet); font-size:var(--small) }
.legend span { display:flex; align-items:center; gap:5px }
.legend span::before { content:""; width:7px; height:7px; border-radius:50% }
.legend strong { color:var(--ink); font-weight:500 }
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
.session-list { padding:4px 6px }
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
@container (max-width: 840px) {
  #usage-controls { grid-template-columns:repeat(6,minmax(0,1fr)) }
  #usage-controls label { grid-column:span 2 }
  #usage-controls label:nth-child(-n+2) { grid-column:span 3 }
}
@container (max-width: 440px) {
  .session-workspace .inspector > section > dl { grid-template-columns:1fr; gap:2px }
  .session-workspace .inspector dd { margin-bottom:6px }
  .session-total { display:flex; align-items:baseline; gap:8px }
}
</style>
