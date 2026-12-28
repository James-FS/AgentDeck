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
    <summary>{{ ui.t.previewBody }}</summary>
    <p v-if="loading" role="status">{{ ui.t.desktop.loading }}</p>
    <p v-else-if="error" role="alert">{{ error }}</p>
    <template v-else-if="data">
      <div class="body" tabindex="0">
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
.preview { border-block:1px solid var(--line); padding-block:6px }
.preview summary { color:var(--ink) }
.preview[open] > summary { color:var(--accent) }
.body { overflow:auto; max-height:44vh; line-height:1.7; margin:8px 0; padding:12px 16px; background:var(--panel); border-radius:6px }
.body pre { white-space:pre-wrap; padding:10px; border-radius:6px; background:var(--hover); font-size:var(--meta) }
.body h3 { margin:12px 0 6px; font-size:var(--title) }
.body p { white-space:pre-wrap; margin:4px 0 }
code { display:block }
</style>
