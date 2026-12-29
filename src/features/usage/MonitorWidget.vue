<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue'
import { getCurrentWindow, PhysicalSize } from '@tauri-apps/api/window'
import { ArrowUpRight, ChevronDown, ChevronUp, Pin, X } from 'lucide-vue-next'
import { commands } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import { useMonitor } from './useMonitor'

const props = defineProps<{eventError:boolean}>()
const win = getCurrentWindow()
const ui = usePreferences()
const { t, data, windowData, turn, format, fault, status, paused, time, metric } = useMonitor()
metric.value = 'output'
const pinned = ref(true)
const mini = ref(false)
const auto = ref(false)
const hidden = ref(false)
const opacity = ref(96)
const actionError = ref(false)
const collapsed = computed(() => mini.value || hidden.value)
const issue = computed(() => actionError.value ? ui.t.desktop.errors.Window : props.eventError ? ui.t.desktop.errors.Event : fault.value)
const peak = computed(() => Math.max(1, ...windowData.value.bars.map(n => n ?? 0)))
let timer:number
function show() {
  clearTimeout(timer)
  hidden.value = false
}
function leave() {
  if (!auto.value || mini.value || hidden.value) return
  clearTimeout(timer)
  timer = window.setTimeout(() => { hidden.value = true }, 3000)
}
async function act(action: 'pin' | 'main' | 'close') {
  actionError.value = false
  try {
    if (action === 'close') await win.close()
    if (action === 'pin') {
      await win.setAlwaysOnTop(!pinned.value)
      pinned.value = !pinned.value
    }
    if (action === 'main') actionError.value = (await commands.openMainWindow('monitor')).status === 'error'
  } catch (error) {
    console.error(error)
    actionError.value = true
  }
}
watch(collapsed, async small => {
  try {
    await win.setSize(new PhysicalSize(Math.round(320 * window.devicePixelRatio),
      Math.round((small ? 42 : 216) * window.devicePixelRatio)))
  } catch (error) {
    console.error(error)
    actionError.value = true
  }
}, { immediate:true })
onUnmounted(() => clearTimeout(timer))
</script>

<template>
  <div class="widget" :style="{'--opacity':opacity+'%'}" @pointerenter="show" @pointerleave="leave" @focusin="show" @keydown.esc="act('close')">
    <div class="top">
      <div class="drag" data-tauri-drag-region="deep" :title="issue || status">
        <i :class="{quiet:paused || !data, error:issue}"/>
        <strong v-if="collapsed">{{ issue || (paused ? status : format(windowData.rate) + ' ' + t.unit + ' · 60s') }}</strong>
        <strong v-else>{{ status }}</strong>
      </div>
      <button :title="t.main" :aria-label="t.main" @click="act('main')"><ArrowUpRight :size="15"/></button>
      <button :title="t.pin" :aria-label="t.pin" :aria-pressed="pinned" @click="act('pin')"><Pin :size="14"/></button>
      <button :title="collapsed ? t.expand : t.mini" :aria-label="collapsed ? t.expand : t.mini" @click="mini=!collapsed;show()">
        <ChevronDown v-if="collapsed" :size="16"/><ChevronUp v-else :size="16"/>
      </button>
      <button :title="ui.t.desktop.close" :aria-label="ui.t.desktop.close" @click="act('close')"><X :size="16"/></button>
    </div>
    <template v-if="!collapsed">
      <p v-if="issue" role="alert">{{ issue }}</p>
      <template v-else>
        <div class="rate" :title="t.rateNote"><span>{{ t.rate }}</span><strong>{{ format(windowData.rate) }} <small>{{ t.unit }}</small></strong></div>
        <div class="strip" aria-hidden="true"><div v-for="(value,i) in windowData.bars" :key="i" :style="{height:value ? value/peak*100+'%' : '0'}"/></div>
        <div class="line" :title="t.timing"><span>{{ t.latest }} · {{ turn?.model ?? '—' }}</span><small v-if="turn">{{ time(turn.last_record!) }}</small></div>
        <div class="line"><span>{{ t.first }} <b>{{ format(turn?.first_ms) }} ms</b></span><b>{{ format(turn?.tps) }} {{ t.unit }}</b></div>
        <div class="line"><span>{{ t.today }}</span><b>{{ format(data?.today) }}</b></div>
      </template>
      <div class="options">
        <label :title="t.autoHelp"><input type="checkbox" v-model="auto" @change="show"/> {{ t.auto }}</label>
        <label :title="t.opacity"><input type="range" :aria-label="t.opacity" min="60" max="100" step="2" v-model.number="opacity"/> {{ opacity }}%</label>
      </div>
    </template>
  </div>
</template>

<style scoped>
:global(html:has(.widget)) { background:transparent; overflow:hidden }
.widget { background:color-mix(in srgb,var(--elevated) var(--opacity),transparent); border:1px solid var(--line-strong); border-radius:9px; padding:0 12px; height:100vh; font-size:var(--small); display:flex; flex-direction:column; user-select:none }
.top,.drag,.rate,.line,.options,label { display:flex; align-items:center; gap:6px }
.top { height:40px; flex:none; gap:2px; margin-right:-6px }
.drag { flex:1; height:100%; cursor:move; min-width:0 }
.drag strong,.line span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
i { width:7px; height:7px; background:var(--solid); border-radius:50%; flex:none }
i.quiet { background:var(--quiet) }
i.error { background:var(--danger) }
button { height:26px; width:26px; border-radius:4px; display:grid; place-items:center; color:var(--quiet) }
button:hover { background:var(--hover) }
button[aria-pressed=true] { background:var(--active); color:var(--accent) }
.rate,.line,.options { justify-content:space-between; color:var(--quiet) }
.rate strong { font-size:18px; color:var(--accent); white-space:nowrap }
.rate small { font-weight:400 }
.strip { display:flex; height:28px; align-items:end; gap:2px; border-bottom:1px solid var(--line); margin:3px 0 6px }
.strip div { flex:1; background:var(--solid); border-radius:1px }
.line { line-height:22px }
.line small,.line b { white-space:nowrap; flex:none }
.line b { font-weight:600; color:var(--ink) }
.options { margin-top:auto; border-top:1px solid var(--line); min-height:37px }
input { cursor:pointer }
input[type=range] { width:90px }
p { color:var(--danger) }
@media (prefers-reduced-transparency:reduce),(forced-colors:active) { .widget { background:var(--surface) } }
</style>
