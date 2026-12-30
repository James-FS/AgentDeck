<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { FileSearch, Plus, X } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { instanceLabel } from '../../shared/display'
import DeckSelect from '../../shared/DeckSelect.vue'
import { commands, type Agent, type Entry_Serialize, type ProfileImpact, type ProfileRequirement, type ResourceKind, type ProjectDocument, type InstructionTemplateSummary } from '../../generated/bindings'

const { projectId } = defineProps<{ projectId: string }>()
const ui = usePreferences()
const t = computed(() => ui.t.profile)
const instances = ref<Agent[]>([])
const instance = ref('')
const kind = ref<ResourceKind>('Skill')
const keyword = ref('')
const available = ref<Entry_Serialize[]>([])
const selected = ref('')
const requirements = ref<(ProfileRequirement & { name: string })[]>([])
const documents = ref<ProjectDocument[]>([])
const templates = ref<InstructionTemplateSummary[]>([])
const targetDocument = ref('')
const templateIds = ref<string[]>([])
const impacts = ref<ProfileImpact[]>()
const error = ref('')
const busy = ref(false)

function name(entry: Entry_Serialize) {
  const definition = entry.definition
  if (definition.Skill) return definition.Skill.name
  if (definition.Mcp) return definition.Mcp.key
  if (definition.Plugin) return definition.Plugin.name
  return definition.Catalog.name
}

async function request(action: () => Promise<void>) {
  error.value = ''
  busy.value = true
  try { await action() }
  catch { error.value = ui.t.ReadFailed }
  finally { busy.value = false }
}

function search() {
  return request(async () => {
    const result = await commands.listInventory({
      kind: kind.value, instance: instance.value, keyword: keyword.value.trim(),
      favorite: false, authored: false, offset: 0,
    })
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else {
      available.value = result.data.items.filter(entry => typeof entry.scope === 'string' || entry.scope.Project.id === projectId)
      selected.value = ''
    }
  })
}

function add() {
  const entry = available.value.find(item => item.binding_id === selected.value)
  if (!entry || requirements.value.some(item => item.binding_id === entry.binding_id)) return
  requirements.value = [...requirements.value, { binding_id: entry.binding_id, enabled: true, name: name(entry) }]
  selected.value = ''
}

function preview() {
  return request(async () => {
    const result = await commands.previewAgentProfile(projectId, instance.value, requirements.value.map(({ binding_id, enabled }) => ({ binding_id, enabled })),
      targetDocument.value && templateIds.value.length ? { document_id: targetDocument.value, template_ids: templateIds.value } : null)
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else impacts.value = result.data.template ? [...result.data.resources, result.data.template] : result.data.resources
  })
}

watch(instance, () => { available.value = []; selected.value = ''; requirements.value = [] })
watch([requirements, targetDocument, templateIds], () => { impacts.value = undefined }, { deep: true })
onMounted(() => request(async () => {
  const [agents, bound, fragments] = await Promise.all([
    commands.listAgents(), commands.listProjectDocuments(projectId), commands.listInstructionTemplates(),
  ])
  if (agents.status === 'error') error.value = ui.t[agents.error.kind]
  else instances.value = agents.data
  if (bound.status === 'error') error.value = ui.t[bound.error.kind]
  else documents.value = bound.data
  if (fragments.status === 'error') error.value = ui.t[fragments.error.kind]
  else templates.value = fragments.data
}))
</script>

