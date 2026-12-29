<script setup lang="ts">
import { computed } from 'vue'
import { storeToRefs } from 'pinia'
import type { RouteLocationRaw } from 'vue-router'
import { ChartNoAxesCombined } from 'lucide-vue-next'
import type { UsageGroup_Serialize as Group } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import { clientOf } from '../../shared/display'
import { percent, ranked, ratio, useInsightView, vDrill } from './insights'

const props = defineProps<{
  rows: Group[]
  turns:boolean
  mode: 'tokens' | 'cache' | 'performance'
  dimension: 'Model' | 'Agent' | 'Project'
  label: (row: Group) => string
  drill: (row: Group) => RouteLocationRaw
}>()
defineEmits<{trend:[row:Group]}>()
const ui = usePreferences()
const words = computed(() => ui.t.insights)
const { estimated } = storeToRefs(useInsightView())
const speed = computed(() => props.turns ? 'turn_tps' : estimated.value ? 'estimated_tps' : 'measured_tps')
const samples = computed(() => props.turns ? 'turn_samples' : estimated.value ? 'estimated_samples' : 'measured_samples')
const title = computed(() => props.mode === 'tokens' ? words.value.share
  : props.mode === 'cache' ? words.value.hitRate : ui.t.usageUi.perf[speed.value])
const entries = computed(() => {
  if (props.mode === 'tokens') return ranked(props.rows).map(({row,value,share}) => ({
    row, width:share, primary:value === null ? '—' : value.toLocaleString(ui.locale) + ' Token', secondary:percent(share),
  }))
  const cache = props.mode === 'cache'
  const items = props.rows.map(row => ({
    row, value:cache ? ratio(row.cache_hits,row.cache_input) : row[speed.value],
    count:cache ? row.cache_samples : row[samples.value],
  })).filter(item => item.value !== null).sort((a,b) => b.value! - a.value!)
  const max = cache ? 1 : items[0]?.value
  return items.map(({row,value,count}) => ({
    row, width:max ? value! / max : 0,
    primary:cache ? percent(value) : value!.toLocaleString(ui.locale,{maximumFractionDigits:1}) + ' ' + words.value.speedUnit,
    secondary:cache ? count + ' / ' + row.requests : count + ' ' + (props.turns ? ui.t.performance.turnUnit : words.value.samples),
  }))
})
</script>

<template>
  <section class="ranking" :aria-label="title">
    <div class="heading-line">
      <h2>{{ title }}<small v-if="entries.length > 5"> · {{ words.topFive }}</small></h2>
      <div v-if="mode === 'performance' && !turns" class="segmented">
        <button :aria-pressed="!estimated" @click="estimated = false">{{ words.measured }}</button>
        <button :aria-pressed="estimated" @click="estimated = true">{{ words.estimated }}</button>
      </div>
    </div>
    <p v-if="!entries.length" class="empty-state">{{ words.noSample }}</p>
    <div v-for="{row,width,primary,secondary} in entries.slice(0,5)" :key="row.bucket ?? ''" class="ranking-line">
      <RouterLink v-drill="'ranking'" :to="drill(row)" :data-client="dimension === 'Agent' && row.instance_id ? clientOf(row.instance_id) : undefined">
        <span :title="label(row)">{{ label(row) }}</span>
        <div><i v-if="width !== null && width > 0" :style="{width: 100 * width + '%'}"/></div>
        <strong>{{ primary }}</strong><small>{{ secondary }}</small>
      </RouterLink>
      <button v-if="dimension === 'Model'" :aria-label="words.showTrend + ' · ' + label(row)" :title="words.showTrend"
        @click="$emit('trend',row)"><ChartNoAxesCombined :size="14" aria-hidden="true"/></button>
    </div>
  </section>
</template>

<style scoped>
.ranking { padding:8px 0 14px; container-type:inline-size }
.ranking .heading-line { margin-bottom:8px; justify-content:space-between }
.ranking h2 { margin:0; font-size:var(--meta); color:var(--quiet); font-weight:500 }
.ranking-line { display:flex; align-items:center; gap:10px; border-radius:5px }
.ranking-line:hover { background:var(--panel) }
.ranking-line > button { min-height:26px; padding:4px; color:var(--quiet); border-color:transparent }
.ranking a { flex:1; min-width:0; display:grid; grid-template-columns:minmax(100px,1.3fr) 3fr minmax(110px,auto) 76px; align-items:center; gap:12px; color:var(--ink); padding-block:6px; font-size:var(--meta) }
.ranking span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
.ranking strong,.ranking a small { text-align:right; white-space:nowrap; font-weight:600 }
.ranking a small { color:var(--quiet); font-weight:500 }
.ranking a div { background:var(--hover); border-radius:4px }
.ranking i { display:block; min-width:2px; height:5px; border-radius:4px; background:var(--agent-color,var(--solid)) }
.empty-state { padding-block:18px }
@container(max-width:720px) {
  .ranking a { grid-template-columns:minmax(90px,1.4fr) 1fr auto 70px; gap:6px }
}
</style>
