<script setup lang="ts">
import { computed, provide, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ChevronUp, CircleAlert, LoaderCircle, Pause, Search, PanelLeft, Puzzle } from 'lucide-vue-next'
import WindowActions from './WindowActions.vue'
import { usePanelCatalog } from '../features/extensions/panelCatalog'
import { groups } from './navigation'
import { localTime } from '../shared/display'
import { installGlassLens } from '../shared/glassLens'
import { commands, events, type Failure } from '../generated/bindings'
import { savedText, usePreferences } from './preferences'
import { useDesktop } from './desktop'
import GlobalSearch from './GlobalSearch.vue'
import Popover from '../features/overview/Popover.vue'

const panels=usePanelCatalog()
const ui = usePreferences()
const desktop = useDesktop()
const router = useRouter()
const current = isTauri() ? getCurrentWindow() : null
const popover = current?.label === 'popover'
const searching = ref(false)
provide('searching',searching)
const content = ref<HTMLElement>()
const searchButton = ref<HTMLButtonElement>()
let searchOrigin: Element | null
const eventError = ref(false)
const rail = savedText('ui.rail', 'wide')
const startupError = ref<Failure>()
const windowError = ref(false)
const detailAlerts = computed(() => {
  const errors = ui.t.desktop.errors
  const state = desktop.state
  const messages = []
  if (startupError.value) messages.push(ui.t[startupError.value.kind] + ' · ' + startupError.value.context)
  if (eventError.value || desktop.stateError) messages.push(errors.Event)
  if (windowError.value) messages.push(ui.t.layout.windowError)
  if (desktop.languageError) messages.push(errors[desktop.languageError])
  if (state?.usage_failed) messages.push(errors.Usage)
  if (state?.library_error) messages.push(errors[state.library_error])
  if (state?.refresh_error && !state.scan_failure) messages.unshift(errors[state.refresh_error])
  return [...new Set(messages)]
})
const alerts = computed(() => desktop.state?.scan_failure
  ? [ui.t.desktop.errors.Scan, ...detailAlerts.value] : detailAlerts.value)
const watchWarning = computed(() => desktop.state?.watcher_error && ui.t.desktop.errors[desktop.state.watcher_error])
const progress = computed(() => desktop.progress && !desktop.progress.done ? desktop.progress : null)
const statusText = computed(() => ui.locale === 'zh'
  ? { issue:'采集异常', waiting:'等待首次采集', pending:'本次尚未完成', scan:'资源扫描', watch:'目录监听', active:'已开启' }
  : { issue:'Collection issue', waiting:'Waiting for first refresh', pending:'Not yet this run', scan:'Resource scan', watch:'Folder monitoring', active:'Active' })
const refreshing = ref(false)
const refreshError = ref<'Busy' | 'Event'>()
async function refreshAll() {
  refreshing.value = true
  refreshError.value = undefined
  try {
    const result = await commands.refreshAll()
    // The desktop state owns task failures. Busy returns before a task starts.
    if (result.status === 'error' && result.error === 'Busy') refreshError.value = 'Busy'
  } catch (error) {
    console.error(error)
    refreshError.value = 'Event'
  } finally {
    refreshing.value = false
  }
}
const activity = computed(() => {
  if (desktop.stateError) return ui.t.usageUi.unavailable
  if (progress.value) {
    const stages = ui.t.desktop.stages
    return stages[progress.value.stage as keyof typeof stages] ?? progress.value.stage
  }
  if (!desktop.state) return ui.t.desktop.loading
  if (desktop.state.collection_paused) return ui.t.layout.paused
  if (desktop.state.refresh_error || watchWarning.value || refreshError.value) return statusText.value.issue
  return desktop.state.last_scan_at === null && desktop.state.last_usage_refresh_at === null
    ? statusText.value.waiting : ui.t.layout.collecting
})
const activityLabel = computed(() => alerts.value[0] ?? watchWarning.value ?? activity.value)
const unlisteners: Array<() => void> = []
let mounted = true
let destroying = false
let stopLens: (() => void) | undefined
function subscribe(pending: Promise<() => void>) {
  return pending.then(stop => {
    if (mounted) unlisteners.push(stop)
    else stop()
  }).catch(error => {
    console.error(error)
    eventError.value = true
  })
}
function openSearch() {
  searchOrigin = document.activeElement
  searching.value = true
}
function shortcut(event: KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault()
    if (!searching.value) openSearch()
  }
}
async function closeSearch(projectId?: string | null) {
  searching.value = false
  await nextTick()
  const route = router.currentRoute.value
  if (projectId && route.name === 'projects' && route.query.target === projectId) {
    // The modal no longer owns focus. The same project can be selected again after filtering.
    desktop.projectJump++
    return
  }
  if (searchOrigin instanceof HTMLElement && searchOrigin.isConnected && searchOrigin !== document.body) searchOrigin.focus()
  else searchButton.value!.focus()
}

