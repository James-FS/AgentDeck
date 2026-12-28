<script setup lang="ts">
import { ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { commands, type DesktopError } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import { summaryTokens, useSummary } from './useSummary'
import QuotaSummary from './QuotaSummary.vue'

const ui = usePreferences()
const { summary, error, loading, read } = useSummary(true)
const actionError = ref<DesktopError>()
const busy = ref(false)
async function run(action: 'open' | 'refresh' | 'close') {
  busy.value = true
  actionError.value = undefined
  try {
    if (action === 'close') await getCurrentWindow().close()
    else {
      const result = await (action === 'open' ? commands.openMainWindow(null) : commands.refreshAll())
      if (result.status === 'error') actionError.value = result.error
      else if (action === 'refresh') await read()
    }
  } catch (error) {
    console.error(error)
    actionError.value = action === 'refresh' ? 'Event' : 'Window'
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <main class="popover">
    <header><strong>AgentDeck</strong><button :disabled="busy" @click="run('close')">{{ ui.t.desktop.close }}</button></header>
    <article>
      <p v-if="loading && !summary" role="status">{{ ui.t.desktop.loading }}</p>
      <p v-if="actionError || error" role="alert">{{ ui.t.desktop.errors[(actionError || error)!] }}</p>
      <template v-if="summary">
        <h2>{{ ui.t.today }}</h2>
        <p class="total">{{ summary.today ? summaryTokens(summary.today)?.toLocaleString(ui.locale) ?? ui.t.desktop.unknown : ui.t.desktop.noRecord }}</p>
        <QuotaSummary :quotas="summary.quotas"/>
      </template>
      <div class="flex flex-wrap gap-2">
        <button :disabled="busy" @click="run('open')">{{ ui.t.desktop.openMain }}</button>
        <button :disabled="busy" @click="run('refresh')">{{ ui.t.desktop.refresh }}</button>
      </div>
    </article>
  </main>
</template>

<style scoped>
.popover { height:100vh; overflow:auto; }
header { justify-content:space-between; }
.total { font-size:var(--kpi); font-weight:600; color:var(--ink); font-variant-numeric:tabular-nums }
.popover article { padding:16px 20px }
.popover article > .flex { margin-top:24px }
</style>
