<script setup lang="ts">
import { computed } from 'vue'
import { Activity, Monitor, Puzzle } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import SettingGroup from '../../shared/SettingGroup.vue'
import SettingRow from '../../shared/SettingRow.vue'
import type { ExtensionAction, ExtensionInfo } from '../../generated/bindings'
import { useExtensions } from './useExtensions'

type LocalEntry=ReturnType<typeof useExtensions>['entries']['value'][number]
const props=defineProps<{ entry:LocalEntry; pending:boolean }>()
const emit=defineEmits<{ action:[entry:ExtensionInfo,action:ExtensionAction] }>()
const ui=usePreferences()
const {labels}=useExtensions()
const words=computed(()=>ui.locale==='zh'?{
  builtin:'内置',registered:'已注册',enabled:'已启用',access:'权限与数据',local:'本地摘要',none:'不读取活动摘要',
  behavior:'桌面浮窗',hidden:'隐藏只关闭浮窗；停用会撤销授权并关闭浮窗。',
}:{
  builtin:'Built-in',registered:'Registered',enabled:'Enabled',access:'Permissions and data',local:'Local activity',none:'No activity-summary access',
  behavior:'Desktop overlay',hidden:'Hiding closes the overlay only. Disabling revokes permission and closes the overlay.',
})
const status=computed(()=>!props.entry.enabled?labels.value.off:words.value.enabled+' · '+(props.entry.visible?labels.value.visible:labels.value.hidden))
</script>

<template>
  <section id="extensions" class="extension-detail" :aria-label="labels.label">
    <div :id="'extension-'+entry.id" class="extension-detail-hero" tabindex="-1" role="group" :aria-label="entry.displayName">
      <div class="extension-detail-mark">
        <img v-if="entry.icon" :src="'data:image/png;base64,'+entry.icon" alt="" width="40" height="40"/>
        <Puzzle v-else :size="28" aria-hidden="true"/>
      </div>
      <div class="extension-detail-copy">
        <h2>{{ entry.displayName }}</h2>
        <small>v{{ entry.version }} · {{ entry.id==='agentdeck.chestnut'?words.builtin:words.registered }} · {{ labels.overlay }} · <span :class="{'extension-state-active':entry.enabled}">{{ status }}</span></small>
        <p>{{ entry.descriptionText }}</p>
      </div>
      <div class="extension-detail-actions">
        <button v-if="!entry.enabled" type="button" class="primary" :disabled="pending" @click="emit('action',entry,'Enable')">{{ labels.enable }}</button>
        <template v-else>
          <button v-if="entry.visible" type="button" :disabled="pending" @click="emit('action',entry,'Hide')">{{ labels.hide }}</button>
          <button v-else type="button" class="primary" :disabled="pending" @click="emit('action',entry,'Show')">{{ entry.displayTitle }}</button>
          <button type="button" :disabled="pending" @click="emit('action',entry,'Disable')">{{ labels.disable }}</button>
        </template>
      </div>
    </div>
    <p v-if="entry.enabled && entry.failed" role="alert">{{ labels.failed }}</p>
    <SettingGroup :title="words.access">
      <SettingRow :title="words.local" :icon="Activity"><template #description>{{ entry.activity?labels.activity:words.none }}</template></SettingRow>
      <SettingRow :title="words.behavior" :icon="Monitor">
        <template #description><p>{{ words.hidden }}</p><p v-if="entry.enabled">{{ labels.shortcut }}</p></template>
      </SettingRow>
    </SettingGroup>
  </section>
</template>
