<script setup lang="ts">
import { computed, ref } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { ArrowUpRight, PictureInPicture2, RefreshCw } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { commands } from '../../generated/bindings'
import { instanceLabel, localTime } from '../../shared/display'
import { ranges, useMonitor } from './useMonitor'

const desktop = isTauri()
const ui = usePreferences()
const { t, span, metric, now, data, windowData: view, turn, time, format, fault, status, paused, read } = useMonitor()
const opening = ref(false)
const windowError = ref(false)
const keyboardSlot = ref<number>()
const pointerSlot = ref<number>()
const focus = computed(() => pointerSlot.value ?? keyboardSlot.value)
function inspectSlot(index:number) {
  pointerSlot.value = undefined
  keyboardSlot.value = index
}
function changeSpan(seconds:number) {
  span.value = seconds
  pointerSlot.value = undefined
  keyboardSlot.value = undefined
}
const peak = computed(() => Math.max(0, ...view.value.bars.map(n => n ?? 0)))
const step = computed(() => span.value / 60)
function label(seconds:number) {
  return seconds === 3600 ? '1 ' + t.value.hour : seconds / 60 + ' ' + t.value.minute
}
function stamp(index:number) {
  return time(now.value - (59 - index) * step.value * 1000)
}
function sessionRoute(key:string, instance:string) {
  return { name:'sessions', query:{ from:'monitor', session:key, agent:instance, model:'', project:'', start:'', end:'', sort:'recent' } }
}
async function openWidget() {
  opening.value = true
  try {
    windowError.value = (await commands.showMonitor()).status === 'error'
  } catch (error) {
    console.error(error)
    windowError.value = true
  } finally { opening.value = false }
}
</script>

