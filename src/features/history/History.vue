<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { useDesktop } from '../../app/desktop'
import { savedText, usePreferences } from '../../app/preferences'
import { operationError } from '../../app/translations'
import { commands, type Error_Serialize, type JournalEntry, type Preview_Serialize } from '../../generated/bindings'
import { Clock3, FileClock, FileDiff, History, RefreshCw, Search, X } from 'lucide-vue-next'
import { shortPath } from '../../shared/display'
import SplitView from '../../shared/SplitView.vue'

const { targetId } = defineProps<{ page: 'history'; targetId?: string }>()
const ui = usePreferences()
const desktop = isTauri()
const pageSize = 50
const state = useDesktop()
const target = savedText('history.target')
watch(() => targetId, value => {
  if (value !== undefined) target.value = value
}, { immediate: true })
const availability = savedText('history.availability')
const selectedId = savedText('history.selected')
const availabilityOptions = ['Available', 'Missing', 'Corrupted', 'Expired'] as const
const savedOffset = savedText('history.offset', '0')
const offset = ref(Number(savedOffset.value))
watch(offset, value => { savedOffset.value = String(value) })
const operations = ref<JournalEntry[]>([])
const selected = ref<JournalEntry>()
const visible = computed(() => operations.value.filter(entry => !availability.value || entry.availability === availability.value))
const preview = ref<Preview_Serialize>()
const listError = ref<Error_Serialize>()
const detailError = ref<Error_Serialize>()
const loading = ref(false)
const previewing = ref(false)
const restoring = ref(false)
const acknowledge = ref(false)
const restored = ref('')
let revision = 0

function select(entry?: JournalEntry) {
  ++revision
  selected.value = entry
  if (entry) selectedId.value = entry.id
  preview.value = undefined
  previewing.value = false
  acknowledge.value = false
  detailError.value = undefined
  restored.value = ''
}

async function load(nextOffset: number): Promise<void> {
  select()
  const request = revision
  offset.value = nextOffset
  operations.value = []
  listError.value = undefined
  loading.value = true
  const result = await commands.listOperations(target.value.trim() || null, nextOffset)
  if (request !== revision) return
  loading.value = false
  if (result.status === 'error') listError.value = result.error
  else {
    if (nextOffset > 0 && !result.data.length) return load(0)
    operations.value = result.data
    selected.value = visible.value.find(entry => entry.id === selectedId.value) ?? visible.value[0]
    selectedId.value = selected.value?.id ?? ''
  }
}

async function previewRestore(entry: JournalEntry) {
  select(entry)
  const request = revision
  previewing.value = true
  const result = await commands.previewRestore(entry.id)
  if (request !== revision) return
  previewing.value = false
  if (result.status === 'error') detailError.value = result.error
  else preview.value = result.data
}

async function restore(entry: JournalEntry, plan: Preview_Serialize) {
  if (plan.external_change && (documentChange(entry.action) || !acknowledge.value)) return
  const request = revision
  restoring.value = true
  preview.value = undefined
  try {
    let token = plan.current_version
    if (token === null) {
      const meta = await commands.configConcurrencyToken(entry.id)
      if (request !== revision) return
      if (meta.status === 'error') {
        detailError.value = meta.error
        return
      }
      token = meta.data
    }
    const result = await commands.restoreBackup(entry.id, token, plan.external_change)
    if (request !== revision) return
    if (result.status === 'error') detailError.value = result.error
    else {
      const refresh = load(0)
      const refreshRevision = revision
      await refresh
      if (refreshRevision === revision) restored.value = result.data
    }
  } finally {
    restoring.value = false
  }
}

function managedChange(action: string) {
  return action === 'mcp_distribute' || action === 'mcp_unlink'
}
function documentChange(action: string) {
  return action === 'save_document' || action === 'restore_document'
}
function actionLabel(action: string) {
  const labels = ui.t.historyActions
  if (action === 'save' || action === 'toggle' || action === 'restore' || action === 'mcp' || action === 'mcp_distribute' || action === 'mcp_unlink' || action === 'save_document' || action === 'restore_document') return labels[action]
  return action
}

