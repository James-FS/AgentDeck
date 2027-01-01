<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { ArrowDown, ArrowUp, Plus, X } from 'lucide-vue-next'
import { useDesktop, protectDraft } from '../../app/desktop'
import { savedText, usePreferences } from '../../app/preferences'
import { commands, type Agent, type QuotaError, type QuotaState_Serialize, type QuotaSummary_Serialize } from '../../generated/bindings'
import { antigravity, instanceLabel, planSources, zcodePlans } from '../../shared/display'
import PlanQuota from './PlanQuota.vue'
import DeckSelect from '../../shared/DeckSelect.vue'
import { discoverQuotaOptions, quotaNeedsExpiryUpdate, selectOverviewQuotas, useQuotaDisplay, watchQuotaExpiry, type QuotaOption } from './quotaDisplay'

const props = withDefaults(defineProps<{ agents: Agent[]; quotas?: QuotaSummary_Serialize[]; showHeading?: boolean }>(), { quotas: () => [], showHeading:true })
const ui = usePreferences()
const state = useDesktop()
const displayPrefs = useQuotaDisplay()
const t = computed(() => ui.t.usageUi)
const options = computed(() => discoverQuotaOptions(props.agents, props.quotas, displayPrefs))
const autoCount = computed(() => selectOverviewQuotas(props.quotas, { mode: 'auto', items: [] }).length)
const discoveredCount = computed(() => options.value.watched.filter(item => item.discovered).length + options.value.available.length)

function optionAccount(option: QuotaOption) {
  if (option.instance_id === antigravity.value) return t.value.agyAccount
  if (zcodePlans.some(plan => plan.value === option.instance_id)) return t.value.zcodePlan
  return option.account_id ?? t.value.quotaUnverifiedAccount
}
function optionStatus(option: QuotaOption) {
  if (option.offline) return t.value.quotaOffline
  return ui.t.desktop.quotaStatus[option.status as keyof typeof ui.t.desktop.quotaStatus] ?? option.status
}
function optionLabel(option: QuotaOption) {
  return instanceLabel(option.instance_id) + ' · ' + optionAccount(option)
}

function time(value: number | null) {
  return value === null ? t.value.unavailable : new Date(value).toISOString()
}

function localReset(value: number | null) {
  if (value === null) return t.value.unavailable
  return new Intl.DateTimeFormat(ui.locale, {
    month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  }).format(value)
}

function windowDuration(ms: number | null) {
  if (ms === null) return t.value.unavailable
  const unit = ms % 86400000 === 0 ? 'day' : ms % 3600000 === 0 ? 'hour' : 'minute'
  const divisor = { day: 86400000, hour: 3600000, minute: 60000 }[unit]
  return new Intl.NumberFormat(ui.locale, { style: 'unit', unit, unitDisplay: 'short' }).format(ms / divisor)
}

function display(value: number) {
  return new Intl.NumberFormat(ui.locale, { maximumFractionDigits: 3 }).format(value)
}

