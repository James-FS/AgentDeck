<script setup lang="ts">
import { dismissMenu } from '../../shared/menu'
import ChooseDirectory from '../../shared/ChooseDirectory.vue'
import SkillPreview from './SkillPreview.vue'
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, defineAsyncComponent, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { commands, type Agent, type Detail_Serialize, type Filter_Deserialize,
  type Group, type SkillBodyExcerpt, type Failure, type Client, type Binding, type Error_Serialize, type LibraryError } from '../../generated/bindings'
import { savedText, usePreferences } from '../../app/preferences'
import { libraryError, operationError } from '../../app/translations'
import { Archive, ArrowLeft, ChevronDown, FileText, GitCompare, Pencil, Plus, RefreshCw, Star, Tag } from 'lucide-vue-next'
import SearchField from '../../shared/SearchField.vue'
import DeckSelect from '../../shared/DeckSelect.vue'
import { instanceLabel, skillTargetLabels } from '../../shared/display'
import SplitView from '../../shared/SplitView.vue'
import { protectDraft, useDesktop } from '../../app/desktop'
import Inventory from './Inventory.vue'
import SkillComparison from './SkillComparison.vue'

const Library = defineAsyncComponent(() => import('./Library.vue'))
const props = defineProps<{ target?: string; binding?: string; library?: string; distribution?: string; project?: string }>()
const ui = usePreferences()
const desktop = useDesktop()
const labels = {
  zh: {
    refresh: '刷新', rebuild: '重建索引', register: '登记', instances: '所有实例',
    User: '用户安装', Custom: '自定义目录', Builtin: '内置', ordinary: '排除内置',
    favorite: '收藏', authored: '自制', more: '下一页', back: '上一页', copies: '副本',
    Normal: '正常', Missing: '缺少 SKILL.md', Invalid: '格式异常',
    Disabled: '配置停用', Enabled: '配置启用', Unconfigured: '未配置', Unknown: '配置状态未知',
    bodyMode: '搜索正文', bodySubmit: '查找', bodyHint: '输入至少 2 个字符，在当前筛选范围内查找 SKILL.md 正文。',
    bodyLoading: '正在查找正文…', bodyEmpty: '本批未找到匹配项。', bodyNext: '查找下一批',
    bodyStatus: (checked: number, skipped: number) => '本批检查 ' + checked + ' 组' + (skipped ? '，跳过 ' + skipped + ' 组' : ''),
    snapshot: '只读扫描快照 · 用户范围 · 未验证实际加载', busy: '正在扫描…', noLinks:'当前快照没有客户端关联。',
  },
  en: {
    refresh: 'Refresh', rebuild: 'Rebuild index', register: 'Register', instances: 'All instances',
    User: 'User installation', Custom: 'Custom root', Builtin: 'Built-in', ordinary: 'Exclude built-ins',
    favorite: 'Favorite', authored: 'Self-made', more: 'Next', back: 'Previous', copies: 'Copies',
    Normal: 'Valid', Missing: 'Missing SKILL.md', Invalid: 'Invalid format',
    Disabled: 'Disabled in config', Enabled: 'Enabled in config', Unconfigured: 'Not configured', Unknown: 'Configuration unknown',
    bodyMode: 'Search body', bodySubmit: 'Find', bodyHint: 'Enter at least 2 characters to search SKILL.md bodies in the filtered catalog.',
    bodyLoading: 'Searching bodies…', bodyEmpty: 'No matches in this batch.', bodyNext: 'Search next batch',
    bodyStatus: (checked: number, skipped: number) => 'Groups checked this batch: ' + checked + (skipped ? ' · Skipped: ' + skipped : ''),
    snapshot: 'Read-only snapshot · User scope · Loading unverified', busy: 'Scanning…', noLinks:'No client associations in this snapshot.',
  },
}
const t = computed(() => labels[ui.locale])
const agents = ref<Agent[]>([])
const filter = reactive<Filter_Deserialize>({keyword:'', instance:null, source:null, favorite:false, authored:false, offset:0})
const groups = ref<(Group & { excerpt?: SkillBodyExcerpt })[]>([])
const bodyMode = ref(false)
const bodyKeyword = ref('')
const bodyLoading = ref(false)
const bodyStatus = ref<{ checked: number; skipped: number }>()
const canSearchBody = computed(() => Array.from(filter.keyword.trim()).length >= 2)
const activeKeyword = computed(() => bodyMode.value ? bodyKeyword.value : filter.keyword)
const next = ref<number | null>(null)
const current = ref<Detail_Serialize>()
const bindingLabels = computed(() => current.value ? skillTargetLabels(current.value.bindings.map(binding => binding.target),current.value.summary.name,true) : new Map<string,string>())
const selected = ref<string | null>(localStorage.getItem('codex.selected'))
const clients = ['Codex', 'ClaudeCode', 'DeepSeekHarness'] as const satisfies readonly Client[]
const client = ref<Client>('Codex')
const root = ref('')
const error = ref<Failure>()
const busy = ref(false)
const scanMenu = ref<HTMLDetailsElement>()
const addTask = ref<'copy'|'create'>()
const savedView = savedText('skills.view')
const skillViews = ['Plugin', 'Project', 'Library'] as const
const skillInventory = ref<typeof skillViews[number] | null>(skillViews.find(value => value === savedView.value) ?? null)
watch(skillInventory, value => { savedView.value = value ?? '' })
let revision = 0
let compareRevision = 0
const comparing = ref(false)
const compareBusy = ref(false)
const copies = ref<Detail_Serialize['summary'][]>([])
const comparisonCopies = computed(() => copies.value.map(copy => ({
  key: copy.id, resourceId: copy.id, path: copy.path,
})))
const copyError = ref<Failure>()
const pendingToggle = ref<Binding>()
const pendingNative = ref<{ binding: Binding; kind: 'convert' | 'trash' }>()
const nativeError = ref<LibraryError>()
const nativeSuccess = ref(false)
let skillsActive = true
onBeforeUnmount(() => { skillsActive = false })
const editing = ref(false)
const confirmSave = ref(false)
const draft = ref('')
const dirty = computed(() => !!(pendingToggle.value || pendingNative.value || confirmSave.value
  || editing.value && draft.value))
