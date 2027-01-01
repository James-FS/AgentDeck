<script setup lang="ts">
import { usePreferences } from '../../app/preferences'

const ui = usePreferences()
const mode = defineModel<'tokens' | 'cache' | 'performance'>({ required: true })
</script>

<template>
  <div class="segmented" role="group" :aria-label="ui.t.insights.metric">
    <button :aria-pressed="mode === 'tokens'" @click="mode = 'tokens'">{{ ui.t.layout.tokenView }}</button>
    <button :aria-pressed="mode === 'cache'" @click="mode = 'cache'">{{ ui.t.insights.cache }}</button>
    <button :aria-pressed="mode === 'performance'" @click="mode = 'performance'">{{ ui.t.layout.performance }}</button>
  </div>
</template>
