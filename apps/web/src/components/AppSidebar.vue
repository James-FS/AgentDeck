<script setup lang="ts">
import { storeToRefs } from 'pinia';
import { Check, Monitor, Moon, Sunny } from '@element-plus/icons-vue';
import { useAppStore } from '../store';
import { useUiStore } from '../ui-store';
import { pages } from '../navigation';
import { useOperations } from '../composables/useOperations';
import { selectTheme, themeMode, type ThemeMode } from '../appearance';

const store = useAppStore();
const ui = useUiStore();
const { page } = storeToRefs(ui);
const { operations, goTo } = useOperations();
const appearances = [
  { id: 'system', label: '跟随系统', icon: Monitor },
  { id: 'light', label: '浅色', icon: Sunny },
  { id: 'dark', label: '深色', icon: Moon },
] as const;
</script>

<template>
  <aside class="sidebar">
    <div class="brand" title="AgentDeck"><img class="brand-mark" src="/favicon.svg" alt="" width="32" height="32" /><strong>AgentDeck</strong></div>
    <nav aria-label="主导航"><button v-for="item in pages" :key="item.id" class="nav-item" :class="{active: page === item.id}" :aria-current="page === item.id ? 'page' : undefined" :aria-label="item.label" :title="item.label" @click="goTo(item.id)"><el-icon><component :is="item.icon" /></el-icon><span>{{ item.label }}</span><small v-if="item.id === 'operations' && operations.length">{{ operations.length }}</small></button></nav>
    <div class="sidebar-bottom">
      <el-dropdown trigger="click" placement="top-start" @command="selectTheme($event as ThemeMode)">
        <button class="nav-item appearance-trigger" aria-label="外观" title="外观"><el-icon><component :is="appearances.find(option => option.id === themeMode)?.icon" /></el-icon><span>外观</span></button>
        <template #dropdown><el-dropdown-menu>
          <el-dropdown-item v-for="option in appearances" :key="option.id" :command="option.id" :aria-current="themeMode === option.id ? 'true' : undefined">
            <el-icon><component :is="option.icon" /></el-icon>{{ option.label }}<el-icon v-if="themeMode === option.id" class="appearance-check"><Check /></el-icon>
          </el-dropdown-item>
        </el-dropdown-menu></template>
      </el-dropdown>
      <span class="local-indicator" role="status" :title="store.sessionReady ? '本机服务已连接' : '等待本机服务'"><i :class="{ online: store.sessionReady }"></i><span>{{ store.sessionReady ? '本机服务已连接' : '等待本机服务' }}</span></span>
    </div>
  </aside>
</template>
