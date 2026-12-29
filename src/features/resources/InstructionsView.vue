<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted, ref, watch } from 'vue'
import { RefreshCw, Search } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { shortPath } from '../../shared/display'
import { commands, type Agent, type DocumentText_Serialize as DocumentText, type InstructionCandidate_Serialize as InstructionCandidate, type InstructionQuery_Deserialize as InstructionQuery, type InstructionScan_Serialize as InstructionScan } from '../../generated/bindings'

const { projectId } = defineProps<{ projectId?: string }>()
const MarkdownPreview = defineAsyncComponent(() => import('../../shared/MarkdownPreview.vue'))
const ui = usePreferences()
const t = computed(() => ui.t.instructionView)
const instances = ref<Agent[]>([])
const instance = ref('')
const directory = ref('')
const target = ref('')
const search = ref('')
const scope = ref<'All' | InstructionCandidate['scope']>('All')
const scan = ref<InstructionScan>()
const activeQuery = ref<InstructionQuery>()
const selected = ref<InstructionCandidate>()
const document = ref<DocumentText>()
const source = ref(false)
const loading = ref(false)
const reading = ref(false)
const error = ref('')
let revision = 0
let previewRevision = 0
const visible = computed(() => scan.value?.candidates.filter(candidate =>
  (scope.value === 'All' || scope.value === candidate.scope) && candidate.path.toLowerCase().includes(search.value.trim().toLowerCase())) ?? [])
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
  source.value = false
}

watch([instance, directory, target], () => {
  ++revision
  loading.value = false
  scan.value = undefined
  error.value = ''
  resetDetail()
}, { flush: 'sync' })

async function inspect() {
  const request = ++revision
  const query: InstructionQuery = { instance_id: instance.value, project_id: projectId ?? null, directory: directory.value.trim(), target_file: target.value.trim() || null }
  loading.value = true
  resetDetail()
  error.value = ''
  try {
    const result = await commands.inspectInstructions(query)
    if (request !== revision) return
    if (result.status === 'error') error.value = result.error.kind === 'RestrictedPreview' ? ui.t.documents.previewLimit : ui.t[result.error.kind]
    else {
      activeQuery.value = query
      scan.value = result.data
    }
  } catch {
    if (request === revision) error.value = ui.t.ReadFailed
  } finally {
    if (request === revision) loading.value = false
  }
}

async function read(candidate: InstructionCandidate) {
  resetDetail()
  selected.value = candidate
  error.value = ''
  if (!candidate.id || !activeQuery.value) return
  const request = previewRevision
  reading.value = true
  try {
    const result = await commands.readInstruction(activeQuery.value, candidate.id)
    if (request !== previewRevision) return
    if (result.status === 'error') error.value = result.error.kind === 'RestrictedPreview' ? ui.t.documents.previewLimit : ui.t[result.error.kind]
    else document.value = result.data
  } catch {
    if (request === previewRevision) error.value = ui.t.ReadFailed
  } finally {
    if (request === previewRevision) reading.value = false
  }
}

onMounted(async () => {
  try {
    const result = await commands.listAgents()
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else instances.value = result.data
  } catch {
    error.value = ui.t.ReadFailed
  }
})
</script>

