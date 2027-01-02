import { afterEach, expect, it, vi } from 'vitest'
import { flushPromises, mount, RouterLinkStub } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import Resources from '../../features/resources/Resources.vue'
import Inventory from '../../features/resources/Inventory.vue'
import type { Definition, Entry_Serialize, Project, Query_Deserialize } from '../../generated/bindings'
import { chooseSelectOption, findSelectTrigger, getSelectOptions } from './selectHelper'

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
  localStorage.clear()
  document.body.innerHTML = ''
})

function mountPage(page: 'plugins' | 'mcp', locale = 'en', desktop = true) {
  vi.stubGlobal('isTauri', desktop)
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', locale)
  return mount(Resources, { props: { page }, global: { plugins: [createPinia()], stubs: { RouterLink: RouterLinkStub } } })
}

function entry(bindingId: string, kind: Entry_Serialize['kind'], definition: Definition): Entry_Serialize {
  return {
    binding_id: bindingId, resource_id: 'shared-resource-id', instance_id: 'client', kind, definition,
    scope: 'User', origin: 'User', proof: 'Configuration', storage: 'Native', path: '/fixture/config',
    target: '/fixture/entry', version: null, status: 'Normal', state: 'Unknown', plugin_configuration: null, owner_binding: null,
    favorite: false, authored: false,
  }
}

it.each([
  ['en', 'Components', 'Plugin · Fixture plugin', 'Back to selected entry'],
  ['zh', '组件', '插件 · Fixture plugin', '返回所选条目'],
] as const)('uses accessible Binding controls for F46 component and owner details in %s', async (
  locale, componentsLabel, ownerLabel, backLabel,
) => {
  vi.stubGlobal('isTauri', true)
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', locale)
  const plugin = entry('plugin-id', 'Plugin', { Plugin: { name: 'Fixture plugin' } })
  const skill = entry('skill-id', 'Skill', { Skill: { name: 'Child skill' } })
  const mcp = entry('mcp-id', 'Mcp', { Mcp: { key: 'Child server', transport: 'Stdio' } })
  const calls = vi.fn((command, args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') return { items: [skill], next: null }
    if (command === 'get_inventory_entry') {
      if (args.bindingId === skill.binding_id) return { entry: skill, owner: plugin, components: [] }
      if (args.bindingId === mcp.binding_id) return { entry: mcp, owner: plugin, components: [] }
      if (args.bindingId === plugin.binding_id) return { entry: plugin, owner: null, components: [skill, mcp] }
    }
    throw Error(command)
  })
  mockIPC(calls)
  const view = mount(Inventory, { attachTo: document.body, props: { page: 'skills' }, global: { plugins: [createPinia()] } })
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ kind: 'Skill', origin: 'Plugin' }) })
  const click = async (name: string) => {
    const button = view.findAll('article button').find(item => item.text() === name)!
    expect(button.element.tagName).toBe('BUTTON')
    await button.trigger('click')
    await flushPromises()
  }
  await click(ownerLabel)
  expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: plugin.binding_id })
  expect(document.activeElement).toBe(view.get('article h1').element)
  expect(view.get(`ul[aria-label="${componentsLabel}"]`).findAll('li')).toHaveLength(2)
  await click('MCP · Child server')
  expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: mcp.binding_id })
  await click(backLabel)
  expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: skill.binding_id })
  expect(view.get('button.resource').attributes('aria-pressed')).toBe('true')
  view.unmount()
})