<template>
  <header data-tauri-drag-region="deep">
    <h1>{{ ui.t.monitor }}</h1>
    <span v-if="desktop" class="live-state" :class="{quiet:paused || !data || fault}">{{ status }}</span>
    <button v-if="desktop" class="toolbar-button" :disabled="opening" @click="openWidget"><PictureInPicture2 :size="15"/>{{ t.open }}</button>
  </header>
  <article v-if="!desktop"><p>{{ ui.t.usageUi.desktop }}</p></article>
  <article v-else class="monitor">
    <p v-if="windowError" role="alert">{{ ui.t.desktop.errors.Window }}</p>
    <p v-if="fault" role="alert">{{ fault }} <button @click="read"><RefreshCw :size="14"/>{{ ui.t.desktop.refresh }}</button></p>
    <template v-if="data">
      <div class="readings">
        <div><small>{{ t.rate }}</small><strong>{{ format(view.rate) }} <small>{{ t.unit }}</small></strong><small>{{ t.rateNote }}</small></div>
        <div><small>{{ t.today }}</small><strong>{{ format(data.today) }}</strong></div>
        <div class="turn">
          <div class="heading-line"><small :title="t.timing">{{ t.latest }}</small><small v-if="turn" :title="localTime(turn.last_record!,ui.locale)">{{ turn.model }} · {{ time(turn.last_record!) }}</small></div>
          <div v-if="turn" class="timing">
            <div><strong>{{ format(turn.tps) }} <small>{{ t.unit }}</small></strong><small :title="t.timing">{{ t.speed }}</small></div>
            <div><strong>{{ format(turn.first_ms) }} <small>ms</small></strong><small>{{ t.first }}</small></div>
            <div><strong>{{ format(turn.duration_ms! / 1000) }} <small>{{ t.sec }}</small></strong><small>{{ t.duration }}</small></div>
          </div>
          <p v-else>{{ t.noTurn }}</p>
        </div>
      </div>
      <section class="plot">
        <div class="heading-line">
          <h2>{{ t.total }}</h2>
          <div class="segmented pair" role="group" :aria-label="t.total">
            <button :aria-pressed="metric==='tokens'" @click="metric='tokens'">{{ t.all }}</button>
            <button :aria-pressed="metric==='output'" @click="metric='output'">{{ t.emitted }}</button>
          </div>
          <div class="segmented" role="group" :aria-label="t.window">
            <button v-for="seconds in ranges" :key="seconds" :aria-pressed="span===seconds" @click="changeSpan(seconds)">{{ label(seconds) }}</button>
          </div>
        </div>
        <div class="caption"><span>{{ t.per }} {{ step }} {{ t.sec }} · {{ metric === 'tokens' ? t.note : t.output }}</span>
          <strong v-if="focus!==undefined">{{ stamp(focus) }} · {{ format(view.bars[focus]) }} Token</strong>
          <strong v-else>{{ t.rangeHint }} {{ format(metric==='tokens' ? view.total : view.output) }} Token</strong>
        </div>
        <div class="bars" role="slider" tabindex="0" :aria-label="t.total" aria-valuemin="0" aria-valuemax="59" :aria-valuenow="focus ?? 59"
          :aria-valuetext="stamp(focus ?? 59) + ' · ' + format(view.bars[focus ?? 59]) + ' Token'"
          @focus="inspectSlot(59)" @blur="keyboardSlot=undefined" @pointerleave="pointerSlot=undefined"
          @keydown.home.prevent="inspectSlot(0)" @keydown.end.prevent="inspectSlot(59)"
          @keydown.left.prevent="inspectSlot(Math.max(0,(focus ?? 59)-1))" @keydown.right.prevent="inspectSlot(Math.min(59,(focus ?? 59)+1))">
          <div v-for="(value,i) in view.bars" :key="i" :class="{cursor:focus===i}" @pointerenter="pointerSlot=i">
            <i v-if="value!==null" :style="{height:peak ? value/peak*100+'%' : '0%'}"/>
          </div>
          <p v-if="!view.count">{{ t.noData }}</p>
        </div>
        <div class="axis"><span>{{ time(now-span*1000) }}</span><span>{{ time(now-span*500) }}</span><span>{{ t.now }} · {{ time(now) }}</span></div>
      </section>
      <section class="recent">
        <div class="heading-line"><h2>{{ t.sessions }} <small>{{ view.rows.length }}</small></h2><small>{{ t.rangeHint }} · {{ label(span) }}</small></div>
        <div class="table-scroll">
          <table>
            <thead><tr><th>{{ t.session }}</th><th>{{ ui.t.usageUi.agent }}</th><th>{{ ui.t.insights.models }}</th><th>{{ t.status }}</th><th>{{ t.records }}</th><th>{{ t.output }}</th><th>{{ t.updated }}</th></tr></thead>
            <tbody>
              <tr v-for="row in view.rows" :key="row.key">
                <td>
                  <RouterLink v-if="row.records" :to="sessionRoute(row.key,row.session.instance)" :title="row.session.session">
                    <span>{{ row.session.project ? row.session.project + ' · ' + row.session.session.slice(-8) : row.session.session }}</span><ArrowUpRight :size="14"/>
                  </RouterLink>
                  <span v-else>{{ row.session.session }}</span>
                </td>
                <td>{{ instanceLabel(row.session.instance) }}</td>
                <td :title="row.session.model ?? undefined">{{ row.session.model ?? '—' }}</td>
                <td :class="{active:row.state==='active' && !paused && !fault}">{{ (paused || fault) && row.state==='active' ? t.pending : t[row.state] }}</td>
                <td>{{ row.records }}</td><td>{{ format(row.emitted) }}</td><td>{{ time(row.at) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
        <p v-if="!view.rows.length" class="empty-state">{{ t.waiting }}</p>
      </section>
    </template>
  </article>
</template>

<style scoped>
.monitor { max-width:none; padding:20px var(--gutter); font-size:var(--meta) }
.live-state { display:flex; gap:6px; align-items:center; margin-right:8px }
.live-state::before { content:""; background:var(--plot); width:7px; height:7px; border-radius:50% }
.live-state.quiet::before { background:var(--quiet) }
.readings { display:grid; grid-template-columns:1fr 1fr 2.2fr; gap:16px; padding-bottom:20px; border-bottom:1px solid var(--line) }
.readings strong { display:block; font-size:var(--kpi); font-weight:600; margin:4px 0; overflow-wrap:anywhere }
.readings small { font-weight:400; display:block; overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
.readings strong small { display:inline; white-space:nowrap }
.readings > div { min-width:0 }
.readings > div:first-child strong { color:var(--accent); font-size:clamp(28px,2.6vw,36px); font-weight:700; letter-spacing:-.04em; line-height:1.25 }
.readings > div:first-child strong small { color:var(--quiet); letter-spacing:0 }
.turn { padding-left:22px; border-left:1px solid var(--line) }
.turn .heading-line { justify-content:space-between }
.turn .heading-line small:last-child { min-width:0; max-width:100% }
.timing { display:flex; justify-content:space-between; gap:8px; flex-wrap:wrap }
.turn p { padding-top:12px }
.plot { padding:16px 0; border-bottom:1px solid var(--line) }
.heading-line h2 { margin:0 auto 0 0; font-size:var(--body); font-weight:600; color:var(--ink) }
.caption,.axis { display:flex; justify-content:space-between; flex-wrap:wrap; gap:6px; font-size:var(--small); color:var(--quiet) }
.caption { padding-block:10px }
.caption strong { color:var(--ink); font-weight:500 }
.bars { display:flex; position:relative; height:clamp(115px,22vh,260px); border-block:1px solid var(--line); cursor:crosshair }
.bars::before,.bars::after { content:""; position:absolute; inset:25% 0; border-block:1px solid var(--line); pointer-events:none }
.bars::after { inset:50% 0 auto; border-bottom:none }
.bars div { flex:1; display:flex; align-items:flex-end; padding:0 2px; z-index:1 }
.bars i { width:100%; min-height:2px; border-radius:var(--r-bar) var(--r-bar) 0 0; background:color-mix(in srgb,var(--plot) 76%,var(--surface)) }
.bars .cursor i { background:var(--plot) }
.bars .cursor { background:var(--active) }
.bars p { position:absolute; inset:0; display:grid; place-items:center; color:var(--quiet); z-index:2; pointer-events:none }
.axis { padding-top:6px }
.recent .heading-line { margin:16px 0 8px }
.recent h2 small { margin-left:6px }
.table-scroll { overflow:auto }
table { width:100%; text-align:left; white-space:nowrap }
th,td { padding:9px 8px; border-bottom:1px solid var(--line); max-width:180px; overflow:hidden; text-overflow:ellipsis }
th { font-weight:500; background:var(--panel); color:var(--quiet); font-size:var(--small) }
:is(td,th):nth-last-child(-n+3) { text-align:right }
td a { display:flex; gap:6px; align-items:center; color:var(--accent) }
td span { overflow:hidden; text-overflow:ellipsis }
td a:hover { text-decoration:underline }
.active { color:var(--signal); font-weight:600 }
[role=alert] { color:var(--danger); margin-bottom:12px }
@media(max-width:1120px) {
  .readings { grid-template-columns:1fr 1fr; gap:12px }
  .turn { grid-column:1/-1; padding:10px 0 0; border:0; border-top:1px solid var(--line) }
  .bars div { padding-inline:1px }
}
@media(max-height:640px) {
  .monitor { padding-block:12px }
  .readings { gap:8px; padding-bottom:12px }
  .readings strong { margin-block:2px }
  .timing strong { font-size:var(--title) }
  .turn { padding-top:8px }
  .plot { padding-block:10px }
  .caption { padding-block:6px }
  .bars { height:clamp(86px,16vh,120px) }
  .recent .heading-line { margin:10px 0 6px }
  th,td { padding-block:6px }
}
</style>
