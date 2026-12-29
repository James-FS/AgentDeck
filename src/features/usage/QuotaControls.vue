<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useDesktop } from '../../app/desktop'
import { savedText, usePreferences } from '../../app/preferences'
import { commands, type Agent, type QuotaError, type QuotaState_Serialize } from '../../generated/bindings'

const props = defineProps<{ agents: Agent[] }>()
const ui = usePreferences()
const state = useDesktop()
const t = computed(() => ui.t.usageUi)

function time(value: number | null) {
  return value === null ? t.value.unavailable : new Date(value).toISOString()
}

function display(value: number) {
  return new Intl.NumberFormat(ui.locale, { maximumFractionDigits: 3 }).format(value)
}

const quotaAgent = savedText('usage.analytics.quotaAgent')
const selected = computed(() => props.agents.find(a => a.id === quotaAgent.value))
const quotaState = ref<QuotaState_Serialize>()
const quotaError = ref<QuotaError>()
const quotaBusy = ref(false)
let quotaRevision = 0
async function quotaAction(next: 'read' | 'sync' | 'authorize' | 'refresh'): Promise<void> {
  const request = ++quotaRevision
  const instance = selected.value?.id
  if (next !== 'sync') quotaError.value = undefined
  if (next === 'read') quotaState.value = undefined
  quotaBusy.value = !!instance
  if (!instance) return
  try {
    if (next === 'authorize') {
      const result = await commands.setQuotaAuthorization(instance, !quotaState.value!.authorized)
      if (request !== quotaRevision) return
      if (result.status === 'error') {
        quotaError.value = result.error
        return
      }
    }
    const result = await (next === 'refresh' ? commands.refreshQuota(instance, null) : commands.getQuota(instance, null))
    if (request !== quotaRevision) return
    if (result.status === 'error') quotaError.value ??= result.error
    else {
      quotaState.value = result.data
      if (next === 'authorize') state.summary++
      if (next === 'read' && result.data.authorized && result.data.status === 'Expired'
        && selected.value?.client === 'Codex') {
        await quotaAction('refresh')
      }
    }
  } finally {
    if (request === quotaRevision) quotaBusy.value = false
  }
}
onBeforeUnmount(() => { ++quotaRevision })
watch(() => props.agents, agents => {
  if (quotaAgent.value && agents.length && !agents.some(agent => agent.id === quotaAgent.value)) quotaAgent.value = ''
}, { immediate: true })
watch(() => selected.value?.id,
  () => quotaAction('read'), { immediate: true })
watch([() => state.quota, () => state.usage], () => { if (!quotaBusy.value) void quotaAction('sync') })
</script>

<template>
    <section id="quota" tabindex="-1" :aria-label="t.quota" class="quota">
      <h2>{{ t.quota }}</h2>
      <div class="controls">
        <label>{{ t.quotaAgent }}
          <select v-model="quotaAgent" :aria-label="t.quotaAgent">
            <option value="">{{ t.chooseAgent }}</option>
            <option v-for="entry in agents" :key="entry.id" :value="entry.id">{{ entry.name }}</option>
          </select>
        </label>
        <button :disabled="!quotaState || quotaBusy" :aria-pressed="quotaState?.authorized ?? false"
          @click="quotaAction('authorize')">{{ t.quotaAuthorize }}</button>
        <button :disabled="!quotaAgent || quotaBusy" @click="quotaAction('refresh')">{{ t.quotaRefresh }}</button>
      </div>
      <p v-if="selected?.client === 'Codex'">{{ t.codexQuotaNotice }}</p>
      <p v-if="quotaAgent && quotaState">{{ quotaState.authorized ? t.quotaAuthorized : t.quotaUnauthorized }}</p>
      <p v-if="quotaError" role="alert">{{ t.quotaErrors[quotaError] }}</p>
      <template v-if="quotaState?.snapshot">
        <p v-if="quotaState.status === 'Expired'">{{ ui.t.desktop.quotaStatus.Expired }}</p>
        <p v-if="quotaState.snapshot.source === 'Local'">{{ t.localQuotaScope }}</p>
        <p>{{ t.quotaSources[quotaState.snapshot.source] }} · {{ t.quotaSnapshot }} · {{ time(quotaState.snapshot.fetched_at_ms) }}</p>
        <p>{{ t.quotaExpires }} · {{ time(quotaState.snapshot.expires_at_ms) }}</p>
        <ul>
          <li v-for="(window, index) in quotaState.snapshot.windows" :key="index">
            {{ t.quotaUsed }} · {{ window.used_ratio == null ? t.unavailable : display(window.used_ratio * 100) + '%' }}
            · {{ t.quotaReset }} · {{ time(window.reset_at_ms) }}
            · {{ t.quotaPeriod }} · {{ window.period_ms == null ? t.unavailable : display(window.period_ms / 60_000) + ' min' }}
          </li>
        </ul>
      </template>
      <p v-else-if="quotaState">{{ t.quotaNoSnapshot }}</p>
    </section>
</template>

<style scoped>
.quota { border-top: 1px solid var(--line); padding: var(--s-4) 0 }
.quota h2 { margin: 0 0 var(--s-3); font-size: var(--body); font-weight: 600; color: var(--ink) }
.controls { display: flex; gap: var(--s-2); align-items: end; flex-wrap: wrap; margin-bottom: var(--s-2) }
.controls label { display: grid; gap: 4px; font-size: var(--small); color: var(--quiet) }
.controls label { min-width: 0; max-width: 100% }
.controls select { height: 30px; min-width: min(180px,100%); max-width: 100%; text-overflow: ellipsis }
.quota p { margin: 6px 0; font-size: var(--meta) }
.quota ul { list-style: none; padding: 0; margin: var(--s-2) 0 0; border-top: 1px solid var(--line) }
.quota li { padding: var(--s-2) 0; border-bottom: 1px solid var(--line); font-size: var(--small); font-variant-numeric: tabular-nums; color: var(--ink) }
.quota button[aria-pressed=true] { background: var(--active); border-color: var(--active-line); color: var(--accent) }
</style>
