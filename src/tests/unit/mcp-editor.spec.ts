import { afterEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import McpEditor from '../../features/resources/McpEditor.vue'
import Inventory from '../../features/resources/Inventory.vue'
import type { Entry_Serialize } from '../../generated/bindings'
import { chooseSelectOption } from './selectHelper'

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
  localStorage.clear()
  document.body.innerHTML = ''
})

async function openEditor() {
  localStorage.setItem('ui.language', 'en')
  const view = mount(McpEditor, {
    props: { bindingId: 'binding:a', target: '/fixture/config.toml' },
    global: { plugins: [createPinia()] },
  })
  await flushPromises()
  const button = (label: string) => view.findAll('button').find(item => item.text() === label)!
  const click = async (label: string) => {
    await button(label).trigger('click')
    await flushPromises()
  }
  return { view, button, click }
}

it('checks a full config without echoing values, requires fresh validation, and confirms raw save', async () => {
  const calls = vi.fn((command, args) => {
    if (command === 'read_mcp_config_meta') return { format: 'Toml', token: 'opaque' }
    if (command === 'validate_mcp_config') return args.content.includes('file:')
      ? [{ field: 'url', category: 'InvalidHttp', server: 1, line: 4 }] : []
    if (command === 'save_mcp_server') return 'new-op'
    throw Error(command)
  })
  mockIPC(calls)
  const { view, button, click } = await openEditor()
  const input = view.get('textarea')
  expect(input.element.value).toBe('')
  await input.setValue('url = "file:///PRIVATE"')
  await click('Static check')
  const issues = view.get('ul[aria-label="Static check issues"]')
  expect(issues.text().replace(/\s+/g, ' ')).toContain('Error · Invalid HTTP URL · url · Server #1 · Line 4')
  expect(issues.text()).not.toContain('PRIVATE')
  expect(button('Review save').attributes('disabled')).toBeDefined()
  const clean = '[mcp_servers.demo]\ncommand = "test"'
  await input.setValue(clean)
  await click('Static check')
  await input.setValue(clean + '\n')
  expect(button('Review save').attributes('disabled')).toBeDefined()
  await click('Static check')
  await click('Review save')
  expect(view.text()).toContain('The original file is backed up')
  await click('Confirm save')
  expect(calls).toHaveBeenLastCalledWith('save_mcp_server', { bindingId: 'binding:a', expectedToken: 'opaque', edit: { Raw: clean + '\n' } })
  expect(view.emitted('saved')).toEqual([['new-op', 'binding:a']])
  view.unmount()
})

it('updates an existing field, preserves a conflict draft, and clears input on selection', async () => {
  const calls = vi.fn((command, args) => {
    if (command === 'read_mcp_config_meta') return { format: 'Json', token: 'token:' + args.bindingId }
    if (command === 'save_mcp_server') return Promise.reject({ Conflict: 'never-show-version' })
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openEditor()
  await chooseSelectOption(view, 'Edit mode', 'Single field update')
  await chooseSelectOption(view, 'Single field update', 'Environment')
  const draft = '{"TOKEN":"${FIXTURE_ENV}"}'
  await view.get('textarea').setValue(draft)
  await click('Review save')
  await click('Confirm save')
  expect(calls).toHaveBeenLastCalledWith('save_mcp_server', {
    bindingId: 'binding:a', expectedToken: 'token:binding:a', edit: { Env: { TOKEN: '${FIXTURE_ENV}' } },
  })
  expect(view.get('[role="alert"]').text()).toContain('version changed')
  expect(view.text()).not.toContain('never-show-version')
  expect(view.get('textarea').element.value).toBe(draft)
  await view.setProps({ bindingId: 'binding:b' })
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('read_mcp_config_meta', { bindingId: 'binding:b' })
  expect(view.get('textarea').element.value).toBe('')
  expect(view.find('[role="alert"]').exists()).toBe(false)
  view.unmount()
})

it('offers no save controls if reading metadata fails', async () => {
  mockIPC(() => Promise.reject('UnsafeTarget'))
  const { view, button } = await openEditor()
  expect(view.get('[role="alert"]').text()).toContain('safety check')
  expect(button('Review save')).toBeUndefined()
  view.unmount()
})

it('keeps plugin-provided MCP read-only, opens standalone editors, and re-queries after save', async () => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  vi.stubGlobal('isTauri', true)
  localStorage.setItem('ui.language', 'en')
  const common = { path: '/fixture/config.toml', target: '/fixture/config.toml', state: 'Unknown', scope: 'User', plugin_configuration: null,
    origin: 'User', proof: 'Configuration', storage: 'Native', version: null, status: 'Normal',
    instance_id: 'client', favorite: false, authored: false } as const
  const owned: Entry_Serialize = { ...common, binding_id: 'owned', resource_id: 'resource:owned', kind: 'Mcp',
    definition: { Mcp: { key: 'Provided', transport: 'Stdio' } }, owner_binding: 'owner' }
  const solo: Entry_Serialize = { ...owned, binding_id: 'solo', resource_id: 'resource:solo',
    definition: { Mcp: { key: 'Standalone', transport: 'Stdio' } }, owner_binding: null }
  const owner: Entry_Serialize = { ...common, binding_id: 'owner', resource_id: 'resource:plugin',
    kind: 'Plugin', definition: { Plugin: { name: 'Owner' } }, owner_binding: null }
  const calls = vi.fn((command, args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') return { items: [owned, solo], next: null }
    if (command === 'get_inventory_entry') return args.bindingId === 'owned'
      ? { entry: owned, owner, components: [] } : { entry: solo, owner: null, components: [] }
    if (command === 'read_mcp_config_meta') return { format: 'Toml', token: 'opaque' }
    if (command === 'save_mcp_server') return 'op-solo'
    throw Error(command)
  })
  mockIPC(calls)
  const view = mount(Inventory, { props: { page: 'mcp' }, global: { plugins: [createPinia()] } })
  await flushPromises()
  const button = (name: string) => view.findAll('article button').find(item => item.text() === name)
  expect(view.get('article').text()).toContain('provided by its plugin')
  expect(button('Static check and edit')).toBeUndefined()
  expect(button('Plugin · Owner')).toBeDefined()
  await view.findAll('button.resource')[1].trigger('click')
  await flushPromises()
  await button('Static check and edit')!.trigger('click')
  await flushPromises()
  await chooseSelectOption(view, 'Edit mode', 'Single field update')
  await view.get('textarea').setValue('my-new-command')
  await button('Review save')!.trigger('click')
  await button('Confirm save')!.trigger('click')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('save_mcp_server', { bindingId: 'solo', expectedToken: 'opaque', edit: { Command: 'my-new-command' } })
  expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: 'solo' })
  expect(view.get('[role="status"]').text()).toContain('op-solo')
  expect(view.find('textarea').exists()).toBe(false)
  view.unmount()
})
