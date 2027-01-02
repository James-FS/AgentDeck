<script setup lang="ts">
import { computed, defineAsyncComponent, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { ArrowLeft, ArrowRight, FileText, RefreshCw } from 'lucide-vue-next'
import SearchField from '../../shared/SearchField.vue'
import DeckSelect from '../../shared/DeckSelect.vue'
import { savedText, usePreferences } from '../../app/preferences'
import { distinctPathLabels } from '../../shared/display'
import { commands, type Agent, type DocumentText_Serialize as DocumentText, type InstructionCandidate_Serialize as InstructionCandidate, type InstructionQuery_Deserialize as InstructionQuery, type InstructionScan_Serialize as InstructionScan } from '../../generated/bindings'

const { projectId } = defineProps<{ projectId?: string }>()
const MarkdownPreview = defineAsyncComponent(() => import('../../shared/MarkdownPreview.vue'))
const ui = usePreferences()
const t = computed(() => ui.t.instructionView)
// A user's explicit choice belongs to this scope, not to all projects or clients.
const remembered = savedText(projectId ? `instructions.project.${projectId}.instance` : 'instructions.user.instance')
const instances = ref<Agent[]>([])
const instance = ref('')
const directory = ref('')
const target = ref('')
const search = ref('')
const scope = ref<'All' | InstructionCandidate['scope']>('All')
const showMissing = ref(false)
const scan = ref<InstructionScan>()
const activeQuery = ref<InstructionQuery>()
const selected = ref<InstructionCandidate>()
const document = ref<DocumentText>()
const source = ref(false)
const listing = ref(true)
const listFailed = ref(false)
const loading = ref(false)
const reading = ref(false)
const error = ref('')
const previewError = ref('')
const backButton = ref<HTMLButtonElement>()
const controls = ref<HTMLFormElement>()
let focusOrigin: HTMLButtonElement | undefined
let revision = 0
let previewRevision = 0
let disposed = false
const supports = (agent: Agent) => agent.client === 'Codex' || agent.client === 'ClaudeCode'
const supported = computed(() => instances.value.filter(supports))
const current = computed(() => instances.value.find(item => item.id === instance.value))
const eligible = computed(() => current.value !== undefined && supports(current.value))
const instancePaths = computed(() => distinctPathLabels(instances.value.map(item => item.root), 46, 2))
const instanceOptions = computed(() => instances.value.map(item => ({ value: item.id,
  label: `${item.name} · ${instancePaths.value.get(item.root)!}${supports(item) ? '' : ` · ${t.value.unsupported}`}`,
  title: item.root })))
const candidates = computed(() => scan.value?.candidates ?? [])
const missing = computed(() => candidates.value.filter(candidate => candidate.state === 'Missing').length)
const included = computed(() => candidates.value.filter(candidate => candidate.state === 'Selected' || candidate.state === 'Limited').length)
const pathLabels = computed(() => distinctPathLabels(candidates.value.map(candidate => candidate.path), 38, 2))
const visible = computed(() => candidates.value.filter(candidate =>
  (showMissing.value || candidate.state !== 'Missing') &&
  (scope.value === 'All' || scope.value === candidate.scope) && candidate.path.toLowerCase().includes(search.value.trim().toLowerCase())))
const notes = computed(() => scan.value?.notes.filter(note => note !== 'CodexRuntime' && note !== 'ClaudeRuntime') ?? [])
const overhead = computed(() => {
  const data = scan.value
  if (!data) return
  let startup = 0
  let conditional = 0
  let unknown = 0
  const unresolved = new Set(['OutsideScope', 'PermissionDenied', 'Unreadable', 'Uncertain', 'Unsupported'])
  const onDemand = new Set(['Conditional', 'ConditionMatch', 'ConditionMismatch'])
  for (const candidate of data.candidates) {
    if (candidate.state === 'Selected' || candidate.state === 'Limited') startup += candidate.included_bytes ?? candidate.bytes ?? 0
    else if (onDemand.has(candidate.state)) conditional += candidate.bytes ?? 0
    else if (unresolved.has(candidate.state)) unknown++
  }
  const unresolvedImports = data.references.filter(reference => ['OutsideScope', 'Unsupported', 'Missing', 'DepthLimit'].includes(reference.state)).length
  return { startup, conditional, unknown: unknown + unresolvedImports }
})

function resetDetail() {
  ++previewRevision
  selected.value = undefined
  document.value = undefined
  reading.value = false
  previewError.value = ''
  source.value = false
}

watch([instance, directory, target], () => {
  ++revision
  loading.value = false
  scan.value = undefined
  activeQuery.value = undefined
  error.value = ''
  resetDetail()
}, { flush: 'sync' })

watch(visible, rows => {
  if (selected.value && !rows.includes(selected.value)) resetDetail()
})

watch(instance, () => {
  search.value = ''
  scope.value = 'All'
  showMissing.value = false
  target.value = ''
}, { flush: 'sync' })

async function inspect() {
  if (!eligible.value) return
  const request = ++revision
  const query: InstructionQuery = { instance_id: instance.value, project_id: projectId ?? null, directory: directory.value.trim(), target_file: current.value?.client === 'ClaudeCode' ? target.value.trim() || null : null }
  loading.value = true
  scan.value = undefined
  activeQuery.value = undefined
  resetDetail()
  error.value = ''
  try {
    const result = await commands.inspectInstructions(query)
    if (request !== revision || disposed) return
    if (result.status === 'error') error.value = result.error.kind === 'RestrictedPreview' ? ui.t.documents.previewLimit : ui.t[result.error.kind]
    else {
      activeQuery.value = query
      scan.value = result.data
    }
  } catch {
    if (request === revision && !disposed) error.value = ui.t.ReadFailed
  } finally {
    if (request === revision && !disposed) loading.value = false
  }
}

function chooseInstance(id: string) {
  // Only a user action updates memory. The initial list and selector share this path.
  const fromPicker = !instance.value
  instance.value = id
  remembered.value = id
  if (fromPicker) void nextTick(() => {
    if (!disposed && instance.value === id) controls.value?.querySelector<HTMLElement>('.deck-select-trigger')?.focus()
  })
  void inspect()
}

async function backToFiles() {
  const origin = focusOrigin
  resetDetail()
  await nextTick()
  if (origin?.isConnected) {
    origin.focus({ preventScroll: true })
    origin.scrollIntoView({ block: 'nearest' })
  }
}

async function read(candidate: InstructionCandidate, event: MouseEvent) {
  resetDetail()
  selected.value = candidate
  focusOrigin = event.currentTarget as HTMLButtonElement
  // On compact windows the list yields to the reader; move focus to its return action.
  void nextTick(() => {
    if (!disposed && selected.value === candidate && backButton.value?.getClientRects().length) {
      backButton.value.focus({ preventScroll: true })
      backButton.value.scrollIntoView({ block: 'nearest' })
    }
  })
  if (!candidate.id || !activeQuery.value) return
  const request = previewRevision
  reading.value = true
  try {
    const result = await commands.readInstruction(activeQuery.value, candidate.id)
    if (request !== previewRevision || disposed) return
    if (result.status === 'error') previewError.value = result.error.kind === 'RestrictedPreview' ? ui.t.documents.previewLimit : ui.t[result.error.kind]
    else document.value = result.data
  } catch {
    if (request === previewRevision && !disposed) previewError.value = ui.t.ReadFailed
  } finally {
    if (request === previewRevision && !disposed) reading.value = false
  }
}

async function loadInstances() {
  listing.value = true
  listFailed.value = false
  error.value = ''
  try {
    const result = await commands.listAgents()
    if (disposed) return
    if (result.status === 'error') {
      listFailed.value = true
      error.value = ui.t[result.error.kind]
    } else {
      instances.value = result.data
      const previous = instances.value.find(item => item.id === remembered.value)
      if (previous) instance.value = previous.id
      else if (supported.value.length === 1) instance.value = supported.value[0]!.id
      if (instance.value) void inspect()
    }
  } catch {
    if (!disposed) { listFailed.value = true; error.value = ui.t.ReadFailed }
  } finally {
    if (!disposed) listing.value = false
  }
}

onMounted(loadInstances)
onUnmounted(() => { disposed = true; ++revision; ++previewRevision })
</script>

<template>
  <section :aria-label="ui.t.instructions" class="instructions-view">
    <div v-if="!instance && !listing && !error" class="scope-heading">
      <h2>{{ projectId ? t.projectScope : t.userScope }}</h2>
      <RouterLink v-if="!projectId" class="scope-link" :to="{ name: 'projects' }">{{ t.projectLink }}<ArrowRight :size="14" aria-hidden="true"/></RouterLink>
    </div>
    <form v-else ref="controls" class="instruction-controls" @submit.prevent="inspect">
      <label>{{ projectId ? t.projectScope : t.userScope }} · {{ ui.t.desktop.instance }}
        <DeckSelect
          v-model="instance"
          :label="ui.t.desktop.instance"
          :placeholder="t.chooseInstance"
          :disabled="listing || instances.length === 0"
          required
          :options="instanceOptions"
          @change="chooseInstance"
        />
      </label>
      <label v-if="projectId">{{ t.directory }}<input v-model="directory" :placeholder="t.projectRoot"></label>
      <label v-if="projectId && current?.client === 'ClaudeCode'">{{ t.targetFile }}<input v-model="target" placeholder="src/example.ts"></label>
      <button class="primary" :disabled="!eligible || loading"><RefreshCw :size="14" aria-hidden="true"/>{{ t.inspect }}</button>
      <RouterLink v-if="!projectId" class="scope-link inspect-project" :to="{ name: 'projects' }">{{ t.projectLink }}<ArrowRight :size="14" aria-hidden="true"/></RouterLink>
    </form>
    <div v-if="error" class="error-action"><p role="alert">{{ error }}</p><button v-if="listFailed" type="button" @click="loadInstances">{{ t.retry }}</button></div>
    <p v-if="listing || loading" class="loading-line" role="status">{{ ui.t.desktop.loading }}</p>
    <div v-else-if="!scan && !error && !instance && supported.length > 1" class="instance-picker">
      <div class="picker-heading"><h3>{{ t.chooseTitle }}</h3><p>{{ projectId ? t.scopeHint : t.inspectHint }}</p></div>
      <ul>
        <li v-for="item in instances" :key="item.id">
          <button type="button" @click="chooseInstance(item.id)">
            <FileText :size="16" aria-hidden="true"/>
            <span class="instance-label"><strong>{{ item.name }}</strong><code :title="item.root">{{ instancePaths.get(item.root) }}</code></span>
            <small v-if="!supports(item)">{{ t.unsupported }}</small>
            <ArrowRight :size="14" aria-hidden="true"/>
          </button>
        </li>
      </ul>
    </div>
    <div v-else-if="!scan && !error" class="inspection-start">
      <span class="start-icon"><FileText :size="20" aria-hidden="true"/></span>
      <div>
        <template v-if="instances.length === 0">
          <h3>{{ t.noInstances }}</h3>
          <RouterLink class="scope-link" :to="{ name: 'clients' }">{{ t.registerClient }}<ArrowRight :size="14" aria-hidden="true"/></RouterLink>
        </template>
        <template v-else-if="!supported.length || (current && !eligible)">
          <h3>{{ current ? current.name + ' · ' + t.unsupported : t.noSupported }}</h3>
          <p>{{ t.notes.HarnessUnverified }}</p>
          <RouterLink v-if="projectId" class="scope-link" :to="{ name: 'projects', query: { workspace: projectId, tab: 'documents' } }">{{ ui.t.documents.title }}<ArrowRight :size="14" aria-hidden="true"/></RouterLink>
        </template>
        <template v-else>
          <h3>{{ instance ? t.inspect : t.chooseTitle }}</h3>
          <p>{{ projectId ? t.scopeHint : t.inspectHint }}</p>
        </template>
      </div>
    </div>
    <template v-else-if="scan">
      <section class="scan-summary" :aria-label="t.refreshed">
        <div class="summary-counts" role="status">
          <strong>{{ t.candidateCount(candidates.length) }}</strong>
          <span>{{ t.includedCount(included) }}</span>
          <span v-if="overhead && included">{{ overhead.startup.toLocaleString(ui.locale) }} B</span>
        </div>
        <small>{{ t.staticEvidence }}</small>
      </section>
      <p v-for="note in notes" :key="note" class="scan-note">{{ t.notes[note] }}</p>
      <details class="instruction-notes analysis">
        <summary>{{ t.overhead }}</summary>
        <p v-if="scan.scanned_at_ms !== null">{{ t.refreshed }} · {{ new Date(scan.scanned_at_ms).toLocaleString(ui.locale) }}</p>
        <p v-if="scan.directory"><strong>{{ t.directory }}</strong> <code>{{ scan.directory }}</code></p>
        <p v-if="scan.resolved_project_root"><strong>{{ t.projectRoot }}</strong> <code>{{ scan.resolved_project_root }}</code></p>
        <p v-if="scan.byte_limit !== null">{{ t.limit(scan.byte_limit) }} · {{ scan.limit_source ?? t.defaultLimit }}</p>
        <template v-if="overhead">
          <p>{{ t.startupBytes(overhead.startup) }}</p>
          <p>{{ t.conditionalBytes(overhead.conditional) }}</p>
          <p v-if="overhead.unknown">{{ t.uncovered(overhead.unknown) }}</p>
          <p>{{ t.byteEvidence }}</p>
        </template>
        <p v-for="note in scan.notes.filter(note => note === 'CodexRuntime' || note === 'ClaudeRuntime')" :key="note">{{ t.notes[note] }}</p>
        <p v-if="projectId">{{ ui.t.documents.bindingOnly }}</p>
      </details>
      <p v-if="!candidates.length" class="empty-state">{{ t.noCandidates }}</p>
      <div v-else class="instruction-grid" :class="{ 'has-selection': selected }">
        <section class="instruction-list">
          <div class="instruction-controls search-controls">
            <SearchField v-model="search" :label="t.search"/>
            <DeckSelect v-if="projectId"
              v-model="scope"
              :label="ui.t.inventoryScope"
              :options="[
                { value: 'All', label: ui.t.inventoryAllScopes },
                ...Object.entries(t.scopes).map(([key, label]) => ({ value: key as InstructionCandidate['scope'], label })),
              ]"
            />
          </div>
          <p v-if="!visible.length" class="empty-state">{{ !showMissing && candidates.length === missing && !search && scope === 'All' ? t.noDetected : ui.t.layout.noMatch }}</p>
          <ul v-else class="candidate-rows">
            <li v-for="candidate in visible" :key="candidate.path">
              <button :aria-pressed="candidate === selected" @click="read(candidate, $event)">
                <span class="candidate-heading"><FileText :size="14" aria-hidden="true"/><strong :title="candidate.path">{{ candidate.path.split(/[\\/]/).at(-1) }}</strong></span>
                <span class="candidate-meta"><span :class="['candidate-state', { expected: candidate.state === 'Selected', warning: candidate.state === 'Limited' }]">{{ t.states[candidate.state] }}</span><span>{{ t.scopes[candidate.scope] }}</span><span v-if="candidate.bytes !== null">{{ candidate.bytes.toLocaleString(ui.locale) }} B</span></span>
                <code :title="candidate.path">{{ pathLabels.get(candidate.path) }}</code>
              </button>
            </li>
          </ul>
          <button v-if="missing" class="ghost missing-toggle" :aria-pressed="showMissing" @click="showMissing = !showMissing">{{ showMissing ? t.hideMissing : t.showMissing(missing) }}</button>
        </section>
        <section v-if="selected" class="instruction-detail">
          <button ref="backButton" type="button" class="ghost narrow-back" @click="backToFiles"><ArrowLeft :size="14" aria-hidden="true"/>{{ t.backToFiles }}</button>
          <h2>{{ selected.path.split(/[\\/]/).at(-1) }}</h2>
          <code class="full-path">{{ selected.path }}</code>
          <div class="detail-meta"><strong :class="['candidate-state', { expected: selected.state === 'Selected', warning: selected.state === 'Limited' }]">{{ selected.state === 'Selected' && selected.included_bytes !== null ? t.included(selected.included_bytes) : t.states[selected.state] }}</strong><span>{{ t.scopes[selected.scope] }}</span><span v-if="selected.state !== 'Selected' && selected.included_bytes !== null">{{ t.included(selected.included_bytes) }}</span></div>
          <p v-if="selected.duplicate_of">{{ t.duplicate }} <code>{{ selected.duplicate_of }}</code></p>
          <p v-if="reading" role="status">{{ ui.t.desktop.loading }}</p>
          <p v-if="previewError" role="alert">{{ previewError }}</p>
          <template v-if="document">
            <div class="segmented" role="group" :aria-label="ui.t.preview">
              <button :aria-pressed="!source" @click="source = false">{{ ui.t.documents.rendered }}</button>
              <button :aria-pressed="source" @click="source = true">{{ ui.t.documents.source }}</button>
            </div>
            <pre v-if="source">{{ document.text }}</pre>
            <MarkdownPreview v-else :text="document.text"/>
            <details><summary>{{ ui.t.layout.technical }}</summary><p><code>{{ document.path }}</code></p><code>{{ document.version }}</code></details>
          </template>
          <p v-else-if="!reading && !previewError">{{ t.readUnavailable }}</p>
          <details v-if="scan.references.some(reference => reference.source === selected?.path)">
            <summary>{{ t.references }}</summary>
            <ul>
              <li v-for="(reference, index) in scan.references.filter(reference => reference.source === selected?.path)" :key="index">
                <code>{{ reference.line }} · {{ reference.target }}</code> · {{ t.referenceStates[reference.state] }}
              </li>
            </ul>
          </details>
        </section>
        <div v-else class="preview-empty"><FileText :size="20" aria-hidden="true"/><p>{{ t.chooseCandidate }}</p></div>
      </div>
    </template>
  </section>
