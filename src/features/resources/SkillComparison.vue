<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { commands, type CompareError, type CompareSide, type Comparison, type Failure } from '../../generated/bindings'
import { usePreferences } from '../../app/preferences'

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
    <h1>{{ title }} · {{ ui.t.compareCopies }}</h1>
    <button @click="emit('close')">{{ publicVersions ? ui.t.compareResourceBack : ui.t.compareBack }}</button>
    <p v-if="kind === 'Mcp'">{{ ui.t.compareMcpPrivacy }}</p>
    <p v-if="copyError" role="alert">{{ ui.t[copyError.kind] }} · {{ copyError.context }}</p>
    <p v-else-if="!loading && copies.length < 2">{{ ui.t.compareNeedCopies }}</p>
    <template v-if="copies.length >= 2">
      <label class="compare-side">
        {{ ui.t.compareLeft }}
        <select v-model="leftKey" :aria-label="ui.t.compareLeft">
          <option v-for="copy in copies" :key="copy.key" :value="copy.key">{{ copy.label ?? copy.path }}</option>
        </select>
      </label>
      <label class="compare-side">
        {{ ui.t.compareRight }}
        <select v-model="rightKey" :aria-label="ui.t.compareRight">
          <option v-for="copy in copies" :key="copy.key" :value="copy.key">{{ copy.label ?? copy.path }}</option>
        </select>
      </label>
      <button :disabled="busy || sameResource" @click="compare">{{ ui.t.compareRun }}</button>
      <p v-if="sameResource" role="status">{{ ui.t.compareSame }}</p>
      <section v-if="left" :aria-label="ui.t.compareLeft">
        <h2>{{ ui.t.compareLeft }}</h2>
        <p>{{ left.path }}</p>
        <button @click="emit('details', left.key)">{{ ui.t.compareOpenLeft }}</button>
      </section>
      <section v-if="right" :aria-label="ui.t.compareRight">
        <h2>{{ ui.t.compareRight }}</h2>
        <p>{{ right.path }}</p>
        <button @click="emit('details', right.key)">{{ ui.t.compareOpenRight }}</button>
      </section>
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
          <pre>{{ showLineEndings(span.removed) }}</pre>
        </template>
        <template v-if="span.added">
          <h3>{{ ui.t.compareAdded }} · {{ ui.t.compareLine(span.right_line) }}</h3>
          <pre>{{ showLineEndings(span.added) }}</pre>
        </template>
      </div>
    </section>
  </article>
</template>

<style scoped>
article { overflow-wrap: anywhere; }
button { padding: 4px 8px; border: 1px solid var(--line); border-radius: 5px; }
.compare-side { display: grid; gap: 4px; margin-block: 12px; }
.compare-side select { max-width: 100%; }
</style>
