<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { groups } from './navigation'
import { Search, CornerDownLeft, Puzzle, X } from 'lucide-vue-next'
import { granted,usePanelCatalog } from '../features/extensions/panelCatalog'
import { useExtensions } from '../features/extensions/useExtensions'
import { commands, type SearchHit } from '../generated/bindings'
import { usePreferences } from './preferences'
import { locateTarget } from './targets'

const emit = defineEmits<{close: [projectId?: string | null]}>()
const ui = usePreferences()
const router = useRouter()
const modal = ref<HTMLDialogElement>()
const input = ref<HTMLInputElement>()
const query = ref('')
const hits = ref<SearchHit[]>([])
const pages = groups.flatMap(group => group.links.map(([name, icon]) => ({ name, icon })))
const { labels, entries, pending, failure, run } = useExtensions()
const panels=usePanelCatalog()
const panelMatches=computed(()=>panels.rows.value.filter(r=>[r.id,r.title.zh,r.title.en,r.description[ui.locale]].some(s=>s.toLowerCase().includes(query.value.trim().toLowerCase()))).map(panel=>({panel})))
const matches = computed(() => {
  const q = query.value.trim().toLowerCase()
  return entries.value.filter(entry => entry.id === q ||
    [entry.name, entry.name_en, entry.title, entry.title_en, labels.value.label]
      .some(text => text.toLowerCase().includes(q)) ||
    (q.length >= 2 && entry.descriptionText.toLowerCase().includes(q)))
})
const options = computed(() => query.value.trim() ? [...panelMatches.value,...matches.value, ...hits.value] : pages)
const active = ref(0)
const error = ref('')
const loading = ref(false)
const locating = ref(false)

onMounted(() => {
  modal.value!.showModal()
  input.value!.focus()
})
watch(query, (value, _, cleanup) => {
  let cancelled = false
  cleanup(() => { cancelled = true })
  hits.value = []
  error.value = ''
  failure.value = ''
  active.value = 0
  loading.value = false
  if (!value.trim() || !isTauri()) return
  if (new TextEncoder().encode(value).length > 256) {
    error.value = ui.t.desktop.errors.InvalidQuery
    return
  }
  loading.value = true
  void commands.globalSearch(value, 20).then(result => {
    if (cancelled) return
    if (result.status === 'ok') hits.value = result.data
    else error.value = ui.t.desktop.errors[result.error]
  }).catch(failure => {
    console.error(failure)
    if (!cancelled) error.value = ui.t.error
  }).finally(() => {
    if (!cancelled) loading.value = false
  })
})

async function choose(hit: typeof options.value[number]) {
  if (locating.value || pending.value) return
  locating.value = true
  error.value = ''
  try {
    if ('panel' in hit) {
      const r=hit.panel
      const nav=await router.push(granted(r)?{name:'extensionPanel',query:{panel:r.id}}:{name:'extensionCenter',query:{entry:r.id}})
      if(nav && router.currentRoute.value.name!=='extensionCenter' && router.currentRoute.value.name!=='extensionPanel')return
      emit('close')
      if(router.currentRoute.value.name==='extensionCenter'){await nextTick();window.dispatchEvent(new CustomEvent('focus-extension-entry',{detail:r.id}))}
    } else if ('displayTitle' in hit) {
      if (hit.enabled) {
        if (!await run(hit,'Show')) return
        emit('close')
      } else {
        await router.push({ name:'extensionCenter', query:{entry:hit.id} })
        emit('close')
        await nextTick()
        if (router.currentRoute.value.name !== 'extensionCenter') return
        // Explicitly repeat the focus action even when Vue Router deduplicates the route.
        window.dispatchEvent(new CustomEvent('focus-extension-entry', {detail:hit.id}))
      }
    } else if ('name' in hit) {
      await router.push({ name: hit.name })
      emit('close')
    } else if (await locateTarget(router, hit)) emit('close', hit.target_kind === 'Project' ? hit.target_id : undefined)
    else error.value = ui.t.desktop.missingTarget
  } catch (failure) {
    console.error(failure)
    error.value = ui.t.error
  } finally {
    locating.value = false
  }
}

async function keydown(event: KeyboardEvent) {
  if (event.isComposing) return
  if (event.key === 'Escape') {
    event.preventDefault()
    emit('close')
  } else if (options.value.length && ['ArrowUp', 'ArrowDown', 'Enter'].includes(event.key)) {
    if (event.target !== input.value && event.key === 'Enter') return
    event.preventDefault()
    if (event.key === 'Enter') await choose(options.value[active.value])
    else {
      const direction = event.key === 'ArrowUp' ? -1 : 1
      active.value = (active.value + direction + options.value.length) % options.value.length
      await nextTick()
      modal.value!.querySelectorAll('[role=option]')[active.value].scrollIntoView({ block: 'nearest' })
    }
  }
}
</script>

