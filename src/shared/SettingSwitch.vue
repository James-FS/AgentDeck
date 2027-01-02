<script setup lang="ts">
import { usePreferences } from '../app/preferences'
const props = defineProps<{ checked: boolean | null; label: string; disabled?: boolean; descriptionId?: string }>()
const emit = defineEmits<{ change: [value: boolean] }>()
const ui = usePreferences()
</script>
<template>
  <span class="setting-switch">
    <span aria-hidden="true">{{ checked === null ? (ui.locale === 'zh' ? '未知' : 'Unknown') : checked ? (ui.locale === 'zh' ? '开' : 'On') : (ui.locale === 'zh' ? '关' : 'Off') }}</span>
    <button type="button" role="switch" :aria-label="label" :aria-describedby="descriptionId" :aria-description="checked === null ? (ui.locale === 'zh' ? '状态未知' : 'State unknown') : undefined" :aria-checked="checked === true"
      :disabled="disabled || checked === null" @click="emit('change', !props.checked)">
      <span class="switch-thumb"/>
    </button>
  </span>
</template>
<style scoped>
.setting-switch { display:inline-flex; align-items:center; gap:var(--s-2); color:var(--quiet); font-size:var(--meta) }
.setting-switch button[role=switch] { flex:none; display:flex; align-items:center; justify-content:flex-start; width:44px; min-height:26px; padding:3px; border:1px solid var(--line-strong); background:var(--quiet); border-radius:var(--r-pill); }
.setting-switch button[aria-checked=true] { background:var(--solid); border-color:var(--solid) }
.setting-switch button[role=switch]:enabled:hover { background:var(--quiet); border-color:var(--ink) }
.setting-switch button[aria-checked=true]:enabled:hover { background:var(--solid) }
.switch-thumb { flex:none; width:18px; height:18px; border-radius:50%; background:var(--surface); box-shadow:var(--thumb-shadow) }
button[aria-checked=true] .switch-thumb { transform:translateX(18px) }
@media (prefers-reduced-motion:no-preference) { .switch-thumb { transition:transform .16s ease-out } }
@media (forced-colors:active) { .switch-thumb { border:1px solid currentColor } }
</style>