function visibleNewlines(text: string) {
  return text.replace(/\r\n|\n|\r/g, ending => ending === '\r\n' ? '␍␊\n' : ending === '\n' ? '␊\n' : '␍\n')
}

if (desktop) {
  watch(target, () => load(0))
  void load(offset.value)
  watch(availability, () => {
    if (loading.value) return
    select(visible.value.find(entry => entry.id === selectedId.value) ?? visible.value[0])
    if (!selected.value) selectedId.value = ''
  })
  let refreshed = state.resources
  watch([() => state.resources, preview, previewing, restoring], () => {
    if (preview.value || previewing.value || restoring.value || refreshed === state.resources) return
    refreshed = state.resources
    void load(offset.value)
  })
}
</script>

<template>
  <template v-if="!desktop">
    <header><h1>{{ ui.t[page] }}</h1></header>
    <article><p>{{ ui.t.historyDesktop }}</p></article>
  </template>
  <SplitView v-else>
    <template #list>
      <header data-tauri-drag-region="deep">
        <h1>{{ ui.t[page] }}</h1>
        <button class="action ghost list-refresh" :disabled="restoring" @click="load(offset)"><RefreshCw :size="14" aria-hidden="true"/>{{ ui.t.inventoryRefresh }}</button>
      </header>
      <fieldset class="filters" :disabled="restoring">
        <div class="target-search">
          <Search :size="14" aria-hidden="true"/>
          <input v-model="target" :aria-label="ui.t.historyTarget" :placeholder="ui.t.historyTarget">
          <button v-if="target" class="clear-search" :aria-label="ui.t.clear" @click="target = ''"><X :size="14" aria-hidden="true"/></button>
        </div>
        <select v-model="availability" :aria-label="ui.t.desktop.availability">
          <option value="">{{ ui.t.layout.allBackups }}</option>
          <option v-for="value in availabilityOptions" :key="value" :value="value">{{ ui.t.backupStates[value] }}</option>
        </select>
      </fieldset>
      <p v-if="loading" class="p-4" role="status">{{ ui.t.historyLoading }}</p>
      <p v-else-if="listError" class="p-4" role="alert">{{ operationError(ui.t, listError) }}</p>
      <p v-else-if="!visible.length" class="empty-state">{{ ui.t.historyEmpty }}</p>
      <button v-for="entry in visible" :key="entry.id" class="resource operation"
        :disabled="restoring" :aria-pressed="selected?.id === entry.id" @click="select(entry)">
        <strong>{{ actionLabel(entry.action) }}</strong>
        <span :title="entry.target">{{ shortPath(entry.target) }}</span>
        <small class="backup-badge" :data-state="entry.availability">{{ ui.t.backupStates[entry.availability] }}</small>
        <time :datetime="entry.created" :title="entry.created">{{ entry.created.slice(0, 16).replace('T', ' ') }} UTC</time>
      </button>
      <div v-if="!loading && (offset || operations.length === pageSize)" class="flex gap-2 p-3">
        <button v-if="offset" class="action" :disabled="restoring" @click="load(offset - pageSize)">{{ ui.t.inventoryPrevious }}</button>
        <button v-if="operations.length === pageSize" class="action" :disabled="restoring"
          @click="load(offset + pageSize)">{{ ui.t.inventoryNext }}</button>
      </div>
    </template>
    <template #detail>
      <header data-tauri-drag-region="deep" :title="ui.t.historyDetails">
        <FileClock :size="16" aria-hidden="true"/><span>{{ ui.t.historyDetails }}</span>
      </header>
      <p v-if="restored" class="p-4" role="status">{{ ui.t.historyRestored(restored) }}</p>
      <p v-if="!selected && !loading && !listError" class="empty-state history-empty"><History :size="20" aria-hidden="true"/>{{ operations.length ? ui.t.layout.noSelection : ui.t.layout.noHistory }}</p>
      <article v-if="selected" class="resource-detail">
        <time class="heading-line" :datetime="selected.created"><Clock3 :size="14" aria-hidden="true"/>{{ selected.created }}</time>
        <h1>{{ actionLabel(selected.action) }}</h1>
        <dl>
          <dt>{{ ui.t.historyOperation }}</dt><dd><code>{{ selected.id }}</code></dd>
          <dt>{{ ui.t.historyTarget }}</dt><dd><code>{{ selected.target }}</code></dd>
          <dt>{{ ui.t.historyBackup }}</dt><dd :class="{ available:selected.availability === 'Available' }">{{ ui.t.backupStates[selected.availability] }}</dd>
        </dl>
        <button class="primary" :disabled="selected.availability !== 'Available' || previewing || restoring"
          @click="previewRestore(selected)"><FileDiff :size="14" aria-hidden="true"/>{{ ui.t.historyPreview }}</button>
        <p v-if="selected.availability !== 'Available'">{{ ui.t.backupUnavailable[selected.availability] }}</p>
        <p v-if="previewing" role="status">{{ ui.t.historyLoading }}</p>
        <p v-if="detailError" role="alert">{{ operationError(ui.t, detailError) }}</p>
        <section v-if="preview" :aria-label="ui.t.compareDiff">
          <h2>{{ ui.t.historyChangedLines(preview.changed_lines) }}</h2>
          <p v-if="preview.redacted">{{ ui.t.historyRedacted }}</p>
          <p v-if="preview.external_change" class="warning" role="alert">{{ ui.t.historyExternal }}</p>
          <div v-for="(change, index) in preview.changes" :key="index">
            <template v-if="change.removed">
              <h3>{{ ui.t.historyOnDisk }} · {{ ui.t.compareLine(change.left_line) }}</h3>
              <pre class="removed">{{ visibleNewlines(change.removed) }}</pre>
            </template>
            <template v-if="change.added">
              <h3>{{ ui.t.historyInBackup }} · {{ ui.t.compareLine(change.right_line) }}</h3>
              <pre>{{ visibleNewlines(change.added) }}</pre>
            </template>
          </div>
          <p v-if="preview.redacted && preview.current_version === null">{{ ui.t.historyTokenNotice }}</p>
          <p>{{ ui.t.historyRestoreImpact }}</p>
          <label v-if="preview.external_change && !managedChange(selected.action) && !documentChange(selected.action)" class="flex items-start gap-2">
            <input v-model="acknowledge" type="checkbox">{{ ui.t.historyAcknowledge }}
          </label>
          <button v-if="!managedChange(selected.action)" class="destructive" :disabled="preview.external_change && (documentChange(selected.action) || !acknowledge)"
            @click="restore(selected, preview)">{{ ui.t.historyRestore }}</button>
        </section>
      </article>
    </template>
  </SplitView>
