<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { commands, type SearchHit } from '../generated/bindings'
import { usePreferences } from './preferences'
import { locateTarget } from './targets'

const emit = defineEmits<{close: []}>()
const ui = usePreferences()
const router = useRouter()
const modal = ref<HTMLDialogElement>()
const input = ref<HTMLInputElement>()
const query = ref('')
const hits = ref<SearchHit[]>([])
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

async function choose(hit: SearchHit) {
  if (locating.value) return
  locating.value = true
  error.value = ''
  try {
    if (await locateTarget(router, hit)) emit('close')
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
  } else if (hits.value.length && ['ArrowUp', 'ArrowDown', 'Enter'].includes(event.key)) {
    if (event.target !== input.value && event.key === 'Enter') return
    event.preventDefault()
    if (event.key === 'Enter') await choose(hits.value[active.value])
    else {
      const direction = event.key === 'ArrowUp' ? -1 : 1
      active.value = (active.value + direction + hits.value.length) % hits.value.length
      await nextTick()
      modal.value!.querySelectorAll('[role=option]')[active.value].scrollIntoView({ block: 'nearest' })
    }
  }
}
</script>

<template>
  <dialog ref="modal" :aria-label="ui.t.desktop.globalSearch" @cancel.prevent="emit('close')" @keydown="keydown">
    <header><h2>{{ ui.t.desktop.globalSearch }}</h2><button @click="emit('close')">{{ ui.t.desktop.close }}</button></header>
    <input ref="input" v-model="query" :placeholder="ui.t.layout.search" :aria-label="ui.t.search"
      role="combobox" aria-controls="desktop-hits" :aria-expanded="!!hits.length"
      :aria-activedescendant="hits.length ? 'desktop-hit-' + active : undefined">
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-else-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-else-if="query.trim() && !hits.length" role="status">{{ ui.t.empty }}</p>
    <div id="desktop-hits" role="listbox">
      <button v-for="(hit, index) in hits" :id="'desktop-hit-' + index" :key="hit.target_kind + hit.id"
        role="option" :aria-selected="index === active" @click="choose(hit)" @mouseenter="active = index">
        <strong>{{ hit.title }}</strong><small>{{ ui.t.desktop.targets[hit.target_kind] }} · {{ hit.subtitle }}</small>
      </button>
    </div>
    <div class="key-hint">{{ ui.t.layout.shortcuts }}</div>
  </dialog>
</template>

<style scoped>
dialog { width:min(38rem, 90vw); max-height:80vh; margin:auto; background:var(--surface); color:var(--ink);
  border:1px solid var(--line); border-radius:8px; box-shadow:0 10px 35px #0003; }
dialog::backdrop { background:#0006; }
header { justify-content:space-between; }
input { padding:.75rem 1rem; border-bottom:1px solid var(--line); }
[role=option], p { padding:.5rem 1rem; }
input { width:100%; }
[role=listbox] { max-height:48vh; overflow:auto; }
[role=option] { display:grid; text-align:start; width:100%; }
[aria-selected=true] { background:var(--active); color:var(--accent) }
[role=option] small { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
.key-hint { border-top:1px solid var(--line); padding:12px 16px; font-size:var(--small); color:var(--quiet) }
header button { color:var(--quiet) }
</style>
