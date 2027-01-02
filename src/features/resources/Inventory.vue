<script setup lang="ts">
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { ChevronRight, GitCompare, Pencil, RefreshCw, Star, Tag } from 'lucide-vue-next'
import SearchField from '../../shared/SearchField.vue'
import DeckSelect from '../../shared/DeckSelect.vue'
import { useDesktop } from '../../app/desktop'
import { savedText, usePreferences } from '../../app/preferences'
import {
  commands, type Definition, type Entry_Serialize, type Failure,
  type InventoryDetail_Serialize, type Origin, type Project, type ScopeFilter,
} from '../../generated/bindings'
import { clientOf, instanceLabel } from '../../shared/display'
import SplitView from '../../shared/SplitView.vue'
import SkillComparison from './SkillComparison.vue'
import McpEditor from './McpEditor.vue'

const { page, skillOrigin = 'Plugin', binding, project, workspace } = defineProps<{
  page: 'plugins' | 'mcp' | 'skills'
  skillOrigin?: 'Plugin' | 'Project'
  binding?: string
  project?: string
  workspace?: Project
}>()
const ui = usePreferences()
const desktop = isTauri()
const state = useDesktop()
const key = 'inventory.' + page + (page === 'skills' ? '.' + skillOrigin : '')
const view = ref<'Plugin' | 'Catalog'>(localStorage.getItem(key + '.view') === 'Catalog' ? 'Catalog' : 'Plugin')
// Project tabs have a fixed scope and must not replace the global inventory's search or selection.
const inventoryText = (field: string, initial = '') => workspace ? ref(initial) : savedText(key + field, initial)
const keyword = inventoryText('.keyword')
const origins: Origin[] = ['User', 'Custom', 'Project', 'Plugin', 'Builtin', 'CacheOnly', 'Unknown']
const storedOrigin = workspace ? null : localStorage.getItem(key + '.origin')
const origin = ref<Origin | null>(storedOrigin === '' ? null
  : origins.find(value => value === storedOrigin) ?? (page === 'skills' ? skillOrigin : null))
const scope = inventoryText('.scope', workspace?.id)
if (project) scope.value = project
const preferenceKeys = ['favorite', 'authored'] as const
const preferenceFilter = reactive({
  favorite: !workspace && localStorage.getItem(key + '.favorite') === 'true',
  authored: !workspace && localStorage.getItem(key + '.authored') === 'true',
})
const catalogView = computed(() => page === 'plugins' && view.value === 'Catalog')
const queryPreferences = computed(() => ({
  favorite: !catalogView.value && preferenceFilter.favorite,
  authored: !catalogView.value && preferenceFilter.authored,
}))
// Scope and installed/catalog mode identify the inventory being inspected.
const hasListFilters = computed(() => !!keyword.value.trim() || origin.value !== null
  || queryPreferences.value.favorite || queryPreferences.value.authored)
