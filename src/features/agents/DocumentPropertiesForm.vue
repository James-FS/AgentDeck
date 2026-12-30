<script setup lang="ts">
import { usePreferences } from '../../app/preferences'
import DeckSelect from '../../shared/DeckSelect.vue'
import type { DocumentCategory, DocumentProperties } from '../../generated/bindings'

const properties = defineModel<DocumentProperties>({ required: true })
const ui = usePreferences()
const categories: DocumentCategory[] = ['Instructions', 'Design', 'Progress', 'Decisions', 'Acceptance', 'Handoff', 'Reference']
</script>

<template>
  <div class="document-properties">
    <label>{{ ui.t.documents.alias }}<input v-model.trim="properties.alias" maxlength="64"></label>
    <label>{{ ui.t.documents.category }}
      <DeckSelect
        v-model="properties.category"
        :label="ui.t.documents.category"
        :options="categories.map(category => ({ value: category, label: ui.t.documents.categories[category] }))"
      />
    </label>
    <label>{{ ui.t.documents.position }}<input v-model.number="properties.position" type="number" min="0" max="4294967295" step="1" required></label>
    <label class="pin"><input v-model="properties.pinned" type="checkbox">{{ ui.t.documents.pinned }}</label>
  </div>
</template>

<style scoped>
.document-properties { display: flex; flex-wrap: wrap; gap: var(--s-2); align-items: end }
label { display: grid; gap: var(--s-1); color: var(--quiet); font-size: var(--small) }
label:first-child { flex: 1; min-width: 150px }
label :is(input:not([type=checkbox]), :deep(.deck-select-trigger)) { min-width: 0; width: 100% }
input[type=number] { max-width: 8ch }
.pin { display: flex; align-items: center; gap: var(--s-1); padding-block: var(--s-2) }
</style>
