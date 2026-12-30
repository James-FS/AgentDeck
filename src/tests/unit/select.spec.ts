import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { ref } from 'vue'
import DeckSelect, { type DeckSelectOption } from '../../shared/DeckSelect.vue'
import { chooseSelectOption, getSelectOptions, getSelectTrigger, openSelect } from './selectHelper'

beforeEach(() => {
  localStorage.clear()
  localStorage.setItem('ui.language', 'zh')
})

afterEach(() => {
  document.body.innerHTML = ''
})

describe('DeckSelect', () => {
  it('distinguishes null, empty string, string "null", booleans, and numbers without collision', async () => {
    const model = ref<string | number | boolean | null>(null)
    const options: DeckSelectOption<string | number | boolean | null>[] = [
      { value: null, label: '排除内置' },
      { value: '', label: '全部范围' },
      { value: 'null', label: '字面量 null' },
      { value: true, label: '启用' },
      { value: false, label: '停用' },
      { value: 0, label: '零值' },
      { value: '0', label: '字符串 0' },
    ]
    const view = mount({
      components: { DeckSelect },
      setup: () => ({ model, options }),
      template: '<DeckSelect v-model="model" label="Test" :options="options" />',
    }, { global: { plugins: [createPinia()] }, attachTo: document.body })

    const trigger = getSelectTrigger(view, 'Test')
    expect(trigger.text()).toBe('排除内置')
    expect(model.value).toBeNull()

    for (const option of options.slice(1)) {
      await chooseSelectOption(view, 'Test', option.label)
      expect(model.value).toBe(option.value)
      expect(trigger.text()).toBe(option.label)
    }

    await chooseSelectOption(view, 'Test', '排除内置')
    expect(model.value).toBeNull()
    expect(trigger.text()).toBe('排除内置')
    view.unmount()
  })

  it('distinguishes duplicate display labels by underlying unique ID', async () => {
    const model = ref('codex:a')
    const options: DeckSelectOption<string>[] = [
      { value: 'codex:a', label: 'Codex', title: 'Codex · /root-a' },
      { value: 'codex:b', label: 'Codex', title: 'Codex · /root-b' },
    ]
    const view = mount({
      components: { DeckSelect },
      setup: () => ({ model, options }),
      template: '<DeckSelect v-model="model" label="Instance" :options="options" />',
    }, { global: { plugins: [createPinia()] }, attachTo: document.body })

    const trigger = getSelectTrigger(view, 'Instance')
    expect(trigger.attributes('title')).toBe('Codex · /root-a')
    await openSelect(view, 'Instance')
    const items = [...document.body.querySelectorAll<HTMLElement>('[role="option"]')]
    expect(items).toHaveLength(2)
    items[1].focus()
    items[1].dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    await flushPromises()
    expect(model.value).toBe('codex:b')
    expect(trigger.attributes('title')).toBe('Codex · /root-b')
    view.unmount()
  })

  it('supports disabled options, groups, and empty state', async () => {
    const model = ref('a')
    const view = mount({
      components: { DeckSelect },
      setup: () => ({
        model,
        groups: [
          {
            label: '组 A',
            options: [
              { value: 'a', label: '选项 A' },
              { value: 'b', label: '选项 B（禁用）', disabled: true },
            ],
          },
          {
            label: '组 B',
            options: [{ value: 'c', label: '选项 C' }],
          },
        ],
      }),
      template: '<DeckSelect v-model="model" label="Grouped" :groups="groups" />',
    }, { global: { plugins: [createPinia()] }, attachTo: document.body })

    await openSelect(view, 'Grouped')
    expect(document.body.textContent).toContain('组 A')
    expect(document.body.textContent).toContain('组 B')
    const disabled = [...document.body.querySelectorAll<HTMLElement>('[role="option"]')]
      .find(item => item.textContent?.includes('禁用'))!
    expect(disabled.hasAttribute('data-disabled')).toBe(true)
    disabled.focus()
    disabled.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))
    await flushPromises()
    expect(model.value).toBe('a')
    await chooseSelectOption(view, 'Grouped', '选项 C')
    expect(model.value).toBe('c')
    view.unmount()

    const emptyModel = ref<string | null>(null)
    const emptyView = mount({
      components: { DeckSelect },
      setup: () => ({ emptyModel }),
      template: '<DeckSelect v-model="emptyModel" label="Empty" placeholder="请选择" empty-text="暂无选项" :options="[]" />',
    }, { global: { plugins: [createPinia()] }, attachTo: document.body })

    expect(getSelectTrigger(emptyView, 'Empty').text()).toBe('请选择')
    expect(await getSelectOptions(emptyView, 'Empty')).toEqual([])
    await openSelect(emptyView, 'Empty')
    expect(document.body.textContent).toContain('暂无选项')
    emptyView.unmount()
  })

  it('exposes placeholder until delayed options load, then displays matching label', async () => {
    const model = ref('project:later')
    const options = ref<DeckSelectOption<string>[]>([])
    const view = mount({
      components: { DeckSelect },
      setup: () => ({ model, options }),
      template: '<DeckSelect v-model="model" label="Scope" placeholder="加载中" :options="options" />',
    }, { global: { plugins: [createPinia()] }, attachTo: document.body })

    expect(getSelectTrigger(view, 'Scope').text()).toBe('加载中')
    options.value = [{ value: 'project:later', label: '目标项目' }]
    await flushPromises()
    expect(getSelectTrigger(view, 'Scope').text()).toBe('目标项目')
    view.unmount()
  })
})