<template>
  <dialog ref="modal" :aria-label="ui.t.desktop.globalSearch" @cancel.prevent="emit('close')" @keydown="keydown">
    <div class="search-bar">
      <Search :size="16" class="search-icon" aria-hidden="true"/>
      <input ref="input" v-model="query" :placeholder="ui.t.layout.search + '…'" :aria-label="ui.t.layout.search" autocomplete="off" spellcheck="false"
        role="combobox" aria-controls="desktop-hits" :aria-expanded="!!options.length" aria-autocomplete="list"
        :aria-activedescendant="options.length ? 'desktop-hit-' + active : undefined">
      <button class="close-btn" :aria-label="ui.t.desktop.close" @click="emit('close')"><X :size="16" aria-hidden="true"/></button>
    </div>
    <p v-if="error || failure" role="alert">{{ error || failure }}</p>
    <p v-else-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-else-if="query.trim() && !options.length" role="status">{{ ui.t.empty }}</p>
    <div v-else-if="!query.trim()" class="jump-title">{{ ui.t.layout.jump }}</div>
    <div v-if="options.length" id="desktop-hits" role="listbox" :aria-label="query.trim() ? ui.t.desktop.globalSearch : ui.t.layout.jump">
      <button v-for="(hit, index) in options" :id="'desktop-hit-' + index" :key="'panel' in hit ? hit.panel.id : 'displayTitle' in hit ? hit.id : 'name' in hit ? hit.name : hit.target_kind + hit.id"
        role="option" tabindex="-1" :aria-selected="index === active" @click="choose(hit)" @mousemove="active = index">
        <template v-if="'panel' in hit"><Puzzle :size="16" aria-hidden="true"/><span class="result"><strong>{{hit.panel.title[ui.locale]}}</strong><small>{{granted(hit.panel)?labels.label:labels.review}}</small></span></template>
        <template v-else-if="'displayTitle' in hit">
          <Puzzle :size="16" aria-hidden="true"/>
          <span class="result"><strong>{{ hit.displayTitle }}</strong><small>{{ hit.enabled ? labels.label : labels.review }}</small></span>
        </template>
        <template v-else-if="'name' in hit">
          <component :is="hit.icon" :size="16" aria-hidden="true"/><strong>{{ ui.t[hit.name] }}</strong>
        </template>
        <template v-else>
          <span class="result"><strong>{{ hit.title }}</strong><small>{{ ui.t.desktop.targets[hit.target_kind] }} · {{ hit.subtitle }}</small></span>
        </template>
        <CornerDownLeft v-if="index === active" :size="14" aria-hidden="true"/>
      </button>
    </div>
    <div class="key-hint" aria-hidden="true">
      <span><kbd>↑</kbd><kbd>↓</kbd> {{ ui.t.layout.select }}</span>
      <span><kbd>Enter</kbd> {{ ui.t.layout.open }}</span>
      <span><kbd>Esc</kbd> {{ ui.t.desktop.close }}</span>
    </div>
  </dialog>
</template>

<style scoped>
dialog {
  width: min(560px, 90vw);
  max-height: 76vh;
  margin: 12vh auto auto;
  padding: 0;
  background: var(--elevated);
  color: var(--ink);
  border: 1px solid var(--line-strong);
  border-radius: var(--r-lg);
  box-shadow: var(--shadow-dialog);
  overflow: hidden;
}
dialog[open] { display: flex; flex-direction: column }
.search-bar:focus-within { border-color: var(--accent) }
.search-bar:focus-within .search-icon { color: var(--accent) }
.jump-title { font-size: var(--small); color: var(--quiet); padding: 10px 16px 2px }
dialog::backdrop { background: rgba(15, 20, 26, .38) }
.search-bar {
  display: flex;
  align-items: center;
  gap: var(--s-2);
  padding: 0 var(--s-3) 0 var(--s-4);
  min-height: 48px;
  border-bottom: 1px solid var(--line);
}
.search-icon { color: var(--quiet) }
input {
  flex: 1;
  min-width: 0;
  padding: var(--s-3) 0;
  background: transparent;
  color: var(--ink);
  border: 0;
  outline: none;
  font-size: var(--body);
}
.close-btn {
  padding: 6px;
  border-radius: var(--r-sm);
  border: 1px solid var(--line);
  color: var(--quiet);
  font-size: var(--small);
}
.close-btn:hover { background: var(--hover); color: var(--ink) }
p { padding: var(--s-4); font-size: var(--meta) }
[role=listbox] { max-height: 46vh; overflow: auto; padding: var(--s-1) }
[role=option] {
  display: flex;
  align-items: center;
  gap: 10px;
  text-align: start;
  width: 100%;
  padding: var(--s-2) var(--s-3);
  border-radius: var(--r-sm);
}
[role=option]:hover { background: var(--hover) }
.result { display: grid; gap: 2px; min-width: 0 }
[role=option] > svg:last-child { margin-left: auto }
[role=option][aria-selected=true] { background: var(--active); color: var(--accent) }
[role=option] strong { font-size: var(--meta); font-weight: 550; overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
[role=option] small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--small); color: var(--quiet) }
.key-hint span { display: inline-flex; align-items: center; gap: 4px }
.key-hint kbd { padding: 1px 4px; border: 1px solid var(--line-strong); background: var(--surface); border-radius: var(--r-xs) }
.key-hint {
  display: flex;
  gap: var(--s-4);
  flex-wrap: wrap;
  border-top: 1px solid var(--line);
  padding: var(--s-2) var(--s-4);
  font-size: var(--small);
  color: var(--quiet);
  background: var(--panel);
}
</style>
