<script setup lang="ts">
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, nextTick, reactive, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { ChevronRight, GitCompare, RefreshCw, Search, Star, Tag, X } from 'lucide-vue-next'
import { useDesktop } from '../../app/desktop'
import { savedText, usePreferences } from '../../app/preferences'
import {
  commands, type Definition, type Entry_Serialize, type Failure,
  type InventoryDetail_Serialize, type Origin, type Project, type ScopeFilter,
} from '../../generated/bindings'
import { shortPath, clientOf, instanceLabel } from '../../shared/display'
import SplitView from '../../shared/SplitView.vue'
import SkillComparison from './SkillComparison.vue'
import McpEditor from './McpEditor.vue'

const { page, skillOrigin = 'Plugin', binding, project } = defineProps<{
  page: 'plugins' | 'mcp' | 'skills'
  skillOrigin?: 'Plugin' | 'Project'
  binding?: string
  project?: string
}>()
const ui = usePreferences()
const desktop = isTauri()
const state = useDesktop()
const key = 'inventory.' + page + (page === 'skills' ? '.' + skillOrigin : '')
const view = ref<'Plugin' | 'Catalog'>(localStorage.getItem(key + '.view') === 'Catalog' ? 'Catalog' : 'Plugin')
const keyword = savedText(key + '.keyword')
const origins: Origin[] = ['User', 'Custom', 'Project', 'Plugin', 'Builtin', 'CacheOnly', 'Unknown']
const storedOrigin = localStorage.getItem(key + '.origin')
const origin = ref<Origin | null>(storedOrigin === '' ? null
  : origins.find(value => value === storedOrigin) ?? (page === 'skills' ? skillOrigin : null))
const scope = savedText(key + '.scope')
if (project) scope.value = project
const preferenceKeys = ['favorite', 'authored'] as const
const preferenceFilter = reactive({
  favorite: localStorage.getItem(key + '.favorite') === 'true',
  authored: localStorage.getItem(key + '.authored') === 'true',
})
const catalogView = computed(() => page === 'plugins' && view.value === 'Catalog')
const queryPreferences = computed(() => ({
  favorite: !catalogView.value && preferenceFilter.favorite,
  authored: !catalogView.value && preferenceFilter.authored,
}))
const projects = ref<Project[]>([])
const projectRoot = ref('')
const items = ref<Entry_Serialize[]>([])
const next = ref<number | null>(null)
const trail = savedText(key + '.offsets')
const previousOffsets = ref(trail.value ? trail.value.split(',').map(Number) : [])
watch(previousOffsets, values => { trail.value = values.join(',') }, { deep: true })
const storedOffset = savedText(key + '.offset', '0')
const offset = ref(Number(storedOffset.value))
watch(offset, value => { storedOffset.value = String(value) })
const selected = savedText(key + '.selected')
watch([view, origin, () => preferenceFilter.favorite, () => preferenceFilter.authored], ([mode, source, favorite, authored]) => {
  localStorage.setItem(key + '.view', mode)
  localStorage.setItem(key + '.origin', source ?? '')
  localStorage.setItem(key + '.favorite', String(favorite))
  localStorage.setItem(key + '.authored', String(authored))
})
const detail = ref<InventoryDetail_Serialize>()
const editingMcp = ref(false)
const mcpSaved = ref('')
const detailHeading = ref<HTMLHeadingElement>()
const loading = ref(false)
const detailLoading = ref(false)
const actionBusy = ref(false)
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
    && kind === 'Skill' && projects.value.some(project => project.id === scope.value)) return kind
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

