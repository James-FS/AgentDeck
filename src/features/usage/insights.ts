import { defineStore } from 'pinia'
import type { ObjectDirective } from 'vue'
import type { UsageGroup_Serialize as Group, ModelBucket_Serialize as ModelBucket, ClientBucket_Serialize as ClientBucket } from '../../generated/bindings'
import { summaryTokens } from '../overview/useSummary'

export type Grain = 'Hour' | 'Trend' | 'Month'
export const turnMetrics = ['turn_tps', 'avg_turn_ttft_ms', 'avg_turn_ms'] as const
export const requestMetrics = ['measured_tps', 'estimated_tps', 'avg_ttft_ms', 'avg_request_ms'] as const
export type PerformanceMetric = typeof turnMetrics[number] | typeof requestMetrics[number]
export const performanceSamples = {
  turn_tps:'turn_samples', avg_turn_ttft_ms:'turn_ttft_samples', avg_turn_ms:'turn_samples',
  measured_tps:'measured_samples', estimated_tps:'estimated_samples', avg_ttft_ms:'ttft_samples', avg_request_ms:'duration_samples',
} as const
export function performanceValue(row: Group, metric: PerformanceMetric): number | null {
  const value = row[metric]
  if (value == null || !row[performanceSamples[metric]]) return null
  return metric === 'avg_turn_ms' ? value / 1000 : value
}
export type Bounds = { start_ms: number; end_ms: number }
export const allTimeBounds: Bounds = { start_ms:-8_640_000_000_000_000, end_ms:8_640_000_000_000_000 }
export const chartModes = ['total','parts','byModel','byClient','cacheTrend'] as const
type ChartMode = typeof chartModes[number]

// Transient UI choices survive a drill-down, not an app restart. No rows,
// message content or user paths are saved to browser storage here.
export const useInsightView = defineStore('insight-view', {
  state: () => ({
    overview: 'total' as ChartMode,
    overviewLine: true,
    overviewDay: '',
    overviewEnd: '',
    analytics: 'total' as ChartMode,
    analyticsBucket: '',
    calendarOpen: false,
    distribution: 'Model' as 'Model' | 'Client',
    clientSeries: null as string[] | null,
    analyticsSortKey: '',
    analyticsSortAsc: false,
    analyticsExpanded: [] as string[],
    analyticsScrollTop: 0,
    analyticsTableScrollTop: 0,
    grain: 'Trend' as Grain,
    chartPage: 0,
    metric: 'tokens' as 'tokens' | 'cache' | 'performance',
    estimated: false,
    performanceRequests: false,
    lastDrill: '',
    returning: false,
  }),
})

// An identical destination can be linked from the chart, a ranking and a table.
// Attach to the actual link so asynchronous chart data restores focus too.
export const vDrill: ObjectDirective<HTMLAnchorElement, string> = {
  mounted(el, {value}) {
    const view = useInsightView()
    el.addEventListener('click', () => {
      view.lastDrill = value + el.href
      view.returning = false
    })
    if (view.returning && view.lastDrill === value + el.href) {
      view.returning = false
      if (document.activeElement === document.body) el.focus()
    }
  },
}

export function sumKnown(values: (number | null)[]) {
  const known = values.filter(n => n !== null)
  return known.length ? known.reduce((a, b) => a + b, 0) : null
}

export function cacheStats(rows: Group[]) {
  const input = sumKnown(rows.map(row => row.cache_input))
  const hits = sumKnown(rows.map(row => row.cache_hits))
  const samples = rows.reduce((total, row) => total + row.cache_samples, 0)
  return { input, hits, samples, rate: ratio(hits, input) }
}

export function ratio(value: number | null, total: number | null) {
  return total && value !== null ? value / total : null
}

export function percent(value: number | null) {
  if (value === null) return '—'
  return value > 0 && value < .001 ? '<0.1%' : (value * 100).toFixed(1) + '%'
}

export function ranked(rows: Group[]) {
  const items = rows.map(row => ({row, value: summaryTokens(row)}))
  const total = sumKnown(items.map(item => item.value))
  return items.sort((a, b) => (b.value ?? -1) - (a.value ?? -1))
    .map(item => ({...item, share: ratio(item.value, total)}))
}

export function utcInput(ms: number) {
  return new Date(ms).toISOString().slice(0, -1)
}

export function localDay(day: string) {
  const start = new Date(day + 'T00:00:00')
  const end = new Date(start)
  end.setDate(end.getDate() + 1)
  return { start_ms: start.getTime(), end_ms: end.getTime() }
}

export function localDayKey(date: Date) {
  const y = String(date.getFullYear()).padStart(4, '0')
  const m = String(date.getMonth() + 1).padStart(2, '0')
  const d = String(date.getDate()).padStart(2, '0')
  return `${y}-${m}-${d}`
}

export function localPeriod(days: number, now = new Date()) {
  if (!days) return { start: '', end: '' }
  const endDate = new Date(now.getFullYear(), now.getMonth(), now.getDate())
  const startDate = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (days - 1))
  return {
    start: utcInput(localDay(localDayKey(startDate)).start_ms),
    end: utcInput(localDay(localDayKey(endDate)).end_ms),
  }
}

export function localTimezoneLabel(ms = Date.now()) {
  const offset = -new Date(ms).getTimezoneOffset()
  if (offset === 0) return 'UTC'
  const sign = offset > 0 ? '+' : '-'
  const abs = Math.abs(offset)
  const h = String(Math.floor(abs / 60)).padStart(2, '0')
  const m = String(abs % 60).padStart(2, '0')
  return `UTC${sign}${h}:${m}`
}

function isLocalMidnight(ms: number) {
  const d = new Date(ms)
  return d.getHours() === 0 && d.getMinutes() === 0 && d.getSeconds() === 0 && d.getMilliseconds() === 0
}

