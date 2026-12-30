import { flushPromises, type VueWrapper } from '@vue/test-utils'
import { expect } from 'vitest'

function ensureSelectJsdomSupport() {
  if (!('hasPointerCapture' in Element.prototype)) {
    Object.defineProperty(Element.prototype, 'hasPointerCapture', { value: () => false, configurable: true })
  }
  if (!('setPointerCapture' in Element.prototype)) {
    Object.defineProperty(Element.prototype, 'setPointerCapture', { value: () => {}, configurable: true })
  }
  if (!('releasePointerCapture' in Element.prototype)) {
    Object.defineProperty(Element.prototype, 'releasePointerCapture', { value: () => {}, configurable: true })
  }
  if (!('scrollIntoView' in Element.prototype)) {
    Object.defineProperty(Element.prototype, 'scrollIntoView', { value: () => {}, configurable: true })
  }
  if (!('ResizeObserver' in globalThis)) {
    Object.defineProperty(globalThis, 'ResizeObserver', {
      value: class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
      configurable: true,
    })
  }
}

export function getSelectTrigger(view: VueWrapper, label: string) {
  return view.get<HTMLButtonElement>(`button[role="combobox"][aria-label="${label}"]`)
}

export function findSelectTrigger(view: VueWrapper, label: string) {
  return view.find(`button[role="combobox"][aria-label="${label}"]`)
}

export async function openSelect(view: VueWrapper, label: string) {
  ensureSelectJsdomSupport()
  const trigger = getSelectTrigger(view, label)
  await trigger.trigger('keydown', { key: 'Enter' })
  await flushPromises()
  return trigger
}

function getActiveListbox(trigger: ReturnType<typeof getSelectTrigger>) {
  const id = trigger.attributes('aria-controls')
  if (id) {
    const controlled = document.getElementById(id)
    if (controlled) return controlled
  }
  const listboxes = [...document.body.querySelectorAll<HTMLElement>('[role="listbox"]')]
  return listboxes.at(-1)
}

export async function getSelectOptions(view: VueWrapper, label: string) {
  const trigger = await openSelect(view, label)
  const listbox = getActiveListbox(trigger)
  const items = listbox ? [...listbox.querySelectorAll<HTMLElement>('[role="option"]')] : []
  const texts = items.map(item => item.textContent?.trim() ?? '')
  ;(listbox ?? trigger.element).dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }))
  await flushPromises()
  return texts
}

export async function chooseSelectOption(view: VueWrapper, label: string, optionText: string) {
  const trigger = await openSelect(view, label)
  const listbox = getActiveListbox(trigger)
  const items = listbox ? [...listbox.querySelectorAll<HTMLElement>('[role="option"]')] : []
  const target = items.find(item => item.textContent?.trim() === optionText)
  expect(target, `Option "${optionText}" not found in "${label}" (${items.map(i => i.textContent?.trim()).join(', ')})`).toBeTruthy()
  target!.focus()
  target!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
  await flushPromises()
}
