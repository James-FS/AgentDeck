<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { commands, type CompareError, type CompareSide, type Comparison, type Failure } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'
import DeckSelect from '../../shared/DeckSelect.vue'

type Copy = { key: string; resourceId: string; path: string; label?: string }
const props = defineProps<{
  kind?: 'Skill' | 'Plugin' | 'Mcp'
  title: string
  initialKey: string
  copies: Copy[]
  loading: boolean
  copyError?: Failure
}>()
const emit = defineEmits<{ close: []; details: [key: string] }>()
const ui = usePreferences()
const publicVersions = computed(() => props.kind === 'Plugin' || props.kind === 'Mcp')
const leftKey = ref('')
const rightKey = ref('')
const left = computed(() => props.copies.find(copy => copy.key === leftKey.value))
const right = computed(() => props.copies.find(copy => copy.key === rightKey.value))
const sameResource = computed(() => left.value?.resourceId === right.value?.resourceId)
const busy = ref(false)
const difference = ref<Comparison>()
const error = ref<CompareError>()
let revision = 0

function reset() {
  ++revision
  busy.value = false
  error.value = undefined
  difference.value = undefined
}

watch([leftKey, rightKey], reset, { flush: 'sync' })
watch(() => props.copies, copies => {
  const initial = copies.find(copy => copy.key === props.initialKey) ?? copies[0]
  leftKey.value = initial?.key ?? ''
  rightKey.value = (copies.find(copy => copy.resourceId !== initial?.resourceId)
    ?? copies.find(copy => copy.key !== leftKey.value))?.key ?? ''
}, { immediate: true })

async function compare() {
  const leftCopy = left.value
  const rightCopy = right.value
  if (!leftCopy || !rightCopy || sameResource.value) return
  reset()
  const request = revision
  busy.value = true
  const result = await commands.compareResources(leftCopy.resourceId, rightCopy.resourceId)
  if (request !== revision) return
  busy.value = false
  if (result.status === 'error') error.value = result.error
  else difference.value = result.data
}

function errorText(failure: CompareError): string {
  const t = ui.t
  const side = (value: CompareSide) => value === 'Left' ? t.compareLeft : t.compareRight
  if (failure === 'SameResource') return t.compareSame
  if (failure === 'TooManyLines') return t.compareTooMany
  if (failure.Changed) return side(failure.Changed.side) + ' · ' + t.compareChanged
  if (failure.Replaced) return side(failure.Replaced) + ' · ' + t.compareReplaced
  if (failure.InvalidText) return side(failure.InvalidText) + ' · ' + t.compareInvalidText
  if (failure.UnsupportedKind) return side(failure.UnsupportedKind) + ' · ' + t.compareUnsupported
  if (failure.Source) return side(failure.Source.side) + ' · ' + t[failure.Source.kind]
  return t[failure.Index]
}

function showLineEndings(text: string) {
  return text.replace(/\r?\n/g, ending => ending === '\r\n' ? '␍␊\n' : '␊\n')
}
</script>