if (current && !popover) {
  unlisteners.push(router.beforeEach((to, from) => {
    if ((from.name === 'settings' && to.name !== 'settings') || from.name === 'skills' || from.name === 'plugins' || from.name === 'mcp'
      || (from.name === 'projects' && from.query.tab === 'mcp')) {
      return desktop.confirmClose(ui.t.layout.leave)
    }
  }))
  let pending = Promise.resolve()
  watch([() => ui.language, () => ui.locale], ([, language]) => {
    pending = pending.then(async () => {
      const result = await commands.setTrayLanguage(language)
      desktop.languageError = result.status === 'error' ? result.error : undefined
    }).catch(error => {
      console.error(error)
      desktop.languageError = 'Event'
    })
  }, { immediate: true })
}

onMounted(async () => {
  stopLens = installGlassLens()
  if (!popover) window.addEventListener('keydown', shortcut)
  if (!current) return
  const listeners = [
    subscribe(events.resourcesChanged.listen(({ payload }) => {
      desktop.resources++
      if (payload.source !== 'project') desktop.summary++
    })),
    subscribe(events.usageUpdated.listen(({ payload }) => {
      desktop.usage++
      if (payload.records_changed) desktop.usageChange = payload
      if (payload.quota_changed) desktop.quota++
    })),
    subscribe(events.quotaUpdated.listen(() => { desktop.quota++ })),
    subscribe(events.scanProgress.listen(({ payload }) => {
      desktop.progress = payload
      if (payload.done) refreshError.value = undefined
    })),
    subscribe(events.desktopStateChanged.listen(() => { void desktop.readState() })),
  ]
  if (!popover) {
    listeners.push(subscribe(events.desktopAction.listen(({ payload }) => {
      if (payload.route === 'analytics#quota' || payload.route === 'settings#quota') {
        void router.push({ name:'settings', hash:'#quota' }).then(() => document.getElementById('quota')?.scrollIntoView())
      } else if (router.hasRoute(payload.route)) void router.push({ name: payload.route })
    })))
    listeners.push(subscribe(current.onCloseRequested(async event => {
      event.preventDefault()
      if (destroying || !desktop.confirmClose(ui.t.desktop.discard)) return
      destroying = true
      try {
        await current.destroy()
      } catch (error) {
        destroying = false
        eventError.value = true
        console.error(error)
      }
    })))
  }
  await Promise.all(listeners)
  if (mounted) {
    void desktop.readState()
    desktop.summary++
    if (!popover && router.currentRoute.value.name !== 'skills') {
      try {
        const result = await commands.listAgents()
        if (!mounted) return
        if (result.status === 'error') startupError.value = result.error
        else { desktop.resources++; desktop.summary++ }
      } catch (error) {
        console.error(error)
        eventError.value = true
      }
    }
  }
})

onUnmounted(() => {
  mounted = false
  stopLens?.()
  window.removeEventListener('keydown', shortcut)
  unlisteners.forEach(stop => stop())
})
</script>