protectDraft(() => dirty.value)
const writeError = ref<Error_Serialize>()
const writeSuccess = ref<{ kind: 'skillSaved' | 'skillToggled'; id: string }>()
const builtin = computed(() => filter.source === 'Builtin'
  || !!current.value?.bindings.length && current.value.bindings.every(binding => binding.source === 'Builtin'))

function resetWrite() {
  pendingToggle.value = undefined
  pendingNative.value = undefined
  nativeError.value = undefined
  nativeSuccess.value = false
  editing.value = false
  confirmSave.value = false
  draft.value = ''
  writeError.value = undefined
}

function agentFor(binding: Binding) {
  return agents.value.find(agent => agent.id === binding.instance_id)
}

function nativeDirectory(binding: Binding) {
  if (binding.management !== 'Native' || binding.source === 'Builtin' || !current.value?.summary.version) return false
  const agent = agentFor(binding)
  if (!agent) return false
  const normalize = (path: string) => path.replaceAll('\\', '/').replace(/^\/\/\?\//, '').replace(/\/$/, '')
  const target = normalize(binding.target)
  const parent = normalize(agent.root) + '/skills/'
  const windows = /^[a-z]:\//i.test(parent)
  const underRoot = windows ? target.toLowerCase().startsWith(parent.toLowerCase()) : target.startsWith(parent)
  return underRoot && /^[^/]+\/SKILL\.md$/.test(target.slice(parent.length))
}

async function nativeAction(binding: Binding, kind: 'import' | 'convert' | 'trash') {
  pendingNative.value = undefined
  nativeError.value = undefined
  nativeSuccess.value = false
  busy.value = true
  try {
    const result = await (kind === 'import' ? commands.importNativeResource(binding.id)
      : kind === 'convert' ? commands.convertNativeToManaged(binding.id, true)
        : commands.trashNativeResource(binding.id))
    if (!skillsActive) return
    if (result.status === 'error') nativeError.value = result.error
    else {
      await load(filter.offset)
      if (skillsActive) { nativeSuccess.value = true; desktop.summary++ }
    }
  } finally {
    busy.value = false
  }
}

function openNativeConfirm(binding: Binding, kind: 'convert' | 'trash') {
  resetWrite()
  pendingNative.value = { binding, kind }
}

function addResource(task: 'copy'|'create') {
  addTask.value = task
  skillInventory.value = 'Library'
}

function leaveInventory() {
  if (!desktop.confirmClose(ui.t.desktop.discard)) return
  addTask.value = undefined
  if (skillInventory.value === 'Library') void load(filter.offset)
  skillInventory.value = null
}

function toggleReason(binding: Binding) {
  if (agentFor(binding)?.client !== 'Codex') return ui.t.skillToggleUnsupported
  if (binding.state === 'Unknown') return ui.t.skillToggleUnknown
}

function startEdit() {
  resetWrite()
  writeSuccess.value = undefined
  editing.value = true
}

function requestToggle(binding: Binding) {
  resetWrite()
  writeSuccess.value = undefined
  pendingToggle.value = binding
}

async function commitToggle(binding: Binding) {
  busy.value = true
  writeError.value = undefined
  try {
    const version = await commands.bindingVersion(binding.id)
    if (version.status === 'error') {
      writeError.value = version.error
      return
    }
    const result = await commands.setBindingEnabled(binding.id, version.data, binding.state !== 'Enabled')
    if (result.status === 'error') {
      writeError.value = result.error
      return
    }
    writeSuccess.value = { kind: 'skillToggled', id: result.data }
    await load(filter.offset)
  } finally {
    busy.value = false
  }
}

async function saveDraft(item: Detail_Serialize['summary']) {
  if (item.version === null) return
  confirmSave.value = false
  busy.value = true
  writeError.value = undefined
  try {
    const result = await commands.saveResource(item.id, item.version, draft.value)
    if (result.status === 'error') {
      writeError.value = result.error
      return
    }
    writeSuccess.value = { kind: 'skillSaved', id: result.data }
    await load(filter.offset)
  } finally {
    busy.value = false
  }
}

function closeComparison() {
  ++compareRevision
  compareBusy.value = false
  comparing.value = false
  copies.value = []
  copyError.value = undefined
}

async function openComparison() {
  const summary = current.value!.summary
  const request = ++compareRevision
  comparing.value = true
  compareBusy.value = true
  const ids = new Set<string>()
  let offset: number | null = 0
  while (offset !== null) {
    const result = await commands.listResources({ ...filter, keyword: summary.name, offset })
    if (request !== compareRevision) return
    if (result.status === 'error') {
      copyError.value = result.error
      compareBusy.value = false
      return
    }
    for (const group of result.data.items) {
      if (group.name === summary.name) group.ids.forEach(id => ids.add(id))
    }
    offset = result.data.next
  }
  const results = await Promise.all([...ids].map(id => commands.getResource(id)))
  if (request !== compareRevision) return
  const found = []
  for (const result of results) {
    if (result.status === 'error') {
      copyError.value = result.error
      compareBusy.value = false
      return
    }
    found.push(result.data.summary)
  }
  copies.value = found
  compareBusy.value = false
}

watch(skillInventory, () => {
  closeComparison()
  resetWrite()
  writeSuccess.value = undefined
})

async function select(id: string) {
  closeComparison()
  resetWrite()
  const request = ++revision
  current.value = undefined
  error.value = undefined
  const result = await commands.getResource(id)
  if (request !== revision) return
  if (result.status === 'error') { error.value = result.error; return }
  current.value = result.data
  selected.value = id
  localStorage.setItem('codex.selected', id)
}

async function load(offset = 0, target?: string) {
  closeComparison()
  resetWrite()
  const request = ++revision
  error.value = undefined
  current.value = undefined
  groups.value = []
  next.value = null
  filter.offset = offset
  bodyStatus.value = undefined
  const searchBody = bodyMode.value
  bodyLoading.value = searchBody && bodyKeyword.value !== ''
  if (searchBody && !bodyKeyword.value && !target) return
  const result = await (bodyLoading.value ? commands.searchSkillBodies({ ...filter, keyword: bodyKeyword.value })
    : commands.listResources({ ...filter }))
  if (request !== revision) return
  bodyLoading.value = false
  if (result.status === 'error') { error.value = result.error; return }
  groups.value = result.data.items.map(item => 'excerpt' in item ? { ...item.group, excerpt: item.excerpt } : item)
  if ('checked' in result.data) bodyStatus.value = result.data
  next.value = result.data.next
  const ids = groups.value.flatMap(g => g.ids)
  if (target) await select(target)
  else if (ids.length) await select(selected.value && ids.includes(selected.value) ? selected.value : ids[0])
}

async function discover(mode: 'open' | 'refresh' | 'register' | 'rebuild') {
  closeComparison()
  busy.value = true
  error.value = undefined
  try {
    if (mode === 'open') {
      const snapshot = await commands.listAgents()
      if (snapshot.status === 'error') { error.value = snapshot.error; return }
      agents.value = snapshot.data
      await load(0, props.target)
      if (error.value) return
      return
    }
    const result = await (mode === 'register' ? commands.registerAgent(client.value, root.value)
      : mode === 'rebuild' ? commands.rebuildSkills() : commands.refreshSkills())
    if (result.status === 'error') { error.value = result.error; return }
    agents.value = result.data
    if (mode === 'register') root.value = ''
    if (filter.instance && !agents.value.some(a => a.id === filter.instance)) filter.instance = null
    else await load(0)
  } finally { busy.value = false }
}
async function toggle(key: 'favorite' | 'authored') {
  const item = current.value!.summary
  const changed = {...item, [key]: !item[key]}
  const result = await commands.setPreference(item.id, changed.favorite, changed.authored)
  if (result.status === 'error') { error.value = result.error; return }
  await load(filter.offset)
}
function submitBodySearch() {
  if (!bodyMode.value || !canSearchBody.value) return
  const keyword = filter.keyword.trim()
  if (keyword === bodyKeyword.value) void load()
  else bodyKeyword.value = keyword
}

function clearSearch() {
  filter.keyword = ''
  bodyKeyword.value = ''
}

watch([bodyMode, activeKeyword, () => filter.source, () => filter.instance,
  () => filter.favorite, () => filter.authored], () => load())
watch(() => [props.target, props.binding, props.library, props.distribution, props.project], (_, old) => {
  if (props.library !== undefined) {
    addTask.value = undefined
    skillInventory.value = 'Library'
  }
  else if (props.project) skillInventory.value = 'Project'
  else if (props.binding) skillInventory.value = 'Plugin'
  else if (props.target !== undefined || old) {
    skillInventory.value = null
    if (old && props.target) void select(props.target)
  }
}, { immediate: true })
let refreshed = desktop.resources
watch([() => desktop.resources, dirty, busy, skillInventory], async () => {
  if (skillInventory.value || busy.value || dirty.value || refreshed === desktop.resources) return
  refreshed = desktop.resources
  const response = await commands.listAgents()
  if (!skillsActive) return
  if (response.status === 'error') error.value = response.error
  else { agents.value = response.data; await load(filter.offset, props.target) }
})
void discover('open')
</script>

<template>
  <!-- After the route guard accepts a jump, discard the previous source's drafts and confirmations. -->
  <Library v-if="skillInventory === 'Library'" :key="JSON.stringify([props.library, props.distribution])"
    :agents="agents" @registered="agents = $event" :target="props.library" :add-task="addTask" :distribution="props.distribution">
    <button class="ghost toolbar-button" @click="leaveInventory"><ArrowLeft :size="14" aria-hidden="true"/>{{ ui.t.skillSnapshot }}</button>
  </Library>
  <div v-else-if="skillInventory" class="flex h-full min-h-0 flex-col">
    <div class="subview-bar" data-tauri-drag-region="deep"><button class="ghost toolbar-button" @click="leaveInventory"><ArrowLeft :size="14" aria-hidden="true"/>{{ ui.t.skillSnapshot }}</button></div>
    <div class="min-h-0 flex-1">
      <Inventory :key="skillInventory" page="skills" :skill-origin="skillInventory" :binding="props.binding" :project="props.project"/>
    </div>
  </div>
  <SplitView v-else>
    <template #list>
      <header class="list-head" data-tauri-drag-region="deep">
        <h1>{{ ui.t.skills }}</h1>
        <button class="ghost compact-tool" :aria-label="ui.t.libraryUi.title" :title="ui.t.libraryUi.title" :disabled="busy || dirty" @click="skillInventory = 'Library'">
          <Archive :size="14" aria-hidden="true"/><span>{{ ui.t.libraryUi.title }}</span>
        </button>
        <fieldset class="scan-actions" :disabled="busy || dirty">
          <button class="ghost list-refresh" :aria-label="t.refresh" :title="t.refresh" @click="discover('refresh')">
            <RefreshCw :size="14" aria-hidden="true"/><span class="sr-only">{{ t.refresh }}</span>
          </button>
          <details ref="scanMenu" @focusout="dismissMenu" @keydown.esc.prevent="dismissMenu">
            <summary :aria-label="t.rebuild" :title="t.rebuild"><ChevronDown :size="14" aria-hidden="true"/></summary>
            <div class="add-menu">
              <button @click="scanMenu!.open = false; discover('rebuild')">{{ t.rebuild }}</button>
            </div>
          </details>
        </fieldset>
        <details v-if="!busy && !dirty && !editing" class="add-skill" @focusout="dismissMenu" @keydown.esc.prevent="dismissMenu">
          <summary class="control" :title="ui.t.layout.add" :aria-label="ui.t.layout.add"><Plus :size="14" aria-hidden="true"/><span>{{ ui.t.layout.add }}</span></summary>
          <div class="add-menu">
            <button @click="addResource('create')">{{ ui.t.libraryUi.create }}</button>
            <button @click="addResource('copy')">{{ ui.t.layout.folder }}</button>
          </div>
        </details>
      </header>
      <fieldset class="filters" :disabled="busy || dirty">
        <div class="search-row">
          <SearchField v-model="filter.keyword" class="search-box" :label="bodyMode ? t.bodyMode : ui.t.search"
            @submit="submitBodySearch" @clear="clearSearch"/>
          <button class="mode-toggle" :aria-label="t.bodyMode" :aria-pressed="bodyMode" :title="t.bodyMode" @click="bodyMode = !bodyMode; bodyKeyword = ''">
            <FileText :size="14" aria-hidden="true"/><span>{{ t.bodyMode }}</span>
          </button>
        </div>
        <div v-if="bodyMode" class="body-submit-row">
          <small class="body-hint-inline">{{ t.bodyHint }}</small>
          <button class="primary compact-submit" :disabled="!canSearchBody" @click="submitBodySearch">{{ t.bodySubmit }}</button>
        </div>
        <div class="filter-pair">
          <DeckSelect
            v-model="filter.instance"
            :label="t.instances"
            :options="[{ value: null, label: t.instances }, ...agents.map(a => ({ value: a.id, label: `${a.name} · ${a.root}`, title: `${a.name} · ${a.root}` }))]"
          />
          <DeckSelect
            v-model="filter.source"
            :label="ui.t.source"
            :title="filter.source ? t[filter.source] : t.ordinary"
            :options="[{ value: null, label: t.ordinary }, ...(['User','Custom','Builtin'] as const).map(s => ({ value: s, label: t[s] }))]"
          />
        </div>
        <div class="filter-bar">
          <button :aria-pressed="filter.favorite" @click="filter.favorite = !filter.favorite"><Star :size="14" aria-hidden="true"/><span>{{ t.favorite }}</span></button>
          <button :aria-pressed="filter.authored" @click="filter.authored = !filter.authored"><Tag :size="14" aria-hidden="true"/><span>{{ t.authored }}</span></button>
          <details class="skill-extra">
            <summary>{{ ui.t.layout.menu }}</summary>
            <div class="grid gap-2">
              <div class="filter-pair">
                <button @click="skillInventory = 'Plugin'">{{ ui.t.pluginSkills }}</button>
                <button @click="skillInventory = 'Project'">{{ ui.t.projectSkills }}</button>
              </div>
              <form class="flex flex-wrap gap-2" @submit.prevent="discover('register')">
                <DeckSelect
                  v-model="client"
                  trigger-class="w-full"
                  :label="ui.t.registrationClient"
                  :options="clients.map(option => ({ value: option, label: ui.t[`client${option}`] }))"
                />
                <label class="min-w-0 flex-1"><input v-model.trim="root" required
                  :aria-label="ui.t.registrationRoot" :placeholder="ui.t.registrationRoot"></label>
                <ChooseDirectory @selected="root = $event"/>
                <button type="submit">{{ t.register }}</button>
              </form>
            </div>
          </details>
        </div>
      </fieldset>
      <p v-if="busy" role="status" class="p-3">{{ t.busy }}</p>
      <p v-if="error" role="alert" class="p-4">{{ ui.t[error.kind] }} · {{ error.context }}</p>
      <div v-else-if="bodyMode" class="body-status" role="status">
        <p v-if="bodyLoading">{{ t.bodyLoading }}</p>
        <template v-else-if="bodyStatus">
          <p><strong>{{ bodyKeyword }}</strong> · {{ t.bodyStatus(bodyStatus.checked, bodyStatus.skipped) }}</p>
          <p v-if="!groups.length">{{ t.bodyEmpty }}</p>
        </template>
      </div>
      <div v-else-if="!busy && !groups.length" class="empty-list">
        <p>{{ ui.t.empty }}</p>
      </div>
      <button v-for="g in groups" :key="g.ids[0]" class="resource catalog-row" :disabled="busy"
        :aria-pressed="!!selected && g.ids.includes(selected)" @click="select(g.ids[0])">
        <strong :title="g.name">{{ g.name }}</strong>
        <span :title="g.description">{{ g.description }}</span>
        <small class="row-meta">
          <span v-if="g.status !== 'Normal'" class="status-flag" :title="t[g.status]">{{ t[g.status] }}</span>
          <span v-if="g.ids.length > 1" class="copy-count" :title="t.copies">{{ g.ids.length }}</span>
          <ClientIcon v-for="c in g.clients" :key="c" :client="c" :label="ui.t[`client${c}`]"/>
        </small>
        <span v-if="g.excerpt" class="body-excerpt">{{ g.excerpt.before }}<mark>{{ g.excerpt.matched }}</mark>{{ g.excerpt.after }}</span>
      </button>
      <div v-if="filter.offset || next !== null" class="pager">
        <button v-if="filter.offset" :disabled="busy || bodyLoading" @click="load(filter.offset - 50)">{{ t.back }}</button>
        <button v-if="next !== null" :disabled="busy" @click="load(next)">{{ bodyMode ? t.bodyNext : t.more }}</button>
      </div>
    </template>
    <template #detail>
      <p v-if="nativeSuccess" class="notice ok" role="status">{{ ui.t.libraryUi.success }}</p>
      <p v-if="writeSuccess" class="notice ok" role="status">{{ ui.t[writeSuccess.kind](writeSuccess.id) }}</p>
      <SkillComparison v-if="current && comparing" :title="current.summary.name"
        :initial-key="current.summary.id" :loading="compareBusy" :copy-error="copyError"
        :copies="comparisonCopies"
        @close="closeComparison" @details="select"/>
      <article v-else-if="current" class="resource-detail">
        <div class="detail-hero">
          <div class="resource-heading">
            <h1>{{ current.summary.name }}</h1>
            <div class="resource-tools">
              <button :disabled="busy || editing || !!pendingToggle || !!pendingNative" @click="openComparison"><GitCompare :size="14" aria-hidden="true"/>{{ ui.t.compareCopies }}</button>
              <button class="primary" v-if="!builtin && current.summary.version !== null && !editing" :disabled="busy || !!pendingToggle || !!pendingNative"
                @click="startEdit"><Pencil :size="14" aria-hidden="true"/>{{ ui.t.skillEdit }}</button>
            </div>
          </div>
          <p v-if="current.summary.description" class="detail-desc">{{ current.summary.description }}</p>
          <div class="resource-context">
            <div class="resource-facts">
              <span v-if="current.summary.status !== 'Normal'" class="issue">{{ t[current.summary.status] }}</span>
              <small>{{ t.snapshot }}</small>
              <small v-if="desktop.state?.scan_failure" class="issue">{{ ui.locale === 'zh' ? '扫描失败，快照可能已过期' : 'Scan failed. Snapshot may be outdated.' }}</small>
            </div>
            <div class="pref-group">
              <button v-for="k in (['favorite','authored'] as const)" :key="k" :disabled="busy || editing || !!pendingToggle || !!pendingNative"
                :aria-pressed="current.summary[k]" @click="toggle(k)"><component :is="k === 'favorite' ? Star : Tag" :size="14" aria-hidden="true"/>{{ t[k] }}</button>
            </div>
          </div>
        </div>
        <template v-for="group in groups" :key="group.ids[0]">
          <div v-if="group.copy_clients && group.ids.includes(current.summary.id)" class="copy-switcher">
            <small>{{ t.copies }}</small>
            <div class="segmented">
              <button v-for="(id, i) in group.ids" :key="id" :aria-pressed="id === selected" :disabled="busy" @click="select(id)">
                {{ i + 1 }} · {{ group.copy_clients[id].map(c => ui.t[`client${c}`]).join(' / ') }}
              </button>
            </div>
          </div>
        </template>
        <p v-if="writeError" role="alert" class="notice err">{{ operationError(ui.t, writeError) }}</p>
        <p v-if="nativeError" role="alert" class="notice err">{{ libraryError(ui.t, nativeError) }}</p>
        <p v-if="builtin" class="notice info">{{ ui.t.skillBuiltinReadOnly }}</p>
        <section v-if="editing" class="editor">
          <p>{{ ui.t.skillDraftHelp }}</p>
          <label class="editor-field">
            <span>{{ ui.t.skillDraft }}</span>
            <textarea v-model="draft" rows="10" :disabled="busy || confirmSave"/>
          </label>
          <template v-if="confirmSave">
            <p>{{ ui.t.skillSaveImpact }}</p><code>{{ current.summary.path }}</code>
            <div class="heading-line">
              <button class="primary" :disabled="busy" @click="saveDraft(current.summary)">{{ ui.t.skillConfirmSave }}</button>
              <button :disabled="busy" @click="confirmSave = false">{{ ui.t.cancel }}</button>
            </div>
          </template>
          <div v-else class="heading-line">
            <button class="primary" :disabled="busy || !draft.trim()" @click="confirmSave = true">{{ ui.t.skillReviewSave }}</button>
            <button :disabled="busy" @click="resetWrite">{{ ui.t.cancel }}</button>
          </div>
        </section>
        <section class="resource-block">
          <h2 class="resource-subhead">{{ ui.t.layout.links }} <small>{{ current.bindings.length }}</small></h2>
          <p v-if="!current.bindings.length" class="no-links">{{ t.noLinks }}</p>
          <div v-else class="binding-list">
          <section v-for="b in current.bindings" :key="b.id" class="binding">
            <div class="binding-heading">
              <ClientIcon :client="agentFor(b)?.client" :label="instanceLabel(b.instance_id)"/>
              <strong :title="agentFor(b)?.name ?? b.instance_id">{{ agentFor(b)?.name ?? instanceLabel(b.instance_id) }}</strong>
              <span class="binding-origin">{{ b.management === 'Managed' ? ui.t.managed : t[b.source] }}</span>
              <span class="resource-status" :class="{ enabled: b.state === 'Enabled' }">{{ t[b.state] }}</span>
            </div>
            <p v-if="pendingNative?.binding.id === b.id || pendingToggle?.id === b.id" class="path-full">{{ b.target }}</p>
            <details v-else-if="bindingLabels.get(b.target) !== b.target" class="binding-path">
              <summary class="path-label" :title="b.target">{{ bindingLabels.get(b.target) }}</summary>
              <code>{{ b.target }}</code>
            </details>
            <p v-else class="binding-path path-label" :title="b.target">{{ b.target }}</p>
            <div class="binding-actions">
              <button v-if="pendingToggle?.id !== b.id" :disabled="busy || editing || !!pendingToggle || !!pendingNative || !!toggleReason(b)"
                @click="requestToggle(b)">{{ b.state === 'Enabled' ? ui.t.skillDisable : ui.t.skillEnable }}</button>
              <template v-else>
                <div class="confirm-box">
                  <p>{{ ui.t.skillToggleBackup }}</p>
                  <p>{{ ui.t.native }} · {{ agentFor(b)?.name }} · {{ b.instance_id }}</p>
                  <div class="heading-line">
                    <button class="primary" :disabled="busy" @click="commitToggle(b)">{{ ui.t.skillConfirmToggle }}</button>
                    <button :disabled="busy" @click="resetWrite">{{ ui.t.cancel }}</button>
                  </div>
                </div>
              </template>
              <span v-if="toggleReason(b)" class="toggle-hint">{{ toggleReason(b) }}</span>
              <div v-if="nativeDirectory(b)" class="native-actions">
                <template v-if="pendingNative?.binding.id === b.id">
                  <div class="confirm-box">
                    <p>{{ pendingNative.kind === 'convert' ? ui.t.libraryUi.convertImpact : ui.t.libraryUi.trashImpact }}</p>
                    <div class="heading-line">
                      <button :class="pendingNative.kind === 'trash' ? 'destructive' : 'primary'" :disabled="busy" @click="nativeAction(b, pendingNative.kind)">
                        {{ pendingNative.kind === 'convert' ? ui.t.libraryUi.convert : ui.t.libraryUi.trash }}
                      </button>
                      <button :disabled="busy" @click="resetWrite">{{ ui.t.cancel }}</button>
                    </div>
                  </div>
                </template>
                <details v-else class="binding-menu">
                  <summary>{{ ui.t.layout.menu }}</summary>
                  <div class="heading-line menu-items">
                    <button :disabled="busy || editing || !!pendingToggle || !!pendingNative" @click="nativeAction(b, 'import')">
                      {{ ui.t.libraryUi.import }}
                    </button>
                    <button :disabled="busy || editing || !!pendingToggle || !!pendingNative" @click="openNativeConfirm(b, 'convert')">
                      {{ ui.t.libraryUi.convert }}
                    </button>
                    <button :disabled="busy || editing || !!pendingToggle || !!pendingNative" class="destructive" @click="openNativeConfirm(b, 'trash')">
                      {{ ui.t.libraryUi.trash }}
                    </button>
                  </div>
                </details>
              </div>
            </div>
          </section>
          </div>
        </section>
        <SkillPreview v-if="current.summary.version && !editing" :key="current.summary.id + current.summary.version"
          :id="current.summary.id" :version="current.summary.version"/>
        <details class="file-info" :key="current.summary.id">
          <summary>{{ ui.t.layout.technical }} · SKILL.md</summary>
          <dl>
            <dt>{{ ui.t.path }}</dt><dd><code>{{ current.summary.path }}</code></dd>
            <dt>{{ ui.t.inventoryOwner }}</dt><dd>{{ ui.t.inventoryUnknownOwner }}</dd>
            <dt>SKILL.md</dt><dd>{{ t[current.summary.status] }}</dd>
            <template v-if="current.summary.version"><dt>SHA-256</dt><dd><code>{{ current.summary.version }}</code></dd></template>
          </dl>
        </details>
      </article>
      <div v-else-if="!busy" class="empty-list detail-empty">
        <p>{{ ui.t.layout.inventoryHint }}</p>
      </div>
    </template>
  </SplitView>
</template>

<style scoped>
.subview-bar { display: flex; align-items: center; padding: 6px var(--s-3); border-bottom: 1px solid var(--line); background: var(--panel) }
.scan-actions { display: flex; align-items: center; border-radius:var(--r-sm); background:var(--hover) }
.scan-actions summary { display: grid; place-items: center; width: 26px; height: 28px; padding: 0; list-style: none }
.scan-actions summary:hover, .scan-actions details[open] summary { border-radius: var(--r-xs); background: var(--hover) }
.compact-tool { min-height: 28px; padding: 2px 6px; font-size: var(--small) }
.list-head :is(button,summary) { white-space: nowrap }
.list-head :is(.compact-tool,.add-skill) span { font-size: inherit; color: inherit }

/* Compact 3-row filter stack */
.search-row { display: flex; align-items: center; gap: 6px; min-width: 0 }
.search-box { flex: 1; min-width: 0 }
.mode-toggle {
  flex: none;
  min-height: 30px;
  padding: 0 8px;
  font-size: var(--small);
  white-space: nowrap;
  color: var(--quiet);
}
.mode-toggle[aria-pressed=true] {
  color: var(--accent);
  border-color: var(--active-line);
  background: var(--active);
}
.body-submit-row { display: flex; align-items: center; gap: 8px; justify-content: space-between }
.body-hint-inline { font-size: var(--small); color: var(--quiet); line-height: 1.35 }
.compact-submit { flex: none; min-height: 26px; padding: 2px 10px; font-size: var(--small) }

.skill-extra .filter-pair button { padding-inline: 4px; overflow-wrap: anywhere }
.skill-extra[open] { padding: 0 var(--s-1) var(--s-2) }
.skill-extra form label { flex-basis: 100% }
/* Resource list rows */
.body-status { padding: var(--s-2) var(--s-3); font-size: var(--small); color: var(--quiet); border-bottom: 1px solid var(--line) }
.body-status strong { color: var(--ink) }
.empty-list { display: grid; justify-items: center; gap: var(--s-2); padding: var(--s-7) var(--s-4); color: var(--quiet); font-size: var(--meta) }
.detail-empty { padding-top: 20vh }
.resource.row-meta, .row-meta { gap: 4px; white-space: nowrap; max-width: 156px }
.status-flag { color: var(--warn); font-size: var(--small); font-weight: 500; padding: 0 5px; border-radius: var(--r-xs); background: var(--warn-soft); line-height: 1.5; max-width: 108px; overflow: hidden; text-overflow: ellipsis }
.copy-count {
  min-width: 18px;
  height: 18px;
  padding: 0 5px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--r-xs);
  background: var(--hover);
  color: var(--quiet);
  font-size: var(--small);
  font-variant-numeric: tabular-nums;
}
.catalog-row > .body-excerpt { grid-row: 3; grid-column: 1 / -1; white-space: pre-line; overflow-wrap: anywhere; font-size: var(--small); color: var(--quiet); margin-top: 2px }
.body-excerpt mark { background: var(--active); color: var(--accent); font-weight: 600; border-radius: var(--r-bar); padding: 0 2px }
.pager { display: flex; gap: 6px; padding: var(--s-2) var(--s-3); border-top: 1px solid var(--line) }

