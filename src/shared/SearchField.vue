<script setup lang="ts">
import { Search, X } from 'lucide-vue-next'
import { usePreferences } from '../app/preferences'

const model = defineModel<string>({ required: true })
withDefaults(defineProps<{
  label: string
  placeholder?: string
}>(), {
  placeholder: undefined,
})
const emit = defineEmits<{
  clear: []
  submit: []
}>()

const ui = usePreferences()

function clear() {
  model.value = ''
  emit('clear')
}
</script>

<template>
  <label class="search-field">
    <Search :size="14" aria-hidden="true"/>
    <input
      v-model="model"
      type="text"
      :placeholder="placeholder ?? label"
      :aria-label="label"
      @keyup.enter="emit('submit')"
    >
    <button
      v-if="model"
      type="button"
      class="clear-search"
      :aria-label="ui.t.clear"
      @click="clear"
    >
      <X :size="14" aria-hidden="true"/>
    </button>
  </label>
</template>
