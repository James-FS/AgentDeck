<script setup lang="ts">
import { FileText, Pin, Plus, RefreshCw } from 'lucide-vue-next'
import { computed, defineAsyncComponent, onMounted, ref } from 'vue'
import { usePreferences } from '../../app/preferences'
import { operationError } from '../../app/translations'
import {
  commands, type DocumentProperties, type DocumentSelection, type DocumentText_Serialize, type Failure, type ProjectDocument,
} from '../../generated/bindings'
import DocumentPropertiesForm from './DocumentPropertiesForm.vue'
import DocumentEditor from './DocumentEditor.vue'

const MarkdownPreview = defineAsyncComponent(() => import('../../shared/MarkdownPreview.vue'))
const { projectId } = defineProps<{ projectId: string }>()
const ui = usePreferences()
const t = computed(() => ui.t.documents)
const documents = ref<ProjectDocument[]>([])
const selectedId = ref('')
const selected = computed(() => documents.value.find(document => document.id === selectedId.value))
const content = ref<DocumentText_Serialize>()
const source = ref(false)
const loading = ref(true)
const reading = ref(false)
const busy = ref(false)
const error = ref('')
const previewError = ref('')
const properties = ref<DocumentProperties>()
const pendingUnbind = ref(false)
const editing = ref(false)
const savedOperation = ref('')
const recoveryCode = ref('')
const recoveryText = ref<string>()
const pendingSelection = ref<DocumentSelection>()
const pendingRelocation = ref<ProjectDocument>()
const drafts = ref<DocumentProperties[]>([])
let readSequence = 0
let loadSequence = 0

function message(failure: Failure) {
  return failure.kind === 'RestrictedPreview'
    ? ui.t.documents.previewLimit
    : ui.t[failure.kind]
}

async function preview(document: ProjectDocument) {
  const sequence = ++readSequence
  reading.value = false
  content.value = undefined
  previewError.value = ''
  if (document.status !== 'Available') return
  reading.value = true
  try {
    const result = await commands.readProjectDocument(projectId, document.id)
    if (sequence !== readSequence) return
    if (result.status === 'error') previewError.value = message(result.error)
    else content.value = result.data
  } catch {
    if (sequence === readSequence) previewError.value = ui.t.ReadFailed
  } finally {
    if (sequence === readSequence) reading.value = false
  }
}

async function load(focusId = selectedId.value) {
  const sequence = ++loadSequence
  loading.value = true
  try {
    const result = await commands.listProjectDocuments(projectId)
    if (sequence !== loadSequence) return
    if (result.status === 'error') error.value = message(result.error)
    else {
      documents.value = result.data
      const document = documents.value.find(item => item.id === focusId)
      if (document) select(document)
      else {
        selectedId.value = ''
        content.value = undefined
        ++readSequence
      }
    }
  } catch {
    if (sequence === loadSequence) error.value = ui.t.ReadFailed
  } finally {
    if (sequence === loadSequence) loading.value = false
  }
}

function select(document: ProjectDocument) {
  selectedId.value = document.id
  properties.value = undefined
  pendingUnbind.value = false
  editing.value = false
  recoveryCode.value = ''
  recoveryText.value = undefined
  source.value = false
  void preview(document)
}

async function saved(operationId: string) {
  editing.value = false
  savedOperation.value = operationId
  await load()
}

async function operation(action: () => Promise<void>) {
  busy.value = true
  error.value = ''
  try {
    await action()
  } catch {
    error.value = ui.t.ReadFailed
  } finally {
    busy.value = false
  }
}

function choose(relocation?: ProjectDocument) {
  return operation(async () => {
    const result = await commands.chooseProjectDocuments(projectId, !relocation)
    if (result.status === 'error') error.value = message(result.error)
    else if (result.data !== null) {
      pendingSelection.value = result.data
      pendingRelocation.value = relocation
      drafts.value = result.data.documents.map((_, index) => ({
        alias: '', category: 'Reference', pinned: false, position: documents.value.length + index,
      }))
    }
  })
}

function closeSelection() {
  pendingSelection.value = undefined
  pendingRelocation.value = undefined
}

function confirm(selection: DocumentSelection, relocation?: ProjectDocument) {
  return operation(async () => {
    closeSelection()
    if (relocation) {
      const result = await commands.relocateProjectDocument(projectId, relocation.id, selection.token)
      if (result.status === 'error') error.value = message(result.error)
      else await load(relocation.id)
    } else {
      const result = await commands.confirmProjectDocuments(projectId, selection.token, drafts.value)
      if (result.status === 'error') error.value = message(result.error)
      else await load(result.data[0])
    }
  })
}

function save(id: string, values: DocumentProperties) {
  return operation(async () => {
    const result = await commands.updateProjectDocument(projectId, id, values)
    if (result.status === 'error') error.value = message(result.error)
    else await load(id)
  })
}

function unbind(id: string) {
  return operation(async () => {
    const result = await commands.unbindProjectDocument(projectId, id)
    if (result.status === 'error') error.value = message(result.error)
    else await load()
  })
}