/* Both menus are anchored to the list header, including at the divider's lower limit. */
.add-skill summary {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 28px;
  padding: 0 8px;
  border: 1px solid var(--line-strong);
  border-radius: var(--r-sm);
  background: var(--surface);
  color: var(--ink);
  font-size: var(--meta);
  font-weight: 550;
  list-style: none;
}
.add-skill summary:hover, .add-skill[open] summary { background: var(--hover) }
.add-menu {
  margin: 0;
  position: absolute;
  right: 8px;
  top: calc(100% - 4px);
  z-index: 10;
  display: grid;
  gap: 2px;
  width: min(202px, 100cqi - 16px);
  padding: var(--s-1);
  background: var(--elevated);
  border: 1px solid var(--line-strong);
  border-radius: var(--r-md);
  box-shadow: var(--shadow-popover);
}
.add-menu button { justify-content: flex-start; border-color: transparent; background: transparent; white-space: normal; text-align: left }
.add-menu button:hover { background: var(--hover) }

.notice { margin: var(--s-2) 0; padding: var(--s-2) var(--s-3); border-radius: var(--r-sm); font-size: var(--meta) }
.notice.ok { background: var(--positive); color: var(--signal); margin-inline: var(--s-5) }
.notice.err { background: var(--danger-soft); color: var(--danger) }
.notice.info { background: var(--panel); color: var(--quiet) }