const quotaAgent = savedText('usage.analytics.quotaAgent')
const isAgy = computed(() => quotaAgent.value === antigravity.value)
const plan = computed(() => zcodePlans.find(item => item.value === quotaAgent.value))
const isPlan = computed(() => isAgy.value || !!plan.value)
const apiKey = ref('')
protectDraft(() => !!apiKey.value)
const selected = computed(() => props.agents.find(a => a.id === quotaAgent.value))
const instanceId = computed(() => isPlan.value ? quotaAgent.value : selected.value?.id)
const quotaState = ref<QuotaState_Serialize>()
const quotaError = ref<QuotaError>()
const quotaBusy = ref(false)
let quotaRevision = 0
async function quotaAction(next: 'read' | 'sync' | 'authorize' | 'refresh'): Promise<void> {
  const request = ++quotaRevision
  const instance = instanceId.value
  if (next !== 'sync') quotaError.value = undefined
  if (next === 'read') quotaState.value = undefined
  quotaBusy.value = !!instance
  if (!instance) return
  try {
    if (next === 'authorize') {
      const enable = !quotaState.value!.authorized
      const key = plan.value && enable ? apiKey.value.trim() : null
      apiKey.value = ''
      const result = await commands.setQuotaAuthorization(instance, enable, key)
      if (request !== quotaRevision) return
      if (result.status === 'error') {
        quotaError.value = result.error
        if (plan.value && !enable) await quotaAction('sync')
        return
      }
    }
    const result = await (next === 'refresh' ? commands.refreshQuota(instance, null) : commands.getQuota(instance, null))
    if (request !== quotaRevision) return
    if (result.status === 'error') {
      quotaError.value ??= result.error
      if (isPlan.value && next === 'refresh' && quotaState.value?.snapshot) await quotaAction('sync')
    }
    else {
      quotaState.value = result.data
      if (next === 'authorize') state.quota++
      if (next === 'read' && result.data.authorized && result.data.status === 'Expired'
        && (selected.value?.client === 'Codex' || isPlan.value)) {
        await quotaAction('refresh')
      }
    }
  } finally {
    if (request === quotaRevision) quotaBusy.value = false
  }
}
onBeforeUnmount(() => { ++quotaRevision })
watch(() => props.agents, agents => {
  if (quotaAgent.value && !isPlan.value && agents.length && !agents.some(agent => agent.id === quotaAgent.value)) quotaAgent.value = ''
}, { immediate: true })
watch(instanceId, () => {
  apiKey.value = ''
  void quotaAction('read')
}, { immediate: true })
watchQuotaExpiry(() => isPlan.value ? quotaState.value : undefined, () => {
  if (!quotaBusy.value) void quotaAction('sync')
})
watch(() => state.quota, () => { if (!quotaBusy.value) void quotaAction('sync') })
watch(() => state.usage, () => {
  if (!quotaBusy.value && quotaState.value && quotaNeedsExpiryUpdate(quotaState.value)) void quotaAction('sync')
})
</script>

