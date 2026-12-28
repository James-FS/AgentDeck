<script setup lang="ts">
import { ChartColumn, Folder, FolderOpen, Layers, Plus, Search } from 'lucide-vue-next'
import ChooseDirectory from "../../shared/ChooseDirectory.vue"
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, nextTick, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { commands, type Agent, type Client, type Project, type QuotaSummary_Serialize } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import { useDesktop } from '../../app/desktop'
import { shortPath, instanceLabel } from '../../shared/display'
import QuotaSummary from '../overview/QuotaSummary.vue'

const { page } = defineProps<{page: 'clients'|'projects'}>()
const ui = usePreferences()
const desktop = useDesktop()
const native = isTauri()
const route = useRoute()
const client = ref<Client>('Codex')
const clientKinds = ['Codex', 'ClaudeCode', 'DeepSeekHarness'] as const
const root = ref('')
const filter = ref('')
const agents = ref<Agent[]>([])
const projects = ref<Project[]>([])
const quotas = ref<QuotaSummary_Serialize[]>([])
const error = ref('')
const quotaError = ref('')
const loading = ref(false)
const busy = ref(false)
const target = ref('')
const pending = ref<Agent | Project>()
async function unregister(item: Agent | Project) {
  busy.value = true
  error.value = ''
  try {
    const result = await commands.unregister('client' in item ? { RemoveAgent:item.id } : { RemoveProject:item.root })
    if (result.status === 'error') error.value = ui.t[result.error.kind] + ' · ' + result.error.context
    else {
      pending.value = undefined
      await read()
      desktop.summary++
    }
  } catch (failure) {
    console.error(failure)
    error.value = ui.t.error
  } finally {
    busy.value = false
  }
}
watch([filter, () => page], () => { pending.value = undefined })
let sequence = 0
const heading = ref<HTMLElement[]>()
const matching = computed(() => (page === 'clients' ? agents.value : projects.value)
  .filter(item => (item.name + ' ' + item.root).toLowerCase().includes(filter.value.trim().toLowerCase())))

async function read() {
  const request = ++sequence
  loading.value = true
  try {
    const result = page === 'clients' ? await commands.listAgents() : await commands.listProjects()
    if (request !== sequence) return
    if (result.status === 'error') error.value = ui.t[result.error.kind] + ' · ' + result.error.context
    else if (page === 'clients') agents.value = result.data as Agent[]
    else projects.value = result.data as Project[]
  } catch (failure) {
    console.error(failure)
    if (request === sequence) error.value = ui.t.error
  } finally {
    if (request === sequence) loading.value = false
  }
}

async function loadQuotas() {
  try {
    const result = await commands.getOverviewSummary()
    quotaError.value = result.status === 'error' ? ui.t.desktop.errors[result.error] : ''
    if (result.status === 'ok') quotas.value = result.data.quotas
  } catch (failure) {
    console.error(failure)
    quotaError.value = ui.t.error
  }
}

async function register() {
  busy.value = true
  error.value = ''
  try {
    const result = page === 'clients' ? await commands.registerAgent(client.value, root.value.trim())
      : await commands.registerProject(root.value.trim())
    if (result.status === 'error') error.value = ui.t[result.error.kind] + ' · ' + result.error.context
    else {
      root.value = ''
      await read()
      desktop.summary++
    }
  } catch (failure) {
    console.error(failure)
    error.value = ui.t.error
  } finally {
    busy.value = false
  }
}
watch(() => route.query.target, id => {
  target.value = typeof id === 'string' ? id : ''
  if (target.value) filter.value = ''
}, { immediate: true })
watch([target, loading], async () => {
  if (!target.value || loading.value) return
  await nextTick()
  heading.value?.find(el => el.dataset.target === target.value)?.focus()
}, { flush: 'post' })
if (native) {
  watch(() => desktop.resources, read, { immediate: true })
  if (page === 'clients') watch(() => desktop.summary, loadQuotas, { immediate: true })
}
</script>

