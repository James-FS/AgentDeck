<script setup lang="ts">
import { computed } from 'vue'
import type { QuotaSummary_Serialize } from '../../generated/bindings'
import { antigravity, instanceLabel, planSources } from '../../shared/display'
import PlanQuota from '../usage/PlanQuota.vue'
import { usePreferences } from '../../app/preferences'
import { quotaKey } from '../usage/quotaDisplay'

const props = withDefaults(defineProps<{
  quotas: QuotaSummary_Serialize[]
  heading?: boolean
  interactive?: boolean
  preserveOrder?: boolean
  offlineKeys?: ReadonlySet<string>
  emptyText?: string
  compact?: boolean
  groupAccounts?: boolean
}>(), { heading: true, preserveOrder: false })
const emit = defineEmits<{ details:[] }>()
const ui = usePreferences()
const t = computed(() => ui.t.usageUi)
const percent = computed(() => new Intl.NumberFormat(ui.locale, { style:'percent', maximumFractionDigits:1 }))
const date = computed(() => new Intl.DateTimeFormat(ui.locale, {
  month:'short', day:'numeric', hour:'2-digit', minute:'2-digit', hourCycle:'h23',
}))
const ordered = computed(() => props.preserveOrder
  ? props.quotas
  : [...props.quotas].sort((a, b) => Number(!!b.state.snapshot) - Number(!!a.state.snapshot)))