it.each([
  ['en', 'Enabled in user config', 'Disabled in user config', 'Declared in profile', 'No explicit user setting', 'Plugin setting unverified', 'No recorded plugin setting', 'Runtime loading unverified', 'Marketplace ID', 'Cached version', 'Profile'],
  ['zh', '用户配置启用', '用户配置停用', '已在配置中声明', '用户配置未指定', '启停配置未能确认', '尚无启停配置证据', '未验证实际加载', '市场标识', '缓存版本', '配置方案'],
] as const)('shows only evidenced local plugin status in the list and explains each selected package in %s', async (
  locale, enabled, disabled, declared, unspecified, unavailable, missing, runtime, marketLabel, versionLabel, profileLabel,
) => {
  const settings = ['Enabled', 'Disabled', 'Declared', 'Unspecified', 'Unavailable', null] as const
  const labels = [enabled, disabled, declared, unspecified, unavailable, missing]
  const rows = settings.map((setting, index): Entry_Serialize => ({
    ...entry('plugin-' + index, 'Plugin', { Plugin: { name: 'Plugin ' + index } }),
    plugin_configuration: setting ? {
      setting, market: setting === 'Declared' ? null : 'fixture-market',
      cache_version: setting === 'Declared' ? null : '1.2.3', profile: setting === 'Declared' ? 'dev' : null,
    } : null,
  }))
  mockIPC(vi.fn((command, args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') return { items: rows, next: null }
    if (command === 'get_inventory_entry') return { entry: rows.find(row => row.binding_id === args.bindingId), owner: null, components: [] }
    throw Error(command)
  }))
  const view = mountPage('plugins', locale)
  await flushPromises()
  const list = view.findAll('button.resource')
  expect(list.map(row => row.find('.resource-status').exists() ? row.get('.resource-status').text() : null)).toEqual([
    enabled, disabled, declared, null, null, null,
  ])
  for (let index = 0; index < rows.length; index++) {
    await list[index].trigger('click')
    await flushPromises()
    const detail = view.get('article')
    expect(detail.get('.resource-status').text()).toBe(labels[index])
    expect(detail.text()).toContain(runtime)
    if (index === 2) {
      expect(detail.text()).toContain(profileLabel + 'dev')
      expect(detail.text()).not.toContain(marketLabel)
    } else if (index < 5) {
      expect(detail.text()).toContain(marketLabel + 'fixture-market')
      expect(detail.text()).toContain(versionLabel + '1.2.3')
    } else {
      expect(detail.text()).not.toContain(marketLabel)
    }
  }
  view.unmount()
})

it('queries installed plugins and catalog separately, searches on the backend, and pages by binding', async () => {
  const first = entry('binding-first', 'Plugin', { Plugin: { name: 'Shared name' } })
  const second = entry('binding-second', 'Plugin', { Plugin: { name: 'Shared name' } })
  const later = entry('binding-later', 'Plugin', { Plugin: { name: 'Later plugin' } })
  const catalog = entry('catalog-binding', 'Catalog', { Catalog: { key: 'shared-name', name: 'Shared name' } })
  const calls = vi.fn((command, args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') {
      const query: Query_Deserialize = args.query
      if (query.kind === 'Catalog') return { items: query.keyword ? [] : [catalog], next: null }
      if (query.offset === 71) return { items: [later], next: null }
      return { items: [first, second], next: 71 }
    }
    if (command === 'get_inventory_entry') return {
      entry: [first, second, later, catalog].find(item => item.binding_id === args.bindingId),
      owner: null, components: [],
    }
    throw Error(command)
  })
  mockIPC(calls)
  const view = mountPage('plugins')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ kind: 'Plugin', offset: 0 }) })
  expect(view.get('article').text()).toContain('No recorded components')
  await view.findAll('button.resource')[1].trigger('click')
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: 'binding-second' })
  await view.findAll('button').find(button => button.text() === 'Next')!.trigger('click')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ kind: 'Plugin', offset: 71 }) })
  expect(view.get('article').text()).toContain('Later plugin')
  await view.findAll('button').find(button => button.text() === 'Previous')!.trigger('click')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ kind: 'Plugin', offset: 0 }) })
  await chooseSelectOption(view, 'Plugin list type', 'Marketplace catalog')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ kind: 'Catalog', offset: 0 }) })
  expect(view.findAll('button.resource')).toHaveLength(1)
  expect(view.get('article').text()).toContain('Marketplace entry · Installation unverified')
  expect(view.get('article').find('.resource-status').exists()).toBe(false)
  expect(view.findAll('article button').some(button => button.text() === 'Compare copies')).toBe(false)
  await view.get('input[aria-label="Search resources"]').setValue('  missing  ')
  await flushPromises()
  expect(calls).toHaveBeenLastCalledWith('list_inventory', {
    query: expect.objectContaining({ kind: 'Catalog', keyword: 'missing', offset: 0 }),
  })
  expect(view.text()).toContain('No matching resources')
  expect(view.find('article').exists()).toBe(false)
  view.unmount()
})

