<script setup lang="ts">
import { computed } from 'vue'
import { usePreferences } from '../../app/preferences'
import { Puzzle } from 'lucide-vue-next'
import { useExtensions } from './useExtensions'

const props = defineProps<{enabledOnly: boolean; otherVisible?: boolean}>()
const ui=usePreferences()
const words=computed(()=>ui.locale === 'zh' ? {builtIn:'内置',empty:'没有已启用的扩展。',none:'没有可用的内置扩展。'} : {builtIn:'Built-in',empty:'No extensions enabled.',none:'No built-in extensions available.'})
const { labels, entries, pending, failure, run } = useExtensions()
const visible=computed(()=>entries.value.filter(entry=>!props.enabledOnly || entry.enabled))
</script>

<template>
  <section id="extensions" :aria-label="labels.label">
    <p v-if="!visible.length && !otherVisible" role="status">{{ enabledOnly ? words.empty : words.none }}</p>
    <div v-for="entry in visible" :key="entry.id" :id="'extension-'+entry.id" class="local-extension" tabindex="-1" :aria-label="entry.displayName" role="group">
      <img v-if="entry.icon" :src="'data:image/png;base64,' + entry.icon" width="56" height="56" alt="">
      <Puzzle v-else :size="28" aria-hidden="true" />
      <div class="detail">
        <div class="name"><strong>{{ entry.displayName }}</strong><small>v{{ entry.version }}</small>
          <span v-if="entry.enabled" class="enabled">{{ ui.locale === 'zh' ? '已启用' : 'Enabled' }}</span>
          <span :class="{live:entry.visible}">{{ !entry.enabled ? labels.off : entry.visible ? labels.visible : labels.hidden }}</span>
        </div>
        <p>{{ entry.descriptionText }}</p>
        <small>{{ words.builtIn }} · {{ labels.overlay }}<template v-if="entry.activity"> · {{ labels.activity }}</template></small>
        <p v-if="entry.enabled && entry.failed" role="alert">{{ labels.failed }}</p>
      </div>
      <div class="controls">
        <button v-if="!entry.enabled" type="button" class="primary" :disabled="pending" @click="run(entry,'Enable')">{{ labels.enable }}</button>
        <template v-else>
          <button v-if="entry.visible" type="button" :disabled="pending" @click="run(entry,'Hide')">{{ labels.hide }}</button>
          <button v-else type="button" class="primary" :disabled="pending" @click="run(entry,'Show')">{{ entry.displayTitle }}</button>
          <button type="button" class="ghost" :disabled="pending" @click="run(entry,'Disable')">{{ labels.disable }}</button>
        </template>
      </div>
    </div>
    <small v-if="entries.some(e=>e.enabled)">{{ labels.shortcut }}</small>
    <p v-if="failure" role="alert">{{ failure }}</p>
  </section>
</template>

<style scoped>
.local-extension { width:100%; display:grid; grid-template-columns:56px minmax(0,1fr); align-items:start; gap:var(--s-2) var(--s-3); padding-block:var(--s-4); border-top:1px solid var(--line) }
.local-extension > img { image-rendering:pixelated }
.detail { min-width:0; overflow-wrap:anywhere }
.name,.controls { display:flex; gap:8px; align-items:center; flex-wrap:wrap }
.name strong { font-size:var(--body) }
.name .enabled { color:var(--ink) }
.name span { color:var(--quiet); font-size:var(--small) }
.name .live { color:var(--accent) }
p { margin:3px 0 }
.controls { grid-column:2 }
@container (max-width:360px) {
  .controls { grid-column:1 / -1 }
}
</style>
