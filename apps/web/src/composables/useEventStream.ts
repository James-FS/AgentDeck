import { ref } from 'vue';
import { api } from '../api';
import { useOperations } from './useOperations';
import { useAppStore } from '../store';

const eventStatus = ref<'connecting' | 'connected' | 'offline'>('connecting');
let eventSource: EventSource | undefined;
let refreshTimer: ReturnType<typeof setTimeout> | undefined;
let healthTimer: ReturnType<typeof setInterval> | undefined;
let operationsPending = false;

export function useEventStream() {
  function openEvents() {
    if (eventSource) return;
    const source = new EventSource(api.eventsUrl(), { withCredentials: true });
    const store = useAppStore();
    const { loadOperations } = useOperations();
    source.onopen = () => { eventStatus.value = 'connected'; };
    let pendingRevision = 0;
    function schedule(operations = false, revision = Infinity) {
      pendingRevision = Math.max(pendingRevision, revision);
      operationsPending ||= operations;
      if (refreshTimer) return;
      refreshTimer = setTimeout(() => {
        refreshTimer = undefined;
        const updateOperations = operationsPending; operationsPending = false;
        if (pendingRevision > (store.catalog?.revision ?? -1)) void store.refresh().catch(() => undefined);
        pendingRevision = 0;
        if (updateOperations) void loadOperations();
      }, 100);
    }
    source.addEventListener('catalog.changed', event => {
      schedule(false, JSON.parse((event as MessageEvent).data).revision);
    });
    source.addEventListener('operation.completed', () => schedule(true));
    source.onerror = () => { eventStatus.value = 'offline'; schedule(); };
    eventStatus.value = 'connecting';
    eventSource = source;
    // SSE 经代理断开时浏览器不一定能立刻感知；定时探活兜底，发现 401 即退回连接页。
    if (!healthTimer) healthTimer = setInterval(() => { void store.healthCheck(); }, 30_000);
  }
  function closeEvents() {
    eventSource?.close(); eventSource = undefined;
    if (refreshTimer) clearTimeout(refreshTimer); refreshTimer = undefined;
    if (healthTimer) clearInterval(healthTimer); healthTimer = undefined;
    operationsPending = false;
  }
  return { eventStatus, openEvents, closeEvents };
}
