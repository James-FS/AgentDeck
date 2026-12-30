import { afterEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import Library from '../../features/resources/Library.vue'
import { libraryError, messages } from '../../app/translations'
import type { Agent, Distribution, LibraryError, LibraryItem } from '../../generated/bindings'
import { chooseSelectOption, findSelectTrigger } from './selectHelper'

const drag = vi.hoisted(() => ({ listen: vi.fn() }))
vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({ onDragDropEvent: drag.listen }),
}))

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
  drag.listen.mockReset()
  localStorage.clear()
  document.body.innerHTML = ''
})

const agent: Agent = { id: 'codex', client: 'Codex', name: 'Codex fixture', root: '/codex', discovery: 'Manual', capabilities: [] }
const skill: LibraryItem = { id: 'skill', name: 'Fixture Skill', kind: 'Skill', origin: 'Created', version: 'v', created: '' }
const plugin: LibraryItem = { ...skill, id: 'plugin', name: 'Fixture Plugin', kind: 'Plugin', origin: 'LocalCopy' }
const distribution: Distribution = {
  id: 'dist', library_item_id: skill.id, instance_id: agent.id, entry_path: '/codex/skills/demo',
  expected_source_path: '/library/demo', scope: 'User', status: 'Linked', created: '',
}

async function openLibrary(desktop = true) {
  const unlisten = vi.fn()
  drag.listen.mockResolvedValue(unlisten)
  vi.stubGlobal('isTauri', desktop)
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'en')
  const view = mount(Library, { props: { agents: [agent] }, global: { plugins: [createPinia()] } })
  await flushPromises()
  const buttons = (name: string) => view.findAll('button').filter(button => button.text() === name)
  const click = async (name: string, index = 0) => {
    await buttons(name)[index].trigger('click')
    await flushPromises()
  }
  const form = async (index: number, name: string, value: string) => {
    await view.get('input[aria-label="' + name + '"]').setValue(value)
    await view.findAll('form')[index].trigger('submit')
    await flushPromises()
  }
  return { view, buttons, click, form, unlisten }
}

it('does not start IPC or drag events outside the desktop app', async () => {
  const calls = vi.fn()
  mockIPC(calls)
  const { view } = await openLibrary(false)
  expect(view.text()).toContain('Open the desktop app')
  expect(calls).not.toHaveBeenCalled()
  expect(drag.listen).not.toHaveBeenCalled()
  view.unmount()
})

