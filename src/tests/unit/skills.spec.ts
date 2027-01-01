import { afterEach, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks'
import Skills from '../../features/resources/Skills.vue'
import type { Agent, Client, Detail_Serialize, Page_Serialize } from '../../generated/bindings'
import { chooseSelectOption, getSelectOptions, getSelectTrigger } from './selectHelper'

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
  localStorage.clear()
  document.body.innerHTML = ''
})

it('compares actual same-name copy IDs across pages and clears a successful diff on source errors', async () => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'en')
  const first = { name: 'tool', description: 'first', ids: ['skill:one', 'skill:copy'], status: 'Normal' }
  const second = { name: 'tool', description: 'second', ids: ['skill:two'], status: 'Normal' }
  let failure: unknown
  const calls = vi.fn((cmd, args) => {
    switch (cmd) {
      case 'list_agents':
      case 'refresh_skills': return []
      case 'list_resources':
        if (args.filter.offset === 7) return { items: [second], next: null }
        return { items: [first], next: 7 }
      case 'get_resource':
        return { summary: { id: args.id, path: '/fixture/' + args.id + '/SKILL.md',
          name: 'tool', description: '', version: 'indexed', status: 'Normal', favorite: false, authored: false },
          bindings: [] }
      case 'compare_resources':
        if (failure) return Promise.reject(failure)
        return { left: { id: args.leftId, indexed_version: 'left-indexed', current_version: 'left-current' },
          right: { id: args.rightId, indexed_version: 'right-indexed', current_version: 'right-current' },
          changes: [{ left_line: 5, right_line: 5, removed: 'old\r\n', added: 'new\n' }] }
      default: throw Error(cmd)
    }
  })
  mockIPC(calls)
  const view = mount(Skills, { global: { plugins: [createPinia()] } })
  await flushPromises()
  const click = async (label: string) => {
    await view.findAll('article button').find(button => button.text() === label)!.trigger('click')
    await flushPromises()
  }
  await click('Compare copies')
  expect(await getSelectOptions(view, 'Left copy')).toHaveLength(3)
  expect(calls).toHaveBeenCalledWith('list_resources', { filter: expect.objectContaining({ keyword: 'tool', offset: 7 }) })
  await chooseSelectOption(view, 'Right copy', '/fixture/skill:two/SKILL.md')
  await click('Compare')
  expect(calls).toHaveBeenLastCalledWith('compare_resources', { leftId: 'skill:one', rightId: 'skill:two' })
  const diff = view.get('section[aria-label="Differences"]')
  expect(diff.text()).toContain('right-current')
  expect(diff.text()).toContain('old␍␊')
  expect(diff.text()).toContain('new␊')
  failure = { Changed: { side: 'Right', indexed_version: 'old-digest', current_version: 'new-digest' } }
  await click('Compare')
  expect(view.find('section[aria-label="Differences"]').exists()).toBe(false)
  expect(view.get('[role=alert]').text()).toContain('Right copy · The file changed after indexing.')
  expect(view.get('[role=alert]').text()).toContain('new-digest')
  failure = { Source: { side: 'Left', kind: 'NotFound' } }
  await click('Compare')
  expect(view.get('[role=alert]').text()).toContain('Left copy · Path or resource missing')
  await click('Open right details')
  expect(calls).toHaveBeenLastCalledWith('get_resource', { id: 'skill:two' })
  expect(view.get('article').text()).toContain('/fixture/skill:two/SKILL.md')
  view.unmount()
})