.detail-hero { padding-bottom: var(--s-4); border-bottom: 1px solid var(--line) }
.detail-desc { margin: 8px 0 0; font-size: var(--body); line-height: 1.6; color: var(--quiet); max-width: 78ch }
.copy-switcher { display: flex; align-items: center; gap: var(--s-2); flex-wrap:wrap; padding-top: var(--s-3) }
.copy-switcher .segmented { flex-wrap:wrap; min-width:0 }
.copy-switcher .segmented button { white-space:normal; overflow-wrap:anywhere }
.copy-switcher small { color: var(--quiet); font-size: var(--small) }

.editor { display: grid; gap: var(--s-2); margin-block: var(--s-3); padding: var(--s-3); background: var(--panel); border-radius: var(--r-md) }
.editor-field { display: grid; gap: 6px; font-size: var(--small); color: var(--quiet) }
.editor textarea { width: 100%; padding: var(--s-2) var(--s-3); border: 1px solid var(--line-strong); border-radius: var(--r-sm); color: var(--ink); background: var(--surface); font: var(--meta)/1.5 Consolas, monospace }

/* Client associations */
.no-links { font-size:var(--meta); margin:0 }
.binding-list { display: grid; grid-template-columns: minmax(0, 1fr) }
.binding { padding: 10px 0; border-bottom: 1px solid var(--line) }
.binding:last-child { border-bottom: 0; padding-bottom: 0 }
.binding-heading { display: flex; align-items: center; flex-wrap: wrap; gap: 8px }
.binding-heading strong { font-size: var(--meta); font-weight: 600; color: var(--ink) }
.binding-origin { font-size: var(--small); color: var(--quiet) }
.binding-path summary { display: list-item; list-style-position: inside; padding: 3px 0 }
.binding-path code { display: block; user-select: all; margin: 0 0 8px }
.binding .resource-status { margin-inline-start:6px }
.binding .path-label, .binding .path-full { font-family: Consolas, monospace; font-size: var(--small); color: var(--quiet); margin: 2px 0; white-space:normal; overflow-wrap:anywhere }
.binding .path-full { color:var(--ink); user-select:all }
.binding-actions { display: flex; align-items: center; flex-wrap: wrap; gap: var(--s-2) }
.binding-actions > button { min-height:26px; padding: 3px 9px; font-size:var(--small) }
.toggle-hint { flex: 1 1 148px; font-size: var(--small); color: var(--quiet) }
.native-actions { display: contents }
.confirm-box { flex-basis: 100%; padding: var(--s-2) var(--s-3); border-radius: var(--r-sm); background: var(--panel); display: grid; gap: 6px; font-size: var(--small) }
.confirm-box p { margin: 0; color: var(--ink) }
.binding-menu { margin-inline-start: auto }
.binding-menu summary { padding: 4px 8px; font-size: var(--small); border-radius: var(--r-sm) }
.binding-menu summary:hover { background: var(--hover) }
.menu-items { margin-top: 6px }

