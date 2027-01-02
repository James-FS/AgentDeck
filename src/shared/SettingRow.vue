<script setup lang="ts">
import type { Component } from 'vue'
import { Info } from 'lucide-vue-next'
import { usePreferences } from '../app/preferences'

defineProps<{ title: string; icon?: Component; titleId?: string }>()
const ui = usePreferences()

function closeHelp(event: KeyboardEvent) {
  const details = event.currentTarget as HTMLDetailsElement
  if (details.open) {
    event.stopPropagation()
    details.open = false
    details.querySelector('summary')?.focus()
  }
}
</script>

<template>
  <div class="setting-row">
    <component v-if="icon" :is="icon" :size="20" aria-hidden="true" class="setting-row-icon"/>
    <div class="setting-row-copy">
      <div class="setting-row-heading">
        <strong :id="titleId">{{ title }}</strong>
        <details v-if="$slots.help" class="setting-row-help" @keydown.esc="closeHelp">
          <summary :aria-label="(ui.locale === 'zh' ? '说明：' : 'About: ') + title"><Info :size="14" aria-hidden="true"/></summary>
          <div class="setting-row-help-content"><slot name="help"/></div>
        </details>
      </div>
      <div v-if="$slots.description" class="setting-row-description"><slot name="description"/></div>
    </div>
    <div v-if="$slots.action" class="setting-row-actions"><slot name="action"/></div>
    <div v-if="$slots.body" class="setting-row-body"><slot name="body"/></div>
  </div>
</template>

<style scoped>
.setting-row { display:flex; flex-wrap:wrap; align-items:center; gap:var(--s-2) var(--s-3); min-height:56px; padding:var(--s-3) var(--s-4); min-width:0 }
.setting-row-icon { color:var(--quiet); flex:none }
.setting-row-copy { flex:1 1 168px; min-width:0; overflow-wrap:anywhere }
.setting-row-heading { display:flex; align-items:baseline; gap:var(--s-1); flex-wrap:wrap }
.setting-row-heading strong { color:var(--ink); font-size:var(--body); font-weight:550 }
.setting-row-description { margin-top:var(--s-1); color:var(--quiet); font-size:var(--meta); line-height:1.5; overflow-wrap:anywhere }
.setting-row-description :deep(p) { margin:0 }
.setting-row-actions { display:flex; flex-wrap:wrap; gap:var(--s-2); justify-content:flex-end; align-items:center; margin-inline-start:auto; max-width:100%; min-width:0 }
.setting-row-body { flex-basis:100%; min-width:0; overflow-wrap:anywhere }
.setting-row-help { position:relative }
.setting-row-help summary { display:grid; place-items:center; width:24px; height:24px; color:var(--quiet); border-radius:var(--r-xs); cursor:pointer; list-style:none }
.setting-row-help summary::-webkit-details-marker { display:none }
.setting-row-help summary:hover { background:var(--hover); color:var(--ink) }
.setting-row-copy:has(.setting-row-help[open]) .setting-row-heading { align-items:start }
.setting-row-help[open] { flex-basis:100%; }
.setting-row-help-content { color:var(--quiet); font-size:var(--meta); padding-block:var(--s-1); overflow-wrap:anywhere }
</style>