it('uses generated IPC for search, physical copy selection, preferences and localized failure', async () => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'zh')
  const page: Page_Serialize = { items: [{ name: 'demo-skill', description: 'fixture', ids: ['a','b'], copy_clients:{a:['Codex'],b:['ClaudeCode']}, clients:['ClaudeCode','Codex'], status: 'Normal' }], next: null }
  const calls = vi.fn((cmd, args) => {
    switch (cmd) {
      case 'list_agents': return []
      case 'register_agent': return []
      case 'refresh_skills': return []
      case 'list_resources': return args.filter.keyword === 'none' ? { items: [], next: null } : page
      case 'get_resource': return {
        summary: { kind: 'Skill', id: args.id, path: '/fixture/' + args.id, name: 'demo-skill', description: 'fixture',
          version: 'v1', status: 'Normal', favorite: false, authored: false },
        bindings: [{ id: 'binding', instance_id: 'instance', target: '/fixture/target',
          scope: 'User', source: 'Custom', state: 'Disabled', management: 'Native', operations: ['Inspect'] }],
      } satisfies Detail_Serialize
      case 'preview_skill': return { text:'# Read me\n<img src="https://invalid">', entries:['SKILL.md'] }
      case 'set_preference': return null
      case 'rebuild_skills': return Promise.reject({kind:'InvalidConfig',context:'Codex #abc / config.toml'})
      default: throw Error(cmd)
    }
  })
  mockIPC(calls)
  const view = mount(Skills, { global: { plugins: [createPinia()] } })
  await flushPromises()
  expect(view.findAll('.resource .client-icon')).toHaveLength(2)
  expect(view.get('article').text()).toContain('配置停用')
  expect(calls.mock.calls.some(([cmd]) => cmd === 'preview_skill')).toBe(false)
  const preview = view.get<HTMLDetailsElement>('details.preview')
  preview.element.open = true
  await preview.trigger('toggle')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('preview_skill',{ id:'a',expectedVersion:'v1' })
  expect(preview.get('h3').text()).toBe('Read me')
  expect(preview.find('img').exists()).toBe(false)
  expect(preview.text()).toContain('<img')
  expect(view.get('article').text()).toContain('/fixture/a')
  const click = async (selector: string, label: string) => {
    await view.findAll(selector).find(b => b.text() === label)!.trigger('click')
    await flushPromises()
  }
  const commandNames = () => calls.mock.calls.map(([name]) => name)
  expect(commandNames().slice(0,3)).toEqual(['list_agents','list_resources','get_resource'])
  expect(commandNames().filter(name => name === 'refresh_skills')).toHaveLength(0)
  await click('fieldset button', '刷新')
  expect(commandNames().filter(name => name === 'refresh_skills')).toHaveLength(1)
  expect(commandNames()).not.toContain('rebuild_skills')
  await view.get('input[aria-label="客户端配置根目录"]').setValue('/fixture/client')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('register_agent', {client:'Codex',root:'/fixture/client'})
  await click('article button', '2 · Claude Code')
  expect(view.get('article').text()).toContain('/fixture/b')
  await click('article button', '收藏')
  expect(calls).toHaveBeenCalledWith('set_preference', { id: 'b', favorite: true, authored: false })
  await view.get('input[aria-label="搜索资源"]').setValue('none')
  await flushPromises()
  expect(view.find('article').exists()).toBe(false)
  await click('header button', '重建索引')
  expect(view.get('[role=alert]').text()).toBe('配置格式无效 · Codex #abc / config.toml')
  view.unmount()
})

it.each([
  ['zh', '登记客户端', '客户端配置根目录', '所有实例', '登记', '配置根目录无效'],
  ['en', 'Client to register', 'Client config root', 'All instances', 'Register', 'Invalid config root'],
] as const)('registers selected client identities and preserves failed input in %s', async (
  locale, clientLabel, rootLabel, instancesLabel, registerLabel, invalidRootLabel
) => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', locale)
  const agents: Agent[] = []
  const names: Record<Client, string> = { Codex: 'Codex', ClaudeCode: 'Claude Code', DeepSeekHarness: 'DeepSeek Harness' }
  const calls = vi.fn((cmd, args) => {
    switch (cmd) {
      case 'list_agents':
      case 'refresh_skills': return agents
      case 'list_resources': return { items: [], next: null }
      case 'register_agent': {
        const { client, root } = args as { client: Client, root: string }
        if (root === '/fixture/invalid') return Promise.reject({ kind: 'InvalidRoot', context: names[client] })
        agents.push({
          id: client + ':' + root, client, name: names[client], root,
          discovery: 'Manual', capabilities: ['ReadUserSkills'],
        })
        return [...agents]
      }
      default: throw Error(cmd)
    }
  })
  mockIPC(calls)
  const view = mount(Skills, { global: { plugins: [createPinia()] } })
  await flushPromises()
  const client = getSelectTrigger(view, clientLabel)
  const root = view.get<HTMLInputElement>(`input[aria-label="${rootLabel}"]`)
  expect(view.get('form button[type=submit]').text()).toBe(registerLabel)
  expect(await getSelectOptions(view, clientLabel)).toEqual(Object.values(names))
  expect(client.text()).toBe('Codex')
  for (const value of ['ClaudeCode', 'DeepSeekHarness', 'Codex'] as const) {
    await chooseSelectOption(view, clientLabel, names[value])
    await root.setValue('/fixture/shared')
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(calls).toHaveBeenCalledWith('register_agent', { client: value, root: '/fixture/shared' })
    expect(root.element.value).toBe('')
  }
  expect((await getSelectOptions(view, instancesLabel)).slice(1))
    .toEqual(agents.map(agent => agent.name + ' · /fixture/shared'))
  for (const agent of agents) {
    await chooseSelectOption(view, instancesLabel, agent.name + ' · /fixture/shared')
    await flushPromises()
    expect(calls).toHaveBeenLastCalledWith('list_resources', { filter: expect.objectContaining({ instance: agent.id }) })
  }
  await chooseSelectOption(view, clientLabel, names.DeepSeekHarness)
  await root.setValue('/fixture/invalid')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('register_agent', { client: 'DeepSeekHarness', root: '/fixture/invalid' })
  expect(view.get('[role=alert]').text()).toBe(invalidRootLabel + ' · DeepSeek Harness')
  expect(root.element.value).toBe('/fixture/invalid')
  expect(client.text()).toBe('DeepSeek Harness')
  expect(await getSelectOptions(view, instancesLabel)).toHaveLength(4)
  view.unmount()
})

