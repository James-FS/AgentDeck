<script setup lang="ts">
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, watch } from 'vue';
import { storeToRefs } from 'pinia';
import { FolderAdd, Plus, Refresh, Search } from '@element-plus/icons-vue';
import { useAppStore } from './store';
import { useUiStore } from './ui-store';
import { useEventStream } from './composables/useEventStream';
import { useHotkeys } from './composables/useHotkeys';
import { useOperations } from './composables/useOperations';
import { usePlanFlow } from './composables/usePlanFlow';
import { useScanActions } from './composables/useScanActions';
import AppSidebar from './components/AppSidebar.vue';
import ConnectGate from './components/ConnectGate.vue';
import PageHeading from './components/PageHeading.vue';
const OverviewPage = defineAsyncComponent(() => import('./components/pages/OverviewPage.vue'));
const ResourcesPage = defineAsyncComponent(() => import('./components/pages/ResourcesPage.vue'));
const InstancesPage = defineAsyncComponent(() => import('./components/pages/InstancesPage.vue'));
const ProjectsPage = defineAsyncComponent(() => import('./components/pages/ProjectsPage.vue'));
const OperationsPage = defineAsyncComponent(() => import('./components/pages/OperationsPage.vue'));
const InstanceFormDrawer = defineAsyncComponent(() => import('./components/drawers/InstanceFormDrawer.vue'));
const ProjectFormDrawer = defineAsyncComponent(() => import('./components/drawers/ProjectFormDrawer.vue'));
const PlanDrawer = defineAsyncComponent(() => import('./components/drawers/PlanDrawer.vue'));
const BindingDrawer = defineAsyncComponent(() => import('./components/drawers/BindingDrawer.vue'));
import { scanNotice } from './scan-state';

const store = useAppStore();
const ui = useUiStore();
const scanWarning = computed(() => store.catalog?.lastScan && store.catalog.lastScan.status !== 'succeeded' ? scanNotice(store.catalog).message : null);
const { page, drawer, actionBusy, selectedBinding } = storeToRefs(ui);
const { drawerVisibility, openInstanceForm, openProjectForm } = ui;
const { activePlan } = usePlanFlow();
const { refresh, scanClients, discoverClients } = useScanActions();
const { loadOperations } = useOperations();
const { openEvents, closeEvents } = useEventStream();
let removeServiceListener: (() => void) | undefined;
useHotkeys();

async function connectAndOpen() {
  await store.connect();
  if (!store.sessionReady) return;
  await loadOperations();
  openEvents();
}
watch(() => store.sessionReady, ready => {
  if (ready) return;
  closeEvents();
  if (window.agentDeckDesktop) drawerVisibility(false);
});
onMounted(() => {
  removeServiceListener = window.agentDeckDesktop?.onServiceExited(() => store.markSessionLost(true));
  void connectAndOpen();
});
onBeforeUnmount(() => {
  removeServiceListener?.();
  closeEvents();
});
</script>

<template>
  <div class="app-shell">
    <AppSidebar />

    <main class="main">
      <ConnectGate v-if="!store.sessionReady" @retry="connectAndOpen" />

      <section v-else class="content">
        <PageHeading>
          <template #actions><template v-if="page === 'instances'"><el-button @click="discoverClients" :loading="actionBusy"><el-icon><Search /></el-icon>发现客户端</el-button><el-button type="primary" @click="openInstanceForm"><el-icon><Plus /></el-icon>登记实例</el-button></template><el-button v-if="page === 'projects'" type="primary" @click="openProjectForm"><el-icon><FolderAdd /></el-icon>登记项目</el-button><template v-if="page === 'resources'"><el-button type="primary" data-testid="scan-clients" @click="scanClients" :loading="actionBusy"><el-icon><Refresh /></el-icon>扫描客户端</el-button><el-button data-testid="discover-clients" :loading="actionBusy" aria-label="发现客户端" title="发现本机客户端并扫描用户级配置" @click="discoverClients"><el-icon><Search /></el-icon>发现客户端</el-button></template><el-button class="refresh" circle :loading="store.busy" :disabled="!store.sessionReady" aria-label="刷新当前页面数据" title="刷新当前页面数据" @click="refresh"><el-icon><Refresh /></el-icon></el-button></template>
        </PageHeading>
        <div v-if="store.refreshError" class="inline-error"><el-icon><InfoFilled /></el-icon><span>{{ store.refreshError }}</span><el-button text @click="refresh">重试</el-button></div>
        <el-alert v-if="scanWarning" data-testid="scan-warning" :title="scanWarning" :type="store.catalog?.lastScan?.status === 'failed' ? 'error' : 'warning'" :closable="false" show-icon />

        <OverviewPage v-if="page === 'overview'" />
        <ResourcesPage v-else-if="page === 'resources'" />
        <InstancesPage v-else-if="page === 'instances'" />
        <ProjectsPage v-else-if="page === 'projects'" />
        <OperationsPage v-else />
      </section>
    </main>

    <el-drawer :model-value="drawer!==null" @update:model-value="drawerVisibility" :title="drawer==='instance'?'登记 Agent 实例':drawer==='project'?'登记项目空间':drawer==='binding'?'资源详情':'检查变更计划'" :size="drawer==='plan'?'min(660px,96vw)':'min(500px,96vw)'" destroy-on-close>
      <InstanceFormDrawer v-if="drawer==='instance'" />
      <ProjectFormDrawer v-else-if="drawer==='project'" />
      <PlanDrawer v-else-if="drawer==='plan'&&activePlan" />
      <BindingDrawer v-else-if="drawer==='binding'&&selectedBinding" />
    </el-drawer>
  </div>
</template>