it('shows the library root, registers a new root, lets the user choose what to do with a dropped path, and creates a Skill', async () => {
  let root = '/library'
  const items = [skill, plugin]
  const calls = vi.fn((command, args) => {
    if (command === 'list_library') return { root, items, distributions: [distribution] }
    if (command === 'inspect_import') return { kind:'Skill', client_root:null }
    if (command === 'register_library_root') { root = args.path; return null }
    if (command === 'import_resource') {
      const copied = { ...skill, id: 'copied', name: 'Imported', origin: 'LocalCopy' }
      items.push(copied)
      return copied
    }
    if (command === 'create_library_skill') {
      if (items.some(item => item.name === args.name)) return Promise.reject('AlreadyExists')
      const created = { ...skill, id: 'new', name: args.name }
      items.push(created)
      return created
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, form, unlisten } = await openLibrary()
  expect(view.text()).toContain('Library root · /library')
  expect(view.text()).toContain('1 distribution')
  expect(view.text()).toContain('/codex/skills/demo')
  await form(0, 'New empty library root', 'D:/New Library')
  expect(calls).toHaveBeenCalledWith('register_library_root', { path: 'D:/New Library' })
  expect(view.text()).toContain('Library root · D:/New Library')
  const drop = drag.listen.mock.calls[0][0]
  drop({ payload: { type: 'drop', paths: ['relative'] } })
  await flushPromises()
  expect(view.get('[role="alert"]').text()).toContain('absolute path')
  drop({ payload: { type: 'enter', paths: ['D:\\ignored'] } })
  drop({ payload: { type: 'drop', paths: ['D:\\skill with spaces'] } })
  await flushPromises()
  expect(view.get<HTMLInputElement>('input[aria-label="Local directory path"]').element.value).toBe('D:\\skill with spaces')
  await click('Register in place')
  expect(calls).toHaveBeenCalledWith('inspect_import', { path:'D:\\skill with spaces' })
  expect(view.text()).toContain('skills/name/SKILL.md')
  expect(calls.mock.calls.some(([name]) => name === 'register_agent')).toBe(false)
  expect(calls.mock.calls.some(([name]) => name === 'import_resource')).toBe(false)
  await view.findAll('form')[1].trigger('submit')
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('import_resource', { path: 'D:\\skill with spaces' })
  expect(view.get('article h1').text()).toBe('Imported')
  await form(2, 'New Skill name', 'Fresh Skill')
  expect(calls).toHaveBeenCalledWith('create_library_skill', { name: 'Fresh Skill' })
  expect(view.get('article h1').text()).toBe('Fresh Skill')
  await form(2, 'New Skill name', 'Fresh Skill')
  expect(view.get('[role="alert"]').text()).toContain('already exists')
  await view.findAll('button.resource')[1].trigger('click')
  expect(view.get('article').text()).toContain('Distribution is currently available for Skills.')
  expect(findSelectTrigger(view, 'Target instance').exists()).toBe(false)
  view.unmount()
  expect(unlisten).toHaveBeenCalledOnce()
})

it.each([
  ['IdenticalCopy', 'identical contents'],
  ['DifferentCopy', 'different contents'],
] as const)('requires explicit backup and replacement for %s', async (conflict, message) => {
  const calls = vi.fn((command, args) => {
    if (command === 'list_library') return { root: '/library', items: [skill], distributions: [] }
    if (command === 'distribute_resource') {
      return args.conflictMode === 'Reject' ? Promise.reject({ Conflict: conflict }) : { Linked: 'dist' }
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  await chooseSelectOption(view, 'Target instance', `${agent.name} · ${agent.root}`)
  await click('Distribute')
  expect(view.get('article').text()).toContain(message)
  const expected = { libraryItemId: skill.id, instanceId: agent.id, scope: 'User' }
  expect(calls).toHaveBeenLastCalledWith('distribute_resource', { ...expected, conflictMode: 'Reject' })
  await click('Back up and replace with link')
  expect(calls).toHaveBeenCalledWith('distribute_resource', { ...expected, conflictMode: 'BackupAndReplace' })
  expect(view.get('[role="status"]').text()).toContain('Operation completed')
  view.unmount()
})

it.each([
  [{ Conflict: 'UnrelatedOrOtherManaged' }, 'cannot be replaced'],
  ['PermissionDenied', 'Permission denied'],
] as const)('refuses unsafe distribution %j without offering replacement', async (error, message) => {
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root: '/library', items: [skill], distributions: [] }
    if (command === 'distribute_resource') return Promise.reject(error)
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openLibrary()
  await chooseSelectOption(view, 'Target instance', `${agent.name} · ${agent.root}`)
  await click('Distribute')
  expect(view.get('[role="alert"]').text()).toContain(message)
  expect(buttons('Back up and replace with link')).toHaveLength(0)
  expect(calls.mock.calls.filter(([command]) => command === 'distribute_resource')).toHaveLength(1)
  view.unmount()
})

it('keeps the visible source, its distributions and confirmation target aligned while filtering', async () => {
  const other = { ...distribution, id:'other-link', library_item_id:plugin.id, entry_path:'/fixture/other' }
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root:'/library', items:[skill,plugin], distributions:[distribution, other] }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  const search = view.get('input[aria-label="Search managed resources"]')
  await search.setValue(' PLUGIN ')
  expect(view.get('button.resource[aria-pressed=true]').text()).toContain(plugin.name)
  expect(view.get('article h1').text()).toBe(plugin.name)
  expect(view.get('.distributions').text()).toContain(other.entry_path)
  expect(view.get('.distributions').text()).not.toContain(distribution.entry_path)
  await click('Remove distribution')
  expect(view.get('.confirm').text()).toContain(other.entry_path)
  expect(view.get('fieldset.filters').attributes()).toHaveProperty('disabled')
  await click('Cancel')
  await click('Delete managed source')
  expect(view.get('.confirm').text()).toContain(plugin.name)
  expect(view.get('.confirm').text()).toContain('1 distribution')
  await click('Cancel')
  await search.setValue('absent')
  expect(view.find('button.resource').exists()).toBe(false)
  expect(view.find('article h1').exists()).toBe(false)
  expect(view.find('.remove-source').exists()).toBe(false)
  await search.setValue('')
  expect(view.get('article h1').text()).toBe(skill.name)
  expect(calls.mock.calls.map(([cmd]) => cmd)).toEqual(['list_library'])
  view.unmount()
})

it('refuses to remove a changed link and reports the remaining distributions on deletion', async () => {
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root: '/library', items: [skill], distributions: [distribution] }
    if (command === 'remove_distribution') return Promise.reject('TargetDrift')
    if (command === 'delete_library_item') return Promise.reject({ StillDistributed: ['dist'] })
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  await click('Remove distribution')
  expect(calls.mock.calls.some(([name]) => name === 'remove_distribution')).toBe(false)
  await click('Remove distribution', 1)
  expect(calls).toHaveBeenLastCalledWith('remove_distribution', { distributionId: 'dist' })
  expect(view.get('[role="alert"]').text()).toContain('existing files were kept')
  await click('Delete managed source')
  await click('Delete managed source', 1)
  expect(calls).toHaveBeenLastCalledWith('delete_library_item', { libraryItemId: 'skill' })
  expect(view.get('[role="alert"]').text()).toContain('1 distribution remains')
  view.unmount()
})

it.each([['Repair link', 'Recreate'], ['Clear missing record', 'ForgetMissing']])('reports health and requires confirmation before %s', async (label, action) => {
  let issues = [{ BrokenLink: 'dist' }, { SourceMissing: 'skill' }, { TargetDrift: 'another-dist' }, { InvalidReference: 'unknown' }]
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root: '/library', items: [skill], distributions: [distribution] }
    if (command === 'check_health') return issues
    if (command === 'repair_distribution') {
      issues = []
      return null
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  await click('Check health')
  expect(view.text()).toContain('Broken link or missing destination')
  expect(view.text()).toContain('Managed source missing')
  expect(view.text()).toContain('Destination changed')
  expect(calls.mock.calls.some(([cmd]) => cmd === 'repair_distribution')).toBe(false)
  await click(label)
  expect(calls).toHaveBeenLastCalledWith('check_health', {})
  await click(label, 0)
  expect(calls).toHaveBeenCalledWith('repair_distribution', { distributionId: 'dist', action })
  expect(view.get('article').text()).toContain('No health issues found.')
  view.unmount()
})

it('localizes every P4-1 error shape without exposing an untranslated error key', () => {
  const cases: LibraryError[] = [
    'Database', 'UnsafePath', 'InvalidPackage', 'AlreadyExists', 'Unsupported', 'NotFound',
    'PermissionDenied', 'LinkFailed', 'ConfirmationRequired', 'TargetDrift', 'SourceMissing',
    'BackupFailed', 'RecycleBinUnavailable', 'RefreshFailed', { Conflict: 'IdenticalCopy' },
    { StillDistributed: ['dist'] }, { RecoveryRequired: 'backup-1' },
    { ConversionPreserved: { backup_id: 'backup-2', copy_id: 'copy-2' } },
  ]
  for (const error of cases) {
    const english = libraryError(messages.en, error)
    const chinese = libraryError(messages.zh, error)
    expect(english).toBeTruthy()
    expect(english).not.toBe(error)
    expect(chinese).not.toBe(english)
  }
})


it('refreshes linked, removed, and deleted state from the backend', async () => {
  let items = [skill]
  let distributions = [distribution]
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root: '/library', items, distributions }
    if (command === 'distribute_resource') return { AlreadyLinked: distribution.id }
    if (command === 'remove_distribution') { distributions = []; return null }
    if (command === 'delete_library_item') { items = []; return null }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openLibrary()
  await chooseSelectOption(view, 'Target instance', `${agent.name} · ${agent.root}`)
  await click('Distribute')
  expect(view.get('[role="status"]').text()).toContain('already linked')
  await click('Remove distribution')
  expect(buttons('Remove distribution')).toHaveLength(2)
  await click('Remove distribution', 1)
  expect(calls).toHaveBeenCalledWith('remove_distribution', { distributionId: 'dist' })
  expect(view.get('article').text()).not.toContain(distribution.entry_path)
  await click('Delete managed source')
  await click('Delete managed source', 1)
  expect(calls).toHaveBeenCalledWith('delete_library_item', { libraryItemId: 'skill' })
  expect(view.text()).toContain('The Managed Library is empty.')
  view.unmount()
})


it('shows mixed batch outcomes by item without marking the whole batch successful', async () => {
  const other = { ...skill, id: 'second', name: 'Second Skill' }
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root: '/library', items: [skill, other], distributions: [] }
    if (command === 'remove_distribution') return null
    if (command === 'batch_distribute') return [
      { target_id: 'skill', status: 'Succeeded', detail: { Distribution: 'link-id' } },
      { target_id: 'second', status: 'Skipped', detail: { LibraryError: { Conflict: 'DifferentCopy' } } },
    ]
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  await click('Batch actions')
  await chooseSelectOption(view, 'Target instance', `${agent.name} · ${agent.root}`)
  for (const box of view.findAll('input[type="checkbox"]')) await box.setValue(true)
  await click('Distribute selected')
  expect(view.get('.confirm').text()).toContain('Fixture Skill → /codex')
  expect(calls.mock.calls.map(([cmd]) => cmd)).not.toContain('batch_distribute')
  await click('Confirm batch')
  expect(calls).toHaveBeenCalledWith('batch_distribute', { items: [
    { library_item_id: 'skill', instance_id: 'codex', scope: 'User', conflict_mode: 'Reject' },
    { library_item_id: 'second', instance_id: 'codex', scope: 'User', conflict_mode: 'Reject' },
  ] })
  const result = view.get('section[aria-label="Per-item results"]')
  expect(result.text()).toContain('Succeeded')
  expect(result.text()).toContain('link-id')
  expect(result.text()).toContain('Skipped')
  expect(result.text()).toContain('different contents')
  await click('Undo distribution')
  expect(calls.mock.calls.map(([cmd]) => cmd)).not.toContain('remove_distribution')
  await click('Remove distribution')
  expect(calls).toHaveBeenCalledWith('remove_distribution',{ distributionId:'link-id' })
  expect(result.text()).toContain('Undone')
  expect(view.find('[role="status"]').exists()).toBe(false)
  view.unmount()
})

