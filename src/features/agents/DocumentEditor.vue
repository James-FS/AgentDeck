<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate } from 'vue-router'
import { protectDraft } from '../../app/desktop'
import { usePreferences } from '../../app/preferences'
import { operationError } from '../../app/translations'
import { commands, type DocumentChangePreview_Serialize, type DocumentText_Serialize, type TemplateApplication } from '../../generated/bindings'
import TemplateComposer from './TemplateComposer.vue'

const { projectId, bindingId, content } = defineProps<{ projectId: string; bindingId: string; content: DocumentText_Serialize }>()
const emit = defineEmits<{ saved:[operationId: string]; close:[] }>()
const ui = usePreferences()
const t = computed(() => ui.t.documentEdit)
const draft = ref(content.text)
const reviewed = ref<DocumentChangePreview_Serialize>()
const dirty = computed(() => draft.value !== content.text)
const error = ref('')
const busy = ref(false)
const closed = ref(false)
const recoveryId = ref('')
const recovered = ref<string>()
const templatesOpen = ref(false)
const application = ref<TemplateApplication>()
protectDraft(() => !closed.value && dirty.value)
const allowNavigation = () => !busy.value && (closed.value || !dirty.value || window.confirm(t.value.discardConfirm))
onBeforeRouteLeave(allowNavigation)
onBeforeRouteUpdate(allowNavigation)
watch(draft, () => { reviewed.value = undefined })

function append(text: string, selection: TemplateApplication) {
  draft.value = [draft.value.trimEnd(), text].filter(Boolean).join('\n\n')
  application.value = selection
  templatesOpen.value = false
}

async function preview() {
  busy.value = true
  error.value = ''
  try {
    const result = await commands.previewDocumentChange(projectId, bindingId, content.version, draft.value, application.value ?? null)
    if (result.status === 'error') error.value = operationError(ui.t, result.error)
    else reviewed.value = result.data
  } catch {
    error.value = ui.t.ReadFailed
  } finally {
    busy.value = false
  }
}

async function save(plan: DocumentChangePreview_Serialize) {
  busy.value = true
  error.value = ''
  reviewed.value = undefined
  try {
    const result = await commands.saveProjectDocument(projectId, bindingId, content.version, draft.value, plan.token, application.value ?? null)
    if (result.status === 'error') {
      error.value = operationError(ui.t, result.error)
      if (typeof result.error === 'object') {
        if ('VerificationFailed' in result.error && result.error.VerificationFailed) recoveryId.value = result.error.VerificationFailed.backup_id
        if ('IndexFailed' in result.error && result.error.IndexFailed) recoveryId.value = result.error.IndexFailed
      }
    }
    else {
      closed.value = true
      emit('saved', result.data)
    }
  } catch {
    error.value = ui.t.ReadFailed
  } finally {
    busy.value = false
  }
}

async function recover() {
  busy.value = true
  try {
    const result = await commands.readDocumentRecovery(projectId, bindingId, recoveryId.value)
    if (result.status === 'error') error.value = operationError(ui.t, result.error)
    else recovered.value = result.data
  } catch { error.value = ui.t.ReadFailed }
  finally { busy.value = false }
}
</script>

<template>
  <form class="document-editor" @submit.prevent="reviewed ? save(reviewed) : preview()">
    <label>{{ t.source }} <code>{{ content.path }}</code>
      <textarea v-model="draft" :disabled="busy" rows="14" spellcheck="false"/>
    </label>
    <div class="editor-actions">
      <button type="button" :aria-expanded="templatesOpen" :disabled="busy" @click="templatesOpen = !templatesOpen">{{ ui.t.instructionTemplates.compose }}</button>
      <button v-if="application" type="button" class="ghost" :disabled="busy" @click="application = undefined; reviewed = undefined">{{ ui.t.instructionTemplates.clearPlan }}</button>
    </div>
    <TemplateComposer v-if="templatesOpen" :existing="content.template_tracking?.parts ?? []" @compose="append"/>
    <p v-if="error" role="alert">{{ error }}</p>
    <div v-if="recoveryId" class="editor-actions">
      <button type="button" :disabled="busy" @click="recover">{{ t.openRecovery }}</button>
    </div>
    <label v-if="recovered !== undefined">{{ t.recovery }}<textarea :value="recovered" readonly rows="10"/></label>
    <section v-if="reviewed" class="document-diff" :aria-label="t.review">
      <p>{{ t.saveImpact }}</p>
      <p>{{ t.affected }}</p>
      <ul><li v-for="project in reviewed.projects" :key="project"><code>{{ project }}</code></li></ul>
      <template v-for="(change, index) in reviewed.diff.changes" :key="index">
        <pre v-if="change.removed" class="removed">{{ change.removed }}</pre>
        <pre v-if="change.added" class="added">{{ change.added }}</pre>
      </template>
    </section>
    <div class="editor-actions">
      <button class="primary" :disabled="!dirty || busy || reviewed?.diff.changed_lines === 0">{{ reviewed ? ui.t.skillConfirmSave : t.review }}</button>
      <button type="button" :disabled="busy" @click="emit('close')">{{ dirty ? t.discard : ui.t.cancel }}</button>
    </div>
  </form>
</template>

<style scoped>
.document-editor, label, .document-diff { display: grid; grid-template-columns: minmax(0, 1fr); gap: var(--s-2); min-width: 0 }
.document-editor textarea, pre, code { font: var(--meta)/1.5 Consolas, monospace }
label { color: var(--quiet); font-size: var(--small) }
textarea { width: 100%; color: var(--ink); padding: var(--s-3); line-height: 1.6; tab-size: 4; resize: vertical; border: 1px solid var(--line-strong); border-radius: var(--r-sm); background: var(--surface) }
.document-diff { padding-block: var(--s-3); border-block: 1px solid var(--line) }
.document-diff :is(p, pre) { margin: 0 }
pre { padding: var(--s-2); white-space: pre-wrap; overflow-wrap: anywhere }
.removed { border-left: 2px solid var(--danger); background: var(--danger-soft); color: var(--danger) }
.added { border-left: 2px solid var(--signal); background: var(--positive); color: var(--signal) }
.editor-actions { display: flex; flex-wrap: wrap; gap: var(--s-2) }
</style>
