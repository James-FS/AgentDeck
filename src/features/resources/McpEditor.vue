<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from 'vue'
import { usePreferences } from '../../app/preferences'
import { protectDraft } from '../../app/desktop'
import { operationError } from '../../app/translations'
import { commands, type Edit, type Error_Serialize, type Issue_Serialize, type Meta } from '../../generated/bindings'
import DeckSelect from '../../shared/DeckSelect.vue'

const props = defineProps<{ bindingId: string; target: string }>()
const emit = defineEmits<{ close: []; saved: [id: string, bindingId: string] }>()
const ui = usePreferences()
const fields = ['Command', 'Args', 'Env', 'Cwd', 'Url', 'Headers', 'Enabled', 'Transport'] as const
const mode = ref<'raw' | 'field'>('raw')
const field = ref<typeof fields[number]>('Command')
const value = ref('')
const enabled = ref(true)
const raw = ref('')
const meta = ref<Meta>()
const issues = ref<Issue_Serialize[]>()
const pending = ref<Edit>()
const error = ref<Error_Serialize>()
const validationFailed = ref(false)
const busy = ref(false)
const touchedEnabled = ref(false)
protectDraft(() => !!(pending.value || raw.value || value.value || touchedEnabled.value || busy.value && meta.value))
let revision = 0

watch(() => props.bindingId, async bindingId => {
  const request = ++revision
  mode.value = 'raw'
  field.value = 'Command'
  enabled.value = true
  touchedEnabled.value = false
  raw.value = ''
  value.value = ''
  meta.value = undefined
  pending.value = undefined
  issues.value = undefined
  error.value = undefined
  validationFailed.value = false
  busy.value = true
  const result = await commands.readMcpConfigMeta(bindingId)
  if (request !== revision) return
  busy.value = false
  if (result.status === 'error') error.value = result.error
  else meta.value = result.data
}, { immediate: true })

watch([raw, mode], () => {
  issues.value = undefined
  validationFailed.value = false
})
onBeforeUnmount(() => { ++revision })

async function validate(config: Meta) {
  const request = revision
  const content = raw.value
  issues.value = undefined
  validationFailed.value = false
  error.value = undefined
  busy.value = true
  try {
    const result = await commands.validateMcpConfig(config.format, content)
    if (request === revision && content === raw.value) issues.value = result
  } catch {
    if (request === revision) validationFailed.value = true
  } finally {
    if (request === revision) busy.value = false
  }
}

function fieldEdit(): Edit | undefined {
  switch (field.value) {
    case 'Command': return { Command: value.value }
    case 'Cwd': return { Cwd: value.value }
    case 'Url': return { Url: value.value }
    case 'Transport': return { Transport: value.value }
    case 'Enabled': return { Enabled: enabled.value }
  }
  let data: unknown
  try {
    data = JSON.parse(value.value)
  } catch {
    return
  }
  if (field.value === 'Args') {
    if (Array.isArray(data) && data.every(item => typeof item === 'string')) return { Args: data }
    return
  }
  if (!data || typeof data !== 'object' || Array.isArray(data)) return
  const entries = Object.entries(data)
  if (!entries.every(([, item]) => typeof item === 'string')) return
  const map: Record<string, string> = Object.fromEntries(entries)
  return field.value === 'Env' ? { Env: map } : { Headers: map }
}

function review() {
  error.value = undefined
  const edit = mode.value === 'raw' ? { Raw: raw.value } : fieldEdit()
  if (edit) pending.value = edit
  else error.value = 'InvalidConfig'
}

async function save(config: Meta, edit: Edit) {
  const request = revision
  const bindingId = props.bindingId
  pending.value = undefined
  error.value = undefined
  busy.value = true
  try {
    const result = await commands.saveMcpServer(bindingId, config.token, edit)
    if (request !== revision) return
    if (result.status === 'error') error.value = result.error
    else emit('saved', result.data, bindingId)
  } finally {
    if (request === revision) busy.value = false
  }
}
</script>