it('uses registered project IDs and only displays ownership returned by MCP detail', async () => {
  const project: Project = { id: 'project:abc', root: '/fixtures/repo', name: 'fixture repo', proof: 'Registered' }
  const registered: Project = { id: 'project:def', root: '/fixtures/new', name: 'new fixture', proof: 'Registered' }
  const server = { ...entry('server-binding', 'Mcp', { Mcp: { key: 'server', transport: 'Http' } }),
    scope: { Project: project }, origin: 'Plugin' as const }
  const owner = entry('plugin-binding', 'Plugin', { Plugin: { name: 'Explicit owning plugin' } })
  const component = entry('skill-binding', 'Skill', { Skill: { name: 'Explicit linked skill' } })
  let projects = [project]
  let assignedOwner: Entry_Serialize | null = null
  const calls = vi.fn((command, args) => {
    switch (command) {
      case 'list_projects': return projects
      case 'list_inventory': return { items: [server], next: null }
      case 'get_inventory_entry': return { entry: server, owner: assignedOwner, components: assignedOwner ? [component] : [] }
      case 'register_project':
        if (args.root === '/fixtures/bad') return Promise.reject({ kind: 'InvalidRoot', context: 'Project' })
        projects = [project, registered]
        return registered
      case 'refresh_skills':
        assignedOwner = owner
        return []
      default: throw Error(command)
    }
  })
  mockIPC(calls)
  const view = mountPage('mcp', 'zh')
  await flushPromises()
  expect(findSelectTrigger(view, '插件列表类型').exists()).toBe(false)
  expect(view.get('article').text()).toContain('配置状态未知')
  expect(view.get('article').text()).toContain('所属插件未知')
  expect(view.get('article').text()).toContain('fixture repo · /fixtures/repo')
  await chooseSelectOption(view, '范围', 'fixture repo · /fixtures/repo')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory', {
    query: expect.objectContaining({ kind: 'Mcp', scope: { Project: project.id } }),
  })
  expect(calls.mock.calls.some(([name]) => name === 'register_project' || name === 'refresh_skills')).toBe(false)
  const root = view.get<HTMLInputElement>('input[aria-label="项目根目录"]')
  await root.setValue('/fixtures/bad')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(view.get('[role=alert]').text()).toBe('配置根目录无效 · Project')
  expect(root.element.value).toBe('/fixtures/bad')
  await root.setValue(' /fixtures/new ')
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('register_project', { root: '/fixtures/new' })
  expect(root.element.value).toBe('')
  expect(await getSelectOptions(view, '范围')).toContain('new fixture · /fixtures/new')
  await view.get('button.action').trigger('click')
  await flushPromises()
  expect(calls.mock.calls.filter(([name]) => name === 'refresh_skills')).toHaveLength(1)
  expect(view.get('article').text()).toContain('Explicit owning plugin')
  expect(view.get('article').text()).toContain('Explicit linked skill')
  view.unmount()
})

it('shows loading and a localized list error without displaying fabricated resources', async () => {
  let rejectList!: (reason: unknown) => void
  mockIPC(command => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') return new Promise((_, reject) => { rejectList = reject })
    throw Error(command)
  })
  const view = mountPage('mcp')
  expect(view.get('[role=status]').text()).toBe('Loading inventory…')
  rejectList({ kind: 'Database', context: 'Local inventory' })
  await flushPromises()
  expect(view.get('[role=alert]').text()).toBe('Index database error · Local inventory')
  expect(view.findAll('button.resource')).toHaveLength(0)
  view.unmount()
})

