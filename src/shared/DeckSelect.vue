<script setup lang="ts" generic="T extends DeckSelectValue">
import { computed } from 'vue'
import {
  SelectContent,
  SelectGroup,
  SelectIcon,
  SelectItem,
  SelectItemIndicator,
  SelectItemText,
  SelectLabel,
  SelectPortal,
  SelectRoot,
  SelectScrollDownButton,
  SelectScrollUpButton,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
  SelectViewport,
} from 'reka-ui'
import { Check, ChevronDown, ChevronUp } from 'lucide-vue-next'
import { usePreferences } from '../app/preferences'

export type DeckSelectValue = string | number | boolean | null | undefined

export interface DeckSelectOption<V extends DeckSelectValue = DeckSelectValue> {
  value: V
  label: string
  disabled?: boolean
  title?: string
}

export interface DeckSelectGroup<V extends DeckSelectValue = DeckSelectValue> {
  label: string
  options: DeckSelectOption<V>[]
}

defineOptions({ inheritAttrs: false })

const model = defineModel<T>({ required: true })

const props = withDefaults(defineProps<{
  options?: readonly DeckSelectOption<T>[]
  groups?: readonly DeckSelectGroup<T>[]
  label?: string
  title?: string
  placeholder?: string
  emptyText?: string
  disabled?: boolean
  required?: boolean
  name?: string
  id?: string
  triggerClass?: string
}>(), {
  options: () => [],
  groups: () => [],
  label: undefined,
  title: undefined,
  placeholder: undefined,
  emptyText: undefined,
  disabled: false,
  required: false,
  name: undefined,
  id: undefined,
  triggerClass: undefined,
})

const emit = defineEmits<{
  change: [value: T]
}>()

const ui = usePreferences()

function encodeValue(value: DeckSelectValue): string {
  if (value === undefined) return 'u:undef'
  if (value === null) return 'n:null'
  if (typeof value === 'boolean') return value ? 'b:1' : 'b:0'
  if (typeof value === 'number') return `d:${String(value)}`
  return `s:${value}`
}

const resolvedGroups = computed(() => {
  const result: { label: string | null, options: DeckSelectOption<T>[] }[] = []
  if (props.options.length) result.push({ label: null, options: [...props.options] })
  for (const group of props.groups) {
    result.push({ label: group.label, options: [...group.options] })
  }
  return result
})

const flatOptions = computed(() => resolvedGroups.value.flatMap(group => group.options))

const valueMap = computed(() => {
  const map = new Map<string, DeckSelectOption<T>>()
  for (const option of flatOptions.value) {
    map.set(encodeValue(option.value), option)
  }
  return map
})

const selectedOption = computed(() => valueMap.value.get(encodeValue(model.value)))

const internalValue = computed({
  get: () => {
    const encoded = encodeValue(model.value)
    return valueMap.value.has(encoded) ? encoded : undefined
  },
  set: (encoded: string | undefined) => {
    if (encoded === undefined) return
    const option = valueMap.value.get(encoded)
    if (!option || option.disabled) return
    model.value = option.value
    emit('change', option.value)
  },
})

const triggerTitle = computed(() => props.title ?? selectedOption.value?.title ?? selectedOption.value?.label)
</script>

<template>
  <SelectRoot
    v-model="internalValue"
    :disabled="disabled"
    :required="required"
    :name="name"
  >
    <SelectTrigger
      v-bind="$attrs"
      :id="id"
      class="deck-select-trigger"
      :class="triggerClass"
      :aria-label="label"
      :title="triggerTitle"
      :data-value="selectedOption ? String(selectedOption.value ?? '') : ''"
    >
      <SelectValue class="deck-select-value" :placeholder="placeholder">
        {{ selectedOption?.label ?? placeholder ?? '' }}
      </SelectValue>
      <SelectIcon as-child>
        <ChevronDown :size="14" class="deck-select-chevron" aria-hidden="true"/>
      </SelectIcon>
    </SelectTrigger>
    <SelectPortal>
      <SelectContent
        class="deck-select-content"
        position="popper"
        :side-offset="4"
        :collision-padding="8"
        avoid-collisions
      >
        <SelectScrollUpButton class="deck-select-scroll">
          <ChevronUp :size="14" aria-hidden="true"/>
        </SelectScrollUpButton>
        <SelectViewport class="deck-select-viewport">
          <div v-if="!flatOptions.length" class="deck-select-empty" role="presentation">
            {{ emptyText ?? ui.t.empty }}
          </div>
          <template v-for="(group, groupIndex) in resolvedGroups" :key="group.label ?? `ungrouped-${groupIndex}`">
            <SelectSeparator v-if="groupIndex > 0" class="deck-select-separator"/>
            <SelectGroup>
              <SelectLabel v-if="group.label" class="deck-select-label">{{ group.label }}</SelectLabel>
              <SelectItem
                v-for="option in group.options"
                :key="encodeValue(option.value)"
                class="deck-select-item"
                :value="encodeValue(option.value)"
                :text-value="option.label"
                :disabled="option.disabled"
                :title="option.title ?? option.label"
              >
                <SelectItemIndicator class="deck-select-check">
                  <Check :size="14" aria-hidden="true"/>
                </SelectItemIndicator>
                <SelectItemText class="deck-select-item-text">{{ option.label }}</SelectItemText>
              </SelectItem>
            </SelectGroup>
          </template>
        </SelectViewport>
        <SelectScrollDownButton class="deck-select-scroll">
          <ChevronDown :size="14" aria-hidden="true"/>
        </SelectScrollDownButton>
      </SelectContent>
    </SelectPortal>
  </SelectRoot>
</template>