</template>

<style scoped>
.filters input { flex: 1 }
.operation { height: auto; grid-template-rows: auto auto auto; gap: 2px 8px; padding-block: 7px }
.operation span, .operation time { grid-column: 1 / -1 }
.operation span { font-family: Consolas, monospace; font-size: var(--small) }
.operation small { grid-row: 1; max-width: none; font-weight: 500; color: var(--quiet) }
.backup-badge { line-height: 1.55; font-size: var(--small) }
.backup-badge[data-state="Expired"] { color: var(--warn) }
.backup-badge[data-state="Missing"], .backup-badge[data-state="Corrupted"] { color: var(--danger) }
.available { color: var(--accent) }
time { font-size:var(--small); color:var(--quiet); font-variant-numeric:tabular-nums; overflow-wrap:anywhere }
.history-empty { display:grid; justify-items:center; gap:14px; padding-top:16vh }
article time { margin-bottom:6px }
.resource-detail dl { margin-block: var(--s-4) }
article p,article label { margin-block:12px }
.warning { border-inline-start:3px solid var(--danger); padding-inline-start:10px; font-weight:600 }
h3 { margin:12px 0 4px; font-size:var(--meta); font-weight:500 }
pre { border-inline-start:3px solid var(--accent); border-radius:4px; background:var(--active); user-select:text }
.removed { border-color:var(--danger); background:color-mix(in srgb,var(--danger) 9%,var(--surface)) }
@container (max-width:235px) {
  .operation { grid-template-columns:minmax(0,1fr) }
  .operation small { grid-area:4/1 }
}
</style>
