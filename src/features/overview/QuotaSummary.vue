<script setup lang="ts">
import { computed } from 'vue'
import type { QuotaSummary_Serialize } from '../../generated/bindings'
import { clientOf, instanceLabel } from '../../shared/display'
import { usePreferences } from '../../app/preferences'

const props = withDefaults(defineProps<{ quotas: QuotaSummary_Serialize[]; heading?: boolean; interactive?: boolean }>(), { heading: true })
const emit = defineEmits<{ details:[] }>()
const ui = usePreferences()
const t = computed(() => ui.t.usageUi)
const percent = computed(() => new Intl.NumberFormat(ui.locale, { style:'percent', maximumFractionDigits:1 }))
const date = computed(() => new Intl.DateTimeFormat(ui.locale, {
  month:'short', day:'numeric', hour:'2-digit', minute:'2-digit', hourCycle:'h23',
}))
const ordered = computed(() => [...props.quotas].sort((a, b) => Number(!!b.state.snapshot) - Number(!!a.state.snapshot)))
const utcTime = (ms: number) => new Date(ms).toISOString()
function period(ms: number) {
  const unit = ms % 86400000 === 0 ? 'day' : ms % 3600000 === 0 ? 'hour' : 'minute'
  const duration = { day:86400000, hour:3600000, minute:60000 }
  return new Intl.NumberFormat(ui.locale, { style:'unit', unit, unitDisplay:'short' }).format(ms / duration[unit])
}
</script>

<template>
  <div v-if="heading" class="quota-heading">
    <h2>{{ t.quota }}</h2>
    <slot/>
  </div>
  <p v-if="!quotas.length">{{ ui.t.desktop.noRecord }}</p>
  <p v-else-if="quotas.every(q => !q.state.snapshot && q.status === 'Unavailable')">{{ t.quotaNoSnapshot }}</p>
  <template v-else>
    <section v-for="quota in ordered" :key="quota.instance_id + ':' + quota.account_id"
      class="quota-row" :data-client="clientOf(quota.instance_id)">
      <component :is="interactive ? 'button' : 'div'" class="identity" @click="interactive && emit('details')">
        <strong class="agent-mark" :title="quota.instance_id">{{ instanceLabel(quota.instance_id) }}<template v-if="quota.account_id"> · {{ quota.account_id }}</template></strong>
        <span class="quota-state" :class="{ expired: quota.status === 'Expired', available: quota.status === 'Available' }">{{ ui.t.desktop.quotaStatus[quota.status as keyof typeof ui.t.desktop.quotaStatus] ?? quota.status }}</span>
      </component>
      <template v-if="quota.state.snapshot">
        <div v-for="(window, index) in quota.state.snapshot.windows" :key="index" class="window">
          <div class="window-line">
            <span><template v-if="window.period_ms !== null">{{ period(window.period_ms) }} · </template>{{ t.quotaUsedShort }}
              <b>{{ window.used_ratio === null ? ui.t.desktop.unknown : percent.format(window.used_ratio) }}</b>
            </span>
            <time v-if="window.reset_at_ms !== null" :datetime="utcTime(window.reset_at_ms)" :title="utcTime(window.reset_at_ms)">
              {{ t.resetLocal }} {{ date.format(window.reset_at_ms) }}
            </time>
          </div>
          <div v-if="window.used_ratio !== null" class="meter" aria-hidden="true">
            <i :style="{ width: window.used_ratio * 100 + '%' }"/>
          </div>
        </div>
        <details class="quota-times">
          <summary>{{ quota.state.snapshot.source === 'Local' ? t.unverifiedSource : t.quotaSources.Official }} · {{ t.quotaDetails }}</summary>
          <div v-if="quota.state.snapshot.source === 'Local'">{{ t.localQuotaScope }}</div>
          <div>{{ t.quotaSnapshot }} · {{ quota.state.snapshot.fetched_at_ms === null ? ui.t.desktop.unknown : utcTime(quota.state.snapshot.fetched_at_ms) }}</div>
          <div v-if="quota.state.snapshot.expires_at_ms !== null">{{ t.quotaExpires }} · {{ utcTime(quota.state.snapshot.expires_at_ms) }}</div>
          <template v-for="(window,index) in quota.state.snapshot.windows" :key="index">
            <div v-if="window.reset_at_ms !== null">{{ t.quotaReset }} · {{ utcTime(window.reset_at_ms) }}</div>
          </template>
        </details>
      </template>
    </section>
  </template>
</template>

<style scoped>
.quota-heading, .identity, .window-line { display:flex; align-items:baseline; justify-content:space-between; gap:4px 12px; flex-wrap:wrap }
.quota-heading { margin-bottom:10px; font-size:var(--meta) }
.quota-heading h2 { margin:0; color:var(--ink); font-weight:600; font-size:var(--body) }
.quota-row { padding-block:9px; font-variant-numeric:tabular-nums; overflow-wrap:anywhere }
.quota-row + .quota-row { border-top:1px solid var(--line) }
.identity { align-items:center; color:var(--quiet); font-size:var(--small) }
.quota-row button.identity { display:flex; width:100%; border:0; border-radius:0; padding:0; min-height:24px; background:transparent; text-align:left }
button.identity:hover strong { color:var(--accent); text-decoration:underline }
.identity strong, .window-line b { color:var(--ink) }
.identity strong { min-width: 0; max-width: 100%; font-weight: 550 }
.identity .quota-state { font-size: var(--small); font-weight: 500; color: var(--quiet) }
.identity .quota-state.available { color: var(--accent) }
.identity .expired { color: var(--warn); font-weight: 600 }
.window { margin-top: 7px }
.window-line, .quota-times { font-size: var(--small); color: var(--quiet) }
.window-line b { font-size: inherit; letter-spacing: 0; font-weight: 600 }
.meter { background: var(--hover); height: 4px; margin-top: 4px; border-radius: 2px; overflow: hidden }
.meter i { display:block; height:100%; background:var(--agent-color,var(--solid)) }
@media (forced-colors: active) { .meter i { forced-color-adjust: none; background: Highlight } }
.quota-times { margin-top:4px }
.quota-times summary { padding:4px 0; font:inherit }
</style>