const groups=computed(()=>{
  const entries=new Map<string,QuotaSummary_Serialize[]>()
  for(const quota of ordered.value){
    const group=entries.get(quota.instance_id)??[]
    group.push(quota);entries.set(quota.instance_id,group)
  }
  return [...entries.values()]
})
function groupLabel(group:QuotaSummary_Serialize[]){
  return ui.locale==='zh'
    ? group.length+' 个'+(group.every(q=>q.account_id!==null)?'账户':'额度条目')
    : group.length+' '+(group.every(q=>q.account_id!==null)?'accounts':'quota entries')
}
function groupStatus(group:QuotaSummary_Serialize[]){
  const statuses=new Map<string,number>()
  for(const quota of group){
    const name=statusLabel(quota)
    statuses.set(name,(statuses.get(name)??0)+1)
  }
  return [...statuses.entries()].map(([status,count])=>count+' '+status).join(' · ')
}
function highAccounts(group:QuotaSummary_Serialize[]){
  return group.filter(quota=>quota.status==='Available'&&!isOffline(quota)&&quota.state.snapshot?.windows.some(window=>window.used_ratio!==null&&window.used_ratio>=.9)).length
}
const utcTime = (ms: number) => new Date(ms).toISOString()
function entryKey(quota: QuotaSummary_Serialize) {
  return quotaKey(quota.instance_id, quota.account_id)
}
function isOffline(quota: QuotaSummary_Serialize) {
  return !!props.offlineKeys?.has(entryKey(quota))
}
function statusLabel(quota: QuotaSummary_Serialize) {
  if (isOffline(quota)) return t.value.quotaOffline
  if (quota.status === 'Available' && quota.state.snapshot?.windows[0]?.spent_credits != null) return t.value.wbSpent
  return ui.t.desktop.quotaStatus[quota.status as keyof typeof ui.t.desktop.quotaStatus] ?? quota.status
}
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
  <div v-if="!quotas.length" class="quota-empty">
    <p>{{ emptyText ?? ui.t.desktop.noRecord }}</p>
    <slot name="empty"/>
  </div>
  <p v-else-if="!preserveOrder && quotas.every(q => !q.state.snapshot && q.status === 'Unavailable')">{{ t.quotaNoSnapshot }}</p>
  <template v-else-if="groupAccounts && groups.some(group=>group.length>1)">
    <template v-for="group in groups" :key="group[0].instance_id">
      <details v-if="group.length>1" class="quota-account-group">
        <summary>
          <span><strong v-if="!compact" :title="group[0].instance_id">{{ instanceLabel(group[0].instance_id) }} · </strong>{{ groupLabel(group) }}</span>
          <small>{{ groupStatus(group) }}<span v-if="highAccounts(group)" class="quota-pressure"> · {{ ui.locale==='zh'?highAccounts(group)+' 个接近上限':highAccounts(group)+' near limit' }}</span></small>
        </summary>
        <QuotaSummary :quotas="group" :heading="false" :compact="compact" :preserve-order="preserveOrder" :offline-keys="offlineKeys" :interactive="interactive" @details="emit('details')"/>
      </details>
      <QuotaSummary v-else :quotas="group" :heading="false" :compact="compact" :preserve-order="preserveOrder" :offline-keys="offlineKeys" :interactive="interactive" @details="emit('details')"/>
    </template>
  </template>
  <template v-else>
    <section v-for="quota in ordered" :key="entryKey(quota)"
      class="quota-row" :class="{ compact, stale: quota.status === 'Expired', offline: isOffline(quota) }">
      <component :is="interactive ? 'button' : 'div'" class="identity" @click="interactive && emit('details')">
        <strong v-if="!compact" :title="quota.instance_id">{{ instanceLabel(quota.instance_id) }}<template v-if="quota.account_id"> · {{ quota.account_id }}</template></strong>
        <strong v-else-if="quota.account_id" :title="quota.account_id">{{ quota.account_id }}</strong>
        <small v-else-if="quota.state.snapshot?.source === 'Local'">{{ t.unverifiedSource }}</small>
        <span class="quota-state" :class="{ expired: quota.status === 'Expired', available: quota.status === 'Available' && !isOffline(quota) }">{{ statusLabel(quota) }}</span>
      </component>
      <template v-if="quota.state.snapshot">
        <div v-if="quota.state.snapshot.windows[0]?.spent_credits != null" class="window window-line">
          <b>{{ quota.state.snapshot.windows[0].spent_credits.toLocaleString(ui.locale, { maximumFractionDigits: 4 }) }} {{ t.wbCreditUnit }}</b>
          <time v-if="quota.state.snapshot.fetched_at_ms !== null" :datetime="utcTime(quota.state.snapshot.fetched_at_ms)">{{ t.agyUpdated }} {{ date.format(quota.state.snapshot.fetched_at_ms) }}</time>
        </div>
        <PlanQuota v-else-if="planSources.some(source => source.value === quota.instance_id)" :zcode="quota.instance_id !== antigravity.value"
          :snapshot="quota.state.snapshot" :expired="quota.status === 'Expired'"/>
        <div v-else class="quota-windows">
        <div v-for="(window, index) in quota.state.snapshot.windows" :key="index" class="window"
          :class="{ high: quota.status === 'Available' && window.used_ratio !== null && window.used_ratio >= .9 }">
          <div class="window-line">
            <span><template v-if="window.period_ms !== null">{{ period(window.period_ms) }} · </template>{{ t.quotaUsedShort }}
              <b>{{ window.used_ratio === null ? ui.t.desktop.unknown : percent.format(window.used_ratio) }}</b>
            </span>
            <time v-if="window.reset_at_ms !== null" :datetime="utcTime(window.reset_at_ms)" :title="utcTime(window.reset_at_ms)">
              {{ t.resetLocal }} {{ date.format(window.reset_at_ms) }}
            </time>
          </div>
          <div v-if="window.used_ratio !== null" class="meter" aria-hidden="true">
            <i :style="{ width: Math.min(100, Math.max(0, window.used_ratio * 100)) + '%' }"/>
          </div>
        </div>
        </div>
        <details class="quota-times">
          <summary>{{ quota.state.snapshot.source === 'Local' && (!compact || quota.account_id) ? t.unverifiedSource + ' · ' : '' }}{{ quota.status === 'Expired' ? ui.t.insights.lastSnapshot : t.quotaSourceDetails }}</summary>
          <div v-if="quota.state.snapshot.windows[0]?.spent_credits != null">{{ t.wbScope }}</div>
          <div v-else-if="quota.state.snapshot.source === 'Local'">{{ t.localQuotaScope }}</div>
          <div v-else>{{ t.quotaSources.Official }}</div>
          <div>{{ t.quotaSnapshot }} · {{ quota.state.snapshot.fetched_at_ms === null ? ui.t.desktop.unknown : utcTime(quota.state.snapshot.fetched_at_ms) }}</div>
          <div v-if="quota.state.snapshot.expires_at_ms !== null">{{ t.quotaExpires }} · {{ utcTime(quota.state.snapshot.expires_at_ms) }}</div>
          <template v-for="(window,index) in quota.state.snapshot.windows" :key="index">
            <div v-if="window.reset_at_ms !== null">{{ t.quotaReset }} · {{ utcTime(window.reset_at_ms) }}</div>
          </template>
        </details>
      </template>
      <p v-else class="quota-missing">{{ isOffline(quota) ? t.quotaOffline : t.quotaNoSnapshot }}</p>
    </section>
  </template>
