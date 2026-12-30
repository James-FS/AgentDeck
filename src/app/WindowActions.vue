<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { usePreferences } from './preferences'

const emit = defineEmits<{ failure: [failed: boolean] }>()
const ui = usePreferences()
const current = getCurrentWindow()
const maximized = ref(false)
const sizeLabel = computed(() => maximized.value ? ui.t.layout.restore : ui.t.layout.maximize)

async function syncSize() {
  try {
    maximized.value = await current.isMaximized()
    emit('failure', false)
  } catch (error) {
    console.error(error)
    emit('failure', true)
  }
}

async function act(action: 'minimize' | 'toggleMaximize' | 'close') {
  try {
    // close() requests the normal close event, including the unsaved draft guard.
    await current[action]()
  } catch (error) {
    console.error(error)
    emit('failure', true)
  }
}
onMounted(() => {
  void syncSize()
  window.addEventListener('resize', syncSize)
})
onUnmounted(() => window.removeEventListener('resize', syncSize))
</script>

<template>
  <div class="window-actions">
    <button :aria-label="ui.t.layout.minimize" :title="ui.t.layout.minimize" @click="act('minimize')"><span aria-hidden="true">&#xE921;</span></button>
    <button :aria-label="sizeLabel" :title="sizeLabel" @click="act('toggleMaximize')"><span aria-hidden="true">{{ maximized ? '\uE923' : '\uE922' }}</span></button>
    <button class="close-window" :aria-label="ui.t.layout.closeWindow" :title="ui.t.layout.closeWindow" @click="act('close')"><span aria-hidden="true">&#xE8BB;</span></button>
  </div>
</template>

<style scoped>
.window-actions {
  position: absolute;
  inset: 0 0 auto auto;
  z-index: 5;
  display: flex;
  width: var(--caption-width);
  height: var(--bar-height);
  align-items: stretch;
}
.window-actions::before {
  content: '';
  height: 16px;
  border-left: 1px solid var(--line-strong);
  align-self: center;
}
button {
  flex: 1;
  display: grid;
  place-items: center;
  font: 10px/1 "Segoe Fluent Icons", "Segoe MDL2 Assets";
}
button:hover { background: var(--hover) }
button:active { background: var(--line) }
.close-window:hover { background: #c42b1c; color: white } /* ui-token-ignore: Windows 11 native close caption button color */
.close-window:active { background: #aa261a } /* ui-token-ignore: Windows 11 native close caption button color */
@media (forced-colors:active) {
  button:hover { background: Highlight; color: HighlightText }
}
</style>