it('keeps newly registered projects when the initial project list returns last', async () => {
  const existing: Project = { id: 'project:existing', root: '/fixtures/existing', name: 'Existing', proof: 'Registered' }
  const added: Project = { id: 'project:added', root: '/fixtures/added', name: 'Added', proof: 'Registered' }
  let finishInitial!: (entries: Project[]) => void
  let finishAfterRegistration!: (entries: Project[]) => void
  const initial = new Promise<Project[]>(resolve => { finishInitial = resolve })
  const afterRegistration = new Promise<Project[]>(resolve => { finishAfterRegistration = resolve })
  const listProjects = vi.fn().mockReturnValueOnce(initial).mockReturnValueOnce(afterRegistration)
  mockIPC(command => {
    switch (command) {
      case 'list_inventory': return { items: [], next: null }
      case 'list_projects': return listProjects()
      case 'register_project': return added
      default: throw Error(command)
    }
  })

  const view = mountPage('mcp')
  await flushPromises()
  expect(listProjects).toHaveBeenCalledTimes(1)
  await view.get('input[aria-label="Project root"]').setValue(added.root)
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(listProjects).toHaveBeenCalledTimes(2)

  finishAfterRegistration([existing, added])
  await flushPromises()
  expect(await getSelectOptions(view, 'Scope')).toContain('Added · /fixtures/added')
  finishInitial([existing])
  await flushPromises()
  const scopeOptions = await getSelectOptions(view, 'Scope')
  expect(scopeOptions).toContain('Existing · /fixtures/existing')
  expect(scopeOptions).toContain('Added · /fixtures/added')
  view.unmount()
})

it('shows the desktop requirement in a browser without synthetic entries', () => {
  const view = mountPage('plugins', 'en', false)
  expect(view.text()).toContain('Open the desktop app to view local inventory.')
  expect(view.findAll('button.resource')).toHaveLength(0)
  view.unmount()
})