<template>
  <Popover v-if="popover" :event-error="eventError" />
  <div v-else class="shell" :class="{ compact: rail === 'compact', windowed: current }">
    <button class="skip-main" @click="content!.focus()">{{ ui.t.layout.skip }}</button>
    <nav :aria-label="ui.t.layout.navigation">
      <div class="brand" data-tauri-drag-region="deep"><span class="deck-mark" aria-hidden="true"/><strong translate="no">AgentDeck</strong>
        <button class="rail-toggle" :title="rail === 'wide' ? ui.t.layout.collapse : ui.t.layout.expand"
          :aria-label="rail === 'wide' ? ui.t.layout.collapse : ui.t.layout.expand"
          @click="rail = rail === 'wide' ? 'compact' : 'wide'"><PanelLeft :size="16" aria-hidden="true"/></button></div>
      <button ref="searchButton" class="desktop-search" :title="ui.t.layout.search + ' (Ctrl+K)'" :aria-label="ui.t.desktop.globalSearch + ' Ctrl+K'" aria-keyshortcuts="Control+k" @click="openSearch">
        <Search :size="16" aria-hidden="true"/><span>{{ ui.t.desktop.globalSearch }}</span> <kbd>Ctrl+K</kbd>
      </button>
      <section v-for="group in groups" :key="group.links[0][0]">
        <h2 v-if="group.label">{{ ui.t[group.label] }}</h2>
        <RouterLink v-for="[key, icon] in group.links" :key="key" :to="{name:key}"
          :title="ui.t[key]" :aria-label="ui.t[key]">
          <component :is="icon" :size="16" aria-hidden="true"/><span>{{ ui.t[key] }}</span>
        </RouterLink>
        <template v-if="group.label==='extensionGroup'">
          <RouterLink v-for="panel in panels.pinned.value" :key="panel.id" :to="{name:'extensionPanel',query:{panel:panel.id}}" :title="panel.title[ui.locale]" :aria-label="panel.title[ui.locale]"
            custom v-slot="{href,navigate}"><a :href="href" :title="panel.title[ui.locale]" :aria-label="panel.title[ui.locale]" :class="{'router-link-active':$route.name==='extensionPanel'&&$route.query.panel===panel.id}"
              :aria-current="$route.name==='extensionPanel'&&$route.query.panel===panel.id?'page':undefined" @click="navigate"><Puzzle :size="16" aria-hidden="true"/><span>{{panel.title[ui.locale]}}</span></a></RouterLink>
        </template>
      </section>
    </nav>
    <main ref="content" tabindex="-1" :key="$route.path"><RouterView/></main>
    <WindowActions v-if="current" @failure="windowError = $event"/>
    <footer v-if="current" class="activity-dock" :class="{ fault: alerts.length || watchWarning }">
      <button class="activity-toggle" popovertarget="collection-details" :title="activityLabel"
        :aria-label="ui.t.layout.activity + ' · ' + activityLabel">
        <CircleAlert v-if="alerts.length || watchWarning" :size="16" aria-hidden="true"/>
        <LoaderCircle v-else-if="progress" class="scanning" :size="16" aria-hidden="true"/>
        <Pause v-else-if="desktop.state?.collection_paused" :size="16" aria-hidden="true"/>
        <i v-else class="status-dot" aria-hidden="true"/>
        <span class="activity-label" :role="alerts.length ? 'alert' : 'status'">{{ activityLabel }}</span>
        <ChevronUp class="disclosure" :size="14" aria-hidden="true"/>
      </button>
      <section id="collection-details" popover="auto" :aria-label="ui.t.layout.activity">
        <h2>{{ ui.t.layout.activity }}<span>{{ activity }}</span></h2>
        <progress v-if="progress" :value="progress.progress" max="100" :aria-label="activity"/>
        <dl v-if="desktop.state && !desktop.stateError">
          <dt>{{ ui.t.desktop.lastScan }}</dt>
          <dd><time v-if="desktop.state.last_scan_at !== null">{{ localTime(desktop.state.last_scan_at, ui.locale) }}</time><span v-else>{{ statusText.pending }}</span></dd>
          <dt>{{ ui.t.desktop.lastUsage }}</dt>
          <dd><time v-if="desktop.state.last_usage_refresh_at !== null">{{ localTime(desktop.state.last_usage_refresh_at, ui.locale) }}</time><span v-else>{{ statusText.pending }}</span></dd>
          <template v-if="!desktop.state.collection_paused && desktop.state.watcher_sources.length && !watchWarning">
            <dt>{{ statusText.watch }}</dt><dd>{{ statusText.active }}</dd>
          </template>
        </dl>
        <p v-if="desktop.state?.scan_failure" class="scan-detail">
          <strong>{{ statusText.scan }} · {{ ui.t[desktop.state.scan_failure.kind] }}</strong>
          <span>{{ desktop.state.scan_failure.context }}</span>
          <span>{{ ui.locale === 'zh' ? '资源列表可能不是最新的' : 'Resource list may be outdated' }}</span>
        </p>
        <p v-for="message in detailAlerts" :key="message">{{ message }}</p>
        <p v-if="watchWarning">{{ statusText.watch }} · {{ watchWarning }}</p>
        <p v-if="refreshError" role="alert">{{ ui.t.desktop.errors[refreshError] }}</p>
        <div class="collection-actions">
          <button class="ghost toolbar-button" popovertarget="collection-details" popovertargetaction="hide" @click="router.push({name:'settings',hash:'#background'})">{{ ui.t.settings }}</button>
          <button class="toolbar-button control" :disabled="refreshing || !!progress" @click="refreshAll">{{ ui.t.desktop.refreshAll }}</button>
        </div>
      </section>
    </footer>
    <GlobalSearch v-if="searching" @close="closeSearch"/>
  </div>
</template>

<style scoped>
.skip-main {
  position: fixed;
  left: 8px;
  top: 8px;
  z-index: 10;
  background: var(--surface);
  padding: 6px 12px;
  border-radius: var(--r-sm);
  transform: translateY(-160%);
}
.skip-main:focus-visible { transform: none }
main:focus-visible { outline-offset: -2px }
</style>
