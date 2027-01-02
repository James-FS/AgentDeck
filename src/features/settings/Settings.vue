<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { RadioGroupRoot, RadioGroupItem } from 'reka-ui'
import { themes, languages, usePreferences } from '../../app/preferences'
import { quotaNeedsExpiryUpdate } from '../usage/quotaDisplay'
import { useDesktop } from '../../app/desktop'
import { commands, type Agent, type QuotaSummary_Serialize } from '../../generated/bindings'

import { Activity, ArrowUpRight, Database, Folder, Gauge, Info, Languages, LogOut, Monitor, Moon, Package, Palette, Puzzle, RefreshCw, Sun, Power, Clock } from 'lucide-vue-next'
import About from './About.vue'
import SettingRow from '../../shared/SettingRow.vue'
import SettingGroup from '../../shared/SettingGroup.vue'
import SettingSwitch from '../../shared/SettingSwitch.vue'
import DeckSelect from '../../shared/DeckSelect.vue'
import DataPackages from './DataPackages.vue'
import QuotaControls from '../usage/QuotaControls.vue'

const ui = usePreferences()
const desktop = useDesktop()
const native = isTauri()
const route = useRoute(), router = useRouter()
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
const words = computed(() => ui.locale === 'zh' ? {
  appearance:'外观', general:'常规', collection:'采集与数据', quota:'订阅额度', backup:'备份与维护', about:'关于',
  category:'设置分类', startupHelp:'开机登录后静默进入托盘。', manageExtensions:'管理扩展',
  storage:'数据目录', refresh:'刷新数据', index:'重建索引', attention:'需关注',
  collectionStatus:'后台采集', maintenance:'数据维护', collectionState:'采集记录',
  collectionOn:'采集中', collectionOff:'已暂停', panel:'快捷面板',
} : {
  appearance:'Appearance', general:'General', collection:'Collection and data', quota:'Subscription quotas', backup:'Backup and maintenance', about:'About',
  category:'Settings category', startupHelp:'Start silently in the tray after sign-in.', manageExtensions:'Manage extensions',
  storage:'Data directory', refresh:'Refresh data', index:'Rebuild index', attention:'Needs attention',
  collectionStatus:'Background collection', maintenance:'Data maintenance', collectionState:'Collection records',
  collectionOn:'Collection active', collectionOff:'Paused', panel:'Quick panel',
})
const links = computed(() => [
  ['general', words.value.general, Languages], ['appearance', words.value.appearance, Palette],
  ...(native ? [
    ['background', words.value.collection, Activity], ['quota', words.value.quota, Gauge],
    ['packages', words.value.backup, Package],
  ] as const : []),
  ['version', words.value.about, Info],
] as const)
type Category = 'general' | 'appearance' | 'background' | 'quota' | 'packages' | 'version'
const categoryByAnchor: Record<string, Category> = {
  general:'general', appearance:'appearance', extensions:'general', paths:'background',
  background:'background', quota:'quota', maintenance:'background', packages:'packages', version:'version', about:'version',
}
const layout = ref<HTMLElement>()
const currentSection = ref<Category>('appearance')
const activeHeading = computed(() => links.value.find(([id]) => id === currentSection.value)?.[1] ?? words.value.appearance)
async function reveal(hash: string, focus = true) {
  const anchor = hash.slice(1)
  const category = categoryByAnchor[anchor]
  currentSection.value = links.value.some(([id]) => id === category) ? category! : 'appearance'
  if (!focus || !hash) return
  await nextTick()
  if (route.hash !== hash) return
  const deep = ['extensions', 'paths', 'maintenance'].includes(anchor) && category === currentSection.value
  const target = layout.value?.querySelector<HTMLElement>(deep ? '[id="' + anchor + '"]' : '.settings-category-heading')
  target?.focus({ preventScroll:true })
  if (deep) target?.scrollIntoView({ block:'nearest' })
  else if (layout.value?.closest('main')) layout.value.closest('main')!.scrollTop = 0
}
function selectCategory(id: Category) {
  const hash = '#' + id
  if (route.hash === hash) void reveal(hash)
  else void router.push({ name:'settings', hash })
}
watch(() => route.hash, value => { void reveal(value) }, { immediate:true, flush:'post' })
onMounted(() => { if (route.hash) void reveal(route.hash) })
const collectionStatus = computed(() => {
  const value = state.value
  if (!value) return t.value.unknown
  if (value.collection_paused) return words.value.collectionOff
  if (value.watcher_error || value.scan_failure || value.library_error || value.usage_failed || value.refresh_error) return words.value.attention
  return words.value.collectionOn
})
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
  <div ref="layout" class="settings-layout">
    <aside class="settings-nav" :aria-label="words.category">
      <button v-for="[id,label,icon] in links" :key="id" :aria-controls="'settings-'+id" @click="selectCategory(id)"
        :aria-current="currentSection === id ? 'page' : undefined">
        <component :is="icon" :size="16" aria-hidden="true"/>{{ label }}
      </button>
    </aside>
    <div class="settings-compact-nav">
      <DeckSelect :model-value="currentSection" :options="links.map(([id,label])=>({value:id,label}))"
        :label="words.category" @update:model-value="selectCategory"/>
    </div>
    <article class="settings-page">
      <h2 class="settings-category-heading" tabindex="-1">{{ activeHeading }}</h2>
      <p v-if="desktop.stateError || error" role="alert">{{ error || t.errors.Event }}</p>
      <p v-if="!native">{{ t.desktopOnly }}</p>
      <p v-else-if="!state && !desktop.stateError" role="status">{{ t.loading }}</p>

      <div id="settings-general" class="settings-category" v-show="currentSection==='general'">
        <SettingGroup id="general">
          <SettingRow :title="ui.t.language" :icon="Languages">
            <template #action>
              <RadioGroupRoot v-model="ui.language" :aria-label="ui.t.language" class="flex flex-wrap gap-1" @keydown="selectWithArrow($event, 'language')">
                <RadioGroupItem v-for="option in languages" :key="option" :value="option">{{ ui.t[option] }}</RadioGroupItem>
              </RadioGroupRoot>
            </template>
          </SettingRow>
          <SettingRow v-if="native" class="startup" :title="t.autostart" :icon="Power">
            <template #description>
              <span v-if="state && !state.autostart_supported">{{ t.startupUnavailable }}</span>
              <span v-else>{{ words.startupHelp }}</span>
              <p v-if="state?.autostart_error" role="alert">{{ t.errors[state.autostart_error] }}</p>
            </template>
            <template #action>
              <SettingSwitch :label="t.autostart" :checked="state?.autostart_enabled ?? null"
                :disabled="busy || !state?.autostart_supported" @change="change('startup')"/>
            </template>
          </SettingRow>
        </SettingGroup>
        <SettingGroup v-if="native" id="extensions">
          <SettingRow :title="words.manageExtensions" :icon="Puzzle">
            <template #action><RouterLink class="action" :to="{name:'extensionCenter'}">{{ ui.t.extensionCenter }} <ArrowUpRight :size="14" aria-hidden="true"/></RouterLink></template>
          </SettingRow>
        </SettingGroup>
        <SettingGroup v-if="native">
          <SettingRow :title="t.exit" :icon="LogOut">
            <template #action><button class="destructive" :disabled="busy" @click="change('exit')">{{ t.exit }}</button></template>
          </SettingRow>
        </SettingGroup>
      </div>

      <div id="settings-appearance" class="settings-category" v-show="currentSection==='appearance'">
        <SettingGroup id="appearance">
          <SettingRow :title="ui.t.theme" :icon="Palette">
            <template #action>
              <RadioGroupRoot v-model="ui.theme" :aria-label="ui.t.theme" class="flex flex-wrap gap-1" @keydown="selectWithArrow($event, 'theme')">
                <RadioGroupItem v-for="option in themes" :key="option" :value="option"><component :is="themeIcons[option]" :size="16" aria-hidden="true"/>{{ ui.t[option] }}</RadioGroupItem>
              </RadioGroupRoot>
            </template>
          </SettingRow>
          <SettingRow class="material-setting" :title="ui.t.insights.glass" :icon="Monitor" title-id="glass-label">
            <template #description><p id="glass-description">{{ ui.t.insights.glassHint }} <span>{{ ui.t.insights.glassReduced }}</span></p></template>
            <template #action><SettingSwitch :label="ui.t.insights.glass" :checked="ui.material === 'glass'" description-id="glass-description" @change="ui.material = $event ? 'glass' : 'plain'"/></template>
          </SettingRow>
        </SettingGroup>
        <SettingGroup v-if="native" :title="words.panel">
          <SettingRow :title="ui.t.live.opacity" :icon="Palette">
            <template #action>
              <label class="opacity"><input v-model="ui.panelOpacity" type="range" min="60" max="100" step="4" :aria-label="ui.t.live.opacity"/>
                <output>{{ ui.panelOpacity }}%</output></label>
            </template>
          </SettingRow>
          <SettingRow :title="ui.t.live.auto" :icon="Clock">
            <template #help>{{ ui.t.live.autoHelp }}</template>
            <template #action><SettingSwitch :checked="ui.panelAuto === 'on'" :label="ui.t.live.auto" @change="ui.panelAuto = $event ? 'on' : 'off'"/></template>
          </SettingRow>
        </SettingGroup>
      </div>

      <template v-if="native">
        <div id="settings-background" class="settings-category" v-show="currentSection==='background'">
          <SettingGroup id="background">
            <SettingRow :title="words.collectionStatus" :icon="Activity">
              <template #description><span class="collection-state" :class="{ running:state && !state.collection_paused && !state.refresh_error && !state.watcher_error && !state.scan_failure && !state.usage_failed && !state.library_error }">{{ collectionStatus }}</span></template>
              <template #action><button class="control" :disabled="busy || !state" @click="change('pause')">{{ state?.collection_paused ? t.resume : t.pause }}</button></template>
              <template #body v-if="state && (state.watcher_error || state.scan_failure || state.library_error || state.usage_failed || state.refresh_error)">
                <p v-if="state.watcher_error" role="alert">{{ t.errors[state.watcher_error] }}</p>
                <p v-if="state.scan_failure" role="alert">{{ t.errors.Scan }} · {{ ui.t[state.scan_failure.kind] }} · {{ state.scan_failure.context }}</p>
                <p v-else-if="state.refresh_error" role="alert">{{ t.errors[state.refresh_error] }}</p>
                <p v-if="state.library_error" role="alert">{{ t.errors[state.library_error] }}</p>
                <p v-if="state.usage_failed" role="alert">{{ t.errors.Usage }}</p>
              </template>
            </SettingRow>
            <SettingRow :title="words.collectionState" :icon="Clock">
              <template #body>
                <dl v-if="state" class="collection-info">
                  <dt>{{ t.lastScan }} ({{ t.sessionTimes }})</dt><dd>{{ time(state.last_scan_at) }}</dd>
                  <dt>{{ t.lastUsage }} ({{ t.sessionTimes }})</dt><dd>{{ time(state.last_usage_refresh_at) }}</dd>
                  <dt>{{ t.tray }}</dt><dd>{{ state.tray_reason ? t.errors[state.tray_reason] : state.tray_ready ? t.ready : t.unknown }}</dd>
                </dl>
              </template>
            </SettingRow>
          </SettingGroup>
          <SettingGroup id="paths" :title="t.paths">
            <SettingRow :title="words.storage" :icon="Folder">
              <template #description><code class="data-path" v-if="state">{{ state.app_data_dir }}</code></template>
              <template #body><details v-if="state"><summary>{{ ui.t.layout.paths }} · {{ state.watcher_sources.length }}</summary>
                <ul><li v-for="path in state.watcher_sources" :key="path"><code>{{ path }}</code></li></ul>
              </details></template>
            </SettingRow>
            <SettingRow :title="t.library" :icon="Folder">
              <template #action><RouterLink class="action" :to="{name:'skills', query:{library:''}}">{{ ui.locale === 'zh' ? '打开' : 'Open' }} <ArrowUpRight :size="14" aria-hidden="true"/></RouterLink></template>
            </SettingRow>
            <SettingRow :title="t.resourcePreferences" :icon="Database">
              <template #action><RouterLink class="action" :to="{name:'skills', query:{target:''}}">{{ ui.locale === 'zh' ? '打开' : 'Open' }} <ArrowUpRight :size="14" aria-hidden="true"/></RouterLink></template>
            </SettingRow>
          </SettingGroup>
          <SettingGroup id="maintenance" :title="t.maintenance">
            <SettingRow :title="words.refresh" :icon="RefreshCw">
              <template #action><button class="control" :disabled="busy" @click="change('refresh')">{{ t.refreshAll }}</button></template>
            </SettingRow>
            <SettingRow :title="words.index" :icon="Database">
              <template #action><button class="control" :disabled="busy" @click="change('rebuild')">{{ t.rebuild }}</button></template>
            </SettingRow>
          </SettingGroup>
        </div>
        <div id="settings-quota" class="settings-category" v-show="currentSection==='quota'">
          <p v-if="quotaListError" role="alert">{{ quotaListError }}</p>
          <QuotaControls :agents="agents" :quotas="quotas" :show-heading="false"/>
        </div>
        <div id="settings-packages" class="settings-category" v-show="currentSection==='packages'">
          <div id="packages" tabindex="-1"><DataPackages/></div>
          <SettingGroup :title="words.maintenance">
            <SettingRow :title="t.cleanup" :icon="Database">
              <template #action><RouterLink class="action" :to="{name:'analytics', hash:'#usage-controls'}">{{ ui.locale === 'zh' ? '打开' : 'Open' }} <ArrowUpRight :size="14" aria-hidden="true"/></RouterLink></template>
            </SettingRow>
          </SettingGroup>
        </div>
      </template>
      <div id="settings-version" class="settings-category" v-show="currentSection==='version'">
        <About :version="state?.version" :native="native"/>
      </div>
    </article>
  </div>
