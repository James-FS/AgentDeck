<script setup lang="ts">
import { Connection, InfoFilled, Refresh } from '@element-plus/icons-vue';
import { useAppStore } from '../store';

const emit = defineEmits<{ retry: [] }>();
const store = useAppStore();
const desktop = Boolean(window.agentDeckDesktop);
function connectAndOpen() { emit('retry'); }
</script>

<template>
  <section class="connect-page">
    <div class="connect-art"><span class="ring ring-a"></span><span class="ring ring-b"></span><span class="connect-core"><el-icon><Connection /></el-icon></span><i class="spark a"></i><i class="spark b"></i></div>
    <small class="connect-kicker"><i></i> 需要本机会话</small><h1>连接你的本机工作区</h1>
    <p v-if="desktop">AgentDeck 使用本机后台读取资源。连接中断后，可以在这里恢复。</p>
    <p v-else>仅访问本机服务。请用启动命令输出的链接打开，票据兑换后自动从地址栏移除。</p>
    <div v-if="store.sessionError" class="connect-error"><el-icon><InfoFilled /></el-icon>{{ store.sessionError }}</div>
    <el-button type="primary" :loading="store.busy" @click="connectAndOpen"><el-icon><Refresh /></el-icon>重新连接</el-button>
    <small v-if="!desktop" class="connect-foot"><el-icon><InfoFilled /></el-icon>启动票据 2 分钟内有效，过期请重新运行启动命令 · 开发环境：前端 5173 · API 代理至本机 4780</small>
  </section>
</template>
