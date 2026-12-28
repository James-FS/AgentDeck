<script setup lang="ts">
import ChooseDirectory from '../../shared/ChooseDirectory.vue'
import SkillPreview from './SkillPreview.vue'
import ClientIcon from '../../shared/ClientIcon.vue'
import { computed, onBeforeUnmount, reactive, ref, watch } from 'vue'
import { commands, type Agent, type Detail_Serialize, type Filter_Deserialize,
  type Group, type SkillBodyExcerpt, type Failure, type Client, type Binding, type Error_Serialize, type LibraryError } from '../../generated/bindings'
import { savedText, usePreferences } from '../../app/preferences'
import { libraryError, operationError } from '../../app/translations'
import { Archive, BookOpen, FileText, GitCompare, Pencil, Plus, RefreshCw, Search, Star, Tag, X } from 'lucide-vue-next'
import { instanceLabel, shortPath } from '../../shared/display'
import SplitView from '../../shared/SplitView.vue'
import { protectDraft, useDesktop } from '../../app/desktop'
import Inventory from './Inventory.vue'
import Library from './Library.vue'
import SkillComparison from './SkillComparison.vue'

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
    snapshot: '只读扫描快照 · 用户范围 · 未验证实际加载', busy: '正在扫描…',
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
    snapshot: 'Read-only snapshot · User scope · Loading unverified', busy: 'Scanning…',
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
const selected = ref<string | null>(localStorage.getItem('codex.selected'))
const clients = ['Codex', 'ClaudeCode', 'DeepSeekHarness'] as const satisfies readonly Client[]
const client = ref<Client>('Codex')
const root = ref('')
const error = ref<Failure>()
const busy = ref(false)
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
watch(() => [props.target, props.binding, props.library, props.project], (_, old) => {
  if (props.library !== undefined) skillInventory.value = 'Library'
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
  <div v-if="skillInventory" class="flex h-full min-h-0 flex-col">
    <div class="p-2"><button class="toolbar-button" @click="leaveInventory">{{ ui.t.skillSnapshot }}</button></div>
    <div class="min-h-0 flex-1">
      <Library v-if="skillInventory === 'Library'" :agents="agents" @registered="agents = $event" :target="props.library" :add-task="addTask" :distribution="props.distribution"/>
      <Inventory v-else :key="skillInventory" page="skills" :skill-origin="skillInventory" :binding="props.binding" :project="props.project"/>
    </div>
  </div>
  <SplitView v-else>
    <template #list>
      <header><h1>{{ ui.t.skills }}</h1><button class="maintenance-link" :disabled="busy || dirty" @click="discover('rebuild')">{{ busy ? t.busy : t.rebuild }}</button></header>
      <fieldset class="filters" :disabled="busy || dirty">
        <label class="flex items-center gap-2"><Search :size="14" aria-hidden="true"/>
          <input v-model="filter.keyword" :placeholder="bodyMode ? t.bodyMode : ui.t.search" :aria-label="bodyMode ? t.bodyMode : ui.t.search"
            @keyup.enter="submitBodySearch">
          <button v-if="filter.keyword" class="clear-search" :aria-label="ui.t.clear" @click="clearSearch"><X :size="14"/></button>
        </label>
        <div class="skill-tools">
          <button :aria-pressed="bodyMode" @click="bodyMode = !bodyMode; bodyKeyword = ''"><FileText :size="14" aria-hidden="true"/>{{ t.bodyMode }}</button>
          <button v-if="bodyMode" :disabled="!canSearchBody" @click="submitBodySearch">{{ t.bodySubmit }}</button>
        </div>
        <div class="skill-tools">
          <button @click="skillInventory = 'Library'"><Archive :size="14"/>{{ ui.t.libraryUi.title }}</button>
          <button @click="discover('refresh')"><RefreshCw :size="14"/>{{ t.refresh }}</button>
        </div>
        <div class="skill-tools skill-selects">
          <select v-model="filter.instance" :aria-label="t.instances">
            <option :value="null">{{ t.instances }}</option>
            <option v-for="a in agents" :key="a.id" :value="a.id">{{ a.name }} · {{ a.root }}</option>
          </select>
          <select v-model="filter.source" :title="filter.source ? t[filter.source] : t.ordinary" :aria-label="ui.t.source">
            <option :value="null">{{ t.ordinary }}</option>
            <option v-for="s in (['User','Custom','Builtin'] as const)" :key="s" :value="s">{{ t[s] }}</option>
          </select>
        </div>
        <div class="skill-tools">
          <button :aria-pressed="filter.favorite" @click="filter.favorite = !filter.favorite"><Star :size="14"/>{{ t.favorite }}</button>
          <button :aria-pressed="filter.authored" @click="filter.authored = !filter.authored"><Tag :size="14"/>{{ t.authored }}</button>
        </div>
        <details class="skill-extra">
          <summary>{{ ui.t.layout.filters }} · {{ t.register }}</summary>
          <div class="grid gap-2">
            <button @click="skillInventory = 'Plugin'">{{ ui.t.pluginSkills }}</button>
            <button @click="skillInventory = 'Project'">{{ ui.t.projectSkills }}</button>
            <form class="flex flex-wrap gap-2" @submit.prevent="discover('register')">
              <select v-model="client" class="w-full" :aria-label="ui.t.registrationClient">
                <option v-for="option in clients" :key="option" :value="option">{{ ui.t[`client${option}`] }}</option>
              </select>
              <label class="min-w-0 flex-1"><input v-model.trim="root" required
                :aria-label="ui.t.registrationRoot" :placeholder="ui.t.registrationRoot"></label>
              <ChooseDirectory @selected="root = $event"/>
              <button type="submit">{{ t.register }}</button>
            </form>

          </div>
        </details>
      </fieldset>
      <p v-if="error" role="alert" class="p-4">{{ ui.t[error.kind] }} · {{ error.context }}</p>
      <div v-else-if="bodyMode" class="p-3 text-sm" role="status">
        <p v-if="bodyLoading">{{ t.bodyLoading }}</p>
        <template v-else-if="bodyStatus">
          <p><strong>{{ bodyKeyword }}</strong> · {{ t.bodyStatus(bodyStatus.checked, bodyStatus.skipped) }}</p>
          <p v-if="!groups.length">{{ t.bodyEmpty }}</p>
        </template>
        <p v-else>{{ t.bodyHint }}</p>
      </div>
      <p v-else-if="!busy && !groups.length" class="p-4">{{ ui.t.empty }}</p>
      <button v-for="g in groups" :key="g.ids[0]" class="resource catalog-row" :disabled="busy"
        :aria-pressed="!!selected && g.ids.includes(selected)" @click="select(g.ids[0])">
        <BookOpen :size="16" aria-hidden="true"/><strong :title="g.name">{{ g.name }}</strong><span :title="g.description">{{ g.description }}</span>
        <small class="flex items-center gap-1">
          <span v-if="g.status !== 'Normal' || g.ids.length > 1">{{ t[g.status] }} · {{ g.ids.length }}</span>
          <ClientIcon v-for="client in g.clients" :key="client" :client="client" :label="ui.t[`client${client}`]"/>
        </small>
        <span v-if="g.excerpt" class="body-excerpt">{{ g.excerpt.before }}<mark>{{ g.excerpt.matched }}</mark>{{ g.excerpt.after }}</span>
      </button>
      <button v-if="filter.offset" :disabled="busy || bodyLoading" @click="load(filter.offset - 50)">{{ t.back }}</button>
      <button v-if="next !== null" :disabled="busy" @click="load(next)">{{ bodyMode ? t.bodyNext : t.more }}</button>
    </template>
    <template #detail>
      <header class="detail-title">
        <span class="detail-label"><FileText :size="16" aria-hidden="true"/>{{ ui.t.detail }}</span>
        <details v-if="!busy && !dirty && !editing" class="add-skill">
          <summary><Plus :size="14"/>{{ ui.t.layout.add }}</summary>
          <div>
            <button @click="addResource('create')">{{ ui.t.libraryUi.create }}</button>
            <button @click="addResource('copy')">{{ ui.t.layout.folder }}</button>
          </div>
        </details>
      </header>
      <p v-if="nativeSuccess" class="p-4" role="status">{{ ui.t.libraryUi.success }}</p>
      <p v-if="writeSuccess" class="p-4" role="status">{{ ui.t[writeSuccess.kind](writeSuccess.id) }}</p>
      <SkillComparison v-if="current && comparing" :title="current.summary.name"
        :initial-key="current.summary.id" :loading="compareBusy" :copy-error="copyError"
        :copies="comparisonCopies"
        @close="closeComparison" @details="select"/>
      <article v-else-if="current" class="resource-detail">
        <small class="snapshot">{{ t.snapshot }}</small>
        <h1 class="mt-2">{{ current.summary.name }}</h1>
        <p>{{ current.summary.description }}</p>
        <div class="heading-line resource-tools">
          <button class="primary" v-if="!builtin && current.summary.version !== null && !editing" :disabled="busy || !!pendingToggle || !!pendingNative"
            @click="startEdit"><Pencil :size="14" aria-hidden="true"/>{{ ui.t.skillEdit }}</button>
          <button :disabled="busy || editing || !!pendingToggle || !!pendingNative" @click="openComparison"><GitCompare :size="14" aria-hidden="true"/>{{ ui.t.compareCopies }}</button>
          <div class="flex gap-2">
            <button v-for="k in (['favorite','authored'] as const)" :key="k" :disabled="busy || editing || !!pendingToggle || !!pendingNative"
              :aria-pressed="current.summary[k]" @click="toggle(k)"><component :is="k === 'favorite' ? Star : Tag" :size="14" aria-hidden="true"/>{{ t[k] }}</button>
          </div>
        </div>
        <SkillPreview v-if="current.summary.version && !editing" :key="current.summary.id + current.summary.version"
          :id="current.summary.id" :version="current.summary.version"/>
        <details class="file-info">
          <summary>{{ ui.t.layout.technical }} · SKILL.md</summary>
          <dl>
            <dt>{{ ui.t.path }}</dt><dd>{{ current.summary.path }}</dd>
            <dt>{{ ui.t.inventoryOwner }}</dt><dd>{{ ui.t.inventoryUnknownOwner }}</dd>
            <dt>SKILL.md</dt><dd>{{ t[current.summary.status] }}</dd>
            <template v-if="current.summary.version"><dt>SHA-256</dt><dd>{{ current.summary.version }}</dd></template>
          </dl>
        </details>
        <p v-if="writeError" role="alert">{{ operationError(ui.t, writeError) }}</p>
        <p v-if="nativeError" role="alert">{{ libraryError(ui.t, nativeError) }}</p>
        <p v-if="builtin">{{ ui.t.skillBuiltinReadOnly }}</p>
        <section v-if="editing" class="editor">
          <p>{{ ui.t.skillDraftHelp }}</p>
          <label class="editor">
            {{ ui.t.skillDraft }}
            <textarea v-model="draft" rows="10" :disabled="busy || confirmSave"/>
          </label>
          <template v-if="confirmSave">
            <p>{{ ui.t.skillSaveImpact }}</p><code>{{ current.summary.path }}</code>
            <button :disabled="busy" @click="saveDraft(current.summary)">{{ ui.t.skillConfirmSave }}</button>
            <button :disabled="busy" @click="confirmSave = false">{{ ui.t.cancel }}</button>
          </template>
          <template v-else>
            <button :disabled="busy || !draft.trim()" @click="confirmSave = true">{{ ui.t.skillReviewSave }}</button>
            <button :disabled="busy" @click="resetWrite">{{ ui.t.cancel }}</button>
          </template>
        </section>
        <template v-for="group in groups" :key="group.ids[0]">
          <div v-if="group.ids.length > 1 && group.ids.includes(current.summary.id)" class="flex gap-2">
            {{ t.copies }}
            <button v-for="(id,i) in group.ids" :key="id" :aria-pressed="id === selected" :disabled="busy" @click="select(id)">{{ i+1 }}</button>
          </div>
        </template>
        <h2 class="links-title">{{ ui.t.layout.links }} <small>{{ current.bindings.length }}</small></h2>
        <section v-for="b in current.bindings" :key="b.id" class="binding">
          <div class="binding-heading">
            <ClientIcon :client="agentFor(b)?.client" :label="instanceLabel(b.instance_id)"/>
            <strong :title="agentFor(b)?.name">{{ agentFor(b)?.discovery === 'DefaultHome' ? instanceLabel(b.instance_id) : agentFor(b)?.name }}</strong>
            <span>{{ b.management === 'Managed' ? ui.t.managed : t[b.source] }}</span>
            <span class="binding-state" :class="{ enabled: b.state === 'Enabled' }">{{ t[b.state] }}</span>
          </div>
          <p v-if="pendingNative?.binding.id === b.id || pendingToggle?.id === b.id">{{ b.target }}</p>
          <p v-else class="path-label" :title="b.target">{{ shortPath(b.target) }}</p>
          <p v-if="toggleReason(b)">{{ toggleReason(b) }}</p>
          <button v-if="pendingToggle?.id !== b.id" :disabled="busy || editing || !!pendingToggle || !!pendingNative || !!toggleReason(b)"
            @click="requestToggle(b)">{{ b.state === 'Enabled' ? ui.t.skillDisable : ui.t.skillEnable }}</button>
          <template v-else>
            <p>{{ ui.t.skillToggleBackup }}</p>
            <p>{{ ui.t.native }} · {{ agentFor(b)?.name }} · {{ b.instance_id }}</p>
            <button :disabled="busy" @click="commitToggle(b)">{{ ui.t.skillConfirmToggle }}</button>
            <button :disabled="busy" @click="resetWrite">{{ ui.t.cancel }}</button>
          </template>
          <div v-if="nativeDirectory(b)" class="native-actions">
            <template v-if="pendingNative?.binding.id === b.id">
              <p>{{ pendingNative.kind === 'convert' ? ui.t.libraryUi.convertImpact : ui.t.libraryUi.trashImpact }}</p>
              <button :disabled="busy" @click="nativeAction(b, pendingNative.kind)">
                {{ pendingNative.kind === 'convert' ? ui.t.libraryUi.convert : ui.t.libraryUi.trash }}
              </button>
              <button :disabled="busy" @click="resetWrite">{{ ui.t.cancel }}</button>
            </template>
            <details v-else>
              <summary>{{ ui.t.layout.menu }}</summary>
              <div class="heading-line">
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
        </section>
      </article>
    </template>
  </SplitView>
</template>

<style scoped>

button[aria-pressed=true] { color: var(--accent); background: var(--hover) }
article { overflow-wrap: anywhere }
.native-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-block: 8px; }
.native-actions p { flex-basis: 100%; }
.editor { display: grid; gap: 8px; margin-block: 8px; }
textarea { width: 100%; padding: 8px; border: 1px solid var(--line); color: var(--ink); background: var(--surface); font-family: monospace; }
.detail-title { justify-content:space-between }
.add-skill { position:relative }
.add-skill summary { display:flex; align-items:center; gap:4px; padding:6px 12px; border-radius:6px; background:var(--solid); color:var(--on-solid) }
.add-skill div { position:absolute; right:0; top:calc(100% + 4px); display:grid; gap:4px; min-width:168px; background:var(--surface); padding:8px; border:1px solid var(--line); border-radius:8px }
.skill-tools { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:6px }
.skill-selects { grid-template-columns:minmax(0,9fr) minmax(0,11fr) }
.skill-tools select { width:100%; text-overflow:ellipsis }
.skill-tools button[aria-pressed=true] { background:var(--active); border-color:var(--accent) }
.skill-extra summary { padding:0 }
.catalog-row > .body-excerpt { grid-row:3; grid-column-end:-1; white-space:pre-line; overflow-wrap:anywhere }
.body-excerpt mark { background:var(--active); color:var(--accent); font-weight:650 }
.detail-label,.binding-heading { display:flex; align-items:center; flex-wrap:wrap; gap:8px }
.detail-label { font:inherit; color:inherit }
.links-title { display:flex; gap:8px; align-items:center }
.links-title small { font-weight:500 }
.binding-heading span { font-size:var(--meta); color:var(--quiet) }
.binding-state { margin-inline-start:auto; display:inline-flex; align-items:center; gap:6px }
.binding-state::before { content:""; width:6px; height:6px; background:currentColor; border-radius:50% }
.binding-state.enabled { color:var(--accent) }
.binding .path-label { font-family:Consolas,monospace; font-size:var(--small); margin:6px 0 12px }
.resource-tools { margin-block:18px }
.resource-tools > div { flex-wrap:wrap }
.file-info { border-bottom:1px solid var(--line); padding:6px 0 }
.file-info dl { border:0; margin:0; padding-block:8px }
.binding { padding:14px 0; border-bottom:1px solid var(--line) }
.binding > span,.binding > p { font-size:var(--meta); color:var(--quiet) }
.binding p { margin:6px 0 }
@container (max-width:230px) { .skill-tools { grid-template-columns:1fr } }
</style>
