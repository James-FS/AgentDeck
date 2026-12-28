import { beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import SplitView from '../../shared/SplitView.vue'

// 让 SplitView 的 ResizeObserver 回调可用：手动喂一个可用宽度。
let observed: ResizeObserverCallback | undefined
class FakeResizeObserver {
  constructor(callback: ResizeObserverCallback) { observed = callback }
  observe() {}
  unobserve() {}
  disconnect() {}
}

async function mountSplit(available: number) {
  vi.stubGlobal('ResizeObserver', FakeResizeObserver)
  const wrapper = mount(SplitView, {
    slots: { list: '<p>list</p>', detail: '<p>detail</p>' },
    attachTo: document.body,
  })
  observed?.([{ contentRect: { width: available } }] as unknown as ResizeObserverEntry[], {} as ResizeObserver)
  await nextTick()
  return wrapper
}

describe('SplitView', () => {
  beforeEach(() => {
    localStorage.clear()
    setActivePinia(createPinia())
  })

  it('默认列宽 292，min=184，max=可用宽-228', async () => {
    const wrapper = await mountSplit(1000)
    const divider = wrapper.get('[role="separator"]')
    expect(divider.attributes('aria-valuemin')).toBe('184')
    expect(divider.attributes('aria-valuemax')).toBe('772')
    expect(divider.attributes('aria-valuenow')).toBe('292')
    expect(wrapper.get('.split').attributes('style')).toContain('grid-template-columns: 292px 8px minmax(220px, 1fr)')
  })

  it('键盘 → 每次 +16，← 每次 -16，并写 localStorage', async () => {
    const wrapper = await mountSplit(1000)
    const divider = wrapper.get('[role="separator"]')
    await divider.trigger('keydown', { key: 'ArrowRight' })
    expect(divider.attributes('aria-valuenow')).toBe('308')
    expect(localStorage.getItem('ui.listWidth')).toBe('308')
    await divider.trigger('keydown', { key: 'ArrowLeft' })
    expect(divider.attributes('aria-valuenow')).toBe('292')
  })

  it('Home 到 min、End 到 max', async () => {
    const wrapper = await mountSplit(1000)
    const divider = wrapper.get('[role="separator"]')
    await divider.trigger('keydown', { key: 'Home' })
    expect(divider.attributes('aria-valuenow')).toBe('184')
    await divider.trigger('keydown', { key: 'End' })
    expect(divider.attributes('aria-valuenow')).toBe('772')
  })

  it('边界 clamp：一直右移不超过 max，一直左移不低于 min', async () => {
    const wrapper = await mountSplit(1000)
    const divider = wrapper.get('[role="separator"]')
    for (let i = 0; i < 60; i++) await divider.trigger('keydown', { key: 'ArrowLeft' })
    expect(divider.attributes('aria-valuenow')).toBe('184')
    for (let i = 0; i < 80; i++) await divider.trigger('keydown', { key: 'ArrowRight' })
    expect(divider.attributes('aria-valuenow')).toBe('772')
  })

  it('max 不会小于 min（窄容器时 clamp 成 min）', async () => {
    const wrapper = await mountSplit(300)
    const divider = wrapper.get('[role="separator"]')
    expect(Number(divider.attributes('aria-valuemax'))).toBe(184)
    expect(Number(divider.attributes('aria-valuenow'))).toBe(184)
  })

  it('持久化值超出范围时被 clamp 后渲染', async () => {
    localStorage.setItem('ui.listWidth', '9999')
    const wrapper = await mountSplit(1000)
    expect(wrapper.get('[role="separator"]').attributes('aria-valuenow')).toBe('772')
  })

  it('重新挂载后读到上次的宽度（持久化）', async () => {
    const first = await mountSplit(1000)
    await first.get('[role="separator"]').trigger('keydown', { key: 'ArrowRight' })
    expect(localStorage.getItem('ui.listWidth')).toBe('308')
    first.unmount()
    const second = await mountSplit(1000)
    expect(second.get('[role="separator"]').attributes('aria-valuenow')).toBe('308')
  })

  it('分隔条有 aria-label / aria-orientation / tabindex=0', async () => {
    const wrapper = await mountSplit(1000)
    const divider = wrapper.get('[role="separator"]')
    expect(divider.attributes('aria-orientation')).toBe('vertical')
    expect(divider.attributes('tabindex')).toBe('0')
    expect(divider.attributes('aria-label')).toBeTruthy()
  })
})
