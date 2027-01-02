<script setup lang="ts">
defineProps<{ title?: string }>()
</script>
<template>
  <section class="setting-group" tabindex="-1">
    <h3 v-if="title">{{ title }}</h3>
    <div v-if="$slots.description" class="setting-group-description"><slot name="description"/></div>
    <div class="setting-rows"><slot/></div>
  </section>
</template>
<style scoped>
.setting-group { min-width:0; margin-block:var(--s-4); scroll-margin-top:var(--bar-height) }
.setting-group h3 { font-size:var(--meta); font-weight:600; margin:0 0 var(--s-2); color:var(--ink) }
.setting-group-description { font-size:var(--meta); color:var(--quiet); line-height:1.55; margin-bottom:var(--s-2) }
.setting-rows { border:1px solid var(--line); background:var(--panel); border-radius:var(--r-sm); min-width:0 }
.setting-rows > :deep(.setting-row + .setting-row) { border-top:1px solid var(--line) }
</style>
