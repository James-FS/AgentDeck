<script setup lang="ts">
import { ArrowLeft, ArrowUpRight, ChevronRight, Folder, FolderOpen, Plus, Search } from 'lucide-vue-next'
import ChooseDirectory from "../../shared/ChooseDirectory.vue"
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, defineAsyncComponent, nextTick, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { commands, type Agent, type Client, type Project, type QuotaSummary_Serialize } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import { useDesktop } from '../../app/desktop'
import { shortPath, instanceLabel } from '../../shared/display'
import QuotaSummary from '../overview/QuotaSummary.vue'
import ProjectDocuments from './ProjectDocuments.vue'
const InstructionsView = defineAsyncComponent(() => import('../resources/InstructionsView.vue'))
const AgentProfile = defineAsyncComponent(() => import('./AgentProfile.vue'))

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
const documentCount = ref(0)
const workspace = computed(() => page === 'projects' && projects.value.find(item => item.id === route.query.workspace))
const workspaceTab = computed(() => route.query.tab === 'documents' || route.query.tab === 'instructions' || route.query.tab === 'profile' ? route.query.tab : 'overview')
const enrollOpen = ref(false)
const showEnroll = computed(() => enrollOpen.value || (!loading.value && !(page === 'clients' ? agents.value.length : projects.value.length)))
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
let removeSequence = 0
async function prepareProjectRemoval(project: Project) {
  const request = ++removeSequence
  error.value = ''
  try {
    const result = await commands.countProjectDocuments(project.id)
    if (request !== removeSequence) return
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else {
      documentCount.value = result.data
      pending.value = project
    }
  } catch {
    if (request === removeSequence) error.value = ui.t.ReadFailed
  }
}
watch([filter, () => page, workspace], () => { pending.value = undefined; ++removeSequence })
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
      enrollOpen.value = false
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
  <header v-if="workspace" class="directory-heading workspace-heading">
    <RouterLink class="toolbar-button ghost" :aria-label="ui.t.documents.back" :title="ui.t.documents.back" :to="{ name:'projects', query:{ target:workspace.id } }"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <h1 :title="workspace.name">{{ workspace.name }}</h1>
  </header>
  <header v-else class="directory-heading">
    <h1>{{ ui.t[page] }} <small v-if="native && !loading">{{ matching.length }}</small></h1>
    <label v-if="native" class="directory-search">
      <Search :size="14" aria-hidden="true"/>
      <input v-model="filter" type="search" :aria-label="ui.t.layout.searchDirectory[page]" :placeholder="ui.t.layout.searchDirectory[page]">
    </label>
    <button v-if="native && (page === 'clients' ? agents.length : projects.length)" class="toolbar-button" :aria-expanded="enrollOpen" :class="{ primary: !enrollOpen }" @click="enrollOpen = !enrollOpen">
      <Plus :size="14" aria-hidden="true"/>{{ ui.t.desktop.register }}
    </button>
  </header>
  <article v-if="workspace" class="agent-page workspace-page">
    <div role="navigation" :aria-label="ui.t.documents.workspace" class="workspace-tabs">
      <RouterLink :to="{ name:'projects', query:{ workspace:workspace.id } }" :aria-current="workspaceTab === 'overview' ? 'page' : undefined">{{ ui.t.documents.overview }}</RouterLink>
      <RouterLink :to="{ name:'projects', query:{ workspace:workspace.id, tab:'instructions' } }" :aria-current="workspaceTab === 'instructions' ? 'page' : undefined">{{ ui.t.instructions }}</RouterLink>
      <RouterLink :to="{ name:'projects', query:{ workspace:workspace.id, tab:'documents' } }" :aria-current="workspaceTab === 'documents' ? 'page' : undefined">{{ ui.t.documents.title }}</RouterLink>
      <RouterLink :to="{ name:'skills', query:{ project:workspace.id } }">{{ ui.t.desktop.projectResources }}</RouterLink>
      <RouterLink :to="{ name:'sessions', query:{ project:workspace.root, agent:'', model:'', from:'projects', workspace:workspace.id, workspaceTab } }">{{ ui.t.sessions }}</RouterLink>
      <RouterLink :to="{ name:'projects', query:{ workspace:workspace.id, tab:'profile' } }" :aria-current="workspaceTab === 'profile' ? 'page' : undefined">{{ ui.t.profile.title }}</RouterLink>
    </div>
    <ProjectDocuments v-if="workspaceTab === 'documents'" :key="workspace.id" :project-id="workspace.id"/>
    <InstructionsView v-else-if="workspaceTab === 'instructions'" :key="workspace.id" :project-id="workspace.id"/>
    <AgentProfile v-else-if="workspaceTab === 'profile'" :key="workspace.id" :project-id="workspace.id"/>
    <div v-else class="workspace-overview">
      <dl>
        <dt>{{ ui.t.instructionView.projectRoot }}</dt>
        <dd><code>{{ workspace.root }}</code></dd>
        <dt>{{ ui.t.source }}</dt>
        <dd>{{ ui.t.desktop.proof[workspace.proof] }}</dd>
      </dl>
      <RouterLink v-for="[tab, title, description] in [
        ['documents', ui.t.documents.title, ui.t.documents.bindingOnly],
        ['instructions', ui.t.instructions, ui.t.instructionView.scopeHint],
        ['profile', ui.t.profile.title, ui.t.profile.readonly],
      ]" :key="tab" :to="{ name:'projects', query:{ workspace:workspace.id, tab } }">
        <strong>{{ title }}</strong><span>{{ description }}</span><ChevronRight :size="14" aria-hidden="true"/>
      </RouterLink>
    </div>
  </article>
  <article v-else class="agent-page">
    <p v-if="!native">{{ ui.t.desktop.desktopOnly }}</p>
    <template v-else>
      <form v-if="showEnroll" class="enroll" @submit.prevent="register">
        <label v-if="page === 'clients'">{{ ui.t.clients }}
          <select v-model="client"><option v-for="kind in clientKinds" :key="kind">{{ kind }}</option></select>
        </label>
        <label>{{ ui.t.desktop.root }} <input v-model="root" required></label>
        <ChooseDirectory :disabled="busy" @selected="root = $event"/>
        <button class="primary" :disabled="busy || !root.trim()"><Plus :size="14" aria-hidden="true"/>{{ ui.t.desktop.register }}</button>
        <button v-if="enrollOpen && (page === 'clients' ? agents.length : projects.length)" type="button" class="ghost" @click="enrollOpen = false">{{ ui.t.cancel }}</button>
      </form>
      <p v-if="error" role="alert">{{ error }}</p>
      <p v-if="quotaError" role="alert">{{ quotaError }}</p>
      <p v-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
      <p v-else-if="!matching.length && !error" class="empty-state directory-empty"><FolderOpen :size="20" aria-hidden="true"/>{{ filter ? ui.t.layout.noMatch : page === 'clients' ? ui.t.layout.emptyClient : ui.t.layout.emptyProject }}</p>
      <p v-if="!loading && target && !matching.some(item => item.id === target)" role="alert">{{ ui.t.desktop.missingTarget }}</p>
      <div v-if="matching.length" class="directory-columns" :class="{ 'is-project': page === 'projects' }">
        <span>{{ page === 'clients' ? ui.t.desktop.instance : ui.t.projects }}</span>
        <span v-if="page === 'projects'">{{ ui.t.source }}</span>
        <span>{{ page === 'clients' ? ui.t.usageUi.quota : ui.t.layout.actions }}</span>
      </div>
      <section v-for="item in matching" :key="item.id" class="entity" :class="{ located: item.id === target, 'is-project': !('client' in item) }">
        <div class="entity-main">
          <h2 ref="heading" :data-target="item.id" tabindex="-1">
            <span v-if="'client' in item" class="heading-line" :title="item.name">
              <ClientIcon :client="item.client" :label="ui.t[`client${item.client}`]"/>
              {{ item.discovery === 'DefaultHome' ? instanceLabel(item.id) : item.name }}
            </span>
            <RouterLink v-else class="project-name" :to="{ name:'projects', query:{ workspace:item.id } }" :aria-label="ui.t.documents.open + ' · ' + item.name" :title="ui.t.documents.open">
              <Folder :size="16" aria-hidden="true"/>{{ item.name }}<ChevronRight :size="14" aria-hidden="true"/>
            </RouterLink>
            <small v-if="'client' in item">{{ ui.t.desktop.discovery[item.discovery] }}</small>
          </h2>
          <details class="entity-path"><summary :title="item.root">{{ shortPath(item.root) }}</summary>
            <code>{{ item.root }}</code>
            <p v-if="'client' in item">{{ ui.t.desktop.instance }} · {{ item.id }}</p>
          </details>
          <div v-if="'client' in item" class="capabilities">
            <span v-for="capability in item.capabilities" :key="capability">{{ ui.t.desktop.capability[capability] }}</span>
            <span v-if="!item.capabilities.length">{{ ui.t.empty }}</span>
          </div>
          <template v-if="!('client' in item) || item.discovery === 'Manual'">
            <div v-if="pending?.id === item.id" class="remove">
              <p>{{ ui.t.unregisterImpact }} <template v-if="!('client' in item)">{{ ui.t.documents.removeCount(documentCount) }}</template></p><code>{{ item.root }}</code>
              <div class="heading-line">
                <button class="destructive" :disabled="busy" @click="unregister(item)">{{ ui.t.confirmUnregister }}</button>
                <button :disabled="busy" @click="pending = undefined">{{ ui.t.cancel }}</button>
              </div>
            </div>
            <button v-else-if="'client' in item" class="ghost unregister" :disabled="busy" @click="pending = item">{{ ui.t.unregister }}</button>
          </template>
        </div>
        <div v-if="'client' in item" class="quota-block">
          <QuotaSummary :quotas="quotas.filter(quota => quota.instance_id === item.id)" :heading="false"/>
          <RouterLink class="quota-analytics" :to="{ name:'analytics', query:{ agent:item.id, project:'', model:'' } }">{{ ui.t.analytics }}<ArrowUpRight :size="14" aria-hidden="true"/></RouterLink>
        </div>
        <template v-else>
          <span class="project-proof">{{ ui.t.desktop.proof[item.proof] }}</span>
          <div class="project-links">
            <RouterLink :to="{ name:'skills', query:{ project:item.id } }">{{ ui.t.desktop.projectResources }}</RouterLink>
            <RouterLink :to="{ name:'analytics', query:{ project:item.root, agent:'', model:'' } }">{{ ui.t.desktop.projectUsage }}</RouterLink>
            <button v-if="pending?.id !== item.id" class="ghost unregister" :disabled="busy" @click="prepareProjectRemoval(item)">{{ ui.t.unregister }}</button>
          </div>
        </template>
      </section>
    </template>
  </article>
