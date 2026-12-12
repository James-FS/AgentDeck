<script setup lang="ts">
import { computed } from 'vue';
import { storeToRefs } from 'pinia';
import { pages } from '../navigation';
import { useUiStore } from '../ui-store';

const ui = useUiStore();
const { page } = storeToRefs(ui);
const description = computed(() => page.value === 'resources'
  ? ''
  : page.value === 'instances' ? '登记配置根目录，查看客户端能力。'
    : page.value === 'projects' ? '登记项目根目录，划定扫描边界。'
      : page.value === 'operations' ? '查看配置写入与恢复结果。'
        : '本机客户端状态、资源规模与最近变更。');
</script>

<template>
  <div class="page-heading"><div><h1>{{ pages.find((item) => item.id === page)?.label }}</h1><p v-if="description">{{ description }}</p></div>
    <div class="heading-actions"><slot name="actions" /></div>
  </div>
</template>
