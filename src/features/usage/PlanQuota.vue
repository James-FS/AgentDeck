<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { Snapshot_Serialize } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'

const props = defineProps<{ snapshot: Snapshot_Serialize; expired: boolean; zcode: boolean }>()
const ui = usePreferences()
const t = computed(() => ui.t.usageUi)
function groupName(group?: string) {
  if (!props.zcode) return group
  if (group === 'MCP') return t.value.zcodeMcp
  return group === 'Credits' ? t.value.zcodeCredits : group
}
const now = ref(Date.now())
watch(() => props.expired, (expired, _, cleanup) => {
  if (expired) return
  now.value = Date.now()
  const timer = window.setInterval(() => { now.value = Date.now() }, 60_000)
  cleanup(() => window.clearInterval(timer))
}, { immediate:true })

const date = computed(() => new Intl.DateTimeFormat(ui.locale, {
  month:'short', day:'numeric', hour:'2-digit', minute:'2-digit', hourCycle:'h23',
}))
const percent = computed(() => new Intl.NumberFormat(ui.locale, { style:'percent', maximumFractionDigits:1 }))
function duration(minutes:number) {
  const unit = minutes % 1440 === 0 ? 'day' : minutes % 60 === 0 ? 'hour' : 'minute'
  return new Intl.NumberFormat(ui.locale, { style:'unit', unit, unitDisplay:'short' })
    .format(minutes / { day:1440, hour:60, minute:1 }[unit])
}
function countdown(time:number) {
  const minutes = Math.ceil((time - now.value) / 60_000)
  if (minutes < 60) return duration(minutes)
  const hours = Math.floor(minutes / 60)
  const remainder = minutes % 60
  return duration(hours * 60) + (remainder ? ' ' + duration(remainder) : '')
}
</script>

<template>
  <div class="plan-quota">
    <div class="stamp">{{ zcode ? t.zcodePlan : t.agyAccount }}<template v-if="snapshot.fetched_at_ms !== null"> · {{ t.agyUpdated }} {{ date.format(snapshot.fetched_at_ms) }}</template></div>
    <template v-for="(item, index) in snapshot.windows" :key="index">
      <strong v-if="!index || snapshot.windows[index - 1].model_group !== item.model_group" class="group">{{ groupName(item.model_group) }}</strong>
      <div class="bucket" :class="{ low: !expired && (item.remaining_amount === 0 || (item.used_ratio !== null && item.used_ratio >= .9)) }">
        <div class="line">
          <span>{{ item.period_ms === null ? item.window_label : duration(item.period_ms / 60_000) }}</span>
          <b>{{ t.remaining }} {{ item.used_ratio === null ? item.remaining_amount : percent.format(1 - item.used_ratio) }}</b>
        </div>
        <div v-if="item.used_ratio !== null" class="meter" aria-hidden="true"><i :style="{ width: (1 - item.used_ratio) * 100 + '%' }"/></div>
        <time v-if="item.reset_at_ms !== null" :datetime="new Date(item.reset_at_ms).toISOString()">
          {{ t.resetLocal }} {{ date.format(item.reset_at_ms) }}<template v-if="!expired && item.reset_at_ms > now"> · {{ countdown(item.reset_at_ms) }}</template>
        </time>
      </div>
    </template>
  </div>
</template>

<style scoped>
.plan-quota { font-size:var(--small); font-variant-numeric:tabular-nums; color:var(--quiet); overflow-wrap:anywhere }
.stamp,.bucket { margin-top:var(--s-1) }
.group { display:block; margin-top:var(--s-3); color:var(--ink); font-weight:600 }
.line { display:flex; justify-content:space-between; flex-wrap:wrap; gap:var(--s-1) }
.line b { color:var(--ink); font-size:inherit; line-height:inherit; font-weight:600; letter-spacing:normal }
.meter { height:5px; border-radius:4px; overflow:hidden; background:var(--track); margin-block:var(--s-1) }
.meter i { display:block; height:100%; background:var(--meter-fill) }
.low b { color:var(--warn) }
.low .meter i { background:var(--warn) }
@media (forced-colors:active) { .meter i { forced-color-adjust:none; background:Highlight } }
</style>