<template>
  <article>
    <div class="heading-line">
      <h1>{{ title }} · {{ ui.t.compareCopies }}</h1>
      <button class="ghost" @click="emit('close')">{{ publicVersions ? ui.t.compareResourceBack : ui.t.compareBack }}</button>
    </div>
    <p v-if="kind === 'Mcp'">{{ ui.t.compareMcpPrivacy }}</p>
    <p v-if="copyError" role="alert">{{ ui.t[copyError.kind] }} · {{ copyError.context }}</p>
    <p v-else-if="!loading && copies.length < 2">{{ ui.t.compareNeedCopies }}</p>
    <template v-if="copies.length >= 2">
      <div class="compare-pair">
        <div>
          <label class="compare-side">
            {{ ui.t.compareLeft }}
            <DeckSelect
              v-model="leftKey"
              :label="ui.t.compareLeft"
              :options="copies.map(copy => ({ value: copy.key, label: copy.label ?? copy.path, title: copy.path }))"
            />
          </label>
          <section v-if="left" :aria-label="ui.t.compareLeft">
            <p>{{ left.path }}</p>
            <button @click="emit('details', left.key)">{{ ui.t.compareOpenLeft }}</button>
          </section>
        </div>
        <div>
          <label class="compare-side">
            {{ ui.t.compareRight }}
            <DeckSelect
              v-model="rightKey"
              :label="ui.t.compareRight"
              :options="copies.map(copy => ({ value: copy.key, label: copy.label ?? copy.path, title: copy.path }))"
            />
          </label>
          <section v-if="right" :aria-label="ui.t.compareRight">
            <p>{{ right.path }}</p>
            <button @click="emit('details', right.key)">{{ ui.t.compareOpenRight }}</button>
          </section>
        </div>
      </div>
      <button class="primary" :disabled="busy || sameResource" @click="compare">{{ ui.t.compareRun }}</button>
      <p v-if="sameResource" role="status">{{ ui.t.compareSame }}</p>
    </template>
    <p v-if="loading || busy" role="status">{{ ui.t.compareLoading }}</p>
    <div v-if="error" role="alert">
      <p>{{ errorText(error) }}</p>
      <dl v-if="typeof error === 'object' && error.Changed">
        <dt>{{ ui.t.compareIndexed }}</dt><dd>{{ error.Changed.indexed_version }}</dd>
        <dt>{{ ui.t.compareCurrent }}</dt><dd>{{ error.Changed.current_version }}</dd>
      </dl>
    </div>
    <section v-if="difference" :aria-label="ui.t.compareDiff">
      <h2>{{ ui.t.compareDiff }}</h2>
      <p v-if="publicVersions">{{ ui.t.comparePublicVersions }}</p>
      <dl>
        <dt>{{ ui.t.compareLeft }} · {{ ui.t.compareIndexed }}</dt><dd>{{ difference.left.indexed_version }}</dd>
        <dt>{{ ui.t.compareLeft }} · {{ ui.t.compareCurrent }}</dt><dd>{{ difference.left.current_version }}</dd>
        <dt>{{ ui.t.compareRight }} · {{ ui.t.compareIndexed }}</dt><dd>{{ difference.right.indexed_version }}</dd>
        <dt>{{ ui.t.compareRight }} · {{ ui.t.compareCurrent }}</dt><dd>{{ difference.right.current_version }}</dd>
      </dl>
      <p v-if="!difference.changes.length">{{ publicVersions ? ui.t.compareNoResourceDiff : ui.t.compareNoDiff }}</p>
      <div v-for="span in difference.changes" :key="span.left_line + ':' + span.right_line">
        <template v-if="span.removed">
          <h3>{{ ui.t.compareRemoved }} · {{ ui.t.compareLine(span.left_line) }}</h3>
          <pre class="removed">{{ showLineEndings(span.removed) }}</pre>
        </template>
        <template v-if="span.added">
          <h3>{{ ui.t.compareAdded }} · {{ ui.t.compareLine(span.right_line) }}</h3>
          <pre class="added">{{ showLineEndings(span.added) }}</pre>
        </template>
      </div>
    </section>
  </article>
</template>

<style scoped>
.heading-line { justify-content: space-between }
h1 { margin: 0; font-size: var(--title) }
h2 { margin: 0 0 8px }
h3 { margin-top: var(--s-3); font-size: var(--small); color: var(--quiet) }
p { margin: 8px 0; font-size: var(--meta) }
.compare-pair { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(244px, 100%), 1fr)); gap: var(--s-4); margin: var(--s-4) 0 }
.compare-side { display: grid; gap: 4px; font-size: var(--small); color: var(--quiet) }
.compare-side :deep(.deck-select-trigger) { min-width: 0; max-width: 100% }
.compare-pair section p, dd { font: var(--small)/1.55 Consolas, monospace; user-select: all }
article > section { margin-top: var(--s-4); padding-top: var(--s-4); border-top: 1px solid var(--line) }
dl { margin-block: var(--s-3); grid-template-columns: minmax(90px, 30%) minmax(0, 1fr) }
pre { font: var(--meta)/1.55 Consolas, monospace; border-inline-start: 2px solid; white-space: pre-wrap; overflow-wrap: anywhere }
.removed { background: var(--danger-soft); border-color: var(--danger) }
.added { background: var(--positive); border-color: var(--signal) }
</style>
