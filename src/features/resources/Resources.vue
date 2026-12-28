<script setup lang="ts">
import Inventory from './Inventory.vue'

defineProps<{ page: 'plugins' | 'mcp'; binding?: string }>()
</script>

<template>
  <Inventory :page="page" :binding="binding"/>
</template>
