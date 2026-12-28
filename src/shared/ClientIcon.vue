<script setup lang="ts">
import { Asterisk, SquareTerminal, Waves } from 'lucide-vue-next'
import type { Client } from '../generated/bindings'

defineProps<{ client: Client | undefined; label: string }>()
const symbols = { Codex: SquareTerminal, ClaudeCode: Asterisk, DeepSeekHarness: Waves }
</script>

<template>
  <span class="client-icon" :data-client="client" :title="label" role="img" :aria-label="label">
    <component v-if="client" :is="symbols[client]" :size="16" aria-hidden="true"/>
  </span>
</template>

<style scoped>
.client-icon { display:inline-flex; align-items:center; color:var(--agent-color); vertical-align:middle; flex:none }
</style>
