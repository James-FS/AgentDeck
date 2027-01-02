<script setup lang="ts">
import { computed, ref } from 'vue'
import { usePreferences } from '../../app/preferences'
import { Download, Upload } from 'lucide-vue-next'
import SettingRow from '../../shared/SettingRow.vue'
import SettingGroup from '../../shared/SettingGroup.vue'
import { useDesktop, protectDraft } from '../../app/desktop'
import { commands, type PackageApplied, type PackageError, type PackageExport, type PackagePreview, type PackageSettings } from '../../generated/bindings'
import PackageContents from './PackageContents.vue'

const ui = usePreferences()
const desktop = useDesktop()
const t = computed(() => ui.t.dataPackage)
const busy = ref<'export' | 'import'>()
const exportError = ref<PackageError | 'Event'>()
const importError = ref<PackageError | 'FileRead' | 'SettingsWrite' | 'Event'>()
const exported = ref<PackageExport>()
const preview = ref<PackagePreview>()
const applied = ref<PackageApplied>()
protectDraft(() => !!preview.value)
let json = ''
const settings = (): PackageSettings => ({ theme: ui.theme, language: ui.language })
function errorText(error: PackageError | 'FileRead' | 'SettingsWrite' | 'Event') {
  if (typeof error === 'string') return t.value.errors[error]
  return t.value.recoveryRequired(error.RecoveryRequired.backup_file, error.RecoveryRequired.staging_folder)
}

async function exportPackage(includeLibrary: boolean) {
  busy.value = 'export'
  exportError.value = undefined
  exported.value = undefined
  try {
    const result = await (includeLibrary ? commands.exportDataPackage(settings()) : commands.exportPreferencesPackage(settings()))
    if (result.status === 'ok') exported.value = result.data
    else exportError.value = result.error
  } catch {
    exportError.value = 'Event'
  } finally {
    busy.value = undefined
  }
}

function savePackage() {
  const url = URL.createObjectURL(new Blob([exported.value!.json], { type: 'application/json' }))
  const link = document.createElement('a')
  link.href = url
  link.download = 'agentdeck-data.json'
  link.click()
  setTimeout(() => URL.revokeObjectURL(url), 0)
}

async function readPreview(current: PackageSettings) {
  const result = await commands.previewDataImport(json, current)
  if (result.status === 'ok') preview.value = result.data
  else importError.value = result.error
}

async function selectFile(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  input.value = ''
  preview.value = undefined
  applied.value = undefined
  importError.value = undefined
  if (file.size > 16 * 1024 * 1024) {
    importError.value = 'TooLarge'
    return
  }
  busy.value = 'import'
  try {
    try {
      json = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer())
    } catch {
      importError.value = 'FileRead'
      return
    }
    await readPreview(settings())
  } catch {
    importError.value = 'Event'
  } finally {
    busy.value = undefined
  }
}

async function confirmImport() {
  const revision = preview.value!.revision
  preview.value = undefined
  importError.value = undefined
  busy.value = 'import'
  try {
    const result = await commands.confirmDataImport(json, settings(), revision)
    if (result.status === 'error') {
      importError.value = result.error
      if (result.error === 'PreviewChanged') await readPreview(settings())
      return
    }
    applied.value = result.data
    json = ''
    try {
      ui.theme = result.data.settings.theme
      ui.language = result.data.settings.language
    } catch {
      importError.value = 'SettingsWrite'
    }
    await desktop.readState()
  } catch {
    importError.value = 'Event'
  } finally {
    busy.value = undefined
  }
}
</script>

<template>
  <section class="setting packages" :aria-label="ui.t.desktop.packages">
    <p>{{ t.scope }}</p>
    <p class="package-trust">{{ t.trust }}</p>
    <SettingGroup>
      <SettingRow :title="t.exportTitle" :icon="Download">
        <template #action>
          <button type="button" :disabled="!!busy" @click="exportPackage(true)">{{ t.export }}</button>
          <button type="button" :disabled="!!busy" @click="exportPackage(false)">{{ t.exportPreferences }}</button>
        </template>
      </SettingRow>
      <div v-if="busy === 'export' || exportError || exported" class="package-preview">
      <p v-if="busy === 'export'" role="status">{{ t.working }}</p>
      <p v-if="exportError" role="alert">{{ errorText(exportError) }}</p>
      <template v-if="exported">
        <p>{{ t.preferenceCount(exported.preference_count) }} · {{ ui.t[exported.settings.theme] }} · {{ ui.t[exported.settings.language] }}</p>
        <PackageContents :content="exported.content" :summary="exported.summary" />
        <p v-if="exported.summary.library_items > exported.content.length">{{ t.omittedItems(exported.summary.library_items - exported.content.length) }}</p>
        <button type="button" :disabled="!!busy" @click="savePackage">{{ t.save }}</button>
      </template>
      </div>
      <SettingRow :title="t.importTitle" :icon="Upload">
        <template #action><label>{{ t.choose }} <input type="file" accept=".json,application/json" :disabled="!!busy" @change="selectFile"></label></template>
      </SettingRow>
      <div v-if="busy === 'import' || importError || preview || applied" class="package-preview">
      <p v-if="busy === 'import'" role="status">{{ t.working }}</p>
      <p v-if="importError" role="alert">{{ errorText(importError) }}</p>
      <template v-if="preview">
        <h4>{{ t.preview }}</h4>
        <dl>
          <dt>{{ t.added }}</dt><dd>{{ preview.added }}</dd>
          <dt>{{ t.overwritten }}</dt><dd>{{ preview.overwritten }}</dd>
          <dt>{{ t.unchanged }}</dt><dd>{{ preview.unchanged }}</dd>
          <dt>{{ t.unmatched }}</dt><dd>{{ preview.unmatched }}</dd>
        </dl>
        <p>{{ preview.settings_changed ? t.settingsChanged : t.settingsUnchanged }} · {{ ui.t[preview.settings.theme] }} · {{ ui.t[preview.settings.language] }}</p>
        <PackageContents :content="preview.content" :summary="preview.summary" />
        <p v-if="preview.credentials_require_rebinding">{{ t.rebind }}</p>
        <button type="button" :disabled="!!busy" @click="confirmImport">{{ t.confirm }}</button>
      </template>
      <div v-if="applied" role="status">
        <p>{{ t.applied(applied.restored, applied.written) }}</p>
        <p>{{ t.beforeImportBackup(applied.backup_file) }}</p>
        <p v-if="applied.credentials_require_rebinding">{{ t.rebind }}</p>
      </div>
      </div>
    </SettingGroup>
  </section>
</template>

<style scoped>
.packages > p { margin:0 }
.packages > .setting-group { width:100% }
.package-preview { display:grid; grid-template-columns:minmax(0,1fr); gap:var(--s-2); padding:var(--s-3) var(--s-4); border-top:1px solid var(--line); min-width:0 }
.package-preview > * { max-width:100%; min-width:0; overflow-wrap:anywhere }
.package-preview > button { justify-self:start }
.package-actions, label { display: flex; flex-wrap: wrap; gap: 8px; align-items: center }
label { font-size: var(--meta); color: var(--quiet) }
input[type=file] { max-width: 100%; min-width: 0 }
input::file-selector-button { margin-right: 8px; padding: 4px 10px; border: 1px solid var(--line-strong); border-radius: var(--r-sm); color: var(--ink); background: var(--surface); cursor: pointer }
input::file-selector-button:hover { background: var(--hover) }
.package-trust { color: var(--ink) }
dl { width: 100%; margin: 0; padding: 12px 0 }
dd { text-align: right }
</style>
