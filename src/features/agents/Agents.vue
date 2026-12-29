<script setup lang="ts">
import { ArrowLeft, ArrowUpRight, ChevronRight, Ellipsis, Folder, FolderOpen, Plus, Search } from 'lucide-vue-next'
import { dismissMenu } from '../../shared/menu'
import Inventory from '../resources/Inventory.vue'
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
// Keep the directory and registration controls mounted while a later scan refreshes the snapshot.
const loading = ref(true)
const busy = ref(false)
const target = ref('')
const pending = ref<Agent | Project>()
const documentCount = ref(0)
const workspace = computed(() => page === 'projects' && projects.value.find(item => item.id === route.query.workspace))
const workspaceTab = computed(() => {
  const tab = route.query.tab
  return tab === 'documents' || tab === 'instructions' || tab === 'profile' || tab === 'skills' || tab === 'mcp' ? tab : 'overview'
})
const inventoryTab = computed(() => workspaceTab.value === 'skills' || workspaceTab.value === 'mcp' ? workspaceTab.value : null)
const groups = computed(() => [
  { label: ui.t.documents.context, tabs: ['documents', 'instructions', 'profile'] as const },
  { label: ui.t.desktop.projectResources, tabs: ['skills', 'mcp'] as const },
  { label: ui.t.documents.activity, tabs: ['analytics', 'sessions'] as const },
])
type Destination = typeof groups.value[number]['tabs'][number]
function destination(project: Project, tab: Destination) {
  if (tab === 'analytics' || tab === 'sessions') {
    return { name: tab, query: { project: project.root, agent: '', model: '', from: 'projects', workspace: project.id, workspaceTab: workspaceTab.value } }
  }
  return { name: 'projects', query: { workspace: project.id, tab } }
}
function label(tab: Destination) {
  if (tab === 'profile') return ui.t.profile.title
  if (tab === 'documents') return ui.t.documents.title
  return ui.t[tab]
}
const workspaceHeading = ref<HTMLElement>()
const counts = ref<Partial<Record<Destination, string>>>({})
watch([workspace, workspaceTab], async ([project, tab], [previous, previousTab], onCleanup) => {
  if (!project || tab !== 'overview') return
  if (!previous || previous.id !== project.id || tab !== previousTab) counts.value = {}
  let active = true
  onCleanup(() => { active = false })
  const query = { scope: { Project:project.id }, keyword:'', favorite:false, authored:false, offset:0 }
  const [documents, skills, mcp] = await Promise.all([
    commands.countProjectDocuments(project.id),
    commands.listInventory({ ...query, kind:'Skill', origin:'Project' }),
    commands.listInventory({ ...query, kind:'Mcp' }),
  ])
  if (!active) return
  function entries(result: typeof skills) {
    if (result.status === 'error') return ui.t[result.error.kind]
    return String(result.data.items.length) + (result.data.next === null ? '' : '+')
  }
  counts.value = {
    documents: documents.status === 'ok' ? String(documents.data) : ui.t[documents.error.kind],
    skills: entries(skills), mcp: entries(mcp),
  }
}, { immediate: true })
watch([() => route.query.workspace, workspaceTab, () => !!workspace.value], () => {
  const heading = workspaceHeading.value
  if (!heading) return
  heading.closest('main')!.scrollTop = 0
  heading.focus({ preventScroll: true })
}, { flush: 'post' })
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
function showProjectMenu(event: Event) {
  const menu = event.currentTarget as HTMLDetailsElement
  if (menu.open) menu.closest('.entity')!.scrollIntoView({ block:'nearest' })
}
async function prepareProjectRemoval(project: Project, event: MouseEvent) {
  const menu = (event.currentTarget as HTMLElement).closest('details')!
  menu.open = false
  menu.querySelector('summary')!.focus()
  pending.value = undefined
  const request = ++removeSequence
  error.value = ''
  try {
    const result = await commands.countProjectDocuments(project.id)
    if (request !== removeSequence) return
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else {
      documentCount.value = result.data
      pending.value = project
      await nextTick()
      menu.closest('.entity')?.querySelector<HTMLButtonElement>('.remove .cancel')?.focus()
    }
  } catch {
    if (request === removeSequence) error.value = ui.t.ReadFailed
  }
}
async function cancelRemoval(event: MouseEvent) {
  const row = (event.currentTarget as HTMLElement).closest('.entity')!
  pending.value = undefined
  await nextTick()
  row.querySelector<HTMLElement>(page === 'projects' ? '.project-menu summary' : 'h2')!.focus()
}
let sequence = 0
watch([filter, () => page, workspace, target, () => desktop.projectJump], () => { pending.value = undefined; ++removeSequence })
const heading = ref<HTMLElement[]>()
const matching = computed(() => (page === 'clients' ? agents.value : projects.value)
  .filter(item => (item.name + ' ' + item.root).toLowerCase().includes(filter.value.trim().toLowerCase())))