async function writableSkill(source: 'User' | 'Builtin' = 'User') {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'en')
  const agents: Agent[] = [
    { client: 'Codex', id: 'codex', name: 'Codex test', root: '/codex', discovery: 'Manual', capabilities: [] },
    { client: 'ClaudeCode', id: 'claude', name: 'Claude test', root: '/claude', discovery: 'Manual', capabilities: [] },
  ]
  let enabled = false
  let failure: unknown
  const calls = vi.fn((cmd, args) => {
    switch (cmd) {
      case 'list_agents':
      case 'refresh_skills': return agents
      case 'list_resources': return { items: [{ name: 'fixture', description: '', ids: ['skill:a', 'skill:b'], copy_clients:{'skill:a':['Codex'],'skill:b':['Codex']}, status: 'Normal' }], next: null }
      case 'get_resource': return {
        summary: { kind: 'Skill', id: args.id, name: 'fixture', description: '', path: '/' + args.id + '/SKILL.md',
          status: 'Normal', version: 'version:' + args.id, favorite: false, authored: false },
        bindings: ['codex', 'claude'].map(instance => ({
          id: instance + ':' + args.id, instance_id: instance, target: '/' + instance + '/Skill',
          scope: 'User', source, state: enabled ? 'Enabled' : 'Disabled', management: 'Native', operations: ['Inspect'],
        })),
      }
      case 'binding_version': return 'config-version'
      case 'set_binding_enabled':
        if (failure) return Promise.reject(failure)
        enabled = args.enabled
        return 'toggle-op'
      case 'save_resource':
        if (failure) return Promise.reject(failure)
        return 'save-op'
      default: throw Error(cmd)
    }
  })
  mockIPC(calls)
  const view = mount(Skills, { global: { plugins: [createPinia()] } })
  await flushPromises()
  const buttons = (label: string) => view.findAll('article button').filter(button => button.text() === label)
  const click = async (label: string) => {
    await buttons(label)[0].trigger('click')
    await flushPromises()
  }
  return { view, buttons, click, calls, setFailure: (value: unknown) => { failure = value } }
}

it('requires a Codex confirmation and checks the binding config version before toggling', async () => {
  const { view, buttons, click, calls, setFailure } = await writableSkill()
  expect(buttons('Enable')).toHaveLength(2)
  expect(buttons('Enable')[1].attributes('disabled')).toBeDefined()
  expect(view.text()).toContain('Only Codex is supported.')
  await click('Enable')
  expect(view.get('article').text()).toContain('Codex test')
  expect(view.get('article').text()).toContain('/codex/Skill')
  expect(view.get('article').text()).toContain('backup before writing')
  expect(calls.mock.calls.some(([cmd]) => cmd === 'binding_version')).toBe(false)
  await click('Confirm state change')
  const commands = calls.mock.calls.map(([cmd]) => cmd)
  const i = commands.indexOf('binding_version')
  expect(calls.mock.calls.slice(i, i + 2)).toEqual([
    ['binding_version', { bindingId: 'codex:skill:a' }],
    ['set_binding_enabled', { bindingId: 'codex:skill:a', expectedVersion: 'config-version', enabled: true }],
  ])
  expect(view.get('article').text()).toContain('/skill:a/SKILL.md')
  expect(view.get('[role="status"]').text()).toContain('toggle-op')
  setFailure('BackupFailed')
  await click('Disable')
  await click('Confirm state change')
  expect(calls).toHaveBeenLastCalledWith('set_binding_enabled', {
    bindingId: 'codex:skill:a', expectedVersion: 'config-version', enabled: false,
  })
  expect(view.get('[role="alert"]').text()).toContain('backup could not be created or verified')
  expect(view.get('article').text()).toContain('Enabled in config')
  view.unmount()
})

