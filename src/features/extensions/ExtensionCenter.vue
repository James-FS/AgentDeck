<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { usePreferences } from '../../app/preferences'
import { useDesktop } from '../../app/desktop'
import PanelRows from './PanelRows.vue'
import { granted, usePanelCatalog } from './panelCatalog'
import LocalExtensions from './LocalExtensions.vue'

const ui = usePreferences(), desktop = useDesktop(), route = useRoute()
const panels=usePanelCatalog()
const native = isTauri()
const enabledOnly = ref(false)
const counts = computed(() => {
  const local = desktop.state!.extensions
  const registered = panels.rows.value
  return {
    all: local.length + registered.length,
    enabled: local.filter(item => item.enabled).length + registered.filter(granted).length,
  }
})
const text = computed(() => ui.locale === 'zh'
  ? {all:'全部',enabled:'已启用',hint:'管理 AgentDeck 内置扩展及其权限。客户端 Plugins 仍在资源管理中。',filters:'筛选扩展'}
  : {all:'All',enabled:'Enabled',hint:'Manage built-in AgentDeck extensions and permissions. Client plugins remain under Resources.',filters:'Filter extensions'})
async function locate(id: unknown) {
  if (typeof id !== 'string' || (!desktop.state?.extensions.some(item => item.id === id) && !panels.find(id))) return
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
watch(() => [route.query.entry, desktop.state?.extensions.map(e=>e.id).join('|'),panels.rows.value.map(e=>e.id).join('|')], () => {
  void locate(route.query.entry)
}, {flush:'post',immediate:true})
</script>

<template>
  <article class="extension-center">
    <header data-tauri-drag-region="deep"><h1>{{ ui.t.extensionCenter }}</h1></header>
    <p>{{ text.hint }}</p>
    <p v-if="route.query.panelStatus==='unavailable'" role="status">{{ui.locale==='zh'?'面板不可用，请检查注册或重新确认权限。':'This panel is unavailable. Check its registration or review permissions again.'}}</p>
    <p v-if="!native">{{ ui.t.desktop.desktopOnly }}</p>
    <p v-else-if="desktop.stateError" role="alert">{{ ui.t.desktop.errors.Event }}</p>
    <p v-else-if="!desktop.state" role="status">{{ ui.t.desktop.loading }}</p>
    <template v-else>
      <div role="group" :aria-label="text.filters" class="extension-filters">
        <button type="button" :aria-pressed="!enabledOnly" @click="enabledOnly=false">{{ text.all }} <span aria-hidden="true">{{ counts.all }}</span></button>
        <button type="button" :aria-pressed="enabledOnly" @click="enabledOnly=true">{{ text.enabled }} <span aria-hidden="true">{{ counts.enabled }}</span></button>
      </div>
      <PanelRows :enabled-only="enabledOnly"/>
      <LocalExtensions :enabled-only="enabledOnly" :other-visible="panels.rows.value.some(p=>!enabledOnly||granted(p))"/>
    </template>
  </article>
</template>

<style scoped>
.extension-center { display:grid; align-content:start; gap:calc(2 * var(--space)); max-width: 920px; padding:var(--gutter); container-type:inline-size }
header { padding:0; padding-inline-end:var(--caption-width,0px) }
.extension-center > p { margin:0 }
.extension-filters { display:flex; gap:4px }
.extension-filters button { padding:4px 10px; border:1px solid var(--line); color:var(--quiet); background:transparent; cursor:pointer; border-radius:4px }
.extension-filters span { color:var(--quiet); font-size:var(--small); font-variant-numeric:tabular-nums }
.extension-filters [aria-pressed="true"] { color:var(--ink); background:var(--active); font-weight:600 }
</style>