async function read() {
  const request = ++sequence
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
watch([() => route.query.target, () => desktop.projectJump], ([id]) => {
  target.value = typeof id === 'string' ? id : ''
  if (target.value) filter.value = ''
}, { immediate: true })
watch([target, loading, () => desktop.projectJump], async () => {
  if (!target.value || loading.value) return
  await nextTick()
  const row = heading.value?.find(el => el.dataset.target === target.value)
  if (!row) return
  const entry = page === 'projects' ? row.querySelector<HTMLAnchorElement>('.project-name')! : row
  entry.focus({ preventScroll: true })
  row.closest('.entity')!.scrollIntoView({ block:'nearest' })
}, { flush: 'post' })
if (native) {
  watch(() => desktop.resources, read, { immediate: true })
  if (page === 'clients') watch(() => desktop.summary, loadQuotas, { immediate: true })
}
</script>

<template>
  <header v-if="workspace" class="directory-heading workspace-heading" data-tauri-drag-region="deep">
    <RouterLink class="toolbar-button ghost" :aria-label="ui.t.documents.back" :title="ui.t.documents.back" :to="{ name:'projects', query:{ target:workspace.id } }"><ArrowLeft :size="16" aria-hidden="true"/></RouterLink>
    <h1 ref="workspaceHeading" tabindex="-1" :title="workspace.name">{{ workspace.name }}</h1>
    <code :title="workspace.root" data-tauri-drag-region="false">{{ workspace.root }}</code>
    <span>{{ ui.t.desktop.proof[workspace.proof] }}</span>
  </header>
  <header v-else class="directory-heading" data-tauri-drag-region="deep">
    <h1>{{ ui.t[page] }} <small v-if="native && !loading">{{ matching.length }}</small></h1>
    <label v-if="native" class="directory-search">
      <Search :size="14" aria-hidden="true"/>
      <input v-model="filter" type="search" :aria-label="ui.t.layout.searchDirectory[page]" :placeholder="ui.t.layout.searchDirectory[page]">
    </label>
    <button v-if="native && (page === 'clients' ? agents.length : projects.length)" class="toolbar-button" :aria-expanded="enrollOpen" :class="{ primary: !enrollOpen }" @click="enrollOpen = !enrollOpen">
      <Plus :size="14" aria-hidden="true"/>{{ ui.t.desktop.register }}
    </button>
  </header>
  <component v-if="workspace" :is="inventoryTab ? 'div' : 'article'" class="agent-page workspace-page" :class="{ 'workspace-inventory': inventoryTab }">
    <div role="navigation" :aria-label="ui.t.documents.workspace"
      :class="workspaceTab === 'overview' ? 'workspace-overview' : 'workspace-tabs'">
      <RouterLink v-if="workspaceTab !== 'overview'" :to="{ name:'projects', query:{ workspace:workspace.id } }" aria-current="false">
        {{ ui.t.documents.overview }}
      </RouterLink>
      <template v-for="group in groups" :key="group.label">
        <h2 v-if="workspaceTab === 'overview'">{{ group.label }}</h2>
        <RouterLink v-for="tab in group.tabs" :key="tab" :to="destination(workspace, tab)"
          :aria-current="workspaceTab === tab ? 'page' : 'false'" :aria-label="label(tab)"
          :aria-describedby="workspaceTab === 'overview' ? 'project-' + tab : undefined">
          <span>{{ label(tab) }}</span>
          <template v-if="workspaceTab === 'overview'">
            <span :id="'project-' + tab" class="destination-note">
              {{ ui.t.documents.links[tab] }}
              <small v-if="counts[tab]">{{ counts[tab] }}</small>
            </span>
            <component :is="tab === 'analytics' || tab === 'sessions' ? ArrowUpRight : ChevronRight" :size="15" aria-hidden="true"/>
          </template>
        </RouterLink>
      </template>
    </div>
    <ProjectDocuments v-if="workspaceTab === 'documents'" :key="workspace.id" :project-id="workspace.id"/>
    <InstructionsView v-else-if="workspaceTab === 'instructions'" :key="workspace.id" :project-id="workspace.id"/>
    <AgentProfile v-else-if="workspaceTab === 'profile'" :key="workspace.id" :project-id="workspace.id"/>
    <div v-else-if="inventoryTab" class="project-inventory">
      <Inventory :key="inventoryTab + workspace.id" :page="inventoryTab" skill-origin="Project" :workspace="workspace"/>
    </div>
  </component>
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
                <button class="cancel" :disabled="busy" @click="cancelRemoval">{{ ui.t.cancel }}</button>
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
            <details v-show="pending?.id !== item.id" class="project-menu" @toggle="showProjectMenu" @focusout="dismissMenu" @keydown.esc.prevent="dismissMenu">
              <summary :aria-label="ui.t.layout.menu + ' · ' + item.name" :title="ui.t.layout.menu">
                <Ellipsis :size="16" aria-hidden="true"/>
              </summary>
              <button class="destructive" :disabled="busy" @click="prepareProjectRemoval(item, $event)">{{ ui.t.unregister }}</button>
            </details>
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
  flex: 1 1 120px;
  max-width: 280px;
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
.workspace-heading { justify-content: flex-start; flex-wrap: nowrap; gap: var(--s-2) }
.workspace-heading h1 { min-width: 0; max-width: 55%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-right: 4px }
.workspace-heading code { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--quiet); font-size: var(--small); user-select: all }
.workspace-heading h1:focus-visible { outline: 0; box-shadow: 0 2px var(--accent) }
.workspace-heading a, .workspace-heading > span { flex: none }
.workspace-heading > span { margin-left: auto }
.workspace-page { padding-top: 0 }
.workspace-tabs { display: flex; flex-wrap: wrap; gap: 0 var(--s-4); margin-bottom: var(--s-4); border-bottom: 1px solid var(--line); font-size: var(--meta) }
.workspace-tabs a { padding: 9px 1px; border-bottom: 2px solid transparent; color: var(--quiet) }
.workspace-tabs a:hover { text-decoration: none; border-color: var(--line-strong); color: var(--ink) }
.workspace-tabs a[aria-current=page] { color: var(--accent); border-color: var(--accent); font-weight: 600 }
.workspace-inventory { display: flex; flex-direction: column; height: calc(100% - var(--bar-height)); max-width: none; padding: 0 }
.workspace-inventory .workspace-tabs a { font-weight: 500 }
.workspace-inventory .workspace-tabs { margin: 0; padding-inline: var(--gutter) }
.project-inventory { flex: 1; min-height: 0 }
.workspace-overview { font-size: var(--meta) }
.destination-note { display: flex; align-items: baseline; justify-content: space-between; gap: 12px }
.destination-note small { color: var(--ink); font-variant-numeric: tabular-nums; text-align: end }
.workspace-overview h2 { margin: 0; padding: 20px 8px 7px; color: var(--quiet); font-size: var(--small); font-weight: 600; border-bottom: 1px solid var(--line) }
.workspace-overview a { display: grid; grid-template-columns: minmax(154px, 22%) minmax(0, 1fr) auto; align-items: center; gap: 12px; min-height: 44px; padding: 8px; border-bottom: 1px solid var(--line); color: var(--ink) }
.workspace-overview a:hover, .workspace-overview a:focus-visible { text-decoration: none; background: var(--panel); color: var(--accent) }
.workspace-overview a > :first-child { font-size: var(--body); font-weight: 600 }
.workspace-overview a > :nth-child(2), .workspace-overview svg { color: var(--quiet) }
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
.is-project { grid-template-columns: minmax(0, 1fr) minmax(124px, 20%) 64px; align-items: center; padding-block: 10px }
.entity.is-project:hover:not(.located) { background: var(--panel) }
.entity-main { min-width: 0 }
.entity.is-project .entity-path { margin-left: 24px }
.directory-columns { padding-block: var(--s-2); color: var(--quiet); font-size: var(--small); font-weight: 500 }
.is-project > :last-child { justify-self: end }
.project-proof { color: var(--quiet); font-size: var(--meta) }
.entity.located { background: var(--active) }
.entity h2 { display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: center; margin: 0 0 2px; font-size: var(--body); font-weight: 600; color: var(--ink) }
.entity h2 small { font-weight: 400 }
.project-name { display: inline-flex; align-items: center; gap: 8px; color: var(--ink); font-weight: 600; min-width: 0; min-height: 26px; overflow-wrap: anywhere }
.project-name svg { flex: none; color: var(--quiet) }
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
.project-menu { position: relative }
.project-menu summary { display: grid; place-items: center; width: 32px; height: 28px; color: var(--quiet); list-style: none; border-radius: var(--r-sm) }
.project-menu[open] summary, .project-menu summary:hover { color: var(--ink); background: var(--hover) }
.project-menu button { position: absolute; z-index: 1; right: calc(100% + 6px); top: 50%; transform: translateY(-50%); width: max-content; min-width: 140px; padding: 8px 12px; background: var(--elevated); box-shadow: 0 4px 14px #0002 }
.project-menu button:hover { background: var(--danger-soft) }
.quota-analytics:hover { color: var(--accent) }
.remove { display: grid; gap: 6px; padding: var(--s-2) var(--s-3); background: var(--panel); border-radius: var(--r-sm); margin-top: var(--s-2) }
.remove p { margin: 0; font-size: var(--small) }
.unregister { color: var(--quiet); font-size: var(--small); min-height: 26px; padding: 2px 8px }
.unregister:hover { color: var(--danger); background: var(--danger-soft) }
.directory-empty { display: grid; justify-items: center; gap: var(--s-3); padding-block: 12vh }
@container (max-width: 680px) {
  .enroll label:last-of-type { flex-basis: 100% }
  .directory-columns { display: none }
  .entity { grid-template-columns: minmax(0, 1fr); gap: var(--s-2) }
  .entity.is-project { grid-template-columns: minmax(0, 1fr) auto auto }
  .quota-block { padding-left: 0; border-left: 0; border-top: 1px solid var(--line); padding-top: var(--s-3) }
}
</style>
