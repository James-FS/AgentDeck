<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ArrowUpRight, ChevronDown, ChevronUp, Pin, RefreshCw, Settings, X } from 'lucide-vue-next'
import { commands, type DesktopError } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import { instanceLabel } from '../../shared/display'
import { useMonitor } from '../usage/useMonitor'
import { selectOverviewQuotas, useQuotaDisplay } from '../usage/quotaDisplay'
import { summaryTokens, useSummary } from './useSummary'
import QuotaSummary from './QuotaSummary.vue'

const props = defineProps<{eventError:boolean}>()
const ui = usePreferences()
const quotaDisplay = useQuotaDisplay()
const { summary, quotas, error, quotaError, planMessages, loading, read } = useSummary(true)
const visibleQuotaEntries = computed(() => selectOverviewQuotas(quotas.value, quotaDisplay))
const visibleQuotas = computed(() => visibleQuotaEntries.value.map(entry => entry.quota))
const offlineQuotaKeys = computed(() => new Set(visibleQuotaEntries.value.filter(entry => entry.offline).map(entry => entry.key)))
const quotaEmptyText = computed(() => quotaDisplay.mode === 'custom' ? ui.t.usageUi.quotaEmptyCustom : ui.t.usageUi.quotaEmptyAuto)
const { t, windowData, turn, format, fault, status, paused, metric, now } = useMonitor()
metric.value = 'output'
const pinned = ref(false)
const mini = ref(false)
const autoHidden = ref(false)
const actionError = ref<DesktopError>()
const busy = ref(false)
const problem = computed(() => {
  const code = actionError.value ?? error.value ?? quotaError.value
  return code ? ui.t.desktop.errors[code] : props.eventError ? ui.t.desktop.errors.Event : fault.value
})
const peak = computed(() => Math.max(1,...windowData.value.bars.map(v => v ?? 0)))
const today = computed(() => summary.value?.today ? summaryTokens(summary.value.today) : null)
const compact = computed(() => new Intl.NumberFormat(ui.locale,{ notation:'compact',maximumFractionDigits:1 }))
const quota = computed(() => {
  const item = visibleQuotas.value.find(q => q.status === 'Available' && q.state.snapshot?.windows.some(w => w.model_group || (w.used_ratio !== null && w.period_ms)))
  const interval = item?.state.snapshot?.windows.find(w => w.model_group || (w.used_ratio !== null && w.period_ms))
  if (!item || !interval) return
  if (interval.model_group) {
    const remaining = interval.used_ratio === null ? interval.remaining_amount : Math.round((1 - interval.used_ratio) * 100) + '%'
    const period = interval.period_ms ? interval.period_ms / 3600000 + 'h' : interval.window_label
    return { name:[instanceLabel(item.instance_id), interval.model_group, period].filter(Boolean).join(' · '),
      label:ui.t.usageUi.remaining + ' ' + remaining }
  }
  const period = interval.period_ms!
  const unit = period % 86400000 === 0 ? 'day' : period % 3600000 === 0 ? 'hour' : 'minute'
  const duration = new Intl.NumberFormat(ui.locale,{style:'unit',unit,unitDisplay:'narrow'}).format(period / {day:86400000,hour:3600000,minute:60000}[unit])
  return { name:instanceLabel(item.instance_id), label:duration + ' ' + ui.t.usageUi.quotaUsedShort + ' ' + Math.round(interval.used_ratio! * 100) + '%' }
})

let timer:number
let unlisten:(() => void) | undefined
async function layout(pin:boolean | null, small=false, automatic=false) {
  clearTimeout(timer)
  try {
    const result = await commands.configurePanel(pin,small,window.devicePixelRatio)
    if (result.status === 'error') { actionError.value = result.error; return }
    pinned.value = result.data
    mini.value = small && pinned.value
    autoHidden.value = automatic && mini.value
    actionError.value = undefined
  } catch (e) {
    console.error(e)
    actionError.value = 'Window'
  }
}
function enter() {
  clearTimeout(timer)
  if (autoHidden.value) void layout(true)
}
function leave() {
  clearTimeout(timer)
  if (pinned.value && !mini.value && ui.panelAuto === 'on') {
    timer = window.setTimeout(() => void layout(true,true,true),3000)
  }
}
function escape(event:KeyboardEvent) {
  if (event.key === 'Escape') void run('close')
}
watch(() => ui.panelAuto, mode => mode === 'off' ? enter() : leave())
watch(() => new Date(now.value).toDateString(), () => void read())
onMounted(async () => {
  window.addEventListener('keydown',escape)
  await layout(null)
  unlisten = await listen('panel-expand', () => void layout(true))
})
onUnmounted(() => {
  clearTimeout(timer)
  window.removeEventListener('keydown',escape)
  unlisten?.()
})