</template>

<style>
.settings-layout { display:grid; grid-template-columns:196px minmax(0,760px); align-items:start; gap:var(--s-6); padding:0 var(--gutter) 0 0 }
.settings-page { min-width:0; width:100%; max-width:760px; padding:var(--s-4) 0 var(--s-6); margin:0; container-type:inline-size }
.settings-category-heading { color:var(--ink); font-size:var(--title); font-weight:600; margin:0; width:fit-content }
.settings-category-heading:focus-visible { outline-width:1px; outline-offset:3px; border-radius:var(--r-xs) }
.settings-nav { position:sticky; top:var(--bar-height); display:grid; align-content:start; gap:2px; padding:var(--s-4) 10px; height:calc(100dvh - var(--bar-height) - 24px); overflow:auto; background:var(--panel); border-right:1px solid var(--line) }
.settings-nav button { display:flex; align-items:center; gap:9px; padding:7px 10px; min-height:34px; text-align:start; border:0; border-radius:var(--r-sm); font-size:var(--meta); color:var(--quiet); background:transparent }
.settings-nav button:hover { background:var(--hover); color:var(--ink) }
.settings-nav button[aria-current] { color:var(--accent); background:var(--active); font-weight:600 }
.settings-compact-nav { display:none }
.settings-page .setting { display:grid; grid-template-columns:minmax(0,1fr); justify-content:stretch; justify-items:start; padding-block:var(--s-4); gap:var(--s-2); min-width:0 }
.settings-page .setting > * { max-width:100%; min-width:0 }
.settings-page .setting :is(code,p,li) { font-size:var(--meta) }
.settings-page .quota { padding-block:var(--s-4); border-top:0 }
.settings-page :is([id=general],[id=appearance],[id=paths],[id=background],[id=maintenance],[id=quota],[id=packages],[id=version],[id=extensions]):focus-visible { outline-offset:2px; border-radius:var(--r-xs) }
.settings-page [role=radio]:hover { color:var(--ink); background:var(--hover) }
.settings-page [role=radiogroup] { background:var(--surface); border:1px solid var(--line); border-radius:var(--r-sm); padding:3px; gap:2px }
.settings-page [role=radio] { border:1px solid transparent; background:transparent; color:var(--quiet); min-height:30px; padding-inline:12px }
.settings-page [role=radio][data-state=checked] { background:var(--panel); color:var(--accent); border-color:var(--line); font-weight:600 }
.setting-row .opacity { display:flex; align-items:center; gap:var(--s-2) }
.setting-row .opacity input[type=range] { width:clamp(78px,11vw,144px) }
.setting-row .opacity output { min-width:36px }
.settings-page .material-setting p span { display:none }
@media (prefers-reduced-transparency:reduce), (forced-colors:active) { .settings-page .material-setting p span { display:inline } }
.settings-page .data-path { display:block; width:100%; user-select:all; overflow-wrap:anywhere }
.settings-page #paths details { width:100%; font-size:var(--meta) }
.settings-page #paths li { padding-block:var(--s-1); overflow-wrap:anywhere }
.settings-page #paths li code { user-select:all }
.settings-page .collection-state { display:inline-flex; align-items:center; gap:var(--s-2) }
.settings-page .collection-state::before { content:""; width:7px; height:7px; border-radius:50%; background:var(--quiet) }
.settings-page .collection-state.running::before { background:var(--signal) }
.settings-page .collection-info { width:100%; margin:0; padding:0; border:none; grid-template-columns:minmax(0,1fr) auto; font-size:var(--meta); font-variant-numeric:tabular-nums }
.collection-info dd { text-align:right; overflow-wrap:anywhere }
.settings-page .setting p { line-height:1.65 }
@container(max-width:440px) {
  .settings-page .collection-info { grid-template-columns:1fr; gap:3px }
  .settings-page .collection-info dd { text-align:left; margin-bottom:var(--s-2) }
  .settings-page [role=radio] { padding-inline:var(--s-2) }
}
@media(max-width:960px) {
  .settings-layout { grid-template-columns:minmax(0,1fr); gap:0; padding:0 var(--gutter) var(--s-4) }
  .settings-nav { display:none }
  .settings-compact-nav { display:block; position:sticky; top:var(--bar-height); z-index:1; padding-block:var(--s-3); background:var(--surface) }
  .settings-compact-nav .deck-select-trigger { width:min(300px,100%) }
  .settings-page { scroll-margin-top:var(--bar-height) }
  .settings-page { padding-top:var(--s-3) }
}
</style>
