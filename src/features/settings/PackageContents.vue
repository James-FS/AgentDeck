<script setup lang="ts">
import { usePreferences } from '../../app/preferences'
import type { ContentEntry, PackageSummary } from '../../generated/bindings'

defineProps<{ content: ContentEntry[]; summary: PackageSummary }>()
const ui = usePreferences()
</script>

<template>
  <div>
    <h4>{{ ui.t.dataPackage.actual }}</h4>
    <p v-if="!content.length">{{ ui.t.dataPackage.noContent }}</p>
    <ul v-else>
      <li v-for="item in content" :key="item.id">
        <strong class="break-all">{{ item.name }}</strong> · {{ ui.t.dataPackage.kinds[item.kind] }} · {{ ui.t.dataPackage.actions[item.action] }}
        <p v-if="item.action === 'DirectoryConflict'">{{ ui.t.dataPackage.conflictDirectory(item.id) }}</p>
        <ul>
          <li v-for="file in item.files" :key="file.path"><code>{{ file.path }}</code></li>
        </ul>
      </li>
    </ul>
    <h4>{{ ui.t.dataPackage.informational }}</h4>
    <p>{{ ui.t.dataPackage.counts(summary.library_items, summary.sessions) }}</p>
  </div>
</template>