</template>

<style scoped>
.instructions-view { display: grid; grid-template-columns: minmax(0, 1fr); min-width: 0; gap: var(--s-3); font-size: var(--meta); container-type: inline-size }
.scope-heading { display: flex; align-items: baseline; justify-content: space-between; gap: var(--s-2); flex-wrap: wrap }
.scope-heading h2 { color: var(--ink); font-weight: 600; font-size: var(--body); margin: 0 }
.inspect-project { margin-inline-start: auto; min-height: 32px; justify-content: flex-end; flex-shrink: 0 }
.scope-link { display: inline-flex; align-items: center; gap: var(--s-1); font-size: var(--meta); color: var(--ink); width: fit-content; max-width: 100% }
.scope-link:hover { text-decoration: underline }
.instruction-controls { display: flex; flex-wrap: wrap; align-items: end; gap: var(--s-2) }
.instruction-controls label:not(.search-field) { display: grid; min-width: 0; max-width: 100%; gap: var(--s-1); color: var(--quiet); font-size: var(--small) }
.instruction-controls :deep(.deck-select-trigger), .instruction-controls label:not(.search-field) input { max-width: 100%; min-width: 0; height: 32px; font-size: var(--meta) }
.instruction-controls > label { flex: 1 1 180px; max-width: 280px }
.instruction-controls > label:first-child { flex-basis: 260px; max-width: 440px }
.instruction-controls button.primary { min-height: 32px }
.instance-picker { max-width: 660px; min-width: 0; border-top: 1px solid var(--line) }
.picker-heading { padding: var(--s-3) 0; display: grid; gap: var(--s-1) }
.picker-heading h3 { font-size: var(--body); font-weight: 600; color: var(--ink) }
.instance-picker li { border-bottom: 1px solid var(--line) }
.instance-picker li:first-child { border-top: 1px solid var(--line) }
.instance-picker li button { display: grid; grid-template-columns: auto minmax(0,1fr) auto; gap: var(--s-2); align-items: center; width: 100%; text-align: start; padding: var(--s-2); border: 0; background: transparent }
.instance-picker li button:has(small) { grid-template-columns: auto minmax(0,1fr) auto auto }
.instance-picker li button:hover { background: var(--hover) }
.instance-picker svg { color: var(--quiet) }
.instance-label { display: grid; min-width: 0; gap: 2px }
.instance-label :is(strong,code) { overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.inspection-start { display: flex; align-items: flex-start; gap: var(--s-3); padding: var(--s-5) 0; border-top: 1px solid var(--line) }
.start-icon { display: grid; place-items: center; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md); width: 40px; height: 40px; color: var(--quiet); flex: none }
.inspection-start div { display: grid; gap: var(--s-1); min-width: 0 }
.inspection-start h3 { font-size: var(--body); font-weight: 600; color: var(--ink); margin: 0 }
.inspection-start p { max-width: 62ch; text-wrap: pretty }
.error-action { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s-2) }
.loading-line { padding: var(--s-3) 0; border-top: 1px solid var(--line) }
.scan-summary { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: var(--s-2); padding-top: var(--s-3); border-top: 1px solid var(--line) }
.summary-counts, .detail-meta { display: flex; align-items: baseline; gap: var(--s-2); flex-wrap: wrap; color: var(--quiet) }
.summary-counts strong { color: var(--ink); font-weight: 600 }
.summary-counts span + span { border-inline-start: 1px solid var(--line); padding-inline-start: var(--s-2) }
.scan-note { font-size: var(--small); color: var(--warn); margin: 0 }
.instruction-notes { display: grid; font-size: var(--small); gap: var(--s-1); color: var(--quiet); overflow-wrap: anywhere }
.instruction-notes p, .instruction-detail :is(p, h2) { margin: 0 }
.analysis summary { width: fit-content; color: var(--quiet); font-weight: 500; padding-block: 0 }
.analysis[open] summary { margin-bottom: var(--s-2) }
.instruction-grid { display: grid; grid-template-columns: minmax(210px, 300px) minmax(0, 1fr); border-top: 1px solid var(--line); min-width: 0 }
.instruction-list { padding: var(--s-3) var(--s-3) var(--s-2) 0; min-width: 0 }
.candidate-rows { display: grid; gap: var(--s-1) }
.instruction-list .candidate-rows button { display: grid; grid-template-columns: minmax(0, 1fr); justify-content: stretch; gap: 2px; min-width: 0; text-align: start; width: 100%; padding: var(--s-2); border: 1px solid transparent; background: transparent }
.instruction-list .candidate-rows button:hover { background: var(--hover) }
.instruction-list .candidate-rows button[aria-pressed=true] { background: var(--active); color: var(--accent) }
.candidate-heading { display: flex; align-items: center; gap: var(--s-1); min-width: 0 }
.candidate-heading svg { color: var(--quiet) }
.candidate-meta { display: flex; align-items: baseline; flex-wrap: wrap; gap: var(--s-1) var(--s-2); font-size: var(--small); color: var(--quiet) }
.candidate-state { font-weight: 500; color: var(--quiet) }
.candidate-state.expected { color: var(--ink); font-weight: 600 }
.candidate-state.warning { color: var(--warn) }
.instruction-list code, .instruction-list strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.search-controls { margin-bottom: var(--s-2) }
.search-controls .search-field { flex: 1 1 140px }
.search-controls :deep(.deck-select-trigger) { flex: 1 1 104px }
.missing-toggle { width: fit-content; color: var(--quiet); margin-top: var(--s-2); padding-inline: var(--s-2) }
.instruction-detail, .preview-empty { display: grid; align-content: start; min-width: 0; gap: var(--s-2); border-inline-start: 1px solid var(--line); padding: var(--s-4) 0 var(--s-4) var(--s-4); overflow-wrap: anywhere }
.preview-empty { justify-items: center; align-content: center; padding: var(--s-5); color: var(--quiet); min-height: 180px; text-align: center }
.narrow-back { display: none; justify-self: start }
.instruction-detail h2 { font-size: var(--title); font-weight: 600; color: var(--ink) }
.instruction-detail .segmented { justify-self: start }
.detail-meta { font-size: var(--small); padding-bottom: var(--s-2); border-bottom: 1px solid var(--line) }
.full-path { user-select: text }
small, code { font-size: var(--small); color: var(--quiet) }
pre { background: var(--panel); padding: var(--s-3); border-radius: var(--r-sm); white-space: pre-wrap; overflow-wrap: anywhere }
@container (max-width: 580px) {
  .instruction-grid { grid-template-columns: minmax(0, 1fr) }
  .instruction-list { padding-inline-end: 0 }
  .instruction-grid.has-selection .instruction-list, .preview-empty { display: none }
  .instruction-detail { border-inline-start: 0; padding-inline-start: 0 }
  .narrow-back { display: inline-flex; padding-inline: 0; min-height: 30px }
  .instruction-controls > label { max-width: none }
  .inspect-project { margin-inline-start: 0 }
}
</style>
