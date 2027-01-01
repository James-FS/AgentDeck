<script setup lang="ts">
import { ref, type Component } from 'vue'
import { Copy } from 'lucide-vue-next'
import { usePreferences } from '../app/preferences'
import SettingRow from './SettingRow.vue'

const props = defineProps<{ title: string; url: string; icon?: Component }>()
const ui = usePreferences()
const copied = ref<boolean>()
async function copy() {
  try {
    await navigator.clipboard.writeText(props.url)
    copied.value = true
  } catch {
    copied.value = false
  }
}
</script>

<template>
  <SettingRow :title="title" :icon="icon">
    <template #description>
      <code class="reference-url">{{ url }}</code>
      <span v-if="copied === true" class="reference-result" role="status">{{ ui.locale === 'zh' ? '已复制' : 'Copied' }}</span>
      <span v-else-if="copied === false" class="reference-result" role="alert">{{ ui.locale === 'zh' ? '无法复制，请手动选中链接。' : 'Could not copy. Select the address to copy it.' }}</span>
    </template>
    <template #action>
      <button type="button" :aria-label="(ui.locale === 'zh' ? '复制链接：' : 'Copy link: ') + title" @click="copy"><Copy :size="14" aria-hidden="true"/>{{ ui.locale === 'zh' ? '复制链接' : 'Copy link' }}</button>
    </template>
  </SettingRow>
</template>
<style scoped>
.reference-url { display:block; user-select:all; overflow-wrap:anywhere; font-size:var(--small); line-height:1.45 }
.reference-result { display:block; margin-top:var(--s-1) }
</style>