const filters = ref<HTMLFieldSetElement>()
const projects = ref<Project[]>([])
const projectRoot = ref('')
const items = ref<Entry_Serialize[]>([])
const next = ref<number | null>(null)
const trail = inventoryText('.offsets')
const previousOffsets = ref(trail.value ? trail.value.split(',').map(Number) : [])
watch(previousOffsets, values => { trail.value = values.join(',') }, { deep: true })
const storedOffset = inventoryText('.offset', '0')
const offset = ref(Number(storedOffset.value))
watch(offset, value => { storedOffset.value = String(value) })
const selected = inventoryText('.selected')
if (!workspace) watch([view, origin, () => preferenceFilter.favorite, () => preferenceFilter.authored], ([mode, source, favorite, authored]) => {
  localStorage.setItem(key + '.view', mode)
  localStorage.setItem(key + '.origin', source ?? '')
  localStorage.setItem(key + '.favorite', String(favorite))
  localStorage.setItem(key + '.authored', String(authored))
})
const detail = ref<InventoryDetail_Serialize>()
const words = computed(() => ui.t.resourceUi)
const editingMcp = ref(false)
const mcpSaved = ref('')
const detailHeading = ref<HTMLHeadingElement>()
const loading = ref(false)
const detailLoading = ref(false)
const actionBusy = ref(false)
const listLocked = computed(() => actionBusy.value || editingMcp.value)
const listError = ref<Failure>()
const detailError = ref<Failure>()
const actionError = ref<Failure>()
let listRevision = 0
let detailRevision = 0
let projectsRevision = 0
let compareRevision = 0
const comparing = ref(false)
const compareLoading = ref(false)
const compareCandidates = ref<Entry_Serialize[]>([])
const compareError = ref<Failure>()
const comparisonCopies = computed(() => {
  const counts = new Map<string, number>()
  for (const { target } of compareCandidates.value) counts.set(target, (counts.get(target) ?? 0) + 1)
  return compareCandidates.value.map(copy => ({
    key: copy.binding_id, resourceId: copy.resource_id, path: copy.target,
    label: counts.get(copy.target) === 1 ? copy.target : copy.target + ' · ' + copy.instance_id,
  }))
})
const comparisonKind = computed(() => {
  const kind = detail.value?.entry.kind
  if (page === 'plugins' && view.value === 'Plugin' && kind === 'Plugin') return kind
  if (page === 'mcp' && kind === 'Mcp') return kind
  if (page === 'skills' && skillOrigin === 'Plugin' && kind === 'Skill') return kind
  if (page === 'skills' && skillOrigin === 'Project'
    && kind === 'Skill' && (workspace || projects.value.some(project => project.id === scope.value))) return kind
})

function closeComparison() {
  ++compareRevision
  comparing.value = false
  compareLoading.value = false
  compareCandidates.value = []
  compareError.value = undefined
}

async function openComparison() {
  const kind = comparisonKind.value!
  const name = nameOf(detail.value!.entry.definition)
  const candidateOrigin = origin.value
  const candidateScope = scopeFilter()
  const preferences = queryPreferences.value
  const request = ++compareRevision
  comparing.value = true
  compareLoading.value = true
  const candidates: Entry_Serialize[] = []
  let pageOffset: number | null = 0
  while (pageOffset !== null) {
    const result = await commands.listInventory({
      kind, origin: candidateOrigin, scope: candidateScope, keyword: name,
      offset: pageOffset, ...preferences,
    })
    if (request !== compareRevision) return
    if (result.status === 'error') {
      compareError.value = result.error
      compareLoading.value = false
      return
    }
    candidates.push(...result.data.items.filter(item => item.kind === kind && nameOf(item.definition) === name))
    pageOffset = result.data.next
  }
  compareCandidates.value = candidates
  compareLoading.value = false
}

// Installed packages can prove a local declaration without proving effective enablement.
function statusText(entry: Entry_Serialize, detail = false): string | undefined {
  if (entry.kind === 'Catalog') return
  if (entry.kind !== 'Plugin') return ui.t.inventoryStates[entry.state]
  const setting = entry.plugin_configuration?.setting
  if (setting === 'Enabled' || setting === 'Disabled' || setting === 'Declared')
    return ui.t.pluginSettings[setting]
  if (detail) return setting ? ui.t.pluginSettings[setting] : ui.t.pluginSettingUnavailable
}

function statusEnabled(entry: Entry_Serialize): boolean {
  return entry.kind === 'Plugin'
    ? entry.plugin_configuration?.setting === 'Enabled'
    : entry.state === 'Enabled'
}

function nameOf(definition: Definition): string {
  if (definition.Mcp) return definition.Mcp.key
  if (definition.Plugin) return definition.Plugin.name
  if (definition.Catalog) return definition.Catalog.name
  return definition.Skill.name
}

function scopeFilter(): ScopeFilter | null {
  if (!scope.value) return null
  if (scope.value === 'User' || scope.value === 'Unknown') return scope.value
  return { Project: scope.value }
}

async function select(bindingId: string, fromList = true, focusDetail = !fromList) {
  editingMcp.value = false
  closeComparison()
  const revision = ++detailRevision
  if (fromList) selected.value = bindingId
  detail.value = undefined
  detailError.value = undefined
  detailLoading.value = true
  const result = await commands.getInventoryEntry(bindingId)
  if (revision !== detailRevision) return
  detailLoading.value = false
  if (result.status === 'error') detailError.value = result.error
  else {
    detail.value = result.data
    if (focusDetail) {
      await nextTick()
      if (revision === detailRevision) detailHeading.value?.focus()
    }
  }
}