it.each([
  ['skills', 'Skill', 'Project'],
  ['skills', 'Skill', 'Plugin'],
  ['plugins', 'Plugin', 'Project'],
  ['mcp', 'Mcp', 'Project'],
] as const)('compares %s Resource IDs (%s, %s) and opens their distinct Binding details', async (page, kind, skillOrigin) => {
  const pluginSkills = skillOrigin === 'Plugin'
  const owner = entry('owner-binding', 'Plugin', { Plugin: { name: 'Right owner' } })
  const project: Project = { id: 'project:compare', name: 'Compare project', root: '/project', proof: 'Registered' }
  const candidate = (id: string, resource: string, name = 'Shared') => ({
    ...entry(id, kind, kind === 'Mcp' ? { Mcp: { key: name, transport: 'Stdio' } }
      : kind === 'Plugin' ? { Plugin: { name } } : { Skill: { name } }),
    resource_id: resource, target: '/fixture/' + id, origin: skillOrigin,
    scope: pluginSkills ? 'User' as const : { Project: project },
    favorite: pluginSkills, authored: pluginSkills,
  })
  const first = candidate('binding-first', 'resource:one')
  const alias = candidate('binding-alias', 'resource:one')
  const second = { ...candidate('binding-second', 'resource:two'), owner_binding: pluginSkills ? owner.binding_id : null }
  const unrelated = candidate('binding-foreign', 'resource:foreign', 'Shared other')
  let stale = false
  const calls = vi.fn((command, args) => {
    if (command === 'list_projects') return [project]
    if (command === 'list_inventory') {
      if (args.query.offset === 7) return { items: [second, unrelated], next: null }
      return { items: [first, alias], next: 7 }
    }
    if (command === 'get_inventory_entry') return {
      entry: [first, alias, second, owner].find(item => item.binding_id === args.bindingId),
      owner: pluginSkills && args.bindingId === second.binding_id ? owner : null, components: [],
    }
    if (command === 'compare_resources') {
      if (stale) return Promise.reject({ Changed: { side: 'Right', indexed_version: 'old', current_version: 'new' } })
      return {
        left: { id: 'resource:one', indexed_version: 'same', current_version: 'same' },
        right: { id: 'resource:two', indexed_version: 'same', current_version: 'same' },
        changes: [{ left_line: 4, right_line: 4, removed: 'before\n',
          added: kind === 'Mcp' ? '[REDACTED command changed]\n' : 'after\n' }],
      }
    }
    throw Error(command)
  })
  mockIPC(calls)
  vi.stubGlobal('isTauri', true)
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'en')
  const view = mount(Inventory, { props: { page, skillOrigin }, global: { plugins: [createPinia()] } })
  await flushPromises()
  const click = async (label: string) => {
    await view.findAll('article button').find(item => item.text() === label)!.trigger('click')
    await flushPromises()
  }
  if (kind === 'Skill' && !pluginSkills) expect(view.get('article').text()).not.toContain('Compare copies')
  if (kind !== 'Skill') await chooseSelectOption(view, 'Source', 'Project')
  if (pluginSkills) {
    for (const name of ['Favorite', 'Self-made']) {
      await view.findAll('.filters button').find(button => button.text() === name)!.trigger('click')
      await flushPromises()
    }
  }
  await chooseSelectOption(view, 'Scope', pluginSkills ? 'User scope' : `${project.name} · ${project.root}`)
  await flushPromises()
  await click('Compare copies')
  for (const offset of [0, 7]) {
    expect(calls).toHaveBeenCalledWith('list_inventory', { query: {
      kind, scope: pluginSkills ? 'User' : { Project: project.id }, origin: skillOrigin,
      keyword: 'Shared', offset, favorite: pluginSkills, authored: pluginSkills,
    } })
  }
  const rightOptions = await getSelectOptions(view, 'Right copy')
  expect(rightOptions).toHaveLength(3)
  await chooseSelectOption(view, 'Right copy', rightOptions[1])
  expect(view.get('[role=status]').text()).toBe('Select two different copies.')
  expect(view.findAll('article button').find(item => item.text() === 'Compare')!.attributes('disabled')).toBeDefined()
  expect(calls.mock.calls.some(([name]) => name === 'compare_resources')).toBe(false)
  await chooseSelectOption(view, 'Right copy', rightOptions[2])
  await click('Compare')
  expect(calls).toHaveBeenLastCalledWith('compare_resources', { leftId: 'resource:one', rightId: 'resource:two' })
  const diff = () => view.find('section[aria-label="Differences"]')
  expect(diff().text()).toContain(kind === 'Mcp' ? '[REDACTED command changed]' : 'after')
  expect(view.get('article').text()).toContain(kind === 'Skill' ? 'Back to Skill details' : 'Back to details')
  if (kind === 'Mcp') {
    expect(diff().findAll('dd').map(item => item.text())).toEqual(['same', 'same', 'same', 'same'])
    expect(diff().text()).toContain('Version summaries reflect only public metadata or projections.')
    expect(diff().text()).not.toContain('No differences found.')
    expect(view.get('article').text()).toContain('MCP comparison shows only redacted differences.')
  }
  if (kind !== 'Skill') {
    const actions: Array<() => Promise<void>> = [
      () => chooseSelectOption(view, 'Scope', 'User scope'),
      async () => { await view.get('input[aria-label="Search resources"]').setValue('Shared') },
      ...(kind === 'Plugin' ? [() => chooseSelectOption(view, 'Plugin list type', 'Marketplace catalog')] : []),
    ]
    for (const [index, apply] of actions.entries()) {
      await apply()
      expect(diff().exists()).toBe(false)
      await flushPromises()
      if (kind === 'Plugin' && index === 2) {
        expect(view.get('article').text()).not.toContain('Compare copies')
        await chooseSelectOption(view, 'Plugin list type', 'Installed plugins')
        await flushPromises()
      }
      await click('Compare copies')
      await click('Compare')
      expect(diff().exists()).toBe(true)
    }
  }
  stale = true
  await click('Compare')
  expect(view.get('[role=alert]').text()).toContain('Right copy · The file changed after indexing.')
  expect(view.find('section[aria-label="Differences"]').exists()).toBe(false)
  await click('Open right details')
  expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: second.binding_id })
  expect(view.get('article').text()).toContain(second.target)
  if (pluginSkills) {
    await click('Plugin · Right owner')
    expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: owner.binding_id })
  }
  view.unmount()
})

