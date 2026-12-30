import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { commands, type LiveMonitor_Serialize, type LiveSession_Serialize } from '../../generated/bindings'
import { useRefreshQueue } from '../../shared/useRefreshQueue'
import { useDesktop } from '../../app/desktop'
import { usePreferences } from '../../app/preferences'

export const ranges = [60, 300, 900, 3600] as const
type Metric = 'tokens' | 'output'
function add(sum:number | null, value:number | null) {
  return value === null ? sum : (sum ?? 0) + value
}

// Each bin covers (start, end]. Null means no observation, not a measured zero.
export function rolling(sessions:LiveSession_Serialize[], now:number, span:number, metric:Metric) {
  const bars = Array<number | null>(60).fill(null)
  const start = now - span * 1000
  const width = span * 1000 / bars.length
  let total:number | null = null
  let output:number | null = null
  let minute:number | null = null
  let count = 0
  const rows = []
  for (const session of sessions) {
    let last = 0
    let emitted:number | null = null
    let records = 0
    for (const point of session.points) {
      if (point.at === null || point.at > now) continue
      if (point.at > now - 60000) minute = add(minute, point.output)
      if (point.at <= start) continue
      const bin = Math.ceil((point.at - start) / width) - 1
      bars[bin] = add(bars[bin], point[metric])
      total = add(total, point.tokens)
      output = add(output, point.output)
      emitted = add(emitted, point.output)
      last = point.at
      count++
      records++
    }
    const at = Math.max(last, session.activity?.at ?? 0)
    if (at <= start || at > now) continue
    const phase = session.activity?.phase
    const state = phase === 'Started' ? (now - at < 60000 ? 'active' : 'pending')
      : phase === 'Aborted' ? 'aborted' : phase === 'Completed' ? 'completed' : 'logged'
    rows.push({ session, at, records, emitted, state, key:JSON.stringify([session.instance, session.session]) } as const)
  }
  rows.sort((a,b) => b.at - a.at)
  return { bars, rows, count, total, output, rate:minute === null ? null : minute / 60 }
}

export function useMonitor() {
  const desktop = useDesktop()
  const ui = usePreferences()
  const t = computed(() => ui.t.live)
  const span = ref<number>(60)
  const metric = ref<Metric>('tokens')
  const now = ref(Date.now())
  const data = shallowRef<LiveMonitor_Serialize>()
  const failure = ref('')
  const windowData = computed(() => rolling(data.value?.sessions ?? [], now.value, span.value, metric.value))
  const turn = computed(() => data.value?.latest)
  const formatter = computed(() => new Intl.NumberFormat(ui.locale, { maximumFractionDigits:2 }))
  const format = (n:number | null | undefined) => n == null ? '—' : formatter.value.format(n)
  const time = (at:number) => new Date(at).toLocaleTimeString(ui.locale, {hour12:false})
  const paused = computed(() => desktop.state?.collection_paused)
  const fault = computed(() => {
    const issue = desktop.state?.watcher_error ?? desktop.state?.refresh_error
    if (desktop.stateError) return ui.t.desktop.errors.Event
    return issue ? ui.t.desktop.errors[issue] : failure.value
  })
  const status = computed(() => fault.value ? ui.t.usageUi.unavailable : paused.value ? ui.t.layout.paused
    : !desktop.state || !data.value ? ui.t.desktop.loading : t.value.live)
  let timer:number
  const queue = useRefreshQueue(async (_:void, isCurrent) => {
    try {
      const result = await commands.getLiveMonitor()
      if (!isCurrent()) return
      failure.value = result.status === 'error' ? ui.t.usageUi.errors[result.error] : ''
      data.value = result.status === 'ok' ? result.data : undefined
      now.value = Date.now()
    } catch {
      if (!isCurrent()) return
      failure.value = ui.t.ReadFailed
      data.value = undefined
    }
  })
  function read() { return queue.refresh() }
  function tick() {
    const next = Date.now()
    if (new Date(now.value).toDateString() !== new Date(next).toDateString()) void read()
    now.value = next
  }
  if (isTauri()) {
    watch(() => desktop.usage, read, { immediate:true })
    onMounted(() => { timer = window.setInterval(tick, 1000) })
    onUnmounted(() => { window.clearInterval(timer) })
  }
  return { t, span, metric, now, data, windowData, turn, time, format, fault, status, paused, read }
}