async function load(pageOffset = 0, linkedDetail?: string): Promise<void> {
  editingMcp.value = false
  closeComparison()
  const revision = ++listRevision
  ++detailRevision
  loading.value = true
  detailLoading.value = false
  items.value = []
  next.value = null
  listError.value = undefined
  detail.value = undefined
  detailError.value = undefined
  const result = await commands.listInventory({
    kind: page === 'skills' ? 'Skill' : page === 'mcp' ? 'Mcp' : view.value,
    keyword: keyword.value.trim(), origin: origin.value, scope: scopeFilter(),
    offset: pageOffset, ...queryPreferences.value,
  })
  if (revision !== listRevision) return
  loading.value = false
  if (result.status === 'error') {
    listError.value = result.error
    return
  }
  if (pageOffset > 0 && !result.data.items.length && !linkedDetail) return firstPage()
  offset.value = pageOffset
  items.value = result.data.items
  next.value = result.data.next
  const entry = items.value.find(item => item.binding_id === selected.value) ?? items.value[0]
  selected.value = entry?.binding_id ?? ''
  if (linkedDetail) void select(linkedDetail, items.value.some(item => item.binding_id === linkedDetail), linkedDetail === binding)
  else if (entry) void select(entry.binding_id)
}

function openMcpEditor() {
  mcpSaved.value = ''
  editingMcp.value = true
}

function closeMcpEditor() {
  if (state.confirmClose(ui.t.layout.leave)) editingMcp.value = false
}

async function finishMcpEdit(id: string, bindingId: string) {
  mcpSaved.value = id
  await load(offset.value, bindingId)
}

function clearListFilters() {
  // The empty-state button disappears when the query is reset. Return the
  // keyboard to the existing search control, keeping the same scope and mode.
  filters.value?.querySelector<HTMLInputElement>('input[type="text"]')?.focus()
  keyword.value = ''
  origin.value = null
  if (!catalogView.value) {
    preferenceFilter.favorite = false
    preferenceFilter.authored = false
  }
}

function firstPage() {
  previousOffsets.value = []
  return load()
}

function nextPage() {
  if (next.value === null) return
  previousOffsets.value.push(offset.value)
  void load(next.value)
}

function previousPage() {
  const previous = previousOffsets.value.pop()
  if (previous !== undefined) void load(previous)
}

async function loadProjects() {
  if (workspace) return
  const revision = ++projectsRevision
  const result = await commands.listProjects()
  if (revision !== projectsRevision) return
  if (result.status === 'error') actionError.value = result.error
  else {
    projects.value = result.data
    if (typeof scopeFilter() === 'object' && scope.value && !projects.value.some(item => item.id === scope.value)) scope.value = ''
  }
}

async function refresh() {
  closeComparison()
  actionBusy.value = true
  actionError.value = undefined
  try {
    const result = await commands.refreshSkills()
    if (result.status === 'error') actionError.value = result.error
    else await firstPage()
  } finally {
    actionBusy.value = false
  }
}

async function togglePreference(entry: Entry_Serialize, key: typeof preferenceKeys[number]) {
  actionBusy.value = true
  actionError.value = undefined
  try {
    const result = await commands.setPreference(entry.resource_id,
      key === 'favorite' ? !entry.favorite : entry.favorite,
      key === 'authored' ? !entry.authored : entry.authored)
    if (result.status === 'error') actionError.value = result.error
    else await load(offset.value, selected.value === entry.binding_id ? undefined : entry.binding_id)
  } finally {
    actionBusy.value = false
  }
}

async function registerProject() {
  const root = projectRoot.value.trim()
  if (!root) return
  closeComparison()
  actionBusy.value = true
  actionError.value = undefined
  try {
    const result = await commands.registerProject(root)
    if (result.status === 'error') {
      actionError.value = result.error
      return
    }
    projectRoot.value = ''
    await loadProjects()
    await load(offset.value, binding)
    state.summary++
  } finally {
    actionBusy.value = false
  }
}