function formatLocalStamp(ms: number) {
  const d = new Date(ms)
  const day = localDayKey(d)
  const hh = String(d.getHours()).padStart(2, '0')
  const mm = String(d.getMinutes()).padStart(2, '0')
  const ss = String(d.getSeconds()).padStart(2, '0')
  const msPart = String(d.getMilliseconds()).padStart(3, '0')
  if (ss !== '00' || msPart !== '000') return `${day} ${hh}:${mm}:${ss}${msPart === '000' ? '' : '.' + msPart}`
  return `${day} ${hh}:${mm}`
}

export function formatLocalRange(startMs: number | null, endMs: number | null) {
  if (startMs === null && endMs === null) return ''
  if (startMs !== null && endMs !== null && isLocalMidnight(startMs) && isLocalMidnight(endMs) && startMs < endMs) {
    const first = localDayKey(new Date(startMs))
    const last = localDayKey(new Date(endMs - 1))
    return first === last ? first : `${first} – ${last}`
  }
  const from = startMs === null ? '…' : formatLocalStamp(startMs)
  const to = endMs === null ? '…' : formatLocalStamp(endMs)
  return `${from} → ${to}`
}

export function compactNumber(value: number | null, locale: string) {
  if (value === null) return '—'
  if (Math.abs(value) < 10_000) return new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(value)
  return new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(value)
}

export function rowExpandKey(bucket: string | null) {
  return bucket === null ? '\0null' : 'v:' + bucket
}

// The chart uses calendar keys, not the distance between the first and last
// requests. Only the visible window is materialized, even for "All time".
function floorUtc(ms: number, grain: Grain) {
  const date = new Date(ms)
  if (grain === 'Hour') date.setUTCMinutes(0, 0, 0)
  else {
    date.setUTCHours(0, 0, 0, 0)
    if (grain === 'Month') date.setUTCDate(1)
  }
  return date.getTime()
}

function move(ms: number, grain: Grain, count: number) {
  if (grain !== 'Month') return ms + count * (grain === 'Hour' ? 3_600_000 : 86_400_000)
  const date = new Date(ms)
  return date.setUTCMonth(date.getUTCMonth() + count)
}

export function periodLabel(key: string) {
  return key.includes('T') ? key.replace('T',' ') + ':00' : key
}

export function seriesColor(id: string, names: string[]) {
  if (id === '') return 4
  if (id === '*') return 3
  const index = names.indexOf(id)
  return index < 0 ? undefined : index
}

export function bucketStart(key: string, grain: Grain) {
  return Date.parse(key + ({Hour: ':00Z', Trend: 'T00:00Z', Month: '-01T00:00Z'})[grain])
}

export function clipBucket(key: string, grain: Grain, bounds: Bounds): Bounds {
  const start = bucketStart(key, grain)
  return {
    start_ms: Math.max(start, bounds.start_ms),
    end_ms: Math.min(move(start, grain, 1), bounds.end_ms),
  }
}

export function timeWindow(first: number, last: number, grain: Grain, page: number) {
  const width = { Hour: 24, Trend: 30, Month: 12 }[grain]
  const lower = floorUtc(first, grain)
  const upper = floorUtc(last, grain)
  const requested = move(upper, grain, -page * width)
  const end = requested < lower ? upper : requested
  const start = Math.max(lower, move(end, grain, 1 - width))
  const keys: string[] = []
  for (let ms = start; ms <= end; ms = move(ms, grain, 1)) {
    keys.push(new Date(ms).toISOString().slice(0, { Hour: 13, Trend: 10, Month: 7 }[grain]))
  }
  return { keys, older: start > lower, newer: end < upper }
}

// Use one stable series order across every visible date. Other and unknown
// are separate groups. Model identifiers never contain "*" or an empty value.
export function modelSeries(rows: ModelBucket[]) {
  const totals = new Map<string, number>()
  for (const {model,tokens} of rows) {
    if (model && tokens !== null) totals.set(model,(totals.get(model) ?? 0) + tokens)
  }
  const names = [...totals.keys()].sort((a,b) => totals.get(b)! - totals.get(a)!)
  const series = names.slice(0,3)
  if (names.length > 3) series.push('*')
  if (rows.some(row => row.model === null)) series.push('')
  const amounts = new Map<string, Map<string,number>>()
  for (const {bucket,model,tokens} of rows) {
    if (tokens === null) continue
    const id = model === null ? '' : series.includes(model) ? model : '*'
    const day = amounts.get(bucket) ?? new Map<string,number>()
    day.set(id, (day.get(id) ?? 0) + tokens)
    amounts.set(bucket,day)
  }
  return {series,amounts}
}

// Select up to three families while keeping every recorded Token in the
// remaining segment. The page's all-client totals and scale never change.
export function clientSeries(rows:ClientBucket[], selected:readonly string[]|null) {
  const totals=new Map<string,number>()
  for(const {client,tokens} of rows) totals.set(client,(totals.get(client)??0)+(tokens??0))
  const names=[...totals.keys()].sort((a,b)=>totals.get(b)!-totals.get(a)!||a.localeCompare(b))
  const chosen=(selected??names.slice(0,3)).filter(name=>totals.has(name)).slice(0,3)
  const series=[...chosen]
  if(names.some(name=>!chosen.includes(name)))series.push('*')
  const amounts=new Map<string,Map<string,number>>()
  for(const {bucket,client,tokens} of rows){
    if(tokens===null)continue
    const name=chosen.includes(client)?client:'*'
    const day=amounts.get(bucket)??new Map<string,number>()
    day.set(name,(day.get(name)??0)+tokens)
    amounts.set(bucket,day)
  }
  return {names,chosen,series,amounts}
}