function unlinkTemplates(id: string) {
  return operation(async () => {
    const result = await commands.unlinkDocumentTemplates(projectId, id)
    if (result.status === 'error') error.value = message(result.error)
    else await load(id)
  })
}

function readRecovery(id: string) {
  return operation(async () => {
    const result = await commands.readDocumentRecovery(projectId, id, recoveryCode.value.trim())
    if (result.status === 'error') error.value = operationError(ui.t, result.error)
    else recoveryText.value = result.data
  })
}

onMounted(load)
</script>

<template>
  <section class="documents-section" :aria-label="t.title">
    <div class="document-actions">
      <button :class="{ primary: !editing && !pendingSelection }" :disabled="busy || loading || editing || !!pendingSelection" @click="choose()"><Plus :size="14" aria-hidden="true"/>{{ t.bind }}</button>
      <button class="ghost" :disabled="busy || loading || editing || !!pendingSelection" @click="operation(() => load())"><RefreshCw :size="14" aria-hidden="true"/>{{ ui.t.inventoryRefresh }}</button>
      <p class="document-note">{{ t.bindingOnly }}</p>
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="savedOperation" role="status">{{ ui.t.skillSaved(savedOperation) }}</p>
    <form v-if="pendingSelection" class="document-form" @submit.prevent="confirm(pendingSelection, pendingRelocation)">
      <template v-if="pendingRelocation">
        <p>{{ t.relocateImpact }}</p>
        <dl><dt>{{ t.previous }}</dt><dd><code>{{ pendingRelocation.path }}</code></dd>
          <dt>{{ t.previousTarget }}</dt><dd><code>{{ pendingRelocation.target }}</code></dd>
          <dt>{{ t.next }}</dt><dd><code>{{ pendingSelection.documents[0].path }}</code> <span v-if="pendingSelection.documents[0].external">{{ t.external }}</span></dd>
          <dt>{{ t.nextTarget }}</dt><dd><code>{{ pendingSelection.documents[0].target }}</code></dd></dl>
      </template>
      <template v-else>
        <p>{{ t.bindingOnly }}</p>
        <div v-for="(document, index) in pendingSelection.documents" :key="index">
          <div class="document-path"><code>{{ document.path }}</code><span v-if="document.external">{{ t.external }}</span></div>
          <DocumentPropertiesForm v-model="drafts[index]"/>
        </div>
      </template>
      <div class="document-actions">
        <button class="primary" :disabled="busy">{{ pendingRelocation ? t.confirmRelocate : t.confirmBind }}</button>
        <button type="button" :disabled="busy" @click="closeSelection">{{ ui.t.cancel }}</button>
      </div>
    </form>
    <p v-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-else-if="!documents.length" class="empty-state">{{ t.empty }}</p>
    <div v-else class="document-split">
      <ul class="document-list" :aria-label="t.title">
        <li v-for="document in documents" :key="document.id">
          <button class="document-row" :disabled="busy || editing || !!pendingSelection" :aria-pressed="document.id === selectedId" @click="select(document)">
            <FileText :size="16" aria-hidden="true"/>
            <span class="document-row-label">
              <strong :title="document.path">{{ document.properties.alias || document.path }}</strong>
              <small>{{ t.categories[document.properties.category] }}<template v-if="document.external"> · {{ t.external }}</template><template v-if="document.status !== 'Available'"> · {{ t.states[document.status] }}</template></small>
            </span>
            <Pin v-if="document.properties.pinned" :size="14" :aria-label="t.pinned"/>
          </button>
        </li>
      </ul>
      <section v-if="selected" class="document-detail">
        <h2>{{ selected.properties.alias || selected.path }}</h2>
        <div class="document-path"><code>{{ selected.path }}</code><span v-if="selected.external">{{ t.external }}</span></div>
        <div v-if="content?.template_tracking && !editing" class="document-actions">
          <span>{{ ui.t.instructionTemplates.states[content.template_tracking.state] }}</span>
          <button class="ghost" :disabled="busy || !!pendingSelection" @click="unlinkTemplates(selected.id)">{{ ui.t.instructionTemplates.unlink }}</button>
        </div>
        <div v-if="!editing" class="document-actions">
          <button :disabled="busy || !!pendingSelection" @click="properties = { ...selected.properties }; pendingUnbind = false">{{ t.editBinding }}</button>
          <button :disabled="busy || !!pendingSelection" @click="choose(selected)">{{ t.relocate }}</button>
          <button class="ghost destructive" :disabled="busy || !!pendingSelection" @click="pendingUnbind = true; properties = undefined">{{ t.unbind }}</button>
          <button v-if="source && content?.editable" class="primary" :disabled="busy || !!pendingSelection" @click="editing = true; properties = undefined; pendingUnbind = false">{{ ui.t.documentEdit.edit }}</button>
          <RouterLink class="action" :to="{ name:'history', query:{ target:selected.id } }">{{ ui.t.history }}</RouterLink>
        </div>
        <details v-if="!editing">
          <summary>{{ ui.t.documentEdit.openRecovery }}</summary>
          <form class="document-actions" @submit.prevent="readRecovery(selected.id)">
            <label>{{ ui.t.documentEdit.recoveryId }} <input v-model.trim="recoveryCode" required></label>
            <button :disabled="busy || !recoveryCode">{{ ui.t.documentEdit.openRecovery }}</button>
          </form>
          <pre v-if="recoveryText !== undefined" class="document-source">{{ recoveryText }}</pre>
        </details>
        <form v-if="properties" class="document-form" @submit.prevent="save(selected.id, properties)">
          <DocumentPropertiesForm v-model="properties"/>
          <div class="document-actions">
            <button class="primary" :disabled="busy">{{ t.saveBinding }}</button>
            <button type="button" @click="properties = undefined">{{ ui.t.cancel }}</button>
          </div>
        </form>
        <div v-if="pendingUnbind" class="document-form">
          <p>{{ t.unbindImpact }}</p>
          <div class="document-actions">
            <button class="destructive" :disabled="busy" @click="unbind(selected.id)">{{ t.confirmUnbind }}</button>
            <button @click="pendingUnbind = false">{{ ui.t.cancel }}</button>
          </div>
        </div>
        <p v-if="selected.status !== 'Available'" role="status">{{ t.states[selected.status] }}</p>
        <p v-else-if="reading" role="status">{{ ui.t.desktop.loading }}</p>
        <p v-else-if="previewError" role="alert">{{ previewError }}</p>
        <DocumentEditor v-else-if="content && editing" :project-id="projectId" :binding-id="selected.id" :content="content"
          @saved="saved" @close="editing = false"/>
        <template v-else-if="content">
          <div class="segmented document-display" role="group" :aria-label="ui.t.preview">
            <button :aria-pressed="!source" @click="source = false">{{ t.rendered }}</button>
            <button :aria-pressed="source" @click="source = true">{{ t.source }}</button>
          </div>
          <pre v-if="source" class="document-source">{{ content.text }}</pre>
          <MarkdownPreview v-else :text="content.text"/>
          <details>
            <summary>{{ ui.t.layout.technical }}</summary>
            <dl><dt>{{ ui.t.path }}</dt><dd><code>{{ content.path }}</code></dd><dt>{{ t.size }}</dt><dd>{{ content.bytes }} B</dd><dt>{{ ui.t.version }}</dt><dd><code>{{ content.version }}</code></dd></dl>
          </details>
        </template>
      </section>
      <p v-else class="empty-state">{{ t.select }}</p>
    </div>
  </section>