</template>

<style scoped>
.directory-heading h1 small { margin-left: 4px; font-weight: 450 }
.directory-search {
  display: flex;
  align-items: center;
  gap: 8px;
  width: min(280px, 55%);
  min-height: 30px;
  padding: 0 10px;
  border: 1px solid var(--line-strong);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--quiet);
}
.directory-search:focus-within { border-color: var(--accent); outline: 2px solid var(--active); outline-offset: -1px }
.directory-search input { width: 100%; min-width: 0; outline: none; color: var(--ink); font-size: var(--meta); background: transparent }
.agent-page { max-width: 1400px; padding: var(--s-3) var(--gutter) var(--s-6); container-type: inline-size }
.workspace-heading { justify-content: flex-start; gap: var(--s-2) }
.workspace-heading h1 { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.workspace-heading a { flex: none }
.workspace-page { padding-top: 0 }
.workspace-tabs { display: flex; flex-wrap: wrap; gap: 0 var(--s-4); margin-bottom: var(--s-4); border-bottom: 1px solid var(--line); font-size: var(--meta) }
.workspace-tabs a { padding: 11px 2px; border-bottom: 2px solid transparent; color: var(--quiet) }
.workspace-tabs a:hover { text-decoration: none; border-color: var(--line-strong); color: var(--ink) }
.workspace-tabs a[aria-current=page] { color: var(--accent); border-color: var(--accent); font-weight: 600 }
.workspace-overview { max-width: 880px; font-size: var(--meta) }
.workspace-overview dl { margin: 0; border-top: 0; padding-top: 0 }
.workspace-overview code { user-select: all }
.workspace-overview a { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 4px; padding: 16px 8px; border-bottom: 1px solid var(--line); color: var(--ink) }
.workspace-overview a:hover { text-decoration: none; background: var(--panel); color: var(--accent) }
.workspace-overview span { grid-column: 1; color: var(--quiet); font-weight: 400 }
.workspace-overview svg { grid-area: 1 / 2 / 3; color: var(--quiet) }
.enroll {
  display: flex;
  gap: var(--s-2);
  align-items: end;
  flex-wrap: wrap;
  border-bottom: 1px solid var(--line);
  padding: 0 0 var(--s-4);
  margin-bottom: var(--s-4);
}
.enroll label { display: grid; gap: 4px; color: var(--quiet); font-size: var(--small) }
.enroll label:last-of-type { flex: 1; min-width: 180px }
.enroll :is(button, select, input) { height: 32px; min-height: 32px }
.directory-columns, .entity {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(300px, 44%);
  gap: var(--s-5);
  padding: var(--s-4) var(--s-2);
  border-bottom: 1px solid var(--line);
  font-size: var(--meta);
}
.is-project { grid-template-columns: minmax(0, 1fr) 14% minmax(270px, 32%); align-items: center; padding-block: 12px }
.is-project:hover { background: var(--panel) }
.directory-columns { padding-block: var(--s-2); color: var(--quiet); font-size: var(--small); font-weight: 500 }
.is-project > :last-child { justify-self: end }
.project-proof { color: var(--quiet); font-size: var(--meta) }
.entity.located { background: var(--active) }
.entity h2 { display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: center; margin: 0 0 2px; font-size: var(--body); font-weight: 600; color: var(--ink) }
.entity h2 small { font-weight: 400 }
.project-name { display: inline-flex; align-items: center; gap: 8px; color: var(--ink); font-weight: 600; min-width: 0 }
.project-name svg { color: var(--quiet) }
.project-name:hover { color: var(--accent) }
.entity-path { min-width: 0 }
.entity-path:not([open]) summary { list-style-position: inside; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.entity-path summary { color: var(--quiet); font: var(--small)/1.5 Consolas, monospace; padding-block: 2px }
.entity-path summary:hover { color: var(--accent) }
.entity-path code { display: block; margin: 4px 0 6px; font: var(--small)/1.5 Consolas, monospace; user-select: all; color: var(--ink) }
.capabilities { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; margin-top: 6px }
.capabilities span { font-size: var(--small); color: var(--quiet) }
.capabilities span + span::before { content: '·'; margin-right: 6px }
.quota-block { display: flex; flex-direction: column; min-width: 0; gap: 4px }
.quota-block :deep(.quota-row) { padding: 0 0 4px }
.quota-block :deep(.quota-row + .quota-row) { padding-top: var(--s-2) }
.quota-analytics { display: inline-flex; align-items: center; gap: 4px; font-size: var(--small); color: var(--quiet); align-self: flex-start }
.project-links { display: flex; align-items: center; justify-content: end; gap: var(--s-3); flex-wrap: wrap }
.project-links a { display: inline-flex; align-items: center; min-height: 28px; color: var(--quiet); font-size: var(--meta) }
.project-links a:hover, .quota-analytics:hover { color: var(--accent) }
.remove { display: grid; gap: 6px; padding: var(--s-2) var(--s-3); background: var(--panel); border-radius: var(--r-sm); margin-top: var(--s-2) }
.remove p { margin: 0; font-size: var(--small) }
.unregister { color: var(--quiet); font-size: var(--small); min-height: 26px; padding: 2px 8px }
.unregister:hover { color: var(--danger); background: var(--danger-soft) }
.directory-empty { display: grid; justify-items: center; gap: var(--s-3); padding-block: 12vh }
@container (max-width: 680px) {
  .enroll label:last-of-type { flex-basis: 100% }
  .directory-columns { display: none }
  .entity { grid-template-columns: minmax(0, 1fr); gap: var(--s-2) }
  .entity.is-project { grid-template-columns: minmax(0, 1fr) auto }
  .is-project > :last-child { grid-column: 1 / -1; justify-self: start }
  .project-links { justify-content: start }
  .quota-block { padding-left: 0; border-left: 0; border-top: 1px solid var(--line); padding-top: var(--s-3) }
}
</style>