it.each([
  ['plugins', 'Plugin', { Plugin: { name: 'Shared' } }],
  ['mcp', 'Mcp', { Mcp: { key: 'Shared', transport: 'Stdio' } }],
] as const)('localizes the %s comparison for Chinese readers', async (page, kind, definition) => {
  const copy = entry('binding-first', kind, definition)
  mockIPC((command) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') return { items: [copy], next: null }
    if (command === 'get_inventory_entry') return { entry: copy, owner: null, components: [] }
    throw Error(command)
  })
  const view = mountPage(page, 'zh')
  await flushPromises()
  await view.findAll('article button').find(button => button.text() === '比较副本')!.trigger('click')
  await flushPromises()
  expect(view.get('article button').text()).toBe('返回详情')
  expect(view.get('article').text()).not.toContain('返回 Skill 详情')
  if (kind === 'Mcp') expect(view.get('article').text()).toContain('MCP 比较仅显示脱敏差异')
  view.unmount()
})

it.each([
  ['en', 'Source', 'Exclude built-in and cache-only', 'Built-in', 'Cache only', 'Disabled in config'],
  ['zh', '来源', '排除内置与仅缓存', '内置', '仅缓存', '配置停用'],
] as const)('keeps disabled entries visible and lets %s readers opt into hidden origins', async (
  locale, sourceLabel, ordinary, builtin, cacheOnly, disabledLabel,
) => {
  const ordinaryEntry = { ...entry('disabled-binding', 'Mcp', { Mcp: { key: 'Disabled example', transport: 'Stdio' } }),
    state: 'Disabled' as const }
  const builtInEntry = { ...entry('built-in-binding', 'Mcp', { Mcp: { key: 'Built-in example', transport: 'Stdio' } }),
    origin: 'Builtin' as const }
  const cacheEntry = { ...entry('cache-binding', 'Mcp', { Mcp: { key: 'Cached example', transport: 'Stdio' } }),
    origin: 'CacheOnly' as const }
  const entries = [ordinaryEntry, builtInEntry, cacheEntry]
  const calls = vi.fn((command, args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') return {
      items: [entries.find(item => item.origin === (args.query.origin ?? 'User'))], next: null,
    }
    if (command === 'get_inventory_entry') return {
      entry: entries.find(item => item.binding_id === args.bindingId), owner: null, components: [],
    }
    throw Error(command)
  })
  mockIPC(calls)
  const view = mountPage('mcp', locale)
  await flushPromises()
  expect((await getSelectOptions(view, sourceLabel))[0]).toBe(ordinary)
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ origin: null }) })
  expect(view.get('button.resource small').text()).toBe(disabledLabel)
  expect(view.get('article').text()).toContain(disabledLabel)
  for (const [origin, label] of [['Builtin', builtin], ['CacheOnly', cacheOnly]]) {
    await chooseSelectOption(view, sourceLabel, label)
    await flushPromises()
    expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ origin }) })
    expect(view.get('button.resource span').text()).toBe(label)
    expect(view.get('article dd').text()).toBe(label)
  }
  view.unmount()
})