</template>

<style scoped>
.quota-heading, .identity, .window-line { display:flex; align-items:baseline; justify-content:space-between; gap:4px 12px; flex-wrap:wrap }
.quota-heading { margin-bottom:10px; font-size:var(--meta) }
.quota-heading h2 { margin:0; color:var(--ink); font-weight:600; font-size:var(--body) }
.quota-row { padding-block:9px; font-variant-numeric:tabular-nums; overflow-wrap:anywhere }
.quota-row + .quota-row, .quota-row + .quota-account-group, .quota-account-group + .quota-row, .quota-account-group + .quota-account-group { border-top:1px solid var(--line) }
.quota-account-group { padding-block:var(--s-2) }
.quota-account-group summary { color:var(--ink); cursor:pointer; font-size:var(--meta); overflow-wrap:anywhere }
.quota-account-group summary small { display:block; margin-top:var(--s-1); margin-left:var(--s-3); color:var(--quiet); font-size:var(--small) }
.quota-account-group summary strong { font-weight:600 }
.quota-pressure { color:var(--warn); font-weight:600 }
.quota-account-group[open] > summary { margin-bottom:var(--s-2) }
.quota-account-group[open] > :deep(.quota-row) { margin-inline-start:var(--s-3) }
.identity { align-items:center; color:var(--quiet); font-size:var(--small) }
.quota-row button.identity { display:flex; width:100%; border:0; border-radius:0; padding:0; min-height:24px; background:transparent; text-align:left }
button.identity:hover strong { color:var(--accent); text-decoration:underline }
.identity strong, .window-line b { color:var(--ink) }
.identity strong { min-width: 0; max-width: 100%; font-size:var(--meta); font-weight:600 }
.identity .quota-state { font-size: var(--small); font-weight: 500; color: var(--quiet) }
.identity .quota-state.available { color: var(--accent) }
.identity .expired { color: var(--warn); font-weight: 600 }
.window { margin-top: 11px }
.stale:not(:has(.quota-times[open])) :is(.window, .plan-quota) { display:none }
.window-line, .quota-times { font-size: var(--small); color: var(--quiet) }
.window-line b { font-size: inherit; letter-spacing: 0; font-weight: 600 }
.meter { background:var(--track); height:5px; margin-top:6px; border-radius:4px; overflow:hidden }
.meter i { display:block; height:100%; border-radius:inherit; background:var(--meter-fill) }
.high .window-line b { color:var(--warn) }
.high .meter i { background:var(--warn) }
@media (forced-colors: active) { .meter i { forced-color-adjust: none; background: Highlight } }
.quota-times { margin-top:6px }
.quota-times summary { padding:4px 0; font:inherit }
.quota-empty { display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:6px 12px; padding-block:6px; font-size:var(--small); color:var(--quiet) }
.quota-empty p { margin:0 }
.compact .identity { justify-content: space-between; min-height: 18px }
.compact .identity .quota-state:only-child { margin-inline-start: auto }
.compact .quota-windows { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(156px, 100%), 1fr)); gap: var(--s-2) var(--s-3) }
.compact .window { margin-top: var(--s-2) }
.compact .window-line { gap: 2px 8px }
.compact .window-line time { white-space: nowrap }
.compact .quota-times { margin-top: var(--s-1) }
.compact .quota-times summary { padding-block: 2px }
.compact.stale:not(:has(.quota-times[open])) .quota-windows { display: none }
.quota-missing { margin:4px 0 0; font-size:var(--small); color:var(--quiet) }
</style>
