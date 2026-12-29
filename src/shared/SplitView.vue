<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, useTemplateRef } from 'vue'
import { usePreferences } from '../app/preferences'

// 三栏宽度契约：列表列可拖（下限 MIN_LIST）、分隔条 DIVIDER、详情列 minmax(DETAIL_MIN, 1fr)。
// max = 可用宽 − (DETAIL_MIN + DIVIDER)，与 CSS 的 minmax 下限完全一致，不再各自写一个数。
const MIN_LIST = 184
const DETAIL_MIN = 220
const DIVIDER = 8

const ui = usePreferences()
const root = useTemplateRef('root')
const width = ref(Number(localStorage.getItem('ui.listWidth') ?? 292))
const available = ref(0)
const max = computed(() => Math.max(MIN_LIST, available.value - (DETAIL_MIN + DIVIDER)))
const clamp = (n: number) => Math.max(MIN_LIST, Math.min(max.value, n))
const visible = computed(() => clamp(width.value))
const observer = new ResizeObserver(([entry]) => { available.value = entry.contentRect.width })
onMounted(() => observer.observe(root.value!))
onUnmounted(() => observer.disconnect())

function moveFocus(event: KeyboardEvent) {
  const row = event.target
  if (!(row instanceof HTMLButtonElement) || !row.matches('.resource')) return
  const rows = [...root.value!.querySelectorAll<HTMLButtonElement>(':scope > section:first-child > button.resource:enabled')]
  const index = rows.indexOf(row)
  const next = event.key === 'ArrowDown' ? index + 1 : index - 1
  event.preventDefault()
  if (next >= 0 && next < rows.length) rows[next].focus()
}

function resize(next: number) {
  width.value = clamp(next)
  localStorage.setItem('ui.listWidth', String(width.value))
}
function drag(e: PointerEvent) {
  if ((e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) {
    resize(e.clientX - root.value!.getBoundingClientRect().left - DIVIDER / 2)
  }
}
</script>

<template>
  <div ref="root" class="split"
    :style="{gridTemplateColumns: `${visible}px ${DIVIDER}px minmax(${DETAIL_MIN}px,1fr)`}">
    <section @keydown.down="moveFocus" @keydown.up="moveFocus"><slot name="list"/></section>
    <div class="divider" role="separator" tabindex="0" aria-orientation="vertical"
      :aria-label="ui.t.resize" :aria-valuemin="MIN_LIST" :aria-valuemax="max" :aria-valuenow="visible"
      @pointerdown="($event.currentTarget as HTMLElement).setPointerCapture($event.pointerId)"
      @pointermove="drag" @keydown.left.prevent="resize(visible-16)" @keydown.right.prevent="resize(visible+16)"
      @keydown.home.prevent="resize(MIN_LIST)" @keydown.end.prevent="resize(max)"/>
    <section>
      <div class="pane-caption" data-tauri-drag-region="deep"><span>{{ ui.t.detail }}</span></div>
      <slot name="detail"/>
    </section>
  </div>
</template>
