<script setup lang="ts">
import { ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { RefreshCw, X } from 'lucide-vue-next'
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
    <header class="pop-head">
      <div class="pop-brand"><span class="deck-mark" aria-hidden="true"/><h1 translate="no">AgentDeck</h1></div>
      <button class="ghost pop-close" :disabled="busy" @click="run('close')" :title="ui.t.desktop.close"><X :size="16" aria-hidden="true"/><span class="sr-only">{{ ui.t.desktop.close }}</span></button>
    </header>
    <article class="pop-body">
      <p v-if="loading && !summary" role="status">{{ ui.t.desktop.loading }}</p>
      <p v-if="actionError || error" role="alert">{{ ui.t.desktop.errors[(actionError || error)!] }}</p>
      <template v-if="summary">
        <div class="pop-kpi">
          <div>
            <h2>{{ ui.t.today }}</h2>
            <p class="total">{{ summary.today ? summaryTokens(summary.today)?.toLocaleString(ui.locale) ?? ui.t.desktop.unknown : ui.t.desktop.noRecord }}</p>
          </div>
          <div v-if="summary.today" class="request-count">
            <h2>{{ ui.t.layout.todayRequests }}</h2>
            <strong>{{ summary.today.requests.toLocaleString(ui.locale) }}</strong>
          </div>
        </div>
        <div class="pop-quota" tabindex="0" role="region" :aria-label="ui.t.usageUi.quota">
          <QuotaSummary :quotas="summary.quotas"/>
        </div>
      </template>
      <div class="pop-actions">
        <button class="primary" :disabled="busy" @click="run('open')">{{ ui.t.desktop.openMain }}</button>
        <button :disabled="busy" @click="run('refresh')"><RefreshCw :size="14" aria-hidden="true"/>{{ ui.t.desktop.refresh }}</button>
      </div>
    </article>
  </main>
</template>

<style scoped>
.popover { height: 100vh; overflow: hidden; display: flex; flex-direction: column; background: var(--surface) }
.pop-head { flex: none; justify-content: space-between; min-height: 44px; padding: 6px 14px; border-bottom: 1px solid var(--line) }
.pop-brand { display: flex; align-items: center; gap: 7px; font-size: var(--body); color: var(--ink) }
.pop-brand h1 { font-size: var(--body) }
.pop-brand .deck-mark { width: 20px; height: 20px }
.pop-close { min-height: 28px; padding: 6px; font-size: var(--small) }
.pop-body { flex: 1; min-height: 0; display: flex; flex-direction: column; padding: 14px 16px 12px; max-width: none; margin: 0 }
.pop-kpi { flex:none; display:flex; flex-wrap:wrap; gap:6px 16px; justify-content:space-between; padding-bottom: 10px; border-bottom: 1px solid var(--line) }
.pop-kpi h2 { margin: 0 0 2px; font-size: var(--small); font-weight: 500; color: var(--quiet) }
.request-count { text-align:right }
.request-count strong { font-size:var(--kpi); font-weight:600 }
.total { font-size: 28px; line-height: 1.2; font-weight: 650; letter-spacing: -.03em; color: var(--ink); font-variant-numeric: tabular-nums; margin: 0 }
.pop-quota :deep(.quota-heading) { margin-bottom: 2px }
.pop-quota { padding-top: 10px; flex: 1; min-height: 0; overflow: auto }
.pop-actions { flex: none; display: grid; grid-template-columns: 1fr auto; gap: 8px; margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--line) }
</style>