<template>
    <section id="quota" tabindex="-1" :aria-label="t.quota" class="quota">
      <h2 v-if="showHeading">{{ t.quota }}</h2>
      <div class="quota-display">
        <div class="display-head">
          <h3 class="quota-subhead">{{ t.quotaDisplayTitle }}</h3>
          <div class="segmented pair" role="group" :aria-label="t.quotaDisplayMode">
            <button type="button" :aria-pressed="displayPrefs.mode === 'auto'" @click="displayPrefs.setMode('auto')">{{ t.quotaModeAuto }}</button>
            <button type="button" :aria-pressed="displayPrefs.mode === 'custom'" @click="displayPrefs.setMode('custom')">{{ t.quotaModeCustom }}</button>
          </div>
        </div>
        <template v-if="displayPrefs.mode === 'auto'">
          <p class="display-hint">{{ t.quotaAutoHint }}</p>
          <p class="display-meta">
            <span>{{ t.quotaPreviewCount(autoCount, discoveredCount) }}</span>
            <span v-if="displayPrefs.items.length"> · {{ t.quotaSavedCount(displayPrefs.items.length) }}</span>
          </p>
        </template>
        <template v-else>
          <div class="custom-bar">
            <p class="display-hint">{{ t.quotaCustomHint }}</p>
            <div class="custom-actions">
              <button type="button" :disabled="!options.watched.length" @click="displayPrefs.clearTargets()">{{ t.quotaClear }}</button>
              <button type="button" @click="displayPrefs.setMode('auto')">{{ t.quotaRestoreAuto }}</button>
            </div>
          </div>
          <div class="quota-group">
            <h4 class="quota-list-title">{{ t.quotaWatched }} · {{ options.watched.length }}</h4>
            <p v-if="!options.watched.length" class="display-hint">{{ t.quotaWatchedEmpty }}</p>
            <ul v-else class="quota-options">
              <li v-for="(option, index) in options.watched" :key="option.key" class="quota-option">
                <div class="option-info">
                  <strong>{{ instanceLabel(option.instance_id) }}</strong>
                  <span class="option-account">{{ optionAccount(option) }}</span>
                  <code class="option-id" :title="option.instance_id">{{ option.instance_id }}</code>
                </div>
                <span class="quota-badge" :class="{ available: !option.offline && option.status === 'Available', expired: !option.offline && option.status === 'Expired' }">
                  {{ optionStatus(option) }}
                </span>
                <div class="option-actions">
                  <button type="button" class="ghost option-icon" :disabled="index === 0"
                    :title="t.quotaMoveUp" :aria-label="t.quotaMoveUp + ' · ' + optionLabel(option)"
                    @click="displayPrefs.moveTarget(option.key, -1)">
                    <ArrowUp :size="14" aria-hidden="true"/>
                  </button>
                  <button type="button" class="ghost option-icon" :disabled="index === options.watched.length - 1"
                    :title="t.quotaMoveDown" :aria-label="t.quotaMoveDown + ' · ' + optionLabel(option)"
                    @click="displayPrefs.moveTarget(option.key, 1)">
                    <ArrowDown :size="14" aria-hidden="true"/>
                  </button>
                  <button type="button" class="ghost option-icon"
                    :title="t.quotaRemove" :aria-label="t.quotaRemove + ' · ' + optionLabel(option)"
                    @click="displayPrefs.toggleTarget(option, false)">
                    <X :size="14" aria-hidden="true"/>
                  </button>
                </div>
              </li>
            </ul>
          </div>
          <div class="quota-group">
            <h4 class="quota-list-title">{{ t.quotaAvailable }} · {{ options.available.length }}</h4>
            <p v-if="!options.available.length" class="display-hint">{{ options.watched.some(item => item.discovered) ? t.quotaAllWatched : t.quotaNoSnapshot }}</p>
            <ul v-else class="quota-options">
              <li v-for="option in options.available" :key="option.key" class="quota-option">
                <div class="option-info">
                  <strong>{{ instanceLabel(option.instance_id) }}</strong>
                  <span class="option-account">{{ optionAccount(option) }}</span>
                  <code class="option-id" :title="option.instance_id">{{ option.instance_id }}</code>
                </div>
                <span class="quota-badge" :class="{ available: option.status === 'Available', expired: option.status === 'Expired' }">
                  {{ optionStatus(option) }}
                </span>
                <div class="option-actions">
                  <button type="button" class="option-add" :aria-label="t.quotaAdd + ' · ' + optionLabel(option)"
                    @click="displayPrefs.toggleTarget(option, true)">
                    <Plus :size="14" aria-hidden="true"/>{{ t.quotaAdd }}
                  </button>
                </div>
              </li>
            </ul>
          </div>
        </template>
      </div>
      <div class="quota-source-section">
      <h3 class="quota-subhead">{{ t.quotaSourceHeading }}</h3>
      <div class="controls">
        <label>{{ t.quotaAgent }}
          <DeckSelect
            v-model="quotaAgent"
            :label="t.quotaAgent"
            :options="[
              { value: '', label: t.chooseAgent },
              ...agents.map(entry => ({ value: entry.id, label: entry.name, title: entry.root })),
              ...planSources,
            ]"
          />
        </label>
        <span v-if="quotaAgent && quotaState" class="quota-badges">
          <span class="quota-badge" :class="{ available: quotaState.status === 'Available', expired: quotaState.status === 'Expired' }">
            {{ ui.t.desktop.quotaStatus[quotaState.status as keyof typeof ui.t.desktop.quotaStatus] ?? quotaState.status }}
          </span>
          <span class="quota-badge">
            {{ quotaState.snapshot ? (quotaState.snapshot.source === 'Local' ? t.unverifiedSource : t.quotaSources.Official) : t.quotaNoSnapshot }}
          </span>
          <span class="quota-badge" :class="{ available: quotaState.authorized }">
            {{ quotaState.authorized ? t.quotaAuthorized : t.quotaUnauthorized }}
          </span>
        </span>
      </div>
      <p v-if="quotaError" role="alert">{{ isAgy && quotaError === 'ProviderUnavailable' ? t.agyUnavailable : t.quotaErrors[quotaError] }}</p>
      <p v-if="isAgy">{{ t.agyNotice }}</p>
      <p v-if="plan">{{ t.zcodeNotice(plan.host) }}</p>
      <template v-if="quotaState?.snapshot">
        <PlanQuota v-if="isPlan" :zcode="!!plan" :snapshot="quotaState.snapshot" :expired="quotaState.status === 'Expired'"/>
        <ul v-else class="quota-windows">
          <li v-for="(window, index) in quotaState.snapshot.windows" :key="index" class="quota-window"
            :class="{ high: quotaState.status === 'Available' && window.used_ratio !== null && window.used_ratio >= .9 }">
            <div class="window-line">
              <span>
                <template v-if="window.period_ms !== null">{{ windowDuration(window.period_ms) }} · </template>
                {{ t.quotaUsedShort }}
                <strong>{{ window.used_ratio == null ? t.unavailable : display(window.used_ratio * 100) + '%' }}</strong>
              </span>
              <time v-if="window.reset_at_ms !== null" :datetime="time(window.reset_at_ms)" :title="time(window.reset_at_ms)">
                {{ t.resetLocal }} {{ localReset(window.reset_at_ms) }}
              </time>
            </div>
            <div v-if="window.used_ratio !== null" class="meter" aria-hidden="true">
              <i :style="{ width: Math.min(100, Math.max(0, window.used_ratio * 100)) + '%' }"/>
            </div>
          </li>
        </ul>
      </template>
      <p v-else-if="quotaState">{{ t.quotaNoSnapshot }}</p>
      <details v-if="quotaAgent" class="quota-manage" :open="isPlan || !quotaState?.snapshot || quotaError !== undefined">
        <summary>{{ ui.t.insights.manageQuota }}</summary>
        <div class="manage-body">
          <label v-if="plan && quotaState && !quotaState.authorized" class="plan-key">Coding Plan API Key
            <input v-model="apiKey" :disabled="quotaBusy" type="password" autocomplete="off" spellcheck="false" maxlength="1024" :placeholder="plan.host"/>
          </label>
          <div class="manage-actions">
            <button :disabled="!quotaState || quotaBusy || (!!plan && !quotaState.authorized && !apiKey.trim())" :aria-pressed="quotaState?.authorized ?? false"
              @click="quotaAction('authorize')">{{ plan ? (quotaState?.authorized ? t.zcodeRevoke : t.zcodeAuthorize) : isAgy && quotaState?.authorized ? t.revokeQuota : t.quotaAuthorize }}</button>
            <button :disabled="!quotaAgent || quotaBusy || (isPlan && !quotaState?.authorized)" @click="quotaAction('refresh')">{{ t.quotaRefresh }}</button>
          </div>
          <p v-if="selected?.client === 'Codex'">{{ t.codexQuotaNotice }}</p>
          <p v-if="quotaState?.snapshot?.source === 'Local'">{{ t.localQuotaScope }}</p>
          <dl v-if="quotaState?.snapshot" class="quota-meta">
            <dt>{{ t.quotaSnapshot }}</dt><dd>{{ time(quotaState.snapshot.fetched_at_ms) }}</dd>
            <dt>{{ t.quotaExpires }}</dt><dd>{{ time(quotaState.snapshot.expires_at_ms) }}</dd>
            <template v-for="(window, index) in quotaState.snapshot.windows" :key="index">
              <dt>{{ t.quotaPeriod }} #{{ index + 1 }}</dt><dd>{{ window.period_ms == null ? t.unavailable : display(window.period_ms / 60_000) + ' min' }}</dd>
              <dt>{{ t.quotaReset }} #{{ index + 1 }}</dt><dd>{{ time(window.reset_at_ms) }}</dd>
            </template>
          </dl>
        </div>
      </details>
      </div>
    </section>