async function finishMcpEdit(id: string, bindingId: string) {
  mcpSaved.value = id
  await load(offset.value, bindingId)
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
      <header>
        <h1>{{ page === 'skills' ? (skillOrigin === 'Project' ? ui.t.projectSkills : ui.t.pluginSkills) : ui.t[page] }}</h1>
        <button v-if="desktop" class="action ghost list-refresh" :disabled="actionBusy || loading" @click="refresh">
          <RefreshCw :size="14" aria-hidden="true"/>{{ ui.t.inventoryRefresh }}
        </button>
      </header>
      <p v-if="!desktop" class="p-4">{{ ui.t.inventoryDesktop }}</p>
      <template v-else>
        <fieldset class="filters" :disabled="actionBusy">
          <select v-if="page === 'plugins'" v-model="view" :aria-label="ui.t.inventoryPluginView">
            <option value="Plugin">{{ ui.t.inventoryInstalled }}</option>
            <option value="Catalog">{{ ui.t.inventoryCatalog }}</option>
          </select>
          <label><Search :size="14" aria-hidden="true"/>
            <input v-model="keyword" :placeholder="ui.t.search" :aria-label="ui.t.search">
            <button v-if="keyword" class="clear-search" :aria-label="ui.t.clear" @click="keyword = ''"><X :size="14" aria-hidden="true"/></button>
          </label>
          <div :class="{ 'filter-pair': page !== 'skills' || skillOrigin !== 'Project' }">
            <select v-if="page !== 'skills' || skillOrigin !== 'Project'" v-model="origin" :aria-label="ui.t.source" :title="origin ? ui.t.inventoryOrigins[origin] : ui.t.inventoryOrdinary">
              <option :value="null">{{ ui.t.inventoryOrdinary }}</option>
              <option v-for="option in origins" :key="option" :value="option">{{ ui.t.inventoryOrigins[option] }}</option>
            </select>
            <select v-model="scope" :aria-label="ui.t.inventoryScope">
              <option value="">{{ ui.t.inventoryAllScopes }}</option>
              <option value="User">{{ ui.t.inventoryUserScope }}</option>
              <option value="Unknown">{{ ui.t.inventoryUnknownScope }}</option>
              <option v-for="project in projects" :key="project.id" :value="project.id">
                {{ project.name }} · {{ project.root }}
              </option>
            </select>
          </div>
          <div class="filter-bar">
            <template v-if="!catalogView">
              <button v-for="key in preferenceKeys" :key="key" class="action" type="button"
                :aria-pressed="preferenceFilter[key]" @click="preferenceFilter[key] = !preferenceFilter[key]">
                <component :is="key === 'favorite' ? Star : Tag" :size="14" aria-hidden="true"/>{{ ui.t.inventoryPreferences[key] }}
              </button>
            </template>
            <details><summary>{{ ui.t.inventoryRegisterProject }}</summary>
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
        <p v-else-if="!items.length" class="empty-state">{{ ui.t.empty }}</p>
        <button v-for="item in items" :key="item.binding_id" class="resource catalog-row inventory-entry"
          :disabled="actionBusy" :aria-pressed="selected === item.binding_id" @click="select(item.binding_id)">
          <strong :title="nameOf(item.definition)">{{ nameOf(item.definition) }}</strong>
          <span class="agent-mark" :data-client="clientOf(item.instance_id)" :title="instanceLabel(item.instance_id)">{{ ui.t.inventoryOrigins[item.origin] }}</span>
          <small class="inv-state" :class="{ enabled: item.state === 'Enabled' }">{{ ui.t.inventoryStates[item.state] }}</small>
        </button>
        <div v-if="previousOffsets.length || next !== null" class="flex gap-2 p-3">
          <button v-if="previousOffsets.length" class="action" :disabled="loading || actionBusy" @click="previousPage">
            {{ ui.t.inventoryPrevious }}
          </button>
          <button v-if="next !== null" class="action" :disabled="loading || actionBusy" @click="nextPage">
            {{ ui.t.inventoryNext }}
          </button>
        </div>
      </template>
    </template>
    <template #detail>
      <header>
        <template v-if="detail && !detailLoading">
          <ClientIcon :client="clientOf(detail.entry.instance_id)" :label="instanceLabel(detail.entry.instance_id)"/>
          <span :title="detail.entry.instance_id">{{ instanceLabel(detail.entry.instance_id) }}</span>
          <ChevronRight :size="14" aria-hidden="true"/>
          <span>{{ ui.t.inventoryKinds[detail.entry.kind] }}</span>
        </template>
        <template v-else>{{ ui.t.detail }}</template>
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
        @close="editingMcp = false" @saved="finishMcpEdit"/>
      <article v-else-if="detail" class="resource-detail">
        <button v-if="selected && selected !== detail.entry.binding_id" class="action" @click="select(selected, true, true)">
          {{ ui.t.inventoryBackToSelection }}
        </button>
        <h1 ref="detailHeading" tabindex="-1">{{ nameOf(detail.entry.definition) }}</h1>
        <p v-if="detail.entry.kind === 'Mcp' && detail.owner">{{ ui.t.mcpPluginReadOnly }}</p>
        <div class="resource-tools">
          <button v-if="detail.entry.kind === 'Mcp' && !detail.owner" class="action primary" :disabled="actionBusy" @click="openMcpEditor">{{ ui.t.mcpEdit }}</button>
          <button v-if="comparisonKind" class="action" :disabled="actionBusy" @click="openComparison">
            <GitCompare :size="14" aria-hidden="true"/>{{ ui.t.compareCopies }}
          </button>
          <p v-if="detail.entry.kind === 'Catalog'">{{ ui.t.inventoryCatalogNotice }}</p>
          <div v-else class="pref-group">
            <button v-for="key in preferenceKeys" :key="key" class="action" type="button"
              :disabled="actionBusy" :aria-pressed="detail.entry[key]" @click="togglePreference(detail.entry, key)">
              <component :is="key === 'favorite' ? Star : Tag" :size="14" aria-hidden="true"/>{{ ui.t.inventoryPreferences[key] }}
            </button>
          </div>
        </div>
        <dl>
          <dt>{{ ui.t.source }}</dt><dd>{{ ui.t.inventoryOrigins[detail.entry.origin] }}</dd>
          <template v-if="detail.entry.storage === 'Managed'"><dt>{{ ui.t.libraryUi.title }}</dt><dd>{{ detail.entry.path }}</dd></template>
          <dt>{{ ui.t.inventoryScope }}</dt>
          <dd v-if="detail.entry.scope === 'User'">{{ ui.t.inventoryUserScope }}</dd>
          <dd v-else-if="detail.entry.scope === 'Unknown'">{{ ui.t.inventoryUnknownScope }}</dd>
          <dd v-else>{{ detail.entry.scope.Project.name }} · {{ detail.entry.scope.Project.root }}</dd>
          <dt>{{ ui.t.inventoryState }}</dt><dd><span class="inv-state" :class="{ enabled: detail.entry.state === 'Enabled' }">{{ ui.t.inventoryStates[detail.entry.state] }}</span></dd>
          <dt>{{ ui.t.path }}</dt><dd><details v-if="shortPath(detail.entry.target) !== detail.entry.target"><summary>{{ shortPath(detail.entry.target) }}</summary><code>{{ detail.entry.target }}</code></details><code v-else>{{ detail.entry.target }}</code></dd>
          <template v-if="detail.entry.definition.Mcp">
            <dt>{{ ui.t.inventoryTransport }}</dt><dd>{{ ui.t.inventoryTransports[detail.entry.definition.Mcp.transport] }}</dd>
          </template>
        </dl>
        <template v-if="detail.entry.kind === 'Mcp' || detail.entry.kind === 'Skill'">
          <h2>{{ ui.t.inventoryOwner }}</h2>
          <button v-if="detail.owner" class="action" @click="select(detail.owner.binding_id, false)">
            {{ ui.t.inventoryKinds.Plugin }} · {{ nameOf(detail.owner.definition) }}
          </button>
          <p v-else>{{ ui.t.inventoryUnknownOwner }}</p>
        </template>
        <template v-if="detail.entry.kind === 'Plugin' || detail.components.length">
          <h2>{{ ui.t.inventoryComponents }}</h2>
          <ul v-if="detail.components.length" :aria-label="ui.t.inventoryComponents">
            <li v-for="component in detail.components" :key="component.binding_id">
              <button class="component-link" @click="select(component.binding_id, false)">
                {{ ui.t.inventoryKinds[component.kind] }} · {{ nameOf(component.definition) }}<ChevronRight :size="14" aria-hidden="true"/>
              </button>
            </li>
          </ul>
          <p v-else>{{ ui.t.inventoryNoComponents }}</p>
        </template>
      </article>
      <p v-else-if="desktop && !loading && !listError" class="empty-state">{{ ui.t.layout.inventoryHint }}</p>
    </template>
  </SplitView>
</template>

<style scoped>
.inventory-entry > strong { grid-column: 1 / -1 }
.inventory-entry > .agent-mark { display: flex; font-weight: 400 }
.split .inventory-entry > small { grid-row: 2; max-width: 52cqi }
.inventory-entry > .inv-state { justify-self: end }
.resource-detail dl { margin-block: var(--s-4) }
.component-link { width: 100%; justify-content: space-between; text-align: left; background: transparent; border-color: transparent; overflow-wrap: anywhere }
.component-link svg { color: var(--quiet) }
header span { overflow-wrap: anywhere }
.inv-state { display: inline-flex; align-items: center; gap: 5px; font-size: var(--small); color: var(--quiet) }
.inv-state::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: currentColor }
.inv-state.enabled { color: var(--accent) }
.filters details form { margin-top: 6px }
@container (max-width: 245px) {
  .split .inventory-entry > .inv-state { grid-column: 1 / -1; grid-row: 3; justify-self: start; max-width: 100%; white-space: normal }
  .inventory-entry > .agent-mark { grid-column: 1 / -1 }
}
</style>
