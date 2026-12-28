<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Search, X, FileText } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { demoSkills } from './demo'
import SplitView from '../../shared/SplitView.vue'

const ui = usePreferences()
const key = 'resources.skills'
const query = ref(localStorage.getItem(key + '.query') ?? '')
const sources = ['all', 'native', 'managed'] as const
const source = ref(sources.find(s => s === localStorage.getItem(key + '.source')) ?? 'all')
const selected = ref(localStorage.getItem(key + '.id'))
const items = computed(() => demoSkills.map(([name, origin, zh, en]) => ({
  name, origin, description: ui.locale === 'zh' ? zh : en,
})).filter(item => (source.value === 'all' || item.origin === source.value)
  && (item.name + ' ' + item.description).toLowerCase().includes(query.value.trim().toLowerCase())))
const current = computed(() => items.value.find(item => item.name === selected.value) ?? items.value[0])
watch(query, v => localStorage.setItem(key + '.query', v))
watch(source, v => localStorage.setItem(key + '.source', v))
watch(selected, v => { if (v) localStorage.setItem(key + '.id', v) })
</script>

<template>
  <SplitView>
    <template #list>
      <header><h1>{{ ui.t.skills }}</h1><span>{{ items.length }}</span><span>{{ ui.t.demoOnly }}</span></header>
      <div class="filters">
        <label class="flex items-center gap-2"><Search :size="14"/>
          <input v-model="query" :placeholder="ui.t.search" :aria-label="ui.t.search">
          <button v-if="query" :aria-label="ui.t.clear" @click="query = ''"><X :size="14"/></button>
        </label>
        <select v-model="source" :aria-label="ui.t.source">
          <option v-for="s in sources" :key="s" :value="s">{{ ui.t[s] }}</option>
        </select>
      </div>
      <button v-for="item in items" :key="item.name" class="resource"
        :aria-pressed="current === item" :title="item.description" @click="selected = item.name">
        <strong>{{ item.name }}</strong><span>{{ item.description }}</span>
        <small>{{ ui.t[item.origin] }}</small>
      </button>
      <p v-if="!items.length" class="p-4">{{ ui.t.empty }}</p>
    </template>
    <template #detail>
      <header><FileText :size="16"/>{{ ui.t.detail }}</header>
      <article v-if="current">
        <h1>{{ current.name }}</h1>
        <p>{{ current.description }}</p>
        <dl>
          <dt>{{ ui.t.source }}</dt><dd>{{ ui.t[current.origin] }}</dd>
          <dt>{{ ui.t.version }}</dt><dd>1.0.0</dd>
          <dt>{{ ui.t.path }}</dt><dd class="font-mono">demo/skills/{{ current.name }}</dd>
        </dl>
        <h2>{{ ui.t.preview }}</h2>
        <pre>{{ '# ' + current.name + '\n\n' + current.description }}</pre>
      </article>
      <article v-else role="status"><p>{{ ui.t.empty }}</p></article>
    </template>
  </SplitView>
</template>