</template>

<style scoped>
.quota { border-top: 1px solid var(--line); padding: var(--s-4) 0 }
.quota h2 { margin: 0 0 var(--s-3); font-size: var(--body); font-weight: 600; color: var(--ink) }
.quota-subhead { margin: 0; font-size: var(--meta); font-weight: 600; color: var(--ink) }
.quota-display { display: grid; gap: var(--s-2); padding-bottom: var(--s-4); margin-bottom: var(--s-4); border-bottom: 1px solid var(--line) }
.display-head { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: var(--s-2) }
.display-hint, .display-meta { margin: 0; font-size: var(--small); color: var(--quiet) }
.display-meta { font-variant-numeric: tabular-nums }
.custom-bar { display: flex; align-items: flex-start; justify-content: space-between; flex-wrap: wrap; gap: var(--s-2) }
.custom-bar .display-hint { flex: 1 1 260px }
.custom-actions { display: flex; flex-wrap: wrap; gap: var(--s-2) }
.custom-actions button { min-height: 28px; padding: 2px 10px; font-size: var(--small) }
.quota-group { display: grid; gap: 4px; margin-top: 4px }
.quota-list-title { margin: 0; font-size: var(--small); font-weight: 600; color: var(--quiet) }
.quota-options { list-style: none; padding: 0; margin: 0; border-top: 1px solid var(--line) }
.quota-option { display: flex; align-items: center; gap: 8px 12px; padding: 8px 0; border-bottom: 1px solid var(--line); flex-wrap: wrap }
.option-info { flex: 1 1 200px; min-width: 0; display: flex; align-items: baseline; flex-wrap: wrap; gap: 2px 8px }
.option-info strong { font-size: var(--meta); font-weight: 600; color: var(--ink); overflow-wrap: anywhere }
.option-account { font-size: var(--small); color: var(--quiet); overflow-wrap: anywhere }
.option-id { flex-basis: 100%; font-size: var(--small); color: var(--quiet); overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
.option-actions { display: flex; align-items: center; gap: 4px; flex: none }
.option-icon { width: 28px; height: 28px; min-height: 28px; padding: 0; justify-content: center }
.option-add { min-height: 28px; padding: 2px 10px; font-size: var(--small); display: inline-flex; align-items: center; gap: 4px }
.quota-source-section { display: grid; gap: var(--s-2) }
.controls { display: flex; gap: var(--s-2) var(--s-3); align-items: end; flex-wrap: wrap }
.controls label { display: grid; gap: 4px; font-size: var(--small); color: var(--quiet); min-width: 0; max-width: 100% }
.controls :deep(.deck-select-trigger) { height: 30px; min-width: min(180px,100%); max-width: 100% }
.quota-badges { display: flex; flex-wrap: wrap; gap: 6px; padding-bottom: 4px }
.quota-badge { font-size: var(--small); color: var(--quiet); padding: 2px 8px; border-radius: var(--r-pill); background: var(--panel) }
.quota-badge.available { color: var(--accent); background: var(--active) }
.quota-badge.expired { color: var(--warn); background: color-mix(in srgb, var(--warn) 12%, transparent); font-weight: 600 }
.quota p { margin: 6px 0; font-size: var(--meta) }
.quota-windows { list-style: none; padding: 0; margin: var(--s-2) 0 0; border-top: 1px solid var(--line) }
.quota-window { padding: var(--s-2) 0; border-bottom: 1px solid var(--line); font-size: var(--small); font-variant-numeric: tabular-nums; color: var(--ink) }
.window-line { display: flex; align-items: baseline; justify-content: space-between; gap: 4px 12px; flex-wrap: wrap }
.window-line strong { font-weight: 600 }
.window-line time { color: var(--quiet) }
.meter { background: var(--track); height: 5px; margin-top: 6px; border-radius: 4px; overflow: hidden }
.meter i { display: block; height: 100%; border-radius: inherit; background: var(--meter-fill) }
.high .window-line strong { color: var(--warn) }
.high .meter i { background: var(--warn) }
@media (forced-colors: active) { .meter i { forced-color-adjust: none; background: Highlight } }
.quota-manage { margin-top: var(--s-3) }
.quota-manage summary { display: inline-flex; align-items: center; gap: 6px; padding: 4px 0; font-size: var(--small); color: var(--quiet); cursor: pointer }
.quota-manage summary:hover { color: var(--ink) }
.manage-body { padding: var(--s-2) 0 0; display: grid; gap: var(--s-2) }
.manage-actions { display: flex; flex-wrap: wrap; gap: var(--s-2) }
.plan-key { display:grid; gap:var(--s-1); width:min(100%, 380px); font-size:var(--small); color:var(--quiet) }
.plan-key input { min-width:0; width:100% }
.quota-manage button[aria-pressed=true] { background: var(--active); border-color: var(--active-line); color: var(--accent) }
.quota-meta { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 4px 14px; margin: 4px 0 0; font-size: var(--small); font-variant-numeric: tabular-nums }
.quota-meta dt { color: var(--quiet) }
.quota-meta dd { margin: 0; color: var(--ink); overflow-wrap: anywhere }
</style>
