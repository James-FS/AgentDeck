<script setup lang="ts">
import { BookOpen, Code, ExternalLink, MessageSquare } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import AppUpdate from './AppUpdate.vue'
import SettingGroup from '../../shared/SettingGroup.vue'
import ReferenceLink from '../../shared/ReferenceLink.vue'
import mark from '../../shared/deck.svg'

defineProps<{ version?: string; native: boolean }>()
const ui = usePreferences()
const repository = 'https://github.com/James-FS/AgentDeck'
</script>

<template>
  <div id="version" tabindex="-1" class="about-page">
    <div class="about-hero">
      <img :src="mark" alt="" width="48" height="48"/>
      <div>
        <div class="about-name"><h2>AgentDeck</h2><small v-if="version">v{{ version }}</small></div>
        <p>{{ ui.locale === 'zh' ? '本地 Agent 开发工具管理工作台' : 'A local workspace for AI coding tools' }}</p>
        <small>MIT {{ ui.locale === 'zh' ? '许可证' : 'License' }}</small>
      </div>
    </div>
    <AppUpdate v-if="native"/>
    <SettingGroup :title="ui.locale === 'zh' ? '使用与反馈' : 'Help and feedback'">
      <template #description>{{ ui.locale === 'zh' ? '复制链接到系统浏览器查看。' : 'Copy a link to open it in your system browser.' }}</template>
      <ReferenceLink :title="ui.locale === 'zh' ? '使用手册' : 'User guide'" :icon="BookOpen" :url="repository + '/blob/main/docs/refactor/p7-user-guide.md'"/>
      <ReferenceLink :title="ui.locale === 'zh' ? '更新内容' : 'Release notes'" :icon="ExternalLink" :url="repository + '/releases'"/>
      <ReferenceLink :title="ui.locale === 'zh' ? 'GitHub 项目' : 'GitHub project'" :icon="Code" :url="repository"/>
      <ReferenceLink :title="ui.locale === 'zh' ? '问题反馈' : 'Report an issue'" :icon="MessageSquare" :url="repository + '/issues'"/>
    </SettingGroup>
  </div>
</template>
<style scoped>
.about-hero { display:flex; gap:var(--s-4); align-items:center; padding:var(--s-3) 0; }
.about-hero img { flex:none }
.about-hero h2 { font-size:var(--title); font-weight:600; color:var(--ink); margin:0 }
.about-name { display:flex; flex-wrap:wrap; align-items:baseline; gap:var(--s-2) }
.about-hero p { font-size:var(--meta); margin:var(--s-1) 0 }
</style>