if (desktop) {
  watch([view, keyword, scope, origin, queryPreferences], firstPage)
  watch(() => project, value => { if (value) scope.value = value })
  watch(() => binding, value => { if (value) void load(0, value) })
  let refreshed = state.resources
  watch([() => state.resources, editingMcp, actionBusy], () => {
    if (editingMcp.value || actionBusy.value || refreshed === state.resources) return
    refreshed = state.resources
    void loadProjects()
    void load(offset.value, binding)
  })
  void load(binding || project ? 0 : offset.value, binding)
  void loadProjects()
}
</script>

<template>
  <SplitView>
    <template #list>
      <header data-tauri-drag-region="deep">
        <h1>{{ page === 'skills' ? (skillOrigin === 'Project' ? ui.t.projectSkills : ui.t.pluginSkills) : ui.t[page] }}</h1>
        <button v-if="desktop" class="action ghost list-refresh" :disabled="listLocked || loading" @click="refresh">
          <RefreshCw :size="14" aria-hidden="true"/>{{ ui.t.inventoryRefresh }}
        </button>
      </header>
      <p v-if="!desktop" class="p-4">{{ ui.t.inventoryDesktop }}</p>
      <template v-else>
        <fieldset ref="filters" class="filters" :disabled="listLocked">
          <SearchField v-model="keyword" :label="ui.t.search"/>
          <DeckSelect
            v-if="page === 'plugins'"
            v-model="view"
            :label="ui.t.inventoryPluginView"
            :options="[
              { value: 'Plugin', label: ui.t.inventoryInstalled },
              { value: 'Catalog', label: ui.t.inventoryCatalog },
            ]"
          />
          <div v-if="!workspace || page === 'mcp'" :class="{ 'filter-pair': !workspace && (page !== 'skills' || skillOrigin !== 'Project') }">
            <DeckSelect
              v-if="page !== 'skills' || skillOrigin !== 'Project'"
              v-model="origin"
              :label="ui.t.source"
              :title="origin ? ui.t.inventoryOrigins[origin] : ui.t.inventoryOrdinary"
              :options="[
                { value: null, label: ui.t.inventoryOrdinary },
                ...origins.map(option => ({ value: option, label: ui.t.inventoryOrigins[option] })),
              ]"
            />
            <DeckSelect
              v-if="!workspace"
              v-model="scope"
              :label="ui.t.inventoryScope"
              :options="[
                { value: '', label: ui.t.inventoryAllScopes },
                { value: 'User', label: ui.t.inventoryUserScope },
                { value: 'Unknown', label: ui.t.inventoryUnknownScope },
                ...projects.map(project => ({ value: project.id, label: `${project.name} · ${project.root}`, title: `${project.name} · ${project.root}` })),
              ]"
            />
          </div>
          <div class="filter-bar">
            <template v-if="!catalogView">
              <button v-for="key in preferenceKeys" :key="key" class="action" type="button"
                :aria-pressed="preferenceFilter[key]" @click="preferenceFilter[key] = !preferenceFilter[key]">
                <component :is="key === 'favorite' ? Star : Tag" :size="14" aria-hidden="true"/>{{ ui.t.inventoryPreferences[key] }}
              </button>
            </template>
            <details v-if="!workspace"><summary>{{ ui.t.inventoryRegisterProject }}</summary>
              <form class="grid gap-2" @submit.prevent="registerProject">
                <label class="min-w-0 flex-1">
                  <input v-model="projectRoot" required :aria-label="ui.t.inventoryProjectRoot"
                    :placeholder="ui.t.inventoryProjectRoot">
                </label>
                <button class="action">{{ ui.t.inventoryRegisterProject }}</button>
              </form>
            </details>
          </div>
        </fieldset>
        <p v-if="actionError" class="p-4" role="alert">{{ ui.t[actionError.kind] }} · {{ actionError.context }}</p>
        <p v-if="actionBusy || loading" class="p-4" role="status">{{ ui.t.inventoryLoading }}</p>
        <p v-else-if="listError" class="p-4" role="alert">{{ ui.t[listError.kind] }} · {{ listError.context }}</p>
        <p v-else-if="!items.length && page === 'skills'" class="empty-state">{{ ui.t.empty }}</p>
        <div v-else-if="!items.length && !actionError" class="empty-state inventory-empty">
          <p role="status">{{ hasListFilters ? ui.t.empty : ui.t.inventoryEmpty }}</p>
          <button v-if="hasListFilters" type="button" class="action" :disabled="listLocked" @click="clearListFilters">
            {{ ui.t.insights.clearFilters }}
          </button>
          <RouterLink v-else-if="!workspace && !scope" class="action" :to="{ name: 'clients' }">
            {{ ui.t.inventoryCheckClients }}
          </RouterLink>
        </div>
        <button v-for="item in items" :key="item.binding_id" class="resource catalog-row inventory-entry"
          :disabled="listLocked" :aria-pressed="selected === item.binding_id" @click="select(item.binding_id)">
          <strong :title="nameOf(item.definition)">{{ nameOf(item.definition) }}</strong>
          <span class="entry-source" :title="ui.t.inventoryOrigins[item.origin]">{{ ui.t.inventoryOrigins[item.origin] }}</span>
          <small v-if="statusText(item)" class="resource-status" :class="{ enabled: statusEnabled(item) }">{{ statusText(item) }}</small>
          <ClientIcon :client="clientOf(item.instance_id)" :label="instanceLabel(item.instance_id)"/>
        </button>
        <div v-if="previousOffsets.length || next !== null" class="flex gap-2 p-3">
          <button v-if="previousOffsets.length" class="action" :disabled="loading || listLocked" @click="previousPage">
            {{ ui.t.inventoryPrevious }}
          </button>
          <button v-if="next !== null" class="action" :disabled="loading || listLocked" @click="nextPage">
            {{ ui.t.inventoryNext }}
          </button>
        </div>
      </template>
    </template>
    <template #detail>
      <header v-if="editingMcp || comparing" data-tauri-drag-region="deep">
        <template v-if="detail && !detailLoading">
          <ClientIcon :client="clientOf(detail.entry.instance_id)" :label="instanceLabel(detail.entry.instance_id)"/>
          <span :title="detail.entry.instance_id">{{ instanceLabel(detail.entry.instance_id) }}</span>
          <ChevronRight :size="14" aria-hidden="true"/>
          <span>{{ ui.t.inventoryKinds[detail.entry.kind] }}</span>
        </template>
        <span v-else>{{ ui.t.detail }}</span>
      </header>
      <p v-if="mcpSaved" class="p-4" role="status">{{ ui.t.mcpSaved(mcpSaved) }}</p>
      <p v-if="detailLoading" class="p-4" role="status">{{ ui.t.inventoryLoading }}</p>
      <p v-else-if="detailError" class="p-4" role="alert">{{ ui.t[detailError.kind] }} · {{ detailError.context }}</p>
      <SkillComparison v-else-if="detail && comparing && comparisonKind" :kind="comparisonKind"
        :title="nameOf(detail.entry.definition)"
        :initial-key="detail.entry.binding_id" :copies="comparisonCopies" :loading="compareLoading"
        :copy-error="compareError" @close="closeComparison" @details="id => select(id, true, true)"/>
      <McpEditor v-else-if="detail && editingMcp" :key="detail.entry.binding_id"
        :binding-id="detail.entry.binding_id" :target="detail.entry.target"
        @close="closeMcpEditor" @saved="finishMcpEdit"/>
      <article v-else-if="detail" class="resource-detail">
        <button v-if="selected && selected !== detail.entry.binding_id" class="action" @click="select(selected, true, true)">
          {{ ui.t.inventoryBackToSelection }}
        </button>
        <div class="resource-heading">
          <h1 ref="detailHeading" tabindex="-1">{{ nameOf(detail.entry.definition) }}</h1>
          <div class="resource-tools" v-if="comparisonKind || detail.entry.kind === 'Mcp' && !detail.owner">
            <button v-if="comparisonKind" class="action" :disabled="actionBusy" @click="openComparison">
              <GitCompare :size="14" aria-hidden="true"/>{{ ui.t.compareCopies }}
            </button>
            <button v-if="detail.entry.kind === 'Mcp' && !detail.owner" class="action primary" :disabled="actionBusy" @click="openMcpEditor">
              <Pencil :size="14" aria-hidden="true"/>{{ ui.t.mcpEdit }}
            </button>
          </div>
        </div>
        <div class="resource-context">
          <div class="resource-facts">
            <span :title="detail.entry.instance_id">
              <ClientIcon :client="clientOf(detail.entry.instance_id)" :label="instanceLabel(detail.entry.instance_id)"/>
              <strong>{{ instanceLabel(detail.entry.instance_id) }}</strong>
            </span>
            <span>{{ ui.t.inventoryKinds[detail.entry.kind] }}</span>
            <span v-if="statusText(detail.entry, true)" class="resource-status" :class="{ enabled: statusEnabled(detail.entry) }"
              :title="detail.entry.kind === 'Plugin' ? ui.t.pluginSettingScope : ui.t.inventoryState">
              {{ statusText(detail.entry, true) }}
            </span>
            <span v-if="detail.entry.status !== 'Normal'" class="issue">{{ words.status[detail.entry.status] }}</span>
          </div>
          <div v-if="!catalogView && detail.entry.kind !== 'Catalog'" class="pref-group">
            <button v-for="key in preferenceKeys" :key="key" class="action" type="button"
              :disabled="actionBusy" :aria-pressed="detail.entry[key]" @click="togglePreference(detail.entry, key)">
              <component :is="key === 'favorite' ? Star : Tag" :size="14" aria-hidden="true"/>{{ ui.t.inventoryPreferences[key] }}
            </button>
          </div>
        </div>
        <dl class="entry-facts">
          <div><dt>{{ ui.t.source }}</dt><dd>{{ ui.t.inventoryOrigins[detail.entry.origin] }}</dd></div>
          <div>
            <dt>{{ ui.t.inventoryScope }}</dt>
            <dd v-if="detail.entry.scope === 'User'">{{ ui.t.inventoryUserScope }}</dd>
            <dd v-else-if="detail.entry.scope === 'Unknown'">{{ ui.t.inventoryUnknownScope }}</dd>
            <dd v-else :title="detail.entry.scope.Project.root">{{ detail.entry.scope.Project.name }}</dd>
          </div>
          <template v-if="detail.entry.definition.Mcp">
            <div><dt>{{ ui.t.inventoryTransport }}</dt><dd>{{ ui.t.inventoryTransports[detail.entry.definition.Mcp.transport] }}</dd></div>
            <div><dt>{{ words.connection }}</dt><dd>{{ words.notTested }}</dd></div>
          </template>
          <div v-else>
            <dt>{{ words.provenance }}</dt><dd>{{ words.proof[detail.entry.proof] }}</dd>
          </div>
          <template v-if="detail.entry.kind === 'Plugin' && detail.entry.plugin_configuration">
            <div v-if="detail.entry.plugin_configuration.market">
              <dt>{{ words.market }}</dt><dd>{{ detail.entry.plugin_configuration.market }}</dd>
            </div>
            <div v-if="detail.entry.plugin_configuration.cache_version">
              <dt>{{ ui.t.pluginCacheVersion }}</dt><dd>{{ detail.entry.plugin_configuration.cache_version }}</dd>
            </div>
            <div v-if="detail.entry.plugin_configuration.profile">
              <dt>{{ ui.t.pluginProfile }}</dt><dd>{{ detail.entry.plugin_configuration.profile }}</dd>
            </div>
          </template>
        </dl>
        <section v-if="detail.entry.kind === 'Mcp' || detail.entry.kind === 'Skill'" class="resource-block">
          <h2 class="resource-subhead">{{ ui.t.inventoryOwner }}</h2>
          <button v-if="detail.owner" class="component-link" @click="select(detail.owner.binding_id, false)">
            {{ ui.t.inventoryKinds.Plugin }} · {{ nameOf(detail.owner.definition) }}<ChevronRight :size="14" aria-hidden="true"/>
          </button>
          <p v-else>{{ ui.t.inventoryUnknownOwner }}</p>
          <p v-if="detail.entry.kind === 'Mcp' && detail.owner" class="owner-note">{{ ui.t.mcpPluginReadOnly }}</p>
        </section>
        <section v-if="detail.entry.kind === 'Plugin' || detail.components.length" class="resource-block">
          <h2 class="resource-subhead">{{ ui.t.inventoryComponents }} <small>{{ detail.components.length }}</small></h2>
          <ul v-if="detail.components.length" :aria-label="ui.t.inventoryComponents">
            <li v-for="component in detail.components" :key="component.binding_id">
              <button class="component-link" @click="select(component.binding_id, false)">
                {{ ui.t.inventoryKinds[component.kind] }} · {{ nameOf(component.definition) }}<ChevronRight :size="14" aria-hidden="true"/>
              </button>
            </li>
          </ul>
          <p v-else>{{ ui.t.inventoryNoComponents }}</p>
        </section>
        <p class="scan-note">{{ detail.entry.kind === 'Catalog' ? ui.t.inventoryCatalogNotice : words.unverified }}</p>
        <details :key="detail.entry.binding_id" class="file-info">
          <summary>{{ words.evidence }}</summary>
          <dl>
            <template v-if="detail.entry.scope !== 'User' && detail.entry.scope !== 'Unknown'">
              <dt>{{ ui.t.inventoryProjectRoot }}</dt><dd>{{ detail.entry.scope.Project.name }} · {{ detail.entry.scope.Project.root }}</dd>
            </template>
            <template v-if="detail.entry.definition.Mcp">
              <dt>{{ words.provenance }}</dt><dd>{{ words.proof[detail.entry.proof] }}</dd>
            </template>
            <dt>{{ detail.entry.kind === 'Catalog' ? words.catalogFile : words.entry }}</dt><dd><code>{{ detail.entry.target }}</code></dd>
            <template v-if="detail.entry.path !== detail.entry.target || detail.entry.storage === 'Managed'">
              <dt>{{ detail.entry.storage === 'Managed' ? ui.t.libraryUi.title : words.sourceFile }}</dt><dd><code>{{ detail.entry.path }}</code></dd>
            </template>
            <template v-if="detail.entry.version"><dt>{{ ui.t.compareIndexed }}</dt><dd><code>{{ detail.entry.version }}</code></dd></template>
          </dl>
        </details>
      </article>
      <p v-else-if="desktop && !loading && !listError && (page === 'skills' || items.length)" class="empty-state">{{ ui.t.layout.inventoryHint }}</p>
    </template>
  </SplitView>
