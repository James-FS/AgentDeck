<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ArrowRight, FileText, Plus } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import DeckSelect from '../../shared/DeckSelect.vue'
import {
  commands, type InstructionTemplateDraft, type InstructionTemplateSummary, type TemplateVersion,
} from '../../generated/bindings'

const ui = usePreferences()
const t = computed(() => ui.t.instructionTemplates)
const templates = ref<InstructionTemplateSummary[]>([])
const selection = ref<TemplateVersion>()
const draft = ref<InstructionTemplateDraft>()
const busy = ref(false)
const error = ref('')
const categories = ['General', 'Language', 'Project'] as const

async function request(action: () => Promise<void>) {
  busy.value = true
  error.value = ''
  try { await action() }
  catch { error.value = ui.t.ReadFailed }
  finally { busy.value = false }
}

async function list() {
  const result = await commands.listInstructionTemplates()
  if (result.status === 'error') error.value = ui.t[result.error.kind]
  else templates.value = result.data
}

function create() {
  selection.value = undefined
  draft.value = { title: '', category: 'General', body: '' }
}

function edit(id: string) {
  return request(async () => {
    const result = await commands.getInstructionTemplate(id)
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else {
      const { summary, body } = result.data
      selection.value = { id: summary.id, version: summary.version }
      draft.value = { title: summary.title, category: summary.category, body }
    }
  })
}

function save(values: InstructionTemplateDraft) {
  return request(async () => {
    const result = await commands.saveInstructionTemplate(selection.value ?? null, values)
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else {
      selection.value = { id: result.data.id, version: result.data.version }
      await list()
    }
  })
}

onMounted(() => request(list))
</script>

<template>
  <section :aria-label="t.title" class="template-library">
    <div class="template-intro"><p>{{ t.purpose }}</p><RouterLink :to="{ name: 'projects' }">{{ ui.t.projects }}<ArrowRight :size="14" aria-hidden="true"/></RouterLink></div>
    <p v-if="error" role="alert">{{ error }}</p>
    <div class="template-grid">
      <div class="template-list">
        <div class="template-toolbar"><h2>{{ t.fragments(templates.length) }}</h2><button :class="{ primary: !draft }" :disabled="busy" @click="create"><Plus :size="14" aria-hidden="true"/>{{ t.add }}</button></div>
        <ul>
          <li v-for="item in templates" :key="item.id">
            <button :aria-pressed="selection?.id === item.id" :disabled="busy" @click="edit(item.id)">
              <strong :title="item.title">{{ item.title }}</strong><small>{{ t.categories[item.category] }}</small>
            </button>
          </li>
        </ul>
      </div>
      <form v-if="draft" @submit.prevent="save(draft)">
        <label>{{ t.name }}<input v-model.trim="draft.title" maxlength="64" :disabled="busy" required></label>
        <label>{{ ui.t.documents.category }}<DeckSelect
          v-model="draft.category"
          :label="ui.t.documents.category"
          :disabled="busy"
          :options="categories.map(category => ({ value: category, label: t.categories[category] }))"
        /></label>
        <label>{{ ui.t.documentEdit.source }}<textarea v-model="draft.body" rows="14" spellcheck="false" :disabled="busy" required/></label>
        <button class="primary save" :disabled="busy || !draft.body.trim() || !draft.title">{{ t.save }}</button>
      </form>
      <div v-else class="template-empty"><FileText :size="20" aria-hidden="true"/><p>{{ templates.length ? t.choose : t.empty }}</p></div>
    </div>
  </section>
</template>

<style scoped>
.template-library { display: grid; grid-template-columns: minmax(0, 1fr); gap: var(--s-3); font-size: var(--meta) }
.template-intro { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: space-between; gap: var(--s-2); padding-bottom: var(--s-3); border-bottom: 1px solid var(--line) }
.template-intro a { display: inline-flex; align-items: center; gap: var(--s-1); color: var(--ink) }
.template-intro a:hover { text-decoration: underline }
.template-grid { display: grid; grid-template-columns: minmax(210px, 300px) minmax(0, 1fr); gap: var(--s-4) }
.template-toolbar { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: var(--s-2) }
.template-toolbar h2 { color: var(--ink); font-size: var(--body); font-weight: 600 }
.template-empty { display: grid; justify-items: center; align-content: center; gap: var(--s-2); min-height: 180px; color: var(--quiet) }
.template-list { min-width: 0; padding-inline-end: var(--s-3); border-right: 1px solid var(--line) }
.template-list ul { margin-top: var(--s-3) }
.template-list li strong { overflow: hidden; white-space: nowrap; text-overflow: ellipsis }
.template-grid form { grid-template-columns: minmax(0, 1fr) minmax(120px, 32%); align-content: start }
.template-grid label:last-of-type { grid-column: 1 / -1 }
.template-grid label input, .template-grid label :deep(.deck-select-trigger) { height: 32px; font-size: var(--meta) }
.template-grid form, label { display: grid; gap: var(--s-2); min-width: 0 }
label { color: var(--quiet); font-size: var(--small) }
textarea { width: 100%; background: var(--panel); padding: var(--s-2); resize: vertical; color: var(--ink); border: 1px solid var(--line-strong); border-radius: var(--r-sm); font: var(--meta)/1.5 Consolas, monospace }
.template-grid li button { display: grid; grid-template-columns: minmax(0, 1fr); justify-content: stretch; width: 100%; text-align: start; border-color: transparent; background: transparent }
.template-grid li button:hover { background: var(--hover) }
.template-grid li button[aria-pressed=true] { background: var(--active); border-color: var(--active-line); color: var(--accent) }
small { font-size: var(--small); color: var(--quiet) }
.save { justify-self: start }
@container (max-width: 580px) {
  .template-grid { grid-template-columns: minmax(0, 1fr) }
  .template-list ul { max-height: 30vh; overflow-y: auto }
  .template-list { padding: 0 0 var(--s-3); border: 0; border-bottom: 1px solid var(--line) }
}
@container (max-width: 400px) {
  .template-grid form { grid-template-columns: minmax(0, 1fr) }
}
</style>