<template>
  <section class="agent-profile" :aria-label="t.title">
    <p>{{ t.readonly }}</p>
    <form class="profile-controls" @submit.prevent="search">
      <label>{{ ui.t.desktop.instance }}<DeckSelect
        v-model="instance"
        :label="ui.t.desktop.instance"
        :placeholder="ui.t.instructionView.chooseInstance"
        :disabled="busy"
        required
        :options="instances.map(item => ({ value: item.id, label: instanceLabel(item.id), title: item.root }))"
      /></label>
      <label>{{ ui.t.resources }}<DeckSelect
        v-model="kind"
        :label="ui.t.resources"
        :disabled="busy"
        :options="[{ value: 'Skill', label: 'Skill' }, { value: 'Mcp', label: 'MCP' }]"
      /></label>
      <label>{{ ui.t.search }}<input v-model="keyword" type="search" :disabled="busy"></label>
      <button :disabled="busy || !instance">{{ t.find }}</button>
    </form>
    <div v-if="available.length" class="profile-controls">
      <label>{{ t.resource }}<DeckSelect
        v-model="selected"
        :label="t.resource"
        :disabled="busy"
        :options="[
          { value: '', label: t.choose },
          ...available
            .filter(entry => !requirements.some(item => item.binding_id === entry.binding_id))
            .map(entry => ({ value: entry.binding_id, label: `${name(entry)} · ${entry.target}`, title: `${name(entry)} · ${entry.target}` })),
        ]"
      /></label>
      <button :disabled="busy || !selected || requirements.length === 50" @click="add"><Plus :size="14" aria-hidden="true"/>{{ ui.t.layout.add }}</button>
    </div>
    <ul v-if="requirements.length" class="requirements">
      <li v-for="requirement in requirements" :key="requirement.binding_id">
        <span>{{ requirement.name }}</span>
        <DeckSelect
          v-model="requirement.enabled"
          :disabled="busy"
          :label="t.desired + ' · ' + requirement.name"
          :options="[
            { value: true, label: ui.t.skillEnable },
            { value: false, label: ui.t.skillDisable },
          ]"
        />
        <button class="ghost" :disabled="busy" :aria-label="t.remove + ' · ' + requirement.name" @click="requirements = requirements.filter(item => item !== requirement)"><X :size="14"/></button>
      </li>
    </ul>
    <details v-if="templates.length && documents.length">
      <summary>{{ ui.t.instructionTemplates.title }}</summary>
      <label>{{ ui.t.documents.title }}<DeckSelect
        v-model="targetDocument"
        :label="ui.t.documents.title"
        :disabled="busy"
        :options="[
          { value: '', label: t.chooseDocument },
          ...documents.map(document => ({ value: document.id, label: document.properties.alias || document.path, title: document.path })),
        ]"
      /></label>
      <label v-for="template in templates" :key="template.id" class="template-check">
        <input v-model="templateIds" type="checkbox" :value="template.id" :disabled="busy || (!templateIds.includes(template.id) && templateIds.length === 16)">{{ template.title }}
      </label>
    </details>
    <button class="primary" :disabled="busy || !instance || (!requirements.length && !(targetDocument && templateIds.length))" @click="preview"><FileSearch :size="14" aria-hidden="true"/>{{ t.preview }}</button>
    <p v-if="error" role="alert">{{ error }}</p>
    <p v-if="busy" role="status">{{ ui.t.desktop.loading }}</p>
    <dl v-if="impacts" class="impact-list">
      <div v-for="impact in impacts" :key="impact.binding_id" :data-impact="impact.state">
        <dt>{{ impact.name }} <small>{{ t.states[impact.state] }}</small></dt>
        <dd><code>{{ impact.path }}</code></dd>
        <dd v-if="impact.global" class="global-impact">{{ t.global }}</dd>
      </div>
    </dl>
  </section>
</template>

<style scoped>
.agent-profile { display: grid; grid-template-columns: minmax(0, 1fr); max-width: 960px; justify-items: start; gap: var(--s-3); font-size: var(--meta) }
p, dl, dd { margin: 0 }
.profile-controls { width: 100%; display: flex; flex-wrap: wrap; align-items: end; gap: var(--s-2); max-width: 100% }
label { display: grid; min-width: 0; max-width: 100%; gap: var(--s-1); color: var(--quiet); font-size: var(--small) }
:deep(.deck-select-trigger) { min-width: 0; max-width: 100% }
.profile-controls label:first-child { flex: 1 1 180px }
.profile-controls label:last-of-type { flex: 1 1 190px }
.profile-controls :is(:deep(.deck-select-trigger), input) { height: 32px; font-size: var(--meta) }
.requirements, .impact-list { width: 100%; margin: 0 }
.requirements { border-block: 1px solid var(--line) }
.impact-list { display: block; padding: 0 }
.impact-list dt { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 4px }
.impact-list [data-impact=Satisfied] small { color: var(--accent) }
.impact-list :is([data-impact=Conflict], [data-impact=Unsupported]) small, .global-impact { color: var(--warn) }
.impact-list dd { margin-top: 4px }
details { max-width: 100% }
.requirements li { display: flex; align-items: center; gap: var(--s-2); padding-block: var(--s-1) }
.requirements :deep(.deck-select-trigger) { width: auto; flex: none; min-width: 104px }
.requirements span { flex: 1; min-width: 0; overflow-wrap: anywhere }
.impact-list > div { padding-block: var(--s-3); overflow-wrap: anywhere }
.impact-list > div + div { border-top: 1px solid var(--line); overflow-wrap: anywhere }
dt { color: var(--ink); font-weight: 600 }
small, dd { color: var(--quiet); font-size: var(--small); font-weight: 400 }
small { margin-inline-start: var(--s-2) }
.template-check { display: flex; align-items: center; padding-block: var(--s-1) }
</style>
