<script setup lang="ts">
import { computed, ref } from 'vue'
import { RefreshCw } from 'lucide-vue-next'
import { protectDraft } from '../../app/desktop'
import SettingGroup from '../../shared/SettingGroup.vue'
import SettingRow from '../../shared/SettingRow.vue'
import { usePreferences } from '../../app/preferences'
import { commands, type AppUpdatePreview, type StagedUpdate, type UpdateCheck, type UpdateError } from '../../generated/bindings'

const ui = usePreferences()
const t = computed(() => ui.t.appUpdate)
const busy = ref(false)
const error = ref<UpdateError | 'Event'>()
const errorText = computed(() => {
  if (!error.value) return ''
  return typeof error.value === 'string'
    ? t.value.errors[error.value]
    : t.value.recovery(error.value.FixtureRecoveryRequired.backup)
})
const checked = ref<UpdateCheck>()
const verified = ref<AppUpdatePreview>()
const staged = ref<StagedUpdate>()
protectDraft(() => !!verified.value)

async function run(action: 'check' | 'preview' | 'confirm') {
  busy.value = true
  error.value = undefined
  const previous = verified.value
  verified.value = undefined
  try {
    if (action === 'check') {
      checked.value = undefined
      staged.value = undefined
      const result = await commands.checkAppUpdate()
      if (result.status === 'error') error.value = result.error
      else checked.value = result.data
    } else if (action === 'preview') {
      const result = await commands.previewAppUpdate()
      if (result.status === 'error') error.value = result.error
      else verified.value = result.data
    } else {
      const result = await commands.confirmAppUpdate(previous!.revision)
      if (result.status === 'error') error.value = result.error
      else staged.value = result.data
    }
  } catch {
    error.value = 'Event'
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="app-update" aria-labelledby="app-update-heading">
    <h3 id="app-update-heading">{{ ui.t.desktop.updaters }}</h3>
    <SettingGroup>
      <SettingRow :title="ui.locale === 'zh' ? '应用更新' : 'App update'" :icon="RefreshCw">
        <template #description>
          <p v-if="busy" role="status">{{ t.working }}</p>
          <p v-else-if="error" role="alert">{{ errorText }}</p>
          <p v-else-if="checked?.Offline" role="status">{{ t.offline }}</p>
          <p v-else-if="checked?.Current" role="status">{{ t.current }}</p>
          <p v-else-if="checked?.Available && !verified && !staged" role="status">{{ t.candidate(checked.Available.version) }}</p>
          <p v-else-if="!checked">{{ ui.locale === 'zh' ? '尚未检查' : 'Not checked' }}</p>
        </template>
        <template #action><button type="button" :disabled="busy" @click="run('check')">{{ t.check }}</button></template>
      </SettingRow>
    </SettingGroup>
    <div v-if="staged" role="status">
      <p v-if="staged.installer_started">{{ t.installPending }}</p>
      <template v-else-if="staged.replacement">
        <p>{{ t.replaced(staged.replacement.target) }}</p>
        <p>{{ t.backup }} <code class="break-all">{{ staged.replacement.backup }}</code></p>
      </template>
      <p v-else>{{ t.staged(staged.version) }}</p>
      <code class="break-all">{{ staged.file }}</code>
    </div>
    <div v-else-if="verified">
      <p>{{ t.verified(verified.version) }}</p>
      <dl>
        <dt>{{ t.digest }}</dt><dd><code class="break-all">{{ verified.sha256 }}</code></dd>
        <dt>{{ t.size }}</dt><dd>{{ verified.bytes.toLocaleString(ui.locale) }}</dd>
        <dt>{{ t.revision }}</dt><dd><code class="break-all">{{ verified.revision }}</code></dd>
      </dl>
      <p v-if="verified.installer">{{ t.installScope }}</p>
      <template v-if="verified.fixture">
        <p>{{ t.fixtureScope(verified.fixture.target) }}</p>
        <dl>
          <dt>{{ t.targetDigest }}</dt>
          <dd><code class="break-all">{{ verified.fixture.previous_sha256 }}</code></dd>
        </dl>
      </template>
      <button type="button" :disabled="busy" @click="run('confirm')">{{ verified.installer ? t.install : verified.fixture ? t.confirmFixture : t.confirm }}</button>
    </div>
    <div v-else-if="checked?.Available">
      <button type="button" :disabled="busy" @click="run('preview')">{{ t.preview }}</button>
    </div>
  </section>
</template>

<style scoped>
.app-update { margin-block:var(--s-4); min-width:0 }
.app-update h3 { color:var(--ink); font-size:var(--meta); font-weight:600; margin:0 }
.app-update > :is(div,button) { overflow-wrap:anywhere; font-size:var(--meta) }
dl { margin: 12px 0; padding-block: 12px }
code { user-select: all }
</style>
