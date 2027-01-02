<script setup lang="ts">
import { isTauri } from '@tauri-apps/api/core'
import { ref } from 'vue'
import { usePreferences } from '../../app/preferences'
import InstructionsView from './InstructionsView.vue'
import InstructionTemplates from './InstructionTemplates.vue'

const ui = usePreferences()
const native = isTauri()
const view = ref<'instructions' | 'templates'>('instructions')
</script>

<template>
  <header data-tauri-drag-region="deep">
    <h1>{{ ui.t.instructions }}</h1>
    <div v-if="native" class="segmented main-switch">
      <button :aria-pressed="view === 'instructions'" @click="view = 'instructions'">{{ ui.t.instructionView.tab }}</button>
      <button :aria-pressed="view === 'templates'" @click="view = 'templates'">{{ ui.t.instructionTemplates.tab }}</button>
    </div>
  </header>
  <article class="instructions-page">
    <template v-if="native">
      <KeepAlive>
        <component :is="view === 'instructions' ? InstructionsView : InstructionTemplates"/>
      </KeepAlive>
    </template>
    <p v-else>{{ ui.t.desktop.desktopOnly }}</p>
  </article>
</template>

<style scoped>
.instructions-page { max-width: 1400px; padding: var(--s-4) var(--gutter); container-type: inline-size }
</style>