async function run(action:'open'|'refresh'|'close'|'settings'|'analytics'|'settings#quota'|'analytics#quota'|'monitor') {
  busy.value = true
  actionError.value = undefined
  try {
    if (action === 'close') await getCurrentWindow().close()
    else {
      const result = await (action === 'refresh' ? commands.refreshAll() : commands.openMainWindow(action === 'open' ? null : action))
      if (result.status === 'error') actionError.value = result.error
      else if (action === 'refresh') await read(true)
    }
  } catch (e) {
    console.error(e)
    actionError.value = action === 'refresh' ? 'Event' : 'Window'
  } finally { busy.value = false }
}
</script>

<template>
  <main class="popover" :class="{pinned,mini}" :style="{'--opacity':(pinned ? ui.panelOpacity : '100')+'%'}"
    @pointerenter="enter" @pointerleave="leave" @focusin="enter">
    <div class="top">
      <div class="drag" :data-tauri-drag-region="pinned ? 'deep' : undefined">
        <template v-if="mini">
          <i class="dot" :class="{off:paused,bad:problem}" :title="problem || status"/>
          <strong class="short-rate" :title="t.rate">{{ paused || problem ? status : format(windowData.rate) + ' ' + t.unit }}</strong>
          <span :title="ui.t.today">{{ ui.locale === 'zh' ? '今日' : 'Today' }} {{ today === null ? '—' : compact.format(today) }}</span>
          <span v-if="quota" :title="quota.name + ' · ' + quota.label">{{ quota.label }}</span>
        </template>
        <template v-else><span class="deck-mark" aria-hidden="true"/><h1 translate="no">AgentDeck</h1></template>
      </div>
      <button v-if="pinned" class="control" :title="mini ? t.expand : t.mini" :aria-label="mini ? t.expand : t.mini" @click="layout(true,!mini)">
        <ChevronDown v-if="mini" :size="16"/><ChevronUp v-else :size="16"/>
      </button>
      <button class="control" :aria-pressed="pinned" :aria-label="pinned ? t.unpin : t.pin" :title="pinned ? t.unpin : t.pin" @click="layout(!pinned)"><Pin :size="15"/></button>
      <button v-if="!mini" class="control" :title="ui.t.settings" :aria-label="ui.t.settings" @click="run('settings')"><Settings :size="15"/></button>
      <button class="control" :title="ui.t.desktop.close" @click="run('close')"><X :size="16"/><span class="sr-only">{{ ui.t.desktop.close }}</span></button>
    </div>
    <template v-if="!mini">
      <div class="pop-body">
        <p v-if="loading && !summary" role="status">{{ ui.t.desktop.loading }}</p>
        <p v-if="problem" role="alert">{{ problem }}</p>
        <button v-if="summary" class="pop-kpi" :title="ui.t.analytics" @click="run('analytics')">
          <span><small>{{ ui.t.today }}</small><strong>{{ summary.today ? format(today) : ui.t.desktop.noRecord }}</strong></span>
          <span><small>{{ ui.t.layout.todayRequests }}</small><strong>{{ format(summary.today?.requests) }}</strong></span>
        </button>
        <button class="pulse" :title="t.main" @click="run('monitor')">
          <span class="row"><span>{{ t.rate }}</span><strong>{{ format(windowData.rate) }} <small>{{ t.unit }}</small></strong></span>
          <span class="bars" aria-hidden="true">
            <i v-for="(n,index) in windowData.bars" :key="index" :style="{height:n ? n / peak * 100 + '%' : '0'}"/>
            <span v-if="windowData.rate === null">{{ t.waiting }}</span>
          </span>
          <span class="turn-summary">
            <small :title="t.timing">{{ t.latest }}</small>
            <span v-if="turn" class="row detail">
              <span>{{ t.first }} <b>{{ format(turn.first_ms) }} ms</b></span>
              <span>{{ t.speed }} <b>{{ format(turn.tps) }} {{ t.unit }}</b></span>
            </span>
            <small v-else>{{ t.noTurn }}</small>
          </span>
        </button>
        <div v-if="summary" class="pop-quota" tabindex="0" role="region" :aria-label="ui.t.usageUi.quota">
          <p v-for="message in planMessages" :key="message" role="alert">{{ message }}</p>
          <QuotaSummary :quotas="visibleQuotas" interactive preserve-order :offline-keys="offlineQuotaKeys" :empty-text="quotaEmptyText" @details="run('settings#quota')">
            <button class="quota-link" @click="run('settings#quota')">{{ ui.t.layout.quotaSourcesLink }} <ArrowUpRight :size="13"/></button>
          </QuotaSummary>
        </div>
      </div>
      <div class="pop-actions">
        <small :title="problem || status"><i class="dot" :class="{off:paused,bad:problem}"/>{{ status }}</small>
        <button class="control" :disabled="busy" @click="run('refresh')"><RefreshCw :size="14"/>{{ ui.t.desktop.refresh }}</button>
        <button class="control open" :disabled="busy" @click="run('open')">{{ ui.t.desktop.openMain }}<ArrowUpRight :size="14"/></button>
      </div>
    </template>
  </main>