<template>
  <section :aria-label="ui.t.instructions" class="instructions-view">
    <form class="instruction-controls" @submit.prevent="inspect">
      <label>{{ ui.t.desktop.instance }}
        <select v-model="instance" required>
          <option disabled value="">{{ t.chooseInstance }}</option>
          <option v-for="item in instances" :key="item.id" :value="item.id" :title="item.root">{{ item.name }} · {{ shortPath(item.root) }}</option>
        </select>
      </label>
      <label v-if="projectId">{{ t.directory }}<input v-model="directory" :placeholder="t.projectRoot"></label>
      <label v-if="projectId && instances.find(item => item.id === instance)?.client === 'ClaudeCode'">{{ t.targetFile }}<input v-model="target" placeholder="src/example.ts"></label>
      <button class="primary" :disabled="!instance || loading"><RefreshCw :size="14" aria-hidden="true"/>{{ t.inspect }}</button>
    </form>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
    <div v-else-if="!scan && !error" class="inspection-start">
      <h2>{{ t.inspect }}</h2>
      <p>{{ projectId ? t.scopeHint : t.inspectHint }}</p>
      <small>{{ t.staticEvidence }}</small>
      <RouterLink v-if="!projectId" :to="{ name: 'projects' }">{{ ui.t.projects }} →</RouterLink>
    </div>
    <template v-else-if="scan">
      <div class="instruction-notes">
        <p class="evidence">{{ t.staticEvidence }}<template v-if="scan.scanned_at_ms !== null"> · {{ new Date(scan.scanned_at_ms).toLocaleString(ui.locale) }}</template></p>
        <p v-if="scan.directory"><strong>{{ t.directory }}</strong> <code>{{ scan.directory }}</code></p>
        <p v-if="scan.resolved_project_root"><strong>{{ t.projectRoot }}</strong> <code>{{ scan.resolved_project_root }}</code></p>
        <p v-if="scan.byte_limit !== null">{{ t.limit(scan.byte_limit) }} · {{ scan.limit_source ?? t.defaultLimit }}</p>
        <p v-for="note in scan.notes" :key="note">{{ t.notes[note] }}</p>
      </div>
      <details v-if="overhead && scan.candidates.length" class="instruction-notes analysis">
        <summary>{{ t.overhead }}</summary>
        <p>{{ t.startupBytes(overhead.startup) }}</p>
        <p>{{ t.conditionalBytes(overhead.conditional) }}</p>
        <p v-if="overhead.unknown">{{ t.uncovered(overhead.unknown) }}</p>
        <p>{{ t.byteEvidence }}</p>
        <p v-if="projectId">{{ ui.t.documents.bindingOnly }}</p>
      </details>
      <p v-if="!scan.candidates.length" class="empty-state">{{ t.noCandidates }}</p>
      <div v-else class="instruction-grid">
        <section class="instruction-list">
          <div class="instruction-controls search-controls">
            <label><Search :size="14" aria-hidden="true"/><input v-model="search" type="search" :aria-label="t.search" :placeholder="t.search"></label>
            <select v-model="scope" :aria-label="ui.t.inventoryScope">
              <option value="All">{{ ui.t.inventoryAllScopes }}</option>
              <option v-for="(label, key) in t.scopes" :key="key" :value="key">{{ label }}</option>
            </select>
          </div>
          <p v-if="visible.length === 0" class="empty-state">{{ ui.t.layout.noMatch }}</p>
          <ul v-else>
            <li v-for="candidate in visible" :key="candidate.path">
              <button :aria-pressed="candidate === selected" @click="read(candidate)">
                <strong :title="candidate.path">{{ candidate.path.split(/[\\/]/).at(-1) }}</strong>
                <small>{{ t.scopes[candidate.scope] }} · {{ t.states[candidate.state] }} <template v-if="candidate.bytes !== null">· {{ candidate.bytes }} B</template></small>
                <code :title="candidate.path">{{ candidate.path }}</code>
              </button>
            </li>
          </ul>
        </section>
        <section v-if="selected" class="instruction-detail">
          <h2>{{ selected.path.split(/[\\/]/).at(-1) }}</h2>
          <code>{{ selected.path }}</code>
          <p>{{ t.scopes[selected.scope] }} · {{ t.states[selected.state] }}
            <template v-if="selected.included_bytes !== null">· {{ t.included(selected.included_bytes) }}</template>
          </p>
          <p v-if="selected.duplicate_of">{{ t.duplicate }} <code>{{ selected.duplicate_of }}</code></p>
          <p v-if="reading" role="status">{{ ui.t.desktop.loading }}</p>
          <template v-if="document">
            <div class="segmented" role="group" :aria-label="ui.t.preview">
              <button :aria-pressed="!source" @click="source = false">{{ ui.t.documents.rendered }}</button>
              <button :aria-pressed="source" @click="source = true">{{ ui.t.documents.source }}</button>
            </div>
            <pre v-if="source">{{ document.text }}</pre>
            <MarkdownPreview v-else :text="document.text"/>
            <details><summary>{{ ui.t.layout.technical }}</summary><p><code>{{ document.path }}</code></p><code>{{ document.version }}</code></details>
          </template>
          <details v-if="scan.references.some(reference => reference.source === selected?.path)">
            <summary>{{ t.references }}</summary>
            <ul>
              <li v-for="(reference, index) in scan.references.filter(reference => reference.source === selected?.path)" :key="index">
                <code>{{ reference.line }} · {{ reference.target }}</code> · {{ t.referenceStates[reference.state] }}
              </li>
            </ul>
          </details>
        </section>
        <p v-else class="empty-state">{{ t.chooseCandidate }}</p>
      </div>
    </template>
  </section>