@container (min-width: 281px) and (max-width: 339px) {
  .list-head:lang(en) .compact-tool svg { display:none }
  .list-head:lang(en) .compact-tool { padding-inline:3px }
  .list-head:lang(en) .add-skill summary { padding-inline:4px }
}
@container (min-width: 540px) {
  .binding:not(:has(.confirm-box,.binding-menu[open])) {
    display:grid; grid-template-columns:minmax(0,1fr) auto; align-items:center; gap:0 18px;
  }
  .binding-heading { grid-area:1 / 1 }
  .binding-path { grid-area:2 / 1 }
  .binding:not(:has(.binding-menu[open])) .binding-actions:not(:has(.confirm-box)) { grid-area:1 / 2 / 3; justify-content:flex-end; max-width:230px }
  .binding-actions .toggle-hint { order:1; flex:1 0 100%; text-align:end }
  .binding-menu { margin-inline-start:0 }
}
@container (max-width: 280px) {
  .compact-tool span, .mode-toggle span { display:none }
}
@container (max-width: 225px) {
  .list-head .add-skill span { display:none }
  .list-head :is(.compact-tool, .scan-actions .list-refresh, .add-skill summary, .scan-actions summary) {
    width: 24px; min-width:24px; padding-inline:0;
  }
  .list-head h1 { font-size: var(--body) }
}
</style>