<template>
  <article>
    <div class="heading-line">
      <h1>{{ ui.t.mcpEdit }}</h1>
      <button class="ghost" :disabled="busy" @click="emit('close')">{{ ui.t.compareResourceBack }}</button>
    </div>
    <code>{{ target }}</code>
    <p>{{ ui.t.mcpEditorPrivacy }}</p>
    <p v-if="busy" role="status">{{ ui.t.mcpWorking }}</p>
    <p v-if="error" role="alert">{{ operationError(ui.t, error) }}</p>
    <p v-if="validationFailed" role="alert">{{ ui.t.mcpCheckFailed }}</p>
    <template v-if="meta">
      <fieldset :disabled="busy || !!pending" class="editor">
        <label>
          {{ ui.t.mcpEditMode }}
          <DeckSelect
            v-model="mode"
            :label="ui.t.mcpEditMode"
            :options="[
              { value: 'raw', label: ui.t.mcpRaw },
              { value: 'field', label: ui.t.mcpField },
            ]"
          />
        </label>
        <template v-if="mode === 'raw'">
          <label class="source">{{ ui.t.mcpRawContents }} · {{ meta.format.toUpperCase() }}
            <textarea v-model="raw" :aria-label="ui.t.mcpRawContents" rows="10" autocomplete="off" spellcheck="false"/>
          </label>
          <button :disabled="!raw.trim()" @click="validate(meta)">{{ ui.t.mcpCheck }}</button>
        </template>
        <template v-else>
          <p>{{ ui.t.mcpExistingField }}</p>
          <label>{{ ui.t.mcpField }}
            <DeckSelect
              v-model="field"
              :label="ui.t.mcpField"
              :options="fields.map(key => ({ value: key, label: ui.t.mcpFields[key] }))"
              @change="value = ''"
            />
          </label>
          <label v-if="field === 'Enabled'"><input v-model="enabled" type="checkbox" @change="touchedEnabled = true"> {{ ui.t.mcpFields.Enabled }}</label>
          <label v-else class="editor">{{ ui.t.mcpValue }}
            <textarea v-model="value" rows="3" autocomplete="off" spellcheck="false"/>
          </label>
          <p v-if="field === 'Args'">{{ ui.t.mcpArrayHelp }}</p>
          <p v-if="field === 'Env' || field === 'Headers'">{{ ui.t.mcpMapHelp }}</p>
        </template>
        <button class="primary" :disabled="mode === 'raw' && issues?.length !== 0" @click="review">{{ ui.t.skillReviewSave }}</button>
      </fieldset>
      <template v-if="mode === 'raw' && issues">
        <p v-if="!issues.length" role="status">{{ ui.t.mcpCheckPassed }}</p>
        <ul v-else :aria-label="ui.t.mcpIssues">
          <li v-for="(issue, index) in issues" :key="index">
            {{ ui.t.mcpIssueError }} · {{ ui.t.mcpCategories[issue.category] ?? issue.category }} · {{ issue.field }}
            <template v-if="issue.server !== null"> · {{ ui.t.mcpServerLocation(issue.server) }}</template>
            <template v-if="issue.line !== null"> · {{ ui.t.compareLine(issue.line) }}</template>
          </li>
        </ul>
      </template>
      <template v-if="pending">
        <p>{{ ui.t.mcpSaveImpact }}</p>
        <button class="primary" @click="save(meta, pending)">{{ ui.t.skillConfirmSave }}</button>
        <button @click="pending = undefined">{{ ui.t.cancel }}</button>
      </template>
    </template>
  </article>
</template>

<style scoped>
.heading-line { justify-content: space-between; margin-bottom: 8px }
h1 { margin: 0; font-size: var(--title) }
p, li { margin-block: 8px; font-size: var(--meta) }
code { font: var(--small)/1.5 Consolas, monospace; user-select: all }
.editor { display: flex; align-items: end; flex-wrap: wrap; gap: var(--s-3); margin-block: var(--s-4); padding-block: var(--s-4); border-block: 1px solid var(--line); min-width: 0 }
.editor :is(.source, p) { flex-basis: 100% }
.editor :is(label, select, .deck-select-trigger) { min-width: 0; max-width: 100% }
.editor label:has(input[type=checkbox]) { display: flex; align-items: center; min-height: 30px }
.editor label { display: grid; gap: 4px; font-size: var(--small); color: var(--quiet) }
textarea { width: 100%; padding: var(--s-2) var(--s-3); border: 1px solid var(--line-strong); border-radius: var(--r-sm); background: var(--surface); color: var(--ink); font: var(--meta)/1.5 Consolas, monospace }
</style>
