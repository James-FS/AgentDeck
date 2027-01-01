<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { RadioGroupRoot, RadioGroupItem } from 'reka-ui'
import { themes, languages, usePreferences } from '../../app/preferences'
import { quotaNeedsExpiryUpdate } from '../usage/quotaDisplay'
import { useDesktop } from '../../app/desktop'
import { commands, type Agent, type QuotaSummary_Serialize } from '../../generated/bindings'

import { Activity, ArrowUpRight, Database, Folder, Gauge, Languages, Monitor, Moon, Package, Palette, Puzzle, RefreshCw, Sun } from 'lucide-vue-next'
import { useExtensions } from '../extensions/useExtensions'
import AppUpdate from './AppUpdate.vue'
import DataPackages from './DataPackages.vue'
import QuotaControls from '../usage/QuotaControls.vue'

const ui = usePreferences()
const { labels: extensionLabels } = useExtensions()
const desktop = useDesktop()
const native = isTauri()
const route = useRoute()
const state = computed(() => desktop.state)
const busy = ref(false)
const error = ref('')
const t = computed(() => ui.t.desktop)
const agents = ref<Agent[]>([])
const quotas = ref<QuotaSummary_Serialize[]>([])
const agentListError = ref('')
const quotaSummaryError = ref('')
const quotaListError = computed(() => agentListError.value || quotaSummaryError.value)
const themeIcons = { system: Monitor, light: Sun, dark: Moon }
const links = computed(() => [
  ['appearance', t.value.appearance, Palette], ['general', t.value.general, Languages],
  ['extensions', extensionLabels.value.label, Puzzle],
  ['paths', t.value.paths, Folder], ['background', t.value.background, Activity],
  ['quota', ui.t.usageUi.quota, Gauge], ['maintenance', t.value.maintenance, Database],
  ['packages', t.value.packages, Package], ['version', t.value.updaters, RefreshCw],
] as const)
const layout = ref<HTMLElement>()
const currentSection = ref('appearance')
function reveal(id: string) {
  const section = layout.value!.querySelector<HTMLElement>('#' + id)!
  section.focus({ preventScroll: true })
  section.scrollIntoView({ block:'start' })
  currentSection.value = id
}
const listeners = new AbortController()
watch(() => route.hash, value => {
  if (native && (value === '#extensions' || value === '#background' || value === '#quota')) reveal(value.slice(1))
})
onMounted(() => {
  if (!native) return
  if (route.hash === '#extensions' || route.hash === '#background' || route.hash === '#quota') reveal(route.hash.slice(1))
  const main = layout.value!.parentElement!
  const sections = [...links.value].reverse().map(([id]) => layout.value!.querySelector<HTMLElement>('#' + id)!)
  main.addEventListener('scroll', () => {
    const top = main.getBoundingClientRect().top + 80
    if (main.scrollTop + main.clientHeight >= main.scrollHeight - 1) {
      const selected = sections.find(section => section.id === currentSection.value)!
      if (selected.getBoundingClientRect().top < top - 1) currentSection.value = 'version'
      return
    }
    currentSection.value = sections.find(section => section.getBoundingClientRect().top <= top)?.id ?? 'appearance'
  }, { passive:true, signal:listeners.signal })
})
onUnmounted(() => listeners.abort())
let agentRequest = 0
let quotaSummaryRequest = 0
if (native) {
  watch(() => desktop.resources, async () => {
    const current = ++agentRequest
    try {
      const result = await commands.listAgents()
      if (current !== agentRequest) return
      agentListError.value = result.status === 'error' ? ui.t[result.error.kind] + ' · ' + result.error.context : ''
      if (result.status === 'ok') agents.value = result.data
    } catch (failure) {
      console.error(failure)
      if (current === agentRequest) agentListError.value = t.value.errors.Event
    }
  }, { immediate: true })
  watch([() => desktop.resources, () => desktop.quota, () => desktop.usage], async ([resources, quota], [previousResources, previousQuota]) => {
    if (resources === previousResources && quota === previousQuota &&
        !quotas.value.some(q => quotaNeedsExpiryUpdate(q.state))) return
    const current = ++quotaSummaryRequest
    try {
      const result = await commands.getOverviewQuotas()
      if (current !== quotaSummaryRequest) return
      quotaSummaryError.value = result.status === 'error' ? t.value.errors[result.error] : ''
      if (result.status === 'ok') quotas.value = result.data
    } catch (failure) {
      console.error(failure)
      if (current === quotaSummaryRequest) quotaSummaryError.value = t.value.errors.Event
    }
  }, { immediate: true })
}

