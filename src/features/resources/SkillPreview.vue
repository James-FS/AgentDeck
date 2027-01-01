<script setup lang="ts">
import { ref } from 'vue'
import { usePreferences } from '../../app/preferences'
import { commands, type SkillPreview } from '../../generated/bindings'

const props = defineProps<{ id:string; version:string }>()
const ui = usePreferences()
const data = ref<SkillPreview>()
const loading = ref(false)
const error = ref('')

async function open(event: Event) {
  if (!(event.target as HTMLDetailsElement).open || loading.value) return
  loading.value = true
  error.value = ''
  data.value = undefined
  try {
    const result = await commands.previewSkill(props.id, props.version)
    if (result.status === 'ok') data.value = result.data
    else error.value = ui.t[result.error.kind] + ' · ' + result.error.context
  } catch (failure) {
    console.error(failure)
    error.value = ui.t.error
  } finally {
    loading.value = false
  }
}

// Render blocks as text only. Never load embedded HTML, links or images.
function blocks(text:string) {
  const result: { tag:'pre'|'h3'|'p'; text:string }[] = []
  const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/)
  let fence = ''
  for (const [i,line] of lines.entries()) {
    if (fence) {
      if (line.trim() === fence) fence = ''
      else result[result.length - 1].text += line + '\n'
    } else if (line.startsWith('```') || (i === 0 && line === '---')) {
      fence = line.slice(0,3)
      result.push({ tag:'pre', text:'' })
    } else if (/^#{1,6} /.test(line)) {
      result.push({ tag:'h3', text:line.replace(/^#+ /,'') })
    } else if (line.trim()) {
      result.push({ tag:'p', text:line.replace(/^[-*] /,'• ') })
    }
  }
  return result
}
</script>

<template>
  <details class="preview" @toggle="open">
    <summary><h2>{{ ui.t.previewBody }}</h2></summary>
    <p v-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-else-if="error" role="alert">{{ error }}</p>
    <template v-else-if="data">
      <div class="body" tabindex="0" role="region" :aria-label="ui.t.previewBody">
        <component v-for="(block,i) in blocks(data.text)" :key="i" :is="block.tag">{{ block.text }}</component>
      </div>
      <details v-if="data.entries.length">
        <summary>{{ ui.t.packageFiles }} · {{ data.entries.length }}</summary>
        <code v-for="entry in data.entries" :key="entry">{{ entry }}</code>
      </details>
    </template>
  </details>
</template>

<style scoped>
.preview { border-bottom: 1px solid var(--line); padding-block: var(--s-2) }
.preview h2 { display: inline; margin: 0; font: inherit; color: inherit }
.preview summary { color: var(--ink); font-weight: 550 }
.preview[open] > summary { color: var(--accent) }
.body {
  overflow: auto;
  max-height: 60vh;
  overflow-wrap: anywhere;
  line-height: 1.65;
  margin: var(--s-2) 0;
  padding: var(--s-3) var(--s-4);
  border-left: 2px solid var(--line);
  font-size: var(--meta);
}
.body pre {
  white-space: pre-wrap;
  padding: var(--s-2) var(--s-3);
  border-radius: var(--r-sm);
  background: var(--panel);
  font: var(--small)/1.55 Consolas, monospace;
}
.body h3 { margin: var(--s-3) 0 4px; font-size: var(--body); font-weight: 600; color: var(--ink) }
.body h3:first-child { margin-top: 0 }
.body p { white-space: pre-wrap; margin: 4px 0; color: var(--ink) }
code { display: block; font: var(--small)/1.6 Consolas, monospace; color: var(--quiet) }
</style>
