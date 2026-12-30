<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { usePreferences } from '../../app/preferences'
import { useDesktop } from '../../app/desktop'
import LocalExtensions from './LocalExtensions.vue'

const ui = usePreferences(), desktop = useDesktop(), route = useRoute()
const native = isTauri()
const enabledOnly = ref(false)
const text = computed(() => ui.locale === 'zh'
  ? {all:'全部',enabled:'已启用',hint:'管理 AgentDeck 内置扩展及其权限。客户端 Plugins 仍在资源管理中。',filters:'筛选扩展'}
  : {all:'All',enabled:'Enabled',hint:'Manage built-in AgentDeck extensions and permissions. Client plugins remain under Resources.',filters:'Filter extensions'})
async function locate(id: unknown) {
  if (typeof id !== 'string' || !desktop.state?.extensions.some(item => item.id === id)) return
  enabledOnly.value = false
  await nextTick()
  const row = document.getElementById('extension-' + id)
  row?.focus({preventScroll:true})
  row?.scrollIntoView({block:'nearest'})
}
function repeat(event: Event) { void locate((event as CustomEvent<unknown>).detail) }
onMounted(() => window.addEventListener('focus-extension-entry',repeat))
onUnmounted(() => window.removeEventListener('focus-extension-entry',repeat))
// Resolve a directly restored target only after the registry is available.
watch(() => [route.query.entry, desktop.state?.extensions.map(e=>e.id).join('|')], () => {
  void locate(route.query.entry)
}, {flush:'post',immediate:true})
</script>

<template>
  <article class="extension-center">
    <header data-tauri-drag-region="deep"><h1>{{ ui.t.extensionCenter }}</h1></header>
    <p>{{ text.hint }}</p>
    <p v-if="!native">{{ ui.t.desktop.desktopOnly }}</p>
    <p v-else-if="desktop.stateError" role="alert">{{ ui.t.desktop.errors.Event }}</p>
    <p v-else-if="!desktop.state" role="status">{{ ui.t.desktop.loading }}</p>
    <template v-else>
      <div role="group" :aria-label="text.filters" class="extension-filters">
        <button type="button" :aria-pressed="!enabledOnly" @click="enabledOnly=false">{{ text.all }}</button>
        <button type="button" :aria-pressed="enabledOnly" @click="enabledOnly=true">{{ text.enabled }}</button>
      </div>
      <LocalExtensions :enabled-only="enabledOnly"/>
    </template>
  </article>
</template>

<style scoped>
.extension-center { display:grid; align-content:start; gap:calc(2 * var(--space)); max-width:100%; padding:var(--gutter); container-type:inline-size }
header { padding:0; padding-inline-end:var(--caption-width,0px) }
.extension-center > p { margin:0 }
.extension-filters { display:flex; gap:4px }
.extension-filters button { padding:4px 10px; border:1px solid var(--line); color:var(--quiet); background:transparent; cursor:pointer; border-radius:4px }
.extension-filters [aria-pressed="true"] { color:var(--ink); background:var(--active); font-weight:600 }
</style>