<template>
  <header class="directory-heading">
    <h1>{{ ui.t[page] }}</h1>
    <label v-if="native" class="directory-search">
      <Search :size="15"/>
      <input v-model="filter" type="search" :aria-label="ui.t.layout.searchDirectory[page]" :placeholder="ui.t.layout.searchDirectory[page]">
    </label>
  </header>
  <article class="agent-page">
    <p v-if="!native">{{ ui.t.desktop.desktopOnly }}</p>
    <template v-else>
      <form class="enroll" @submit.prevent="register">
        <label v-if="page === 'clients'">{{ ui.t.clients }}
          <select v-model="client"><option v-for="kind in clientKinds" :key="kind">{{ kind }}</option></select>
        </label>
        <label>{{ ui.t.desktop.root }} <input v-model="root" required></label>
        <ChooseDirectory :disabled="busy" @selected="root = $event"/>
        <button class="primary" :disabled="busy || !root.trim()"><Plus :size="15"/>{{ ui.t.desktop.register }}</button>
      </form>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="quotaError" role="alert">{{ quotaError }}</p>
      <p v-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
      <p v-else-if="!matching.length && !error" class="empty-state directory-empty"><FolderOpen :size="30"/>{{ filter ? ui.t.layout.noMatch : page === 'clients' ? ui.t.layout.emptyClient : ui.t.layout.emptyProject }}</p>
      <p v-if="!loading && target && !matching.some(item => item.id === target)" role="alert">{{ ui.t.desktop.missingTarget }}</p>
      <section v-for="item in matching" :key="item.id" class="entity" :class="{ located: item.id === target }">
        <div>
          <h2 ref="heading" :data-target="item.id" tabindex="-1">
            <span v-if="'client' in item" class="heading-line" :title="item.name">
              <ClientIcon :client="item.client" :label="ui.t[`client${item.client}`]"/>
              {{ item.discovery === 'DefaultHome' ? instanceLabel(item.id) : item.name }}
            </span>
            <span v-else class="heading-line"><Folder :size="17"/>{{ item.name }}</span>
            <small>{{ 'client' in item ? ui.t.desktop.discovery[item.discovery] : ui.t.desktop.proof[item.proof] }}</small>
          </h2>
          <details><summary :title="item.root">{{ shortPath(item.root) }}</summary>
            <code>{{ item.root }}</code>
            <p v-if="'client' in item">{{ ui.t.desktop.instance }} · {{ item.id }}</p>
          </details>
          <div v-if="'client' in item" class="capabilities">
            {{ ui.t.desktop.capabilities }}
            <span v-for="capability in item.capabilities" :key="capability">{{ ui.t.desktop.capability[capability] }}</span>
            <span v-if="!item.capabilities.length">{{ ui.t.empty }}</span>
          </div>
          <template v-if="!('client' in item) || item.discovery === 'Manual'">
            <div v-if="pending?.id === item.id" class="remove">
              <p>{{ ui.t.unregisterImpact }}</p><code>{{ item.root }}</code>
              <button class="destructive" :disabled="busy" @click="unregister(item)">{{ ui.t.confirmUnregister }}</button>
              <button :disabled="busy" @click="pending = undefined">{{ ui.t.cancel }}</button>
            </div>
            <button v-else class="unregister" :disabled="busy" @click="pending = item">{{ ui.t.unregister }}</button>
          </template>
        </div>
        <div v-if="'client' in item" class="quota-block">
          <QuotaSummary :quotas="quotas.filter(quota => quota.instance_id === item.id)"/>
          <RouterLink :to="{ name:'analytics', query:{ agent:item.id, project:'', model:'' } }"><ChartColumn :size="15"/>{{ ui.t.analytics }}</RouterLink>
        </div>
        <div v-else class="project-links">
          <RouterLink :to="{ name:'skills', query:{ project:item.id } }"><Layers :size="15"/>{{ ui.t.desktop.projectResources }}</RouterLink>
          <RouterLink :to="{ name:'analytics', query:{ project:item.root, agent:'', model:'' } }"><ChartColumn :size="15"/>{{ ui.t.desktop.projectUsage }}</RouterLink>
        </div>
      </section>
    </template>
  </article>
</template>

<style scoped>
.directory-heading { padding-inline:clamp(16px,3vw,32px) }
.directory-search { display:flex; align-items:center; gap:8px; width:min(290px,65%); padding:6px 10px; border:1px solid var(--line); border-radius:6px; color:var(--quiet) }
.directory-search:focus-within { border-color:var(--accent); outline:2px solid var(--active) }
.directory-search input { width:100%; min-width:0; outline:none; color:var(--ink); font-size:var(--meta) }
.agent-page { max-width:1180px; padding-block:20px; container-type:inline-size }
.enroll { display:flex; gap:10px; align-items:end; flex-wrap:wrap; background:var(--panel); padding:14px 16px; border-radius:8px; margin-bottom:12px }
.enroll label { display:grid; gap:6px; color:var(--quiet); font-size:var(--meta) }
.enroll label:last-of-type { flex:1; min-width:170px }
.enroll :is(button,select,input) { height:34px }
.entity { display:grid; grid-template-columns:minmax(0,1.4fr) minmax(220px,1fr); gap:24px; padding:20px 12px; font-size:var(--meta) }
.entity + .entity { border-top:1px solid var(--line) }
.located { background:var(--active); box-shadow:inset 3px 0 var(--solid) }
.entity h2 { display:flex; flex-wrap:wrap; gap:8px 12px; align-items:center; margin:0 0 4px; font-size:var(--title) }
.entity h2 small,.capabilities span { font-weight:400; font-size:var(--small); color:var(--quiet); background:var(--panel); border-radius:4px; padding:2px 6px }
.entity summary { color:var(--accent); font-family:Consolas,monospace }
.entity code { display:block; margin-bottom:8px; user-select:all }
.capabilities,.project-links { display:flex; align-items:center; gap:6px; flex-wrap:wrap; margin-top:6px; color:var(--quiet) }
.capabilities span { color:var(--ink) }
.quota-block { border-left:1px solid var(--line); padding-left:24px }
.project-links { align-self:center; justify-content:end; gap:18px }
.entity a { display:inline-flex; align-items:center; gap:6px; min-height:30px }
.remove { padding:10px; background:var(--panel); margin-top:8px }
.unregister { color:var(--quiet); margin-top:8px }
.directory-empty { display:grid; justify-items:center; gap:12px; padding-block:12vh }
@container (max-width:630px) {
  .enroll label:last-of-type { flex-basis:100% }
  .entity { grid-template-columns:minmax(0,1fr); gap:12px }
  .quota-block { padding-left:0; border-left:0 }
  .project-links { justify-content:start }
}
</style>