</template>

<style scoped>
.documents-section { min-width: 0; font-size: var(--meta) }
.document-actions, .document-path { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s-2) }
.document-path, dd, h2 { overflow-wrap: anywhere }
.document-path span, .document-note, dt, small, summary { color: var(--quiet); font-size: var(--small) }
.document-path code, dd code { font: var(--small)/1.5 Consolas, monospace }
.document-form { display: grid; gap: var(--s-3); margin-block: var(--s-3); padding: var(--s-3); background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md) }
.document-form p { margin: 0 }
.document-split { display: grid; grid-template-columns: minmax(180px, 0.85fr) minmax(0, 2fr); margin-top: var(--s-3); border-top: 1px solid var(--line) }
.document-list { min-width: 0; padding: var(--s-4) var(--s-4) var(--s-2) 0 }
.document-row { display: flex; align-items: center; width: 100%; gap: var(--s-2); padding: var(--s-2); text-align: start; border: 1px solid transparent; background: transparent }
.document-row[aria-pressed=true] { background: var(--active); color: var(--accent) }
.document-row svg { flex: none }
.document-row-label { min-width: 0; flex: 1; display: grid }
.document-row-label strong { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.document-detail { display: grid; min-width: 0; align-content: start; gap: var(--s-2); padding: var(--s-4) 0 var(--s-4) var(--s-5); grid-template-columns: minmax(0, 1fr); border-inline-start: 1px solid var(--line) }
.document-detail h2 { margin: 0; font-size: var(--title); font-weight: 600 }
.document-note, dl, dd { margin: 0 }
.document-display { justify-self: start }
.document-detail > .document-actions { padding-block: var(--s-2); border-bottom: 1px solid var(--line) }
.document-actions .action { margin-left: auto }
.document-path code { color: var(--quiet); user-select: all }
.document-actions > .document-note { margin-inline-start: auto }
.document-source { overflow: auto; margin: 0; padding: var(--s-3); background: var(--panel); border-radius: var(--r-sm); font: var(--meta)/1.5 Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere }
@container (max-width: 580px) {
  .document-split { grid-template-columns: minmax(0, 1fr) }
  .document-list { padding-inline-end: 0 }
  .document-detail { border-inline-start: 0; border-top: 1px solid var(--line); padding-inline-start: 0 }
}
</style>