</template>

<style scoped>
.instructions-view { display: grid; grid-template-columns: minmax(0, 1fr); min-width: 0; gap: var(--s-3); font-size: var(--meta) }
.instruction-controls { display: flex; flex-wrap: wrap; align-items: end; gap: var(--s-2) }
.instruction-controls label { display: grid; min-width: 0; max-width: 100%; gap: var(--s-1); color: var(--quiet); font-size: var(--small) }
.instruction-controls :is(input, select) { max-width: 100%; min-width: 0; height: 30px; font-size: var(--meta); text-overflow: ellipsis }
.instruction-controls > label:first-child { flex: 1 1 240px; max-width: min(440px, 100%) }
.inspection-start { display: grid; justify-items: start; gap: 8px; padding-block: var(--s-5); border-top: 1px solid var(--line) }
.inspection-start h2 { margin: 0; font-size: var(--title) }
.inspection-start p { max-width: 66ch; color: var(--ink) }
.inspection-start a { margin-top: 8px }
.evidence { font-weight: 600; color: var(--ink) }
.instruction-notes { display: grid; font-size: var(--small); gap: var(--s-1); color: var(--quiet); overflow-wrap: anywhere }
.instruction-notes p, .instruction-detail :is(p, h2) { margin: 0 }
.analysis { padding: 2px 0; border-top: 1px solid var(--line) }
.analysis summary { color: var(--ink); font-weight: 600 }
.instruction-grid { display: grid; grid-template-columns: minmax(210px, 1fr) minmax(0, 2fr); border-top: 1px solid var(--line) }
.instruction-list { padding: var(--s-4) var(--s-4) var(--s-2) 0; min-width: 0 }
.instruction-list button { display: grid; grid-template-columns: minmax(0, 1fr); justify-content: stretch; gap: 2px; min-width: 0; text-align: start; width: 100%; padding: var(--s-2); border: 1px solid transparent; background: transparent }
.instruction-list button[aria-pressed=true] { background: var(--active); color: var(--accent) }
.instruction-list code, .instruction-list strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.search-controls { margin-bottom: var(--s-2) }
.search-controls label:first-child { display: flex; align-items: center; flex: 1 1 140px; padding-left: 8px; border: 1px solid var(--line-strong); border-radius: var(--r-sm); background: var(--surface) }
.search-controls label:focus-within { border-color: var(--accent) }
.search-controls input { height: 28px; width: 100%; padding-inline: 4px; border: 0 }
.search-controls select { flex: 1 1 104px }
.instruction-detail { display: grid; align-content: start; min-width: 0; gap: var(--s-2); border-inline-start: 1px solid var(--line); padding: var(--s-4) 0 var(--s-4) var(--s-5); overflow-wrap: anywhere }
.instruction-detail h2 { font-size: var(--title); font-weight: 600 }
.instruction-detail .segmented { justify-self: start }
small, code { font-size: var(--small); color: var(--quiet) }
pre { background: var(--panel); padding: var(--s-3); border-radius: var(--r-sm); white-space: pre-wrap; overflow-wrap: anywhere }
@container (max-width: 580px) {
  .instruction-grid { grid-template-columns: minmax(0, 1fr) }
  .instruction-detail { border-inline-start: 0; border-top: 1px solid var(--line); padding-inline-start: 0 }
}
</style>