it('filters inventory copies by persisted Resource preferences and excludes Catalog', async () => {
  const plugin = { ...entry('installed-binding', 'Plugin', { Plugin: { name: 'Example' } }), resource_id: 'plugin-resource' }
  const catalog = entry('catalog-binding', 'Catalog', { Catalog: { key: 'example', name: 'Example' } })
  let reject = false
  const calls = vi.fn((command, args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') {
      const item = args.query.kind === 'Catalog' ? catalog : plugin
      return { items: [{ ...item }], next: null }
    }
    if (command === 'get_inventory_entry') return {
      entry: { ...(args.bindingId === plugin.binding_id ? plugin : catalog) }, owner: null, components: [],
    }
    if (command === 'set_preference') {
      if (reject) return Promise.reject({ kind: 'NotFound', context: 'Preference fixture' })
      Object.assign(plugin, { favorite: args.favorite, authored: args.authored })
      return null
    }
    throw Error(command)
  })
  mockIPC(calls)
  const view = mountPage('plugins')
  await flushPromises()
  const button = (where: string, label: string) => view.findAll(`${where} button`).find(item => item.text() === label)!
  const click = async (where: string, label: string) => {
    await button(where, label).trigger('click')
    await flushPromises()
  }
  expect(button('article', 'Favorite').attributes('aria-pressed')).toBe('false')
  await click('article', 'Favorite')
  expect(calls).toHaveBeenCalledWith('set_preference', { id: plugin.resource_id, favorite: true, authored: false })
  expect(button('article', 'Favorite').attributes('aria-pressed')).toBe('true')
  await click('article', 'Self-made')
  expect(calls).toHaveBeenCalledWith('set_preference', { id: plugin.resource_id, favorite: true, authored: true })
  expect(button('article', 'Self-made').attributes('aria-pressed')).toBe('true')
  expect(calls).toHaveBeenLastCalledWith('get_inventory_entry', { bindingId: plugin.binding_id })

  reject = true
  await click('article', 'Self-made')
  expect(calls).toHaveBeenLastCalledWith('set_preference', { id: plugin.resource_id, favorite: true, authored: false })
  expect(view.get('[role="alert"]').text()).toBe('Path or resource missing · Preference fixture')
  expect(button('article', 'Self-made').attributes('aria-pressed')).toBe('true')

  await click('.filters', 'Favorite')
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ favorite: true, authored: false }) })
  await click('.filters', 'Self-made')
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({ favorite: true, authored: true }) })
  await click('article', 'Compare copies')
  expect(calls).toHaveBeenLastCalledWith('list_inventory', { query: expect.objectContaining({
    kind: 'Plugin', keyword: 'Example', favorite: true, authored: true,
  }) })

  await chooseSelectOption(view, 'Plugin list type', 'Marketplace catalog')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory', { query: expect.objectContaining({
    kind: 'Catalog', favorite: false, authored: false,
  }) })
  expect(view.get('article').text()).toContain('Marketplace entry')
  for (const where of ['.filters', 'article']) {
    expect(view.findAll(`${where} button`).map(item => item.text())).not.toContain('Favorite')
    expect(view.findAll(`${where} button`).map(item => item.text())).not.toContain('Self-made')
  }
  view.unmount()
})

it('does not show an outdated detail after a newer binding fails to load', async () => {
  const first = entry('slow-binding', 'Mcp', { Mcp: { key: 'slow server', transport: 'Stdio' } })
  const second = entry('removed-binding', 'Mcp', { Mcp: { key: 'removed server', transport: 'Http' } })
  let finishFirst!: (result: unknown) => void
  mockIPC((command, args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') return { items: [first, second], next: null }
    if (command === 'get_inventory_entry') {
      const { bindingId } = args as { bindingId: string }
      if (bindingId === first.binding_id) return new Promise(resolve => { finishFirst = resolve })
      return Promise.reject({ kind: 'NotFound', context: 'MCP' })
    }
    throw Error(command)
  })
  const view = mountPage('mcp')
  await flushPromises()
  expect(view.get('[role=status]').text()).toBe('Loading inventory…')
  await view.findAll('button.resource')[1].trigger('click')
  await flushPromises()
  finishFirst({ entry: first, owner: null, components: [] })
  await flushPromises()
  expect(view.get('[role=alert]').text()).toBe('Path or resource missing · MCP')
  expect(view.find('article').exists()).toBe(false)
  expect(view.findAll('button.resource')[1].attributes('aria-pressed')).toBe('true')
  view.unmount()
})

