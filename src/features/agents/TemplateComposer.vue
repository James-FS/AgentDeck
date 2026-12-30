<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { ArrowDown, ArrowUp, X } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import DeckSelect from '../../shared/DeckSelect.vue'
import { commands, type InstructionTemplateSummary, type TemplateApplication, type TemplateComposition, type TemplateVersion } from '../../generated/bindings'

const { existing } = defineProps<{ existing: TemplateVersion[] }>()
const emit = defineEmits<{ compose:[text: string, application: TemplateApplication] }>()
const ui = usePreferences()
const t = computed(() => ui.t.instructionTemplates)
const available = ref<InstructionTemplateSummary[]>([])
const ids = ref(existing.map(part => part.id))
const selected = ref('')
const composition = ref<TemplateComposition>()
const linked = ref(existing.length > 0)
const error = ref('')
const busy = ref(false)
watch(ids, () => { composition.value = undefined })

function move(index: number, step: number) {
  const next = [...ids.value]
  const to = index + step
  ;[next[index], next[to]] = [next[to], next[index]]
  ids.value = next
}

async function run() {
  busy.value = true
  error.value = ''
  try {
    const result = await commands.composeInstructionTemplates(ids.value)
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else composition.value = result.data
  } catch { error.value = ui.t.ReadFailed }
  finally { busy.value = false }
}

onMounted(async () => {
  try {
    const result = await commands.listInstructionTemplates()
    if (result.status === 'error') error.value = ui.t[result.error.kind]
    else available.value = result.data
  } catch { error.value = ui.t.ReadFailed }
})
</script>

<template>
  <div class="template-compose">
    <div class="heading-line">
      <DeckSelect
        v-model="selected"
        :label="t.choose"
        :disabled="busy"
        :options="[
          { value: '', label: t.choose },
          ...available
            .filter(item => !ids.includes(item.id))
            .map(item => ({ value: item.id, label: item.title, title: item.title })),
        ]"
      />
      <button type="button" :disabled="busy || !selected || ids.length === 16" @click="ids = [...ids, selected]; selected = ''">{{ ui.t.layout.add }}</button>
    </div>
    <ol>
      <li v-for="(id, index) in ids" :key="id">
        <span>{{ available.find(item => item.id === id)?.title ?? id }}</span>
        <button type="button" class="ghost" :aria-label="t.up" :disabled="busy || index === 0" @click="move(index, -1)"><ArrowUp :size="14"/></button>
        <button type="button" class="ghost" :aria-label="t.down" :disabled="busy || index + 1 === ids.length" @click="move(index, 1)"><ArrowDown :size="14"/></button>
        <button type="button" class="ghost" :aria-label="t.removePart" :disabled="busy" @click="ids = ids.filter(part => part !== id)"><X :size="14"/></button>
      </li>
    </ol>
    <p v-if="error" role="alert">{{ error }}</p>
    <button type="button" :disabled="busy || !ids.length" @click="run">{{ t.preview }}</button>
    <template v-if="composition">
      <pre>{{ composition.text }}</pre>
      <label class="heading-line"><input v-model="linked" type="checkbox">{{ t.track }}</label>
      <button type="button" @click="emit('compose', composition.text, { parts: composition.parts, linked })">{{ t.append }}</button>
    </template>
  </div>
</template>

<style scoped>
.template-compose { padding-block: 12px; border-block: 1px solid var(--line); display: grid; grid-template-columns: minmax(0,1fr); gap: var(--s-2); justify-items: start; min-width: 0; color: var(--ink); font-size: var(--meta) }
.heading-line { max-width: 100% }
.heading-line :deep(.deck-select-trigger) { width: auto; flex: 1 1 200px; max-width: 100% }
ol { display: grid; gap: var(--s-1); margin: 0; width: 100% }
li { display: flex; align-items: center; gap: var(--s-1) }
li span { flex: 1; min-width: 0; overflow-wrap: anywhere }
pre { width: 100%; overflow-wrap: anywhere; white-space: pre-wrap; background: var(--panel); padding: var(--s-2); border-radius: var(--r-sm); font: var(--meta)/1.5 Consolas, monospace }
</style>
