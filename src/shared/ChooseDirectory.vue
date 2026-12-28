<script setup lang="ts">
import { ref } from 'vue'
import { FolderOpen } from 'lucide-vue-next'
import { usePreferences } from '../app/preferences'
import { commands } from '../generated/bindings'

const emit = defineEmits<{ selected:[path:string] }>()
const ui = usePreferences()
const error = ref('')
const busy = ref(false)
async function choose() {
  error.value = ''
  busy.value = true
  try {
    const result = await commands.chooseDirectory()
    if (result.status === 'error') error.value = ui.t[result.error.kind] + ' · ' + result.error.context
    else if (result.data !== null) emit('selected',result.data)
  } catch (failure) {
    console.error(failure)
    error.value = ui.t.error
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <button type="button" class="heading-line" :disabled="busy" @click="choose">
    <FolderOpen :size="15" aria-hidden="true"/>{{ ui.t.chooseFolder }}
  </button>
  <p v-if="error" role="alert">{{ error }}</p>
</template>