</template>

<style scoped>
:global(html:has(.popover)) { background:transparent; overflow:hidden }
.popover { height:100vh; display:flex; flex-direction:column; overflow:hidden; color:var(--ink); background:color-mix(in srgb,var(--surface) var(--opacity),transparent); border:1px solid var(--line-strong); border-radius:var(--r-sm); font-size:var(--meta) }
.top,.drag,.row,.pop-kpi,.pop-actions,.pop-actions small,.popover button { display:flex; align-items:center }
.top { flex:none; height:45px; padding:0 10px 0 15px; gap:6px; border-bottom:1px solid var(--line) }
.drag { flex:1; min-width:0; height:100%; gap:8px; user-select:none }
.pinned .drag { cursor:move }
.deck-mark { width:19px; height:19px }
h1 { font-size:var(--body); letter-spacing:0 }
.top button { width:28px; height:28px; justify-content:center; border-radius:4px; color:var(--quiet); flex:none }
.top button:hover,.pop-actions button:hover { background:var(--hover); color:var(--ink) }
.top button[aria-pressed=true] { background:var(--active); color:var(--accent) }
.mini .top { height:100%; padding:0 5px 0 10px; border:0 }
.mini .drag { font-size:var(--small); gap:7px; white-space:nowrap }
.mini .drag span,.short-rate { overflow:hidden; text-overflow:ellipsis }
.short-rate { color:var(--ink); font-weight:650 }
.pop-body { display:flex; flex-direction:column; flex:1; min-height:0; overflow:auto; padding:0 16px }
.pop-body > button { flex:none; width:100%; border-bottom:1px solid var(--line); padding:11px 0; text-align:left }
.pop-kpi,.row { justify-content:space-between; width:100%; gap:6px }
.pop-kpi span:last-child { text-align:right }
.pop-kpi strong { display:block; font-size:var(--kpi-lg); font-weight:700; line-height:1.2; letter-spacing:-.04em; color:var(--accent) }
.pop-kpi span:last-child strong { font-size:var(--kpi); line-height:1.45; font-weight:600 }
.pop-kpi:hover strong,.pulse:hover .row:first-child,.quota-link:hover { color:var(--accent) }
.pulse { flex-direction:column; gap:6px }
.row strong { color:var(--ink); font-size:var(--title); font-weight:650 }
.row small { font-weight:400 }
.bars { display:flex; position:relative; width:100%; height:36px; gap:2px; align-items:end; border-bottom:1px solid var(--line) }
.bars i { flex:1; background:var(--plot); border-radius:var(--r-bar) var(--r-bar) 0 0 }
.bars span { position:absolute; inset:0; display:grid; place-items:center; color:var(--quiet); font-size:var(--small) }
.turn-summary { display:grid; gap:2px; width:100%; text-align:left }
.detail { font-size:var(--small); color:var(--quiet); flex-wrap:wrap }
.detail b { font-weight:550; color:var(--ink) }
.pop-quota { padding-top:9px; flex:1; min-height:95px; overflow:auto }
.pop-quota :deep(.quota-heading) { margin-bottom:0 }
.pop-quota :deep(.quota-row) { padding-block:6px }
.quota-link { gap:3px; font-size:var(--small); color:var(--quiet); min-height:24px }
.pop-actions { flex:none; gap:8px; padding:9px 12px 9px 15px; border-top:1px solid var(--line) }
.pop-actions small { margin-right:auto; gap:6px; min-width:0 }
.dot { width:6px; height:6px; flex:none; border-radius:50%; background:var(--plot) }
.dot.off { background:var(--quiet) }
.dot.bad { background:var(--danger) }
.pop-actions button { gap:5px; min-height:30px; padding:4px 10px; border-radius:var(--r-sm); font-size:var(--small) }
.pop-actions button.open { color:var(--on-solid); background:var(--solid); font-weight:600 }
.pop-actions button.open:hover { background:var(--accent) }
.pop-actions button.open:focus-visible,.top button[aria-pressed=true]:focus-visible { outline-offset:1px }
[role=alert] { padding:6px 0; color:var(--danger); font-size:var(--small) }
@media(prefers-reduced-transparency:reduce),(forced-colors:active) { .popover { background:var(--surface) } }
</style>