it('passes offline GitHub provenance only after preview and clears the preview when candidate changes', async () => {
  const github = { repo: 'https://github.com/example/repo', subpath: 'sample', commit: 'a'.repeat(40) }
  const calls = vi.fn((command, args) => {
    if (command === 'list_library') return { root: '/library', items: [skill], distributions: [] }
    if (command === 'preview_github_import') return args.candidate.snapshot
      ? { source: github, version: 'verified', kind: 'Skill', local_snapshot: true }
      : Promise.reject('UnsupportedNetworkTransport')
    if (command === 'import_github_candidate') return skill
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openLibrary()
  await click('Import from GitHub')
  await view.get('input[aria-label="GitHub HTTPS URL"]').setValue(github.repo)
  await view.get('input[aria-label="Repository subpath"]').setValue(github.subpath)
  await view.get('input[aria-label="40-character commit SHA"]').setValue(github.commit)
  await click('Preview import')
  expect(view.get('[role="alert"]').text()).toContain('network transport is unavailable')
  const local = view.get('input[aria-label="Offline snapshot path"]')
  await local.setValue('/snapshot')
  await click('Preview import')
  expect(view.text()).toContain('Local snapshot verified')
  await local.setValue('/new-snapshot')
  expect(buttons('Confirm import')).toHaveLength(0)
  await click('Preview import')
  await click('Confirm import')
  expect(calls).toHaveBeenCalledWith('import_github_candidate', {
    candidate: { source: github, snapshot: '/new-snapshot' }, expectedVersion: 'verified',
  })
  view.unmount()
})

it('only distributes an MCP template with a lossless current token after confirmation', async () => {
  const item = { ...skill, kind: 'Mcp', id: 'mcp', version: 'saved' }
  let unsupported: string[] = ['transport.sse']
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root: '/library', items: [item], distributions: [] }
    if (command === 'save_mcp_template') return item
    if (command === 'preview_mcp_template_distribution') return {
      template_version: 'saved', redacted_fragment: unsupported.length ? null : '[REDACTED]', target_token: 'safe-token',
      format: 'Toml', target_path: '/codex/config.toml', unsupported_fields: unsupported, server_name: 'template', transport: 'Stdio',
      required_env: [], required_headers: [],
    }
    if (command === 'distribute_mcp_template') return 'template-op'
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openLibrary()
  await click('New template')
  await view.get('input[aria-label="Command"]').setValue('node')
  await view.get('textarea[aria-label="Arguments"]').setValue('${FIXTURE_ENV}')
  await click('Save template')
  expect(calls).toHaveBeenCalledWith('save_mcp_template', {
    templateId: null, expectedVersion: null, template: {
      transport: 'Stdio', command: 'node', cwd: null, args: ['${FIXTURE_ENV}'], url: null, required_env: [], required_headers: [],
    },
  })
  await chooseSelectOption(view, 'Target instance', `${agent.name} · ${agent.root}`)
  await click('Preview template distribution')
  expect(view.get('[role="alert"]').text()).toContain('Lossy conversion blocked')
  expect(view.get('ul[aria-label="Unsupported fields on target"]').text()).toContain('transport.sse')
  expect(buttons('Confirm template distribution')).toHaveLength(0)
  unsupported = []
  await click('Preview template distribution')
  await click('Confirm template distribution')
  expect(calls).toHaveBeenCalledWith('distribute_mcp_template', {
    templateId: 'mcp', instanceId: 'codex', scope: 'User', templateVersion: 'saved', expectedToken: 'safe-token', confirm: true,
  })
  expect(view.get('[role="status"]').text()).toContain('template-op')
  view.unmount()
})

it('renders separate market and installed counts without offering native plugin actions', async () => {
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root: '/library', items: [], distributions: [] }
    if (command === 'plugin_native_capabilities') return {
      client: 'ClaudeCode', catalog_entries: 2, installed_entries: 1, version_evidence: 'InstallRecordOnly',
      install: 'UnsupportedOperation', update: 'UnsupportedOperation', uninstall: 'UnsupportedOperation', reason: '',
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openLibrary()
  await click('Plugin capabilities')
  await chooseSelectOption(view, 'Client', 'Claude Code')
  await click('Check capabilities')
  expect(calls).toHaveBeenCalledWith('plugin_native_capabilities', { client: 'ClaudeCode' })
  expect(view.findAll('dd').map(row => row.text()).slice(0, 2)).toEqual(['2', '1'])
  expect(view.findAll('dd').filter(row => row.text().includes('UnsupportedOperation'))).toHaveLength(3)
  expect(buttons('Install')).toHaveLength(0)
  view.unmount()
})


it('inspects a chosen skill and only registers its client root after explicit confirmation', async () => {
  const calls = vi.fn((command) => {
    if (command === 'list_library') return { root:'/library', items:[], distributions:[] }
    if (command === 'choose_directory') return '/client/skills/demo'
    if (command === 'inspect_import') return { kind:'Skill', client_root:'/client' }
    if (command === 'register_agent') return [agent]
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  await click('Choose folder',1)
  expect(calls).toHaveBeenCalledWith('inspect_import',{path:'/client/skills/demo'})
  await click('Register in place')
  expect(view.text()).toContain('Register and scan this entire client root')
  await view.findAll('form')[1].trigger('submit')
  expect(calls.mock.calls.map(([cmd])=>cmd)).not.toContain('register_agent')
  await click('Confirm root registration')
  expect(view.emitted('registered')).toEqual([[[agent]]])
  expect(calls).toHaveBeenCalledWith('register_agent',{client:'Codex',root:'/client'})
  expect(calls.mock.calls.map(([cmd])=>cmd)).not.toContain('import_resource')
  view.unmount()
})

it.each([
  ['Mark selected self-made','batch_set_authored','Authored','batch_set_authored'],
  ['Copy selected into library','batch_import_native',{ Imported:'copy-id' },'undo_import'],
  ['Enable selected','batch_set_binding_enabled',{ Operation:'operation' },'restore_backup'],
  ['Disable selected','batch_set_binding_enabled',{ Operation:'operation' },'restore_backup'],
] as const)('confirms and reverses a single successful %s', async (label,command,detail,undo) => {
  const calls = vi.fn((name,args) => {
    if (name === 'list_library') return { root:'/library', items:[skill], distributions:[], folders:[] }
    if (name === 'list_resources') return { items:[{ ids:['skill'] }], next:null }
    if (name === 'get_resource') return { summary:{id:'skill',name:'demo',path:'/demo'}, bindings:[{id:'binding',instance_id:'codex',target:'/demo/SKILL.md'}] }
    if (name === 'binding_version') return 'before'
    if (name === command) return [{status:'Succeeded',target_id:'skill',detail}]
    if (name === 'preview_restore') return { current_version:null,external_change:false }
    if (name === 'config_concurrency_token') return 'token'
    if (name === undo) return 'restored'
    throw Error(name + JSON.stringify(args))
  })
  mockIPC(calls)
  const {view,click} = await openLibrary()
  await click('Batch actions')
  await click('Load native Skills')
  await view.get('fieldset.detail-fields:last-of-type input[value="skill"]').setValue(true)
  await view.get('input[value="binding"]').setValue(true)
  await click(label)
  if (undo === 'restore_backup') {
    expect(calls).toHaveBeenCalledWith('binding_version',{bindingId:'binding'})
    expect(calls.mock.calls.map(([cmd])=>cmd)).not.toContain(command)
  }
  await click('Confirm batch')
  await click('Undo item')
  await click('Undo item')
  if (detail === 'Authored') expect(calls).toHaveBeenLastCalledWith('get_resource',{id:'skill'})
  if (undo === 'batch_set_authored') expect(calls).toHaveBeenCalledWith(undo,{targetIds:['skill'],authored:false})
  if (undo === 'undo_import') expect(calls).toHaveBeenCalledWith(undo,{id:'copy-id'})
  if (undo === 'restore_backup') expect(calls).toHaveBeenCalledWith(undo,{operationId:'operation',expectedCurrentVersion:'token',force:false})
  expect(view.text()).toContain('Undone')
  view.unmount()
})

it('previews and independently removes a managed MCP entry, then refreshes the library', async () => {
  const template = { ...skill, id: 'mcp', kind: 'Mcp', name: 'managed-server' }
  const other = { ...template, id: 'other', name: 'other-server' }
  const configured = { ...distribution, library_item_id: template.id, entry_path: '/codex/config.toml', status: 'Configured' }
  const otherDist = { ...configured, library_item_id: other.id, id: 'other-dist' }
  let rows = [configured, otherDist]
  let stale = true
  const calls = vi.fn((command, args) => {
    if (command === 'list_library') return { root: '/library', items: [template, other], distributions: rows }
    if (command === 'preview_remove_mcp_distribution') return { target_path: configured.entry_path, server_name: template.name, target_token: 'fixture-version' }
    if (command === 'remove_mcp_distribution') {
      if (stale) return Promise.reject('StalePreview')
      rows = rows.filter(row => row.id !== args.distributionId)
      return 'remove-op'
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  const remove = messages.en.libraryUi.remove
  await click(remove)
  expect(view.get('.confirm').text()).toContain(template.name)
  expect(view.get('.confirm').text()).toContain(configured.entry_path)
  expect(calls.mock.calls.some(([command]) => command === 'remove_mcp_distribution')).toBe(false)
  await click(remove, 1)
  expect(view.get('[role="alert"]').text()).toBe(messages.en.libraryNext.templateStale)
  stale = false
  await click(remove)
  await click(remove, 1)
  expect(calls).toHaveBeenCalledWith('remove_mcp_distribution', { distributionId: 'dist', expectedToken: 'fixture-version' })
  expect(view.text()).toContain('remove-op')
  expect(view.text()).not.toContain(configured.entry_path)
  expect(rows).toEqual([otherDist])
  view.unmount()
})

it('confirms the commit returned by the GitHub preview even when the default branch was requested', async () => {
  const source = { repo: 'https://github.com/example/repo', subpath: 'sample', commit: 'a'.repeat(40) }
  const next = { ...source, commit: 'b'.repeat(40) }
  let items: LibraryItem[] = []
  const calls = vi.fn((command, args) => {
    if (command === 'list_library') return { root: '/library', items, distributions: [] }
    if (command === 'preview_github_import') {
      expect(args.candidate.source.commit).toBe('')
      return { source, version: 'preview-token', kind: 'Skill', local_snapshot: false }
    }
    if (command === 'import_github_candidate') {
      const item = { ...skill, origin: JSON.stringify({ ...source, transport: 'GithubHttps' }) }
      items = [item]
      return item
    }
    if (command === 'preview_library_update') {
      expect(args.candidate.source.commit).toBe('')
      return { item_id: skill.id, current: source, target: next, before: 'before', after: 'after',
        changes: [{ Modified: 'SKILL.md' }], distributions: [], local_snapshot: false }
    }
    if (command === 'apply_library_update') {
      items = [{ ...skill, origin: JSON.stringify({ ...next, transport: 'GithubHttps' }) }]
      return 'github-operation'
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openLibrary()
  await click('Import from GitHub')
  await view.get('input[aria-label="GitHub HTTPS URL"]').setValue(source.repo)
  await view.get('input[aria-label="Repository subpath"]').setValue(source.subpath)
  await click('Preview import')
  expect(view.text()).toContain(source.commit)
  await click('Confirm import')
  expect(calls).toHaveBeenCalledWith('import_github_candidate', {
    candidate: { source, snapshot: null }, expectedVersion: 'preview-token',
  })
  await click('Preview update')
  await click('Preview update')
  expect(view.text()).toContain('SKILL.md')
  expect(view.text()).toContain(next.commit)
  await click('Confirm backup and update')
  expect(calls).toHaveBeenCalledWith('apply_library_update', expect.objectContaining({
    candidate: { source: next, snapshot: null }, confirm: true,
  }))
  expect(view.text()).toContain('github-operation')
  view.unmount()
})

it('previews a scoped native plugin action and reports the observed result only after confirmation', async () => {
  const target = { id: 'example@local', profile: null, version: null, state: 'Available', actions: ['Install'] }
  let targets = [target]
  const calls = vi.fn((command, args) => {
    if (command === 'list_library') return { root: '/library', items: [], distributions: [] }
    if (command === 'plugin_native_capabilities') {
      return { client: 'Codex', catalog_entries: 1, installed_entries: 0, version_evidence: 'ManifestAndCacheDirectory',
        install: 'RequiresCli', update: 'UnsupportedOperation', uninstall: 'UnsupportedOperation', reason: '' }
    }
    if (command === 'list_native_plugin_targets') return targets
    if (command === 'preview_native_plugin_action') {
      return { request: args.request, root: '/codex', target, token: 'verified-plan' }
    }
    if (command === 'apply_native_plugin_action') {
      targets = [{ ...target, state: 'Uncertain', actions: [] }]
      return { outcome: 'Failed', backup_id: 'plugin-fixture', exit_code: 1, after: 'Uncertain', index_refreshed: true }
    }
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click, buttons } = await openLibrary()
  await click('Plugin capabilities')
  await chooseSelectOption(view, 'Target instance', `${agent.name} · ${agent.root}`)
  await flushPromises()
  const executable = view.get('input[aria-label="Trusted native CLI .exe path"]')
  expect(buttons('Install · example@local')[0].attributes('disabled')).toBeDefined()
  await executable.setValue('C:/isolated/codex.exe')
  await click('Install · example@local')
  expect(view.get('.confirm').text()).toContain('example@local')
  expect(view.get('.confirm').text()).toContain('/codex')
  expect(calls.mock.calls.some(([command]) => command === 'apply_native_plugin_action')).toBe(false)
  await click('Confirm native operation')
  expect(calls).toHaveBeenCalledWith('apply_native_plugin_action', expect.objectContaining({ confirm: true }))
  expect(view.get('[role="status"]').text()).toContain('may have changed files')
  expect(view.get('[role="status"]').text()).toContain('plugin-fixture')
  expect(buttons('Install · example@local')).toHaveLength(0)
  view.unmount()
})