it('confirms a complete Skill draft and shows the saved operation ID', async () => {
  const { view, click, calls } = await writableSkill()
  await click('Edit')
  const content = '---\nname: fixture\n---\nUpdated body\n'
  expect(view.text()).toContain('The editor does not load the original file.')
  expect(view.get('textarea').element.value).toBe('')
  await view.get('textarea').setValue(content)
  await click('Review save')
  expect(view.text()).toContain('Saving replaces the current file.')
  expect(calls.mock.calls.some(([cmd]) => cmd === 'save_resource')).toBe(false)
  await click('Confirm save')
  expect(calls).toHaveBeenCalledWith('save_resource', { resourceId: 'skill:a', expectedVersion: 'version:skill:a', content })
  expect(view.find('textarea').exists()).toBe(false)
  expect(view.get('[role="status"]').text()).toContain('save-op')
  view.unmount()
})

it.each([
  [{ ExternalConflict: 'hash-hidden' }, 'changed externally'],
  ['InvalidConfig', 'Invalid configuration'],
  [{ VerificationFailed: { backup_id: 'saved-backup', current_version: 'hash-hidden' } }, 'Backup ID: saved-backup'],
] as const)('keeps a rejected draft editable and clears it on selection (%j)', async (failure, message) => {
  const { view, click, setFailure, calls } = await writableSkill()
  setFailure(failure)
  await click('Edit')
  await view.get('textarea').setValue('my full draft')
  await click('Review save')
  await click('Confirm save')
  expect(view.get('[role="alert"]').text()).toContain(message)
  expect(view.text()).not.toContain('hash-hidden')
  expect(view.get('textarea').element.value).toBe('my full draft')
  await click('2 · Codex')
  expect(view.get('article').text()).toContain('/skill:b/SKILL.md')
  expect(view.find('[role="alert"]').exists()).toBe(false)
  await click('Edit')
  expect(view.get('textarea').element.value).toBe('')
  expect(calls.mock.calls.filter(([cmd]) => cmd === 'save_resource')).toHaveLength(1)
  view.unmount()
})

it('explains why a built-in Skill is read-only', async () => {
  const { view, buttons } = await writableSkill('Builtin')
  expect(view.text()).toContain('Built-in Skills cannot be edited directly.')
  expect(buttons('Edit')).toHaveLength(0)
  view.unmount()
})


it('opens Managed Library and confirms native copy, conversion, and Recycle Bin actions by Binding ID', async () => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  vi.stubGlobal('isTauri', true)
  localStorage.setItem('ui.language', 'en')
  const agent: Agent = { client: 'Codex', id: 'codex', name: 'Codex test', root: '/codex', discovery: 'Manual', capabilities: [] }
  const target = '/codex/skills/demo/SKILL.md'
  const binding = { id: 'binding:demo', instance_id: 'codex', target, scope: 'User',
    source: 'User', state: 'Enabled', management: 'Native', operations: ['Inspect'] }
  const calls = vi.fn((cmd, args) => {
    switch (cmd) {
      case 'list_agents':
      case 'refresh_skills': return [agent]
      case 'list_resources': return { items: [{ name: 'fixture', description: '', ids: ['skill:demo'], status: 'Normal' }], next: null }
      case 'get_resource': return {
        summary: { kind: 'Skill', id: args.id, path: target, name: 'fixture', description: '',
          version: 'v1', status: 'Normal', favorite: false, authored: false },
        bindings: [binding, { ...binding, id: 'built-in', source: 'Builtin' }, { ...binding, id: 'flat', target: '/codex/skills/flat.md' }],
      }
      case 'list_library': return { root: '/library', items: [], distributions: [] }
      case 'import_native_resource': return { id: 'copy', name: 'fixture', kind: 'Skill', origin: 'LocalCopy', version: 'v1', created: '' }
      case 'convert_native_to_managed': return { Linked: 'dist' }
      case 'trash_native_resource': return Promise.reject('RecycleBinUnavailable')
      default: throw Error(cmd)
    }
  })
  mockIPC(calls)
  const view = mount(Skills, { global: { plugins: [createPinia()] } })
  await flushPromises()
  const click = async (label: string) => {
    await view.findAll('button').find(button => button.text() === label)!.trigger('click')
    await flushPromises()
  }
  await click('Managed Library')
  await vi.dynamicImportSettled()
  expect(calls).toHaveBeenCalledWith('list_library', {})
  expect(view.text()).toContain('Library root · /library')
  await click('Back to Skills snapshot')
  expect(view.get('article h1').text()).toBe('fixture')
  expect(view.findAll('article button').filter(button => button.text() === 'Convert to managed')).toHaveLength(1)
  await click('Copy into Managed Library')
  expect(calls).toHaveBeenCalledWith('import_native_resource', { targetId: 'binding:demo' })
  await click('Convert to managed')
  expect(view.get('article').text()).toContain('create a junction in its place')
  expect(calls.mock.calls.some(([cmd]) => cmd === 'convert_native_to_managed')).toBe(false)
  await click('Convert to managed')
  expect(calls).toHaveBeenCalledWith('convert_native_to_managed', { targetId: 'binding:demo', confirm: true })
  await click('Move to Recycle Bin')
  expect(view.get('article').text()).toContain('If unavailable, the folder will not be permanently deleted.')
  expect(calls.mock.calls.some(([cmd]) => cmd === 'trash_native_resource')).toBe(false)
  await click('Move to Recycle Bin')
  expect(calls).toHaveBeenLastCalledWith('trash_native_resource', { targetId: 'binding:demo' })
  expect(view.get('[role="alert"]').text()).toContain('The original files were not deleted.')
  expect(view.get('article').text()).toContain(target)
  view.unmount()
})