</template>

<style scoped>
.split .inventory-entry > strong { grid-column: 1 / -1; padding-inline-end:22px }
.split .inventory-entry > .client-icon { grid-area:1 / 2; justify-self:end }
.split .inventory-entry > small { grid-row: 2; max-width: 52cqi; justify-self:end }
.split .inventory-entry > .resource-status.enabled { color:var(--accent) }
.resource-detail .entry-facts {
  display:grid; grid-template-columns:repeat(auto-fit, minmax(min(100%,132px),1fr)); gap:12px 20px;
  margin:16px 0 0; padding:16px 0; border-block:1px solid var(--line);
}
.entry-facts dt { margin:0 0 4px; font-size:var(--small) }
.entry-facts dd { margin:0; font-size:var(--meta); overflow-wrap:anywhere }
.resource-block p, .scan-note { margin:0; font-size:var(--meta) }
.resource-block .owner-note { margin-top:6px }
.resource-detail .scan-note { padding-block:12px 0; font-size:var(--small) }
.resource-block ul { margin:0; padding:0; list-style:none }
.resource-block li + li { border-top:1px solid var(--line) }
.component-link { width: 100%; justify-content: space-between; text-align: left; background: transparent; border-color: transparent; overflow-wrap: anywhere; padding:7px 4px; color:var(--accent) }
.component-link svg { color: var(--quiet) }
header span { overflow-wrap: anywhere }
.filters details form { margin-top: 6px }
.inventory-empty p { margin: 0 }
.inventory-empty :is(button, a) { margin-top: var(--s-2) }
@container (max-width: 245px) {
  .split .inventory-entry > .resource-status { grid-column: 1 / -1; grid-row: 3; justify-self: start; max-width: 100%; white-space: normal }
  .inventory-entry > .entry-source { grid-column: 1 / -1 }
}
</style>