it.each([
  ['plugins','Plugin','Plugin'], ['plugins','Catalog','Catalog'], ['mcp','Mcp','Plugin'],
] as const)('clears only effective inventory filters for %s / %s', async (page, kind, viewMode) => {
  const project: Project = { id:'project:parity', name:'Fixture', root:'/fixtures/parity', proof:'Registered' }
  const definition: Definition = kind === 'Mcp' ? {Mcp:{key:'Server',transport:'Stdio'}}
    : kind === 'Catalog' ? {Catalog:{key:'fixture',name:'Package'}} : {Plugin:{name:'Package'}}
  const item = {...entry('fixture-binding',kind,definition),scope:{Project:project}}
  const prefix = 'inventory.' + page + '.'
  for (const [key,value] of Object.entries({view:viewMode,origin:'Project',scope:project.id,keyword:'missing',favorite:'true',authored:'true',offset:'51',offsets:'0'})) {
    localStorage.setItem(prefix + key,value)
  }
  const calls = vi.fn((command,args) => {
    if (command === 'list_projects') return [project]
    if (command === 'list_inventory') {
      const q: Query_Deserialize = args.query
      return {items:q.keyword || q.origin || q.favorite || q.authored || q.offset ? [] : [item],next:null}
    }
    if (command === 'get_inventory_entry') return {entry:item,components:[],owner:null}
    throw Error(command)
  })
  mockIPC(calls)
  const view = mountPage(page)
  await flushPromises()
  expect(view.get('.inventory-empty [role=status]').text()).toBe('No matching resources')
  await view.get('.inventory-empty button').trigger('click')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('list_inventory',{query:{
    kind,scope:{Project:project.id},origin:null,keyword:'',favorite:false,authored:false,offset:0,
  }})
  expect(view.find('.inventory-empty').exists()).toBe(false)
  expect(view.findAll('button.resource')).toHaveLength(1)
  expect(view.get('button.resource').attributes('aria-pressed')).toBe('true')
  expect(localStorage.getItem(prefix+'scope')).toBe(project.id)
  expect(localStorage.getItem(prefix+'view')).toBe(viewMode)
  expect(localStorage.getItem(prefix+'favorite')).toBe(kind==='Catalog'?'true':'false')
  expect(localStorage.getItem(prefix+'authored')).toBe(kind==='Catalog'?'true':'false')
  expect(localStorage.getItem(prefix+'offset')).toBe('0')
  expect(localStorage.getItem(prefix+'offsets')).toBe('')
  expect(calls.mock.calls.some(([name])=>name==='refresh_skills'||name==='set_preference')).toBe(false)
  view.unmount()
})

it('distinguishes an empty catalog from hidden filters, list failure and refresh failure', async () => {
  localStorage.setItem('inventory.plugins.view','Catalog')
  localStorage.setItem('inventory.plugins.favorite','true')
  localStorage.setItem('inventory.plugins.authored','true')
  let listFails = false
  let refreshFails = false
  const calls = vi.fn((command,args) => {
    if (command === 'list_projects') return []
    if (command === 'list_inventory') {
      expect(args.query).toMatchObject({kind:'Catalog',favorite:false,authored:false})
      if (listFails) return Promise.reject({kind:'InvalidRoot',context:'Fixture list'})
      return {items:[],next:null}
    }
    if (command === 'refresh_skills') {
      if (refreshFails) return Promise.reject({kind:'InvalidRoot',context:'Fixture refresh'})
      return []
    }
    throw Error(command)
  })
  mockIPC(calls)
  const view = mountPage('plugins')
  await flushPromises()
  const refresh = view.get('button.list-refresh')
  expect(view.get('.inventory-empty [role=status]').text()).toBe('No resources in this list')
  expect(view.find('.inventory-empty button').exists()).toBe(false)
  expect(view.getComponent(RouterLinkStub).props('to')).toEqual({name:'clients'})
  expect(view.find('[role=alert]').exists()).toBe(false)
  listFails = true
  await refresh.trigger('click')
  await flushPromises()
  expect(view.get('[role=alert]').text()).toContain('Fixture list')
  expect(view.find('.inventory-empty').exists()).toBe(false)
  listFails = false
  await refresh.trigger('click')
  await flushPromises()
  expect(view.get('.inventory-empty [role=status]').text()).toBe('No resources in this list')
  refreshFails = true
  await refresh.trigger('click')
  await flushPromises()
  expect(view.get('[role=alert]').text()).toContain('Fixture refresh')
  expect(view.find('.inventory-empty').exists()).toBe(false)
  expect(refresh.attributes('disabled')).toBeUndefined()
  refreshFails = false
  await refresh.trigger('click')
  await flushPromises()
  expect(view.get('.inventory-empty [role=status]').text()).toBe('No resources in this list')
  expect(view.find('[role=alert]').exists()).toBe(false)
  expect(localStorage.getItem('inventory.plugins.favorite')).toBe('true')
  view.unmount()
})
