<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Search, PanelLeft } from 'lucide-vue-next'
import { groups } from './navigation'
import { localTime } from '../shared/display'
import { commands, events, type Failure } from '../generated/bindings'
import { savedText, usePreferences } from './preferences'
import { useDesktop } from './desktop'
import GlobalSearch from './GlobalSearch.vue'
import Popover from '../features/overview/Popover.vue'

const ui = usePreferences()
const desktop = useDesktop()
const router = useRouter()
const current = isTauri() ? getCurrentWindow() : null
const popover = current?.label === 'popover'
const searching = ref(false)
const content = ref<HTMLElement>()
const searchButton = ref<HTMLButtonElement>()
let searchOrigin: Element | null
const eventError = ref(false)
const rail = savedText('ui.rail', 'wide')
const startupError = ref<Failure>()
const unlisteners: Array<() => void> = []
let mounted = true
let destroying = false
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
  unlisteners.push(router.beforeEach((_to, from) => {
    if (from.name === 'skills' || from.name === 'plugins' || from.name === 'mcp'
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
  if (!popover) window.addEventListener('keydown', shortcut)
  if (!current) return
  const listeners = [
    subscribe(events.resourcesChanged.listen(() => { desktop.resources++; desktop.summary++ })),
    subscribe(events.usageUpdated.listen(() => { desktop.usage++; desktop.summary++ })),
    subscribe(events.quotaUpdated.listen(() => { desktop.quota++; desktop.summary++ })),
    subscribe(events.scanProgress.listen(({ payload }) => { desktop.progress = payload })),
    subscribe(events.desktopStateChanged.listen(() => { void desktop.readState(); desktop.summary++ })),
  ]
  if (!popover) {
    listeners.push(subscribe(events.desktopAction.listen(({ payload }) => {
      if (router.hasRoute(payload.route)) void router.push({ name: payload.route })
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
  window.removeEventListener('keydown', shortcut)
  unlisteners.forEach(stop => stop())
})
</script>

<template>
  <Popover v-if="popover" />
  <div v-else class="shell" :class="{ compact: rail === 'compact' }">
    <button class="skip-main" @click="content!.focus()">{{ ui.t.layout.skip }}</button>
    <nav :aria-label="ui.t.layout.navigation">
      <div class="brand"><span class="deck-mark" aria-hidden="true"/><strong translate="no">AgentDeck</strong>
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
      </section>
    </nav>
    <main ref="content" tabindex="-1" :key="$route.path"><RouterView/></main>
    <footer class="flex items-center gap-4">
      <span v-if="startupError" role="alert">{{ ui.t[startupError.kind] }} · {{ startupError.context }}</span>
      <span v-if="eventError" role="alert">{{ ui.t.desktop.errors.Event }}</span>
      <span v-if="desktop.languageError" role="alert">{{ ui.t.desktop.errors[desktop.languageError] }}</span>
      <span v-if="desktop.progress?.error" role="alert">{{ ui.t.desktop.errors[desktop.progress.error] }}</span>
      <span v-else-if="desktop.progress && !desktop.progress.done" role="status">
        {{ ui.t.desktop.stages[desktop.progress.stage as keyof typeof ui.t.desktop.stages] ?? desktop.progress.stage }}
        <progress :value="desktop.progress.progress" max="100"/>
      </span>
      <span v-else-if="desktop.stateError" role="alert">{{ ui.t.desktop.errors.Event }}</span>
      <span v-else-if="desktop.state?.refresh_error" role="alert">{{ ui.t.desktop.errors[desktop.state.refresh_error] }}</span>
      <span v-else-if="desktop.state?.watcher_error" role="status">{{ ui.t.desktop.errors[desktop.state.watcher_error] }}</span>
      <span v-else-if="current && desktop.state" class="status-line"><i class="status-dot" :class="{ paused: desktop.state.collection_paused }" aria-hidden="true"/>{{ ui.t.layout.activity }} · {{ desktop.state.collection_paused ? ui.t.desktop.paused : ui.t.desktop.running }}</span>
      <div v-if="desktop.state && !desktop.stateError" class="status-times">
        <span v-if="desktop.state.last_scan_at !== null">{{ ui.t.desktop.lastScan }}
          <time>{{ localTime(desktop.state.last_scan_at, ui.locale) }}</time>
        </span>
        <span v-if="desktop.state.last_usage_refresh_at !== null">{{ ui.t.desktop.lastUsage }}
          <time>{{ localTime(desktop.state.last_usage_refresh_at, ui.locale) }}</time>
        </span>
      </div>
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