it('renders indexed Skills immediately without issuing a full refresh on mount', async () => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'en')
  const calls = vi.fn((cmd: string, args?: any) => {
    switch (cmd) {
      case 'list_agents': return []
      case 'list_resources': return { items: [{ name: 'cached-skill', description: 'cached', ids: ['skill:cached'], status: 'Normal' }], next: null }
      case 'get_resource': return {
        summary: { kind: 'Skill', id: args?.id, path: '/fixture/cached', name: 'cached-skill', description: 'cached',
          version: 'v1', status: 'Normal', favorite: false, authored: false },
        bindings: [],
      }
      default: throw Error(cmd)
    }
  })
  mockIPC(calls)
  const view = mount(Skills, { global: { plugins: [createPinia()] } })
  await flushPromises()
  expect(view.get('button.resource').text()).toContain('cached-skill')
  expect(calls).not.toHaveBeenCalledWith('refresh_skills', {})
  view.unmount()
})


it('searches Skill bodies on submit and keeps the active filter and term when continuing past an empty batch', async () => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'en')
  const calls = vi.fn((cmd, args) => {
    switch (cmd) {
      case 'list_agents': return []
      case 'list_resources': return { items: [], next: null }
      case 'search_skill_bodies': return args.filter.offset === 0
        ? { items: [], next: 50, checked: 50, skipped: 1 }
        : { items: [{
          group: { name: 'fixture', description: '', ids: ['body-hit'], clients: ['Codex'], status: 'Normal' },
          excerpt: { before: 'Read ', matched: '<img>', after: ' literally' },
        }], next: null, checked: 1, skipped: 0 }
      case 'get_resource': return {
        summary: { id: args.id, kind: 'Skill', name: 'fixture', path: '/fixture/SKILL.md',
          description: '', version: 'v1', status: 'Normal', favorite: true, authored: false },
        bindings: [],
      } satisfies Detail_Serialize
      default: throw Error(cmd)
    }
  })
  mockIPC(calls)
  const view = mount(Skills, { global: { plugins: [createPinia()] } })
  await flushPromises()
  const click = async (label: string) => {
    await view.findAll('button').find(button => button.text() === label)!.trigger('click')
    await flushPromises()
  }
  await click('Favorite')
  await click('Search body')
  const input = view.get('input[aria-label="Search body"]')
  await input.setValue('<img>')
  await flushPromises()
  expect(calls.mock.calls.some(([cmd]) => cmd === 'search_skill_bodies')).toBe(false)
  await click('Find')
  expect(calls).toHaveBeenCalledWith('search_skill_bodies', {
    filter: expect.objectContaining({ keyword: '<img>', favorite: true, offset: 0 }),
  })
  expect(view.get('[role=status]').text()).toContain('Skipped: 1')
  await input.setValue('unsubmitted')
  await click('Search next batch')
  expect(calls).toHaveBeenCalledWith('search_skill_bodies', {
    filter: expect.objectContaining({ keyword: '<img>', favorite: true, offset: 50 }),
  })
  expect(view.get('.resource mark').text()).toBe('<img>')
  expect(view.find('.resource img').exists()).toBe(false)
  expect(view.get('article h1').text()).toBe('fixture')
  view.unmount()
})