function selectWithArrow(event: KeyboardEvent, key: 'theme' | 'language') {
  const direction = event.key === 'ArrowRight' || event.key === 'ArrowDown' ? 1
    : event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? -1 : 0
  if (!direction) return
  if (key === 'theme') ui.theme = themes[(themes.indexOf(ui.theme) + direction + themes.length) % themes.length]
  else ui.language = languages[(languages.indexOf(ui.language) + direction + languages.length) % languages.length]
}

function time(value: number | null) {
  return value === null ? t.value.noRecord : new Date(value).toLocaleString(ui.locale)
}

async function change(action: 'pause' | 'startup' | 'refresh' | 'rebuild' | 'exit') {
  if (action === 'exit' && !desktop.confirmClose(t.value.discard)) return
  busy.value = true
  error.value = ''
  try {
    if (action === 'exit') {
      await commands.requestExit()
    } else if (action === 'rebuild') {
      const result = await commands.rebuildSkills()
      if (result.status === 'error') error.value = ui.t[result.error.kind] + ' · ' + result.error.context
      else { desktop.resources++; desktop.summary++ }
    } else if (action === 'refresh') {
      const result = await commands.refreshAll()
      if (result.status === 'error') error.value = t.value.errors[result.error]
    } else if (state.value) {
      const result = await (action === 'pause' ? commands.setCollectionPaused(!state.value.collection_paused)
        : commands.setAutostart(!state.value.autostart_enabled))
      if (result.status === 'error') error.value = t.value.errors[result.error]
      await desktop.readState()
    }
  } catch (failure) {
    console.error(failure)
    error.value = t.value.errors.Event
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <header class="settings-heading" data-tauri-drag-region="deep"><h1>{{ ui.t.settings }}</h1></header>
  <div ref="layout" class="settings-layout" :class="{ native }">
    <aside v-if="native" class="settings-nav" :aria-label="ui.t.settings">
      <button v-for="[id,label,icon] in links" :key="id" :aria-controls="id" @click="reveal(id)"
        :aria-current="currentSection === id ? 'location' : undefined">
        <component :is="icon" :size="16" aria-hidden="true"/>{{ label }}
      </button>
    </aside>
    <article class="settings-page">
      <p v-if="desktop.stateError || error" role="alert">{{ error || t.errors.Event }}</p>
      <p v-if="!native">{{ t.desktopOnly }}</p>
      <p v-else-if="!state && !desktop.stateError" role="status">{{ t.loading }}</p>
      <section id="appearance" tabindex="-1" class="setting">
        <h2>{{ t.appearance }}<small>{{ ui.t.theme }}</small></h2>
        <RadioGroupRoot v-model="ui.theme" :aria-label="ui.t.theme" class="flex flex-wrap gap-1" @keydown="selectWithArrow($event, 'theme')">
          <RadioGroupItem v-for="option in themes" :key="option" :value="option"><component :is="themeIcons[option]" :size="16" aria-hidden="true"/>{{ ui.t[option] }}</RadioGroupItem>
        </RadioGroupRoot>
        <div class="material-setting">
          <div>
            <strong id="glass-label">{{ ui.t.insights.glass }}</strong>
            <p id="glass-description">{{ ui.t.insights.glassHint }} <span>{{ ui.t.insights.glassReduced }}</span></p>
          </div>
          <button type="button" role="switch" aria-labelledby="glass-label" aria-describedby="glass-description"
            :aria-checked="ui.material === 'glass'" @click="ui.material = ui.material === 'glass' ? 'plain' : 'glass'">
            <span/>
          </button>
        </div>
        <div v-if="native" class="panel-preferences">
          <strong>{{ ui.t.live.panel }}</strong>
          <label class="opacity">{{ ui.t.live.opacity }}
            <input v-model="ui.panelOpacity" type="range" min="60" max="100" step="4" :aria-label="ui.t.live.opacity"/>
            <output>{{ ui.panelOpacity }}%</output>
          </label>
          <label><input type="checkbox" v-model="ui.panelAuto" true-value="on" false-value="off"/> {{ ui.t.live.auto }}</label>
          <small>{{ ui.t.live.autoHelp }}</small>
        </div>
      </section>
      <section id="general" tabindex="-1" class="setting">
        <h2>{{ t.general }}<small>{{ ui.t.language }}</small></h2>
        <RadioGroupRoot v-model="ui.language" :aria-label="ui.t.language" class="flex flex-wrap gap-1" @keydown="selectWithArrow($event, 'language')">
          <RadioGroupItem v-for="option in languages" :key="option" :value="option">{{ ui.t[option] }}</RadioGroupItem>
        </RadioGroupRoot>

      </section>
      <template v-if="native">
        <section id="extensions" class="setting" tabindex="-1">
          <h2>{{ extensionLabels.label }}</h2>
          <RouterLink :to="{name:'extensionCenter'}">{{ ui.t.extensionCenter }}</RouterLink>
        </section>
        <section id="paths" tabindex="-1" class="setting">
          <h2>{{ t.paths }}</h2>
          <code class="data-path" v-if="state">{{ state.app_data_dir }}</code>
          <details v-if="state"><summary>{{ ui.t.layout.paths }} · {{ state.watcher_sources.length }}</summary>
            <ul><li v-for="path in state.watcher_sources" :key="path"><code>{{ path }}</code></li></ul>
          </details>
          <div class="path-actions">
            <RouterLink :to="{name:'skills', query:{library:''}}">{{ t.library }} <ArrowUpRight :size="14" aria-hidden="true"/></RouterLink>
            <RouterLink :to="{name:'skills', query:{target:''}}">{{ t.resourcePreferences }} <ArrowUpRight :size="14" aria-hidden="true"/></RouterLink>
          </div>
        </section>
        <section id="background" tabindex="-1" class="setting">
          <h2>{{ t.background }}</h2>
          <template v-if="state">
            <div class="collection-control">
              <span :class="{ running: !state.collection_paused && !state.refresh_error && !state.watcher_error }">{{ state.collection_paused ? t.paused : ui.locale === 'zh' ? '已开启' : 'Enabled' }}</span>
              <button class="control" :disabled="busy" @click="change('pause')">{{ state.collection_paused ? t.resume : t.pause }}</button>
            </div>
            <dl class="collection-info">
              <dt>{{ t.lastScan }} ({{ t.sessionTimes }})</dt><dd>{{ time(state.last_scan_at) }}</dd>
              <dt>{{ t.lastUsage }} ({{ t.sessionTimes }})</dt><dd>{{ time(state.last_usage_refresh_at) }}</dd>
              <dt>{{ t.tray }}</dt><dd>{{ state.tray_reason ? t.errors[state.tray_reason] : state.tray_ready ? t.ready : t.unknown }}</dd>
            </dl>
            <p v-if="state.watcher_error" role="alert">{{ t.errors[state.watcher_error] }}</p>
            <p v-if="state.scan_failure" role="alert">{{ t.errors.Scan }} · {{ ui.t[state.scan_failure.kind] }} · {{ state.scan_failure.context }}</p>
            <p v-if="state.library_error" role="alert">{{ t.errors[state.library_error] }}</p>
            <p v-if="state.usage_failed" role="alert">{{ t.errors.Usage }}</p>
          </template>
        </section>
        <section class="setting startup">
          <label><input type="checkbox" :checked="state?.autostart_enabled === true"
            :disabled="busy || !state?.autostart_supported || state.autostart_enabled === null" @click.prevent="change('startup')">{{ t.autostart }}</label>
          <p v-if="state && !state.autostart_supported">{{ t.startupUnavailable }}</p>
          <p v-if="state?.autostart_error" role="alert">{{ t.errors[state.autostart_error] }}</p>
        </section>
        <p v-if="quotaListError" role="alert">{{ quotaListError }}</p>
        <QuotaControls :agents="agents" :quotas="quotas"/>
        <section id="maintenance" tabindex="-1" class="setting">
          <h2>{{ t.maintenance }}</h2>
          <div class="maintenance-actions">
            <button class="control" :disabled="busy" @click="change('refresh')">{{ t.refreshAll }}</button>
            <button class="control" :disabled="busy" @click="change('rebuild')">{{ t.rebuild }}</button>
            <RouterLink :to="{name:'analytics', hash:'#usage-controls'}">{{ t.cleanup }}</RouterLink>
          </div>
        </section>
        <div id="packages" tabindex="-1"><DataPackages /></div>
        <div id="version" tabindex="-1"><AppUpdate :version="state?.version" /></div>
        <button class="toolbar-button destructive" :disabled="busy" @click="change('exit')">{{ t.exit }}</button>
      </template>
    </article>
  </div>
</template>

<style>
.settings-layout { padding: 20px var(--gutter) 48px }
.settings-layout.native { display: grid; grid-template-columns: 196px minmax(0, 760px); align-items: start; gap: var(--s-6); padding: 0 var(--gutter) 0 0 }
.settings-page { min-width: 0; width: 100%; max-width: 760px; padding: 0 0 var(--s-6); margin: 0; container-type: inline-size }
.settings-nav {
  position: sticky;
  top: var(--bar-height);
  display: grid;
  align-content: start;
  gap: 2px;
  padding: var(--s-4) 10px;
  height: calc(100dvh - var(--bar-height) - 24px);
  overflow: auto;
  background: var(--panel);
  border-right: 1px solid var(--line);
}
.settings-nav button { display: flex; align-items: center; gap: 9px; padding: 7px 10px; min-height: 34px; text-align: start; border: 0; border-radius: var(--r-sm); font-size: var(--meta); color: var(--quiet); background: transparent }
.settings-nav button:hover { background: var(--hover); color: var(--ink) }
.settings-nav button[aria-current] { color: var(--accent); background: var(--active); font-weight: 600 }
.settings-page .setting { display:grid; grid-template-columns:minmax(0,1fr); justify-content:stretch; justify-items:start; padding-block:20px; gap:10px }
.settings-page .setting > * { max-width:100%; min-width:0 }
.settings-page .setting :is(code,p,li) { font-size:var(--meta) }
.settings-page > button { margin-top:24px }
.settings-page .quota { padding-block:20px }
.settings-page .quota h2,.settings-page .setting h2 { margin:0 }
.settings-page .setting h2 small { display:block; margin-top:3px; font-weight:400 }
.settings-page > :focus-visible { outline-offset: 2px; border-radius: var(--r-xs) }
.settings-page .setting :is(h3,h4) { font-size: var(--meta); font-weight: 600 }
.settings-page .maintenance-actions { display: flex; align-items: center; flex-wrap: wrap; gap: var(--s-2); font-size: var(--meta) }
.settings-page .maintenance-actions a { margin-left: auto }
.settings-page #paths li { padding-block: 4px }
.settings-page #paths li code { user-select: all }
.settings-page #background { border-bottom: none; padding-bottom: 4px }
.settings-page .startup { padding-block: 12px 18px; border-bottom: none }
.settings-page [role=radio]:hover { color: var(--ink); background: var(--hover) }
.settings-page :is(#general,#appearance) { display:flex; justify-content:space-between; align-items:center; gap:12px }
.settings-page #appearance { flex-wrap:wrap }
.panel-preferences { width:100%; display:grid; grid-template-columns:auto 1fr; gap:10px 16px; align-items:center; border-top:1px solid var(--line); padding-top:14px }
.panel-preferences label { display:flex; align-items:center; gap:8px }
.panel-preferences .opacity, .panel-preferences small { justify-self:end; text-align:right }
.panel-preferences output { min-width:36px }
.panel-preferences input[type=range] { width:clamp(78px,11vw,144px) }
@media(max-width:800px) { .panel-preferences {grid-template-columns:1fr} .panel-preferences .opacity,.panel-preferences small {justify-self:start; text-align:left} }
.material-setting { width:100%; display:flex; gap:20px; align-items:center; justify-content:space-between; padding-top:8px }
.material-setting strong { font-weight:600 }
.material-setting p { margin:3px 0 0 }
.material-setting p span { display:none }
.material-setting button[role=switch] { display:flex; justify-content:flex-start; flex:none; width:44px; min-height:25px; padding:3px; background:var(--quiet); border:none; border-radius:var(--r-pill) }
.material-setting button[aria-checked=true] { background:var(--solid) }
.material-setting button span { width:19px; height:19px; border-radius:50%; background:var(--surface); box-shadow:var(--thumb-shadow) }
.material-setting button[aria-checked=true] span { transform:translateX(19px) }
@media (prefers-reduced-motion:no-preference) {
  .material-setting button span { transition:transform .16s ease-out }
}
@media (prefers-reduced-transparency:reduce), (forced-colors:active) {
  .material-setting p span { display:inline }
  .material-setting button[role=switch],.material-setting button span { border:1px solid currentColor }
}
.settings-page [role=radiogroup] { background:var(--panel); border:1px solid var(--line); border-radius:var(--r-sm); padding:3px; gap:2px }
.settings-page [role=radio] { border:1px solid transparent; background:transparent; color:var(--quiet); min-height:30px; padding-inline:12px }
.settings-page [role=radio][data-state=checked] { background:var(--surface); color:var(--accent); border-color:var(--line); font-weight:600 }
.settings-page .data-path { width:100%; line-height:1.6; user-select:all; font-family: Consolas, monospace }
.settings-page #paths details { width:100% }
.settings-page .path-actions,.settings-page .path-actions a,.collection-control,.settings-page .startup label { display:flex; align-items:center; gap:6px }
.settings-page .path-actions { flex-wrap:wrap; gap:8px 20px; font-size:var(--meta) }
.collection-control { width:100%; justify-content:space-between; flex-wrap:wrap }
.collection-control span { display:flex; align-items:center; gap:8px; font-size:var(--meta) }
.collection-control span::before { content:""; width:7px; height:7px; border-radius:50%; background:var(--quiet) }
.collection-control span.running::before { background:var(--solid) }
.settings-page .collection-info { width:100%; margin:0; padding:0; border:none; grid-template-columns:minmax(0,1fr) auto; font-variant-numeric:tabular-nums }
.collection-info dd { text-align:right }
.settings-page .startup label { font-weight:600; gap:8px }
.settings-page input[type=checkbox] { accent-color:var(--solid); width:16px; height:16px }
.settings-page .setting p { line-height:1.65 }
@container(max-width:480px) {
  .settings-page .collection-info { grid-template-columns:1fr; gap:3px }
  .collection-info dd { text-align:left; margin-bottom:6px }
  .settings-page [role=radio] { padding-inline:8px }
}
@media(max-width:960px) {
  .settings-layout.native { display:block; padding:10px var(--gutter) 32px }
  .settings-nav { position:static; display:flex; flex-wrap:wrap; height:auto; border-right:0; padding:0 0 8px; background:transparent; border-bottom:1px solid var(--line) }
  .settings-nav button { padding:6px 8px; gap:6px }
}
</style>
