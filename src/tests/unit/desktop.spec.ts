import ExtensionPanel from '../../features/extensions/ExtensionPanel.vue'
import {panelCatalog,catalogKey,type Catalog,type PanelRecord} from '../../features/extensions/panelCatalog'
import ExtensionCenter from '../../features/extensions/ExtensionCenter.vue'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { defineComponent, h, ref } from 'vue'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { createMemoryHistory, createRouter } from 'vue-router'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { emit } from '@tauri-apps/api/event'
import App from '../../app/App.vue'
import Settings from '../../features/settings/Settings.vue'
import Overview from '../../features/overview/Overview.vue'
import McpEditor from '../../features/resources/McpEditor.vue'
import Agents from '../../features/agents/Agents.vue'
import { useDesktop } from '../../app/desktop'
import { locateTarget } from '../../app/targets'
import type { DesktopState_Serialize, OverviewSummary_Serialize, SearchHit } from '../../generated/bindings'

const nativeWindow = vi.hoisted(() => ({
  label: 'main',
  isMaximized: vi.fn(async () => false),
  minimize: vi.fn(async () => {}),
  toggleMaximize: vi.fn(async () => {}),
  onCloseRequested: vi.fn(),
  destroy: vi.fn(async () => {}),
  close: vi.fn(async () => {}),
}))
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => nativeWindow }))

const state: DesktopState_Serialize = {
  extensions: [],
  collection_paused: false, autostart_enabled: null, autostart_supported: false, autostart_error: null,
  tray_ready: true, tray_reason: null, version: '0.1.0', app_data_dir: '/fixture',
  watcher_sources: ['/fixture/skills'], watcher_error: 'WatchPathMissing', refresh_error: null,
  scan_failure:null, usage_failed:false, library_error:null,
  last_scan_at: null, last_usage_refresh_at: null,
}
const summary: OverviewSummary_Serialize = {
  quotas: [{ instance_id: 'codex-1', account_id: null, status: 'Unavailable', state: { authorized: false, snapshot: null, status: 'Unavailable' } }],
  local_day: '2026-12-21', today: null, trend: [], resources: { skills: 1, plugins: 2, mcp: 3, managed: 4, abnormal: 0 },
  attention: [{ reason: 'WatcherError', target_kind: 'System', target_route: 'settings', target_id: null }],
}
const hit: SearchHit = {
  id: 'template', kind: 'Mcp', title: 'Fixture MCP', subtitle: '/fixture/template',
  target_kind: 'LibraryItem', target_route: 'mcp', target_id: 'template',
}
const empty = defineComponent(() => () => h('div'))
let wrapper: VueWrapper | undefined
let closeHandler: (event: {preventDefault: () => void}) => Promise<void>

beforeEach(() => {
  localStorage.setItem('ui.language', 'en')
  vi.stubGlobal('isTauri', true)
  nativeWindow.label = 'main'
  nativeWindow.onCloseRequested.mockImplementation(async handler => {
    closeHandler = handler
    return () => {}
  })
  Object.defineProperty(HTMLDialogElement.prototype, 'showModal', { configurable: true, value: vi.fn() })
  Object.defineProperty(Element.prototype, 'scrollIntoView', { configurable: true, value: vi.fn() })
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  clearMocks()
  localStorage.clear()
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

async function open(page = 'overview',catalog?:Catalog,hash?:string) {
  const pinia = createPinia()
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      {path:'/overview', name:'overview', component:Overview},
      {path:'/settings', name:'settings', component:Settings},
      {path:'/extensionCenter',name:'extensionCenter',component:ExtensionCenter},
      {path:'/extensionPanel',name:'extensionPanel',component:ExtensionPanel},
      {path:'/clients', name:'clients', component:Agents, props:{page:'clients'}},
      {path:'/projects', name:'projects', component:Agents, props:{page:'projects'}},
      ...['skills', 'mcp', 'plugins', 'instructions', 'analytics', 'monitor', 'sessions', 'history'].map(name => ({path:'/' + name, name, component:empty})),
    ],
  })
  await router.push({name:page,hash})
  const view = mount(App, { attachTo: document.body, global: { plugins: [pinia, router],provide: catalog?{[catalogKey as symbol]:catalog}:{} } })
  wrapper = view
  await flushPromises()
  const click = async (text: string) => {
    await view.findAll('button').find(button => button.text() === text)!.trigger('click')
    await flushPromises()
  }
  return { view, router, store: useDesktop(pinia), click }
}

it('shows unknown quota and absent usage honestly, then routes a system attention item', async () => {
  mockIPC(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return summary
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    throw Error(command)
  }, { shouldMockEvents: true })
  const { view, router, click } = await open()
  expect(view.text()).toContain('No subscription quotas to display yet.')
  expect(view.text()).toContain('Manage quota')
  expect(view.text()).toContain('No records')
  expect(view.find('article b').exists()).toBe(false)
  expect(view.text()).toContain('Resources with issues · 0')
  await click('Folder watcher error · System')
  expect(router.currentRoute.value.name).toBe('settings')
})

it('keeps the empty project registration field focused during background scans', async () => {
  mockIPC(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'list_agents' || command === 'list_projects') return []
    throw Error(command)
  }, { shouldMockEvents:true })
  const { view, store } = await open('projects')
  const root = view.get<HTMLInputElement>('form input')
  root.element.focus()
  await root.setValue('/fixture/project')
  store.resources++
  await flushPromises()
  expect(view.get('form input').element).toBe(root.element)
  expect(document.activeElement).toBe(root.element)
  expect(root.element.value).toBe('/fixture/project')
})

it('shows capabilities for discovered instances and reloads projects after registration', async () => {
  const project = { id:'p1', name:'Fixture project', root:'/fixture/project', proof:'Registered' }
  const clients = [
    { id:'codex-1', client:'Codex', name:'First', root:'/fixture/a', discovery:'Environment', capabilities:['ReadUserSkills'] },
    { id:'codex-2', client:'Codex', name:'Second', root:'/fixture/b', discovery:'Manual', capabilities:['ReadSkillControls'] },
  ]
  let projects: unknown[] = []
  const calls = vi.fn((command, args) => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_quotas') return summary.quotas
    if (command === 'set_tray_language') return null
    if (command === 'list_agents') return clients
    if (command === 'list_sessions') {
      expect(args.query).toMatchObject({ project_id:project.root, dimension:'Session', order_by_tokens:false, start_ms:-8_640_000_000_000_000, end_ms:8_640_000_000_000_000 })
      return [{ bucket:JSON.stringify(['codex-1','recent-session']), models:['example-model'], instance_id:'codex-1', end_ms:1767000000000,
        input_uncached:100, output_total:30, cache_read:20, cache_write:null }]
    }
    if (command === 'list_projects') return projects
    if (command === 'count_project_documents') {
      expect(args.projectId).toBe(project.id)
      return 3
    }
    if (command === 'list_inventory') {
      expect(args.query.scope).toEqual({ Project:project.id })
      return args.query.kind === 'Skill' ? { items:[{}, {}], next:2 } : { items:[], next:null }
    }
    if (command === 'register_project') {
      expect(args.root).toBe(project.root)
      projects = [project]
      return project
    }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, router } = await open('clients')
  expect(view.get('.entity-path').attributes('open')).toBeUndefined()
  expect(view.get('.entity-path').text()).toContain('Read user Skills')
  expect(view.get('.entity:nth-of-type(2) .entity-path').text()).toContain('Read Skill controls')
  await router.push('/projects')
  await flushPromises()
  await view.get('form input').setValue(project.root)
  await view.get('form').trigger('submit')
  await flushPromises()
  expect(calls.mock.calls.filter(([command]) => command === 'list_projects')).toHaveLength(2)
  expect(view.text()).toContain(project.name)
  expect(calls.mock.calls.filter(([command]) => command === 'list_sessions')).toHaveLength(0)
  const link = view.get('.project-name')
  expect(link.attributes('href')).toContain('workspace=p1')
  await link.trigger('click')
  await flushPromises()
  expect(view.get('#project-documents small').text()).toBe('3')
  expect(view.get('#project-skills small').text()).toBe('2+')
  expect(view.get('#project-mcp small').text()).toBe('0')
  expect(calls.mock.calls.filter(([command]) => command === 'list_sessions')).toHaveLength(1)
  const recent = router.resolve(view.get('.recent-session').attributes('href')!).query
  expect(recent).toMatchObject({ project:project.root, session:JSON.stringify(['codex-1','recent-session']), workspace:project.id, start:'', end:'', sort:'recent' })
  expect(view.get('.recent-session').text()).toContain('150 Token')
  expect(view.get('a[href*="tab=skills"]').attributes('href')).toContain('workspace=p1')
  expect(view.get('a[href*="tab=mcp"]').attributes('href')).toContain('workspace=p1')
})

it('syncs tray language, honors unsupported startup and updates pause and startup from desktop state', async () => {
  let current = state
  const calls = vi.fn((command, args) => {
    if (command === 'get_desktop_state') return current
    if (command === 'set_tray_language') return null
    if (command === 'set_collection_paused') return (current = { ...current, collection_paused: args.paused })
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'set_autostart') return (current = { ...current, autostart_enabled: args.enabled })
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#general')
  expect(calls).toHaveBeenCalledWith('set_tray_language', { language:'en' })
  expect(view.get('.startup [role=switch]').isVisible()).toBe(true)
  expect(view.get('.startup [role=switch]').attributes('disabled')).toBeDefined()
  await click('Collection and data')
  expect(view.text()).toContain('This run')
  expect(view.text()).toContain('Watched folder is missing')
  await click('Pause collection')
  expect(view.text()).toContain('Resume collection')
  current = { ...current, autostart_supported:true, autostart_enabled:false }
  await emit('desktop-state-changed', {})
  await flushPromises()
  await click('General')
  expect(view.get('.startup [role=switch]').isVisible()).toBe(true)
  view.get<HTMLButtonElement>('.startup [role=switch]').element.click()
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('set_autostart', { enabled:true })
  await click('简体中文')
  expect(calls).toHaveBeenCalledWith('set_tray_language', { language:'zh' })
})

it('restores the autostart switch when writing startup settings fails', async () => {
  const current = { ...state, autostart_supported: true, autostart_enabled: false }
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return current
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'set_autostart') throw 'StartupWrite'
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, store } = await open('settings',undefined,'#general')
  const toggle = view.get<HTMLButtonElement>('.startup [role=switch]')
  expect(toggle.isVisible()).toBe(true)
  expect(toggle.attributes('aria-checked')).toBe('false')
  toggle.element.click()
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('set_autostart', { enabled:true })
  expect(store.state?.autostart_enabled).toBe(false)
  expect(view.findAll('[role=alert]').map(alert => alert.text())).toContain('Could not change start-on-sign-in settings')
  expect(toggle.attributes('aria-checked')).toBe('false')
})

it('shows a startup tray language error on the overview and clears it on the next successful sync', async () => {
  const calls = vi.fn((command, args) => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return summary
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'set_tray_language') {
      if (args.language === 'en') throw 'TrayMenu'
      return null
    }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, router, click, store } = await open()
  expect(calls).toHaveBeenCalledWith('set_tray_language', { language:'en' })
  expect(view.get('footer [role=alert]').text()).toBe('Could not update the tray menu')
  await router.push('/settings#general')
  await flushPromises()
  await click('简体中文')
  expect(calls).toHaveBeenCalledWith('set_tray_language', { language:'zh' })
  expect(store.languageError).toBeUndefined()
  expect(view.find('footer [role=alert]').exists()).toBe(false)
})


it('renders the same summary in popover and closes through the popover capability', async () => {
  nativeWindow.label = 'popover'
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_tray_summary') return summary
    if (command === 'configure_panel') return false
    if (command === 'get_live_monitor') return {today:null,latest:null,sessions:[]}
    if (command === 'open_main_window') return null
    if (command === 'refresh_all') return null
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, click } = await open()
  expect(view.find('nav').exists()).toBe(false)
  expect(view.text()).toContain('No subscription quotas to display yet.')
  expect(view.text()).toContain('Manage quota')
  expect(view.text()).toContain('No records')
  expect(nativeWindow.onCloseRequested).not.toHaveBeenCalled()
  await click('Open main window')
  await click('Refresh')
  await click('Close')
  expect(calls).toHaveBeenCalledWith('open_main_window', { route:null })
  expect(calls).toHaveBeenCalledWith('refresh_all', {})
  expect(nativeWindow.close).toHaveBeenCalledOnce()
  expect(nativeWindow.destroy).not.toHaveBeenCalled()
})

it('requires an explicit grant and keeps overlay visibility separate from enabling', async () => {
  const ext = { id:'sample.clock', name:'时钟', name_en:'Clock', title:'显示时钟',title_en:'Show Clock',
    description:'桌面时钟', description_en:'A clock for your desktop.', icon:null, version:'1.0.0',activity:false,
    enabled:false, visible:false, failed:false }
  const actions: string[] = []
  mockIPC((cmd,args) => {
    if (cmd === 'get_desktop_state') return {...state, extensions:[{...ext}]}
    if (cmd === 'get_overview_summary') return summary
    if (cmd === 'set_tray_language') return null
    if (cmd === 'get_overview_quotas') return []
    if (cmd === 'list_agents' || cmd === 'global_search') return []
    if (cmd === 'manage_extension') {
      const { id,action } = args as { id:string,action:string }
      expect(id).toBe('sample.clock')
      actions.push(action)
      if (action === 'Enable') ext.enabled = true
      else if (action === 'Disable') { ext.enabled = false; ext.visible = false }
      else ext.visible = action === 'Show'
      return null
    }
    throw Error(cmd)
  },{shouldMockEvents:true})
  const { view,router,click } = await open()
  async function search() {
    window.dispatchEvent(new KeyboardEvent('keydown',{key:'k',ctrlKey:true,cancelable:true}))
    await flushPromises()
    const input = view.get('dialog [role=combobox]')
    await input.setValue('clock')
    await flushPromises()
    expect(view.findAll('[role=option]')).toHaveLength(1)
    expect(view.get('[role=option]').text()).toContain('Show Clock')
    expect(view.find('dialog [role=status]').exists()).toBe(false)
    await input.trigger('keydown',{ key:'Enter' })
    await flushPromises()
  }
  await search()
  expect(router.currentRoute.value.fullPath).toBe('/extensionCenter?entry=sample.clock')
  expect(actions).toEqual([])
  expect(view.get('#extensions').text()).not.toContain("today's token count")
  expect(view.get('#extensions').text()).toContain('No activity-summary access')
  await click('Enable and show')
  expect(actions).toEqual(['Enable','Show'])
  await click('Hide')
  expect(view.get('#extensions').text()).toContain('Hidden')
  await search()
  await click('Disable')
  expect(actions).toEqual(['Enable','Show','Hide','Show','Disable'])
  expect(view.get('#extensions').text()).toContain('Disabled')
})

it('uses Ctrl+K and keyboard results to resolve managed targets through the library', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return summary
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'global_search') return [{ ...hit, id:'missing', title:'Missing', target_id:'gone' }, hit]
    if (command === 'list_library') return { items:[{ id:'template' }], distributions:[{id:'link',library_item_id:'template'}] }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, router } = await open()
  window.dispatchEvent(new KeyboardEvent('keydown', { key:'k', ctrlKey:true, cancelable:true }))
  await flushPromises()
  const input = view.get('[role=combobox]')
  await input.setValue('MCP')
  await flushPromises()
  await input.trigger('keydown', { key:'Enter' })
  await flushPromises()
  expect(view.text()).toContain('This target is no longer available.')
  await input.trigger('keydown', { key:'ArrowDown' })
  await input.trigger('keydown', { key:'Enter' })
  await flushPromises()
  expect(calls).toHaveBeenCalledWith('global_search', { query:'MCP', limit:20 })
  expect(router.currentRoute.value).toMatchObject({ name:'skills', query:{ library:'template' } })
  expect(view.find('dialog').exists()).toBe(false)
  await locateTarget(router, { target_kind:'Distribution', target_route:'mcp', target_id:'link' })
  expect(router.currentRoute.value.query).toEqual({ library:'template', distribution:'link' })
})

it('uses current scan state after recovery and keeps unrelated failures visible', async () => {
  const snapshot: DesktopState_Serialize = { ...state, watcher_error:null, refresh_error:'Scan',
    scan_failure:{kind:'InvalidRoot',context:'Codex fixture'}, usage_failed:true }
  mockIPC(command => {
    if (command === 'get_desktop_state') return { ...snapshot }
    if (command === 'get_overview_summary') return summary
    if (command === 'set_tray_language') return
    if (command === 'get_overview_quotas' || command === 'list_agents') return []
    if (command === 'refresh_all') return
    throw Error(command)
  }, {shouldMockEvents:true})
  const { view } = await open()
  await emit('scan-progress', { task_id:1, stage:'done', progress:100, done:true, error:'Scan' })
  await flushPromises()
  const panel = view.get('#collection-details')
  expect(panel.text()).toContain('Codex fixture')
  expect(panel.text()).toContain('Not yet this run')
  expect(panel.text()).not.toContain('Collection active')
  snapshot.scan_failure = null
  snapshot.refresh_error = 'Usage'
  snapshot.last_scan_at = 1798272000000
  await emit('desktop-state-changed', {})
  await flushPromises()
  expect(panel.text()).not.toContain('Codex fixture')
  expect(view.get('.activity-toggle').text()).toContain('Usage refresh failed')
  expect(panel.findAll('time')).toHaveLength(1)
  view.unmount()
})

it('routes caption actions to the main window and keeps status issues visible', async () => {
  mockIPC(command => {
    if (command === 'get_desktop_state') return {...state,collection_paused:true,watcher_error:null}
    if (command === 'get_overview_summary') return summary
    if (command === 'set_tray_language') return
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    throw Error(command)
  }, {shouldMockEvents:true})
  const { view, store } = await open()
  const [minimize, maximize, close] = view.findAll('.window-actions button')
  await minimize.trigger('click')
  expect(nativeWindow.minimize).toHaveBeenCalledOnce()
  await maximize.trigger('click')
  expect(nativeWindow.toggleMaximize).toHaveBeenCalledOnce()
  nativeWindow.isMaximized.mockResolvedValueOnce(true)
  window.dispatchEvent(new Event('resize'))
  await flushPromises()
  expect(maximize.attributes('aria-label')).toBe('Restore window')
  await close.trigger('click')
  expect(nativeWindow.close).toHaveBeenCalledOnce()
  expect(nativeWindow.destroy).not.toHaveBeenCalled()
  expect(view.get('.activity-toggle').text()).toContain('Collection paused')
  await emit('scan-progress', { task_id:1, stage:'library', progress:30, done:false, error:null })
  await flushPromises()
  expect(view.get('.activity-toggle').text()).toContain('Checking managed library')
  expect(view.get('footer progress').attributes('value')).toBe('30')
  store.state!.refresh_error = 'WatchIo'
  await flushPromises()
  expect(view.get('.activity-toggle [role=alert]').text()).toContain('Could not access a watched folder')
  store.stateError = true
  await flushPromises()
  expect(view.get('#collection-details h2').text()).not.toContain('Collection paused')
  expect(view.get('#collection-details h2').text()).not.toContain('Checking managed library')
})

it('routes data events by scope and keeps the main window and draft when close is cancelled', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return summary
    if (command === 'get_usage_summary') return summary.trend
    if (command === 'get_overview_quotas') return summary.quotas
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, router, store } = await open()
  for (const [event, payload, expected] of [
    ['resources-changed', { source:'library' }, 'get_overview_summary'],
    ['usage-updated', { source:'watcher', range_start:null, range_end:null,records_changed:true,quota_changed:false }, 'get_usage_summary'],
    ['usage-updated', { source:'watcher', range_start:null, range_end:null,records_changed:false,quota_changed:true }, 'get_overview_quotas'],
    ['quota-updated', { instance_id:'codex-1', snapshot_at:null, status:'Unavailable' }, 'get_overview_quotas'],
    ['desktop-state-changed', {}, 'get_desktop_state'],
  ] as const) {
    const before = calls.mock.calls.length
    await emit(event, payload)
    await flushPromises()
    expect(calls.mock.calls.slice(before).map(([command]) => command)).toEqual([expected])
  }
  expect(calls.mock.calls.filter(([command]) => command === 'get_desktop_state')).toHaveLength(2)
  await emit('scan-progress', { task_id:1, stage:'library', progress:0, done:false, error:null })
  await flushPromises()
  expect(view.text()).toContain('Checking managed library')
  await emit('desktop-action', { route:'settings' })
  await flushPromises()
  expect(router.currentRoute.value.name).toBe('settings')
  const draft = vi.fn(() => true)
  store.guards.add(draft)
  const confirm = vi.spyOn(window, 'confirm').mockReturnValueOnce(false).mockReturnValueOnce(true)
  const preventDefault = vi.fn()
  await closeHandler({ preventDefault })
  expect(draft).toHaveBeenCalled()
  expect(confirm).toHaveBeenCalled()
  expect(nativeWindow.destroy).not.toHaveBeenCalled()
  expect(store.guards.has(draft)).toBe(true)
  await closeHandler({ preventDefault })
  expect(preventDefault).toHaveBeenCalledTimes(2)
  expect(nativeWindow.destroy).toHaveBeenCalledOnce()
})



it('registers the MCP editor draft until the editor unmounts', async () => {
  mockIPC(command => {
    if (command === 'read_mcp_config_meta') return { format:'Toml', token:'fixture' }
    throw Error(command)
  })
  const pinia = createPinia()
  const editor = mount(McpEditor, {
    props: { bindingId:'local-mcp', target:'/fixture/config.toml' },
    global: { plugins:[pinia] },
  })
  wrapper = editor
  await flushPromises()
  const store = useDesktop(pinia)
  const confirm = vi.spyOn(window, 'confirm').mockReturnValue(false)
  expect(store.confirmClose('Discard?')).toBe(true)
  await editor.get('textarea').setValue('[mcp_servers.fixture]')
  expect(store.confirmClose('Discard?')).toBe(false)
  expect(confirm).toHaveBeenCalledOnce()
  expect(editor.get('textarea').element.value).toBe('[mcp_servers.fixture]')
  editor.unmount()
  wrapper = undefined
  expect(store.confirmClose('Discard?')).toBe(true)
})

it('uses binding, skill resource, client and project IDs with their matching lookup commands', async () => {
  const calls = vi.fn((command, args) => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return summary
    if (command === 'set_tray_language') return null
    if (command === 'get_inventory_entry') return { entry:{ scope:{ Project:{ id:'project' } } } }
    if (command === 'get_resource') return { summary:{ id:args.id }, bindings:[] }
    if (command === 'list_agents') return [{ id:'client', client:'Codex', name:'Fixture', root:'/fixture', capabilities:[], discovery:'Manual' }]
    if (command === 'list_projects') return [{ id:'project', name:'Fixture', root:'/fixture/project', proof:'Registered' }]
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { router } = await open()
  expect(await locateTarget(router, { target_kind:'EntryBinding', target_route:'skills', target_id:'entry' })).toBe(true)
  expect(router.currentRoute.value.query).toEqual({ binding:'entry', project:'project' })
  expect(calls).toHaveBeenCalledWith('get_inventory_entry', { bindingId:'entry' })
  expect(await locateTarget(router, { target_kind:'SkillResource', target_route:'skills', target_id:'skill' })).toBe(true)
  expect(router.currentRoute.value.query).toEqual({ target:'skill' })
  expect(calls).toHaveBeenCalledWith('get_resource', { id:'skill' })
  expect(await locateTarget(router, { target_kind:'Client', target_route:'clients', target_id:'client' })).toBe(true)
  expect(router.currentRoute.value.query).toEqual({ target:'client' })
  expect(await locateTarget(router, { target_kind:'Project', target_route:'projects', target_id:'project' })).toBe(true)
  expect(router.currentRoute.value.query).toEqual({ target:'project' })
  expect(await locateTarget(router, { target_kind:'Project', target_route:'projects', target_id:'gone' })).toBe(false)
  await flushPromises()
})

it('requires update verification before confirmation and sends the verified revision', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'check_app_update') return { Available: { current:'0.1.0', version:'0.2.0' } }
    if (command === 'preview_app_update') return { version:'0.2.0', sha256:'fixture-digest', bytes:101, revision:'verified-r1', fixture:null }
    if (command === 'confirm_app_update') return { version:'0.2.0', file:'staged-fixture.bin', replacement:null }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#version')
  expect(view.get('#version').isVisible()).toBe(true)
  await click('Check for updates')
  expect(view.text()).toContain('has a verified manifest')
  expect(view.text()).not.toContain('Confirm and stage update')
  expect(view.text()).not.toContain('Signature and payload digest verified')
  await click('Preview and verify')
  expect(view.text()).toContain('Signature and payload digest verified')
  expect(view.text()).toContain('fixture-digest')
  expect(view.text()).toContain('verified-r1')
  await click('Confirm and stage update')
  expect(calls.mock.calls.filter(([command]) => command.includes('app_update'))).toEqual([
    ['check_app_update', {}], ['preview_app_update', {}], ['confirm_app_update', { revision:'verified-r1' }],
  ])
  expect(view.text()).toContain('verified and staged for installation')
  expect(view.text()).toContain('staged-fixture.bin')
})

it('shows offline, current, update source failures and signature rejection', async () => {
  let result: unknown = { Offline: { current:'0.1.0' } }
  let failure: string | undefined
  mockIPC(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'check_app_update') {
      if (failure) throw failure
      return result
    }
    if (command === 'preview_app_update') throw 'InvalidSignature'
    throw Error(command)
  }, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#version')
  expect(view.get('#version').isVisible()).toBe(true)
  await click('Check for updates')
  expect(view.text()).toContain('Offline. The update source is unavailable.')
  result = { Current: { current:'0.1.0' } }
  await click('Check for updates')
  expect(view.text()).toContain('The verified update source has no newer version.')
  failure = 'SourceIo'
  await click('Check for updates')
  expect(view.text()).toContain('Could not read the update source.')
  failure = 'SourceTooLarge'
  await click('Check for updates')
  expect(view.text()).toContain('exceeds the size limit')
  failure = undefined
  result = { Available: { current:'0.1.0', version:'0.2.0' } }
  await click('Check for updates')
  await click('Preview and verify')
  expect(view.text()).toContain('Update rejected because the signature is invalid.')
  expect(view.text()).not.toContain('Confirm and stage update')
  expect(view.text()).not.toContain('verified and staged')
})


it('shows the isolated replacement target before confirmation and identifies the backup on an uncertain result', async () => {
  let fail = true
  mockIPC((command, args) => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'check_app_update') return { Available: { current:'0.1.0', version:'0.2.0' } }
    if (command === 'preview_app_update') return {
      version:'0.2.0', sha256:'new-digest', bytes:101, revision:'target-revision',
      fixture:{ layout:'Portable', target:'portable/AgentDeck.exe', previous_sha256:'existing-digest' },
    }
    if (command === 'confirm_app_update') {
      expect(args).toEqual({revision:'target-revision'})
      if (fail) throw { FixtureRecoveryRequired: { backup:'portable/before-update-a.bin' } }
      return {
        version:'0.2.0', file:'staged-fixture.bin',
        replacement:{ target:'portable/AgentDeck.exe', backup:'portable/before-update-b.bin' },
      }
    }
    throw Error(command)
  }, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#version')
  const section = () => view.get('section[aria-labelledby="app-update-heading"]')
  expect(view.get('#version').isVisible()).toBe(true)
  await click('Check for updates')
  await click('Preview and verify')
  expect(section().text()).toContain('portable/AgentDeck.exe')
  expect(section().text()).toContain('existing-digest')
  expect(section().text()).not.toContain('Confirm and stage update')
  await click('Confirm test file replacement')
  expect(section().get('[role=alert]').text()).toContain('portable/before-update-a.bin')
  expect(section().text()).not.toContain('replaced and verified')
  fail = false
  await click('Preview and verify')
  await click('Confirm test file replacement')
  expect(section().text()).toContain('replaced and verified')
  expect(section().text()).toContain('portable/before-update-b.bin')
})

it('separates exported files from informational counts and saves the JSON returned by IPC', async () => {
  const content = [{id:'one',name:'Fixture skill',kind:'Skill',action:'Included',files:[{path:'SKILL.md',bytes:12,sha256:'fixture'}]}]
  const json = '{"fixture":true}'
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'export_data_package') return {json,content,settings:{theme:'system',language:'en'},preference_count:5,summary:{library_items:42,sessions:91}}
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#packages')
  expect(view.get('#packages').isVisible()).toBe(true)
  await click('Preview export')
  expect(calls).toHaveBeenCalledWith('export_data_package', { settings:{theme:'system',language:'en'} })
  expect(view.text()).toContain('Files included in the package')
  expect(view.text()).toContain('Fixture skill · Skill · Included')
  expect(view.text()).toContain('SKILL.md')
  expect(view.text()).toContain('Informational counts only')
  expect(view.text()).toContain('Library items: 42 · Sessions: 91')
  const objectUrl = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:fixture-package')
  const revoke = vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {})
  const submit = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {})
  try {
    await click('Save JSON')
    const blob = objectUrl.mock.calls[0][0] as Blob
    expect(await blob.text()).toBe(json)
    expect((submit.mock.contexts[0] as HTMLAnchorElement).download).toBe('agentdeck-data.json')
    await vi.waitFor(() => expect(revoke).toHaveBeenCalledWith('blob:fixture-package'))
  } finally {
    objectUrl.mockRestore()
    revoke.mockRestore()
    submit.mockRestore()
  }
})

it('re-previews stale imports and applies settings only after confirmation of the new revision', async () => {
  const settings = { theme:'dark',language:'zh' }
  const json = '{"fixture":true}'
  let previews = 0
  const calls = vi.fn((command, args) => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'preview_data_import') return {
      revision:'r'+ ++previews, settings, settings_changed:true, added:1, overwritten:2, unchanged:3, unmatched:4,
      credentials_require_rebinding:true, summary:{library_items:90,sessions:100},
      content:[{id:'added',name:'Fixture plugin',kind:'Plugin',action:'Add',files:[{path:'plugin.json'}]}],
    }
    if (command === 'confirm_data_import') {
      if (args.revision === 'r1') throw 'PreviewChanged'
      return { settings, restored:1, written:3, backup_file:"before-import-fixture.json", credentials_require_rebinding:true }
    }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#packages')
  expect(view.get('#packages').isVisible()).toBe(true)
  const input = view.get('input[type=file]')
  Object.defineProperty(input.element,'files',{value:[new File([json],'fixture.json')]})
  await input.trigger('change')
  await flushPromises()
  expect(view.text()).toContain('Fixture plugin · Plugin · Add')
  expect(view.text()).toContain('Informational counts only')
  expect(view.text()).toContain('Preferences to overwrite')
  expect(view.text()).toContain('Reconnect credentials after importing.')
  expect(localStorage.getItem('ui.language')).toBe('en')
  await click('Confirm import')
  expect(view.text()).toContain('Data changed. Review the new preview and confirm again.')
  expect(localStorage.getItem('ui.language')).toBe('en')
  expect(previews).toBe(2)
  await click('Confirm import')
  expect(calls.mock.calls.filter(([command]) => command.endsWith('_data_import'))).toEqual([
    ['preview_data_import',{json,current:{theme:'system',language:'en'}}],
    ['confirm_data_import',{json,current:{theme:'system',language:'en'},revision:'r1'}],
    ['preview_data_import',{json,current:{theme:'system',language:'en'}}],
    ['confirm_data_import',{json,current:{theme:'system',language:'en'},revision:'r2'}],
  ])
  expect(localStorage.getItem('ui.language')).toBe('zh')
  expect(localStorage.getItem('ui.theme')).toBe('dark')
  expect(view.text()).toContain('已导入 1 个库项，写入 3 项资源偏好。')
  expect(view.text()).toContain('before-import-fixture.json')
  expect(view.text()).toContain('请重新绑定凭据。')
})

it('shows actionable managed library errors in data package export and import', async () => {
  mockIPC(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'export_data_package' || command === 'preview_data_import') throw 'LibraryIo'
    throw Error(command)
  }, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#packages')
  expect(view.get('#packages').isVisible()).toBe(true)
  await click('Preview export')
  const input = view.get('input[type=file]')
  Object.defineProperty(input.element,'files',{value:[new File(['{}'],'fixture.json')]})
  await input.trigger('change')
  await flushPromises()
  expect(view.findAll('[role=alert]').filter(alert => alert.text().includes('Check folder access and file permissions.'))).toHaveLength(2)
  expect(view.text()).not.toContain('Save JSON')
  expect(view.text()).not.toContain('Confirm import')
})


it('collapses navigation and shows a single quota placeholder without leaking instance paths', async () => {
  mockIPC(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return {
      ...summary, quotas:['codex','claude-code'].map(id => ({...summary.quotas[0],instance_id:id + ':/private-folder'})),
    }
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    throw Error(command)
  }, {shouldMockEvents:true})
  const {view} = await open()
  expect(view.text()).not.toContain('private-folder')
  expect(view.text().split('No subscription quotas to display yet.')).toHaveLength(2)
  await view.get('.rail-toggle').trigger('click')
  expect(view.get('.shell').classes()).toContain('compact')
  expect(localStorage.getItem('ui.rail')).toBe('compact')
  await view.get('.rail-toggle').trigger('click')
  expect(view.get('.shell').classes()).not.toContain('compact')
})


it('rejects malformed UTF-8 before sending a data package to IPC', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view } = await open('settings',undefined,'#packages')
  expect(view.get('#packages').isVisible()).toBe(true)
  const input = view.get('input[type=file]')
  const invalid = new Uint8Array([0x7b, 0xc3, 0x28, 0x7d])
  Object.defineProperty(input.element,'files',{value:[new File([invalid],'fixture.json')]})
  await input.trigger('change')
  await flushPromises()
  expect(view.get('#packages [role=alert]').text()).toContain('Could not read the selected file as UTF-8')
  expect(calls.mock.calls.some(([command]) => command === 'preview_data_import')).toBe(false)
})

it('distinguishes a pending installer from a completed replacement', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'check_app_update') return { Available: { current:'0.1.0', version:'0.2.0' } }
    if (command === 'preview_app_update') return { version:'0.2.0', sha256:'hash', bytes:101, revision:'r2', fixture:null, installer:true }
    if (command === 'confirm_app_update') return { version:'0.2.0', file:'AgentDeck-update-fixture.exe', replacement:null, installer_started:true }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#version')
  expect(view.get('#version').isVisible()).toBe(true)
  await click('Check for updates')
  await click('Preview and verify')
  expect(view.text()).toContain('backs up and replaces')
  expect(calls.mock.calls.some(([key]) => key === 'confirm_app_update')).toBe(false)
  await click('Install and restart after exit')
  expect(view.text()).toContain('Installation is pending')
  expect(calls).toHaveBeenCalledWith('confirm_app_update', { revision:'r2' })
})

it('exports preferences without accessing library content only when selected', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    if (command === 'export_preferences_package') return { json:'{}', content:[], settings:{theme:'system',language:'en'}, preference_count:2,summary:{library_items:3,sessions:9} }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents: true })
  const { view, click } = await open('settings',undefined,'#packages')
  expect(view.get('#packages').isVisible()).toBe(true)
  await click('Export settings, preferences and counts only')
  expect(calls.mock.calls.some(([key]) => key === 'export_data_package')).toBe(false)
  expect(view.text()).toContain('Library items omitted: 3')
})

it.each([
  [true, 'Expired', false, 1],
  [false, 'Expired', false, 0],
  [true, 'Expired', true, 0],
  [true, 'Available', false, 0],
] as const)('queries Antigravity on entry only for a visible authorized expired snapshot (%s, %s, %s)', async (authorized, status, hidden, expected) => {
  if (hidden) localStorage.setItem('ui.overview.quotas', JSON.stringify({ mode:'custom', items:[] }))
  let calls = 0
  const snapshot = {source:'Official', fetched_at_ms:Date.now()-1000, expires_at_ms:Date.now()+(status==='Expired'?-1:60000),
    windows:[{model_group:'Gemini Models', period_ms:18000000, used_ratio:.1, reset_at_ms:null}]}
  const quotas = [{instance_id:'antigravity',account_id:null,status,state:{status,authorized,snapshot}}]
  mockIPC((command, args) => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return {...summary,quotas}
    if (command === 'get_overview_quotas') return quotas
    if (command === 'set_tray_language') return null
    if (command === 'list_agents') return []
    if (command === 'refresh_quota') {
      expect(args).toEqual({instanceId:'antigravity',accountId:null})
      calls++
      return Promise.reject('ProviderUnavailable')
    }
    throw Error(command)
  }, {shouldMockEvents:true})
  const {view,store}=await open()
  store.quota++
  await flushPromises()
  expect(calls).toBe(expected)
  if (expected) expect(view.text()).toContain('Antigravity quota unavailable')
})

it('puts measured quota first, keeps exact UTC detail and never draws an unknown window as zero', async () => {
  const snapshot = { source:'Local', fetched_at_ms:1700000000000, expires_at_ms:1700001000000,
    windows:[
      { period_ms:18000000, used_ratio:0.36, reset_at_ms:1700001000000 },
      { period_ms:604800000, used_ratio:null, reset_at_ms:null },
    ] }
  mockIPC(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'get_overview_summary') return { ...summary, quotas:[...summary.quotas,
      { instance_id:'codex:/demo/.codex', account_id:null, status:'Expired', state:{ status:'Expired', snapshot, authorized:false } }] }
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas') return []
    if (command === 'list_agents') return []
    throw Error(command)
  }, { shouldMockEvents:true })
  const { view } = await open()
  const row = view.get('.quota-row')
  expect(row.text()).toContain('Expired')
  expect(row.get('.window').text()).toContain('36%')
  expect(row.findAll('.meter')).toHaveLength(1)
  expect(row.get('details summary').text()).toContain('Account unverified')
  expect(row.get('details').text()).toContain('2023-11-14T22:13:20.000Z')
  expect(row.get('time').attributes('datetime')).toBe('2023-11-14T22:30:00.000Z')
  view.unmount()
})


it('client quota snapshots react to scoped events without reading the full overview, and unregister confirms the exact instance', async () => {
  const client = { id:'codex-1', client:'Codex', name:'Work Codex', root:'/fixture/work', discovery:'Manual', capabilities:['ReadUserSkills'] }
  let used = .76
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'list_agents') return [client]
    if (command === 'get_overview_quotas') return [{
      instance_id:client.id, account_id:'work', status:'Available',
      state:{ authorized:false, status:'Available', snapshot:{ source:'Local', fetched_at_ms:Date.now(), expires_at_ms:null,
        windows:[{ period_ms:18000000, used_ratio:used, reset_at_ms:null },{ period_ms:604800000, used_ratio:.42, reset_at_ms:null }] } },
    }]
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents:true })
  const { view } = await open('clients')
  expect(view.get('.quota-block').text()).toContain('76%')
  used = .23
  await emit('quota-updated', { instance_id:client.id, status:'Available', snapshot_at:Date.now() })
  await flushPromises()
  expect(view.get('.quota-block').text()).toContain('23%')
  expect(view.get('.quota-block').text()).not.toContain('76%')
  used = .32
  await emit('usage-updated', { source:client.id, records_changed:false, quota_changed:true, range_start:null, range_end:null })
  await flushPromises()
  expect(view.get('.quota-block').text()).toContain('32%')
  expect(calls.mock.calls.some(([command]) => command === 'get_overview_summary')).toBe(false)
  expect(view.get('.quota-block').text()).toContain('42%')
  expect(view.get('.quota-block').text()).toContain('work')
  const actions = view.get('.client-actions')
  expect(actions.findAll('a').map(link => link.attributes('href'))).toEqual([
    expect.stringContaining('agent=codex-1'), expect.stringContaining('agent=codex-1'),
  ])
  await actions.get('.project-menu button').trigger('click')
  await flushPromises()
  expect(view.get('.remove code').text()).toBe(client.root)
  expect(document.activeElement).toBe(view.get('.remove .cancel').element)
  await view.get('.remove .cancel').trigger('click')
  await flushPromises()
  expect(document.activeElement).toBe(actions.get('.project-menu summary').element)
  expect(calls.mock.calls.some(([command]) => command === 'unregister')).toBe(false)
})

it('navigates a synthetic registered panel through center, sidebar and Ctrl+K after unpin; restores focus after revocation',async()=>{
  mockIPC(cmd=>{
    if(cmd==='get_desktop_state')return state
    if(cmd==='set_tray_language')return null
    if(cmd==='global_search'||cmd==='list_agents')return []
    throw Error(cmd)
  },{shouldMockEvents:true})
  const entry:PanelRecord={id:'fixture.reader',digest:'known',granted:null,title:{zh:'阅读台',en:'Offline Reader'},description:{zh:'测试',en:'Synthetic'},retained:{zh:'无',en:'None'},domains:[],version:'1.0'}
  const records=ref<PanelRecord[]>([entry]),close=vi.fn()
  const catalog=panelCatalog({records,grant:async()=>{records.value=[{...entry,granted:'known'}]},revoke:async()=>{records.value=[entry]},open:async()=>close},localStorage)
  const {view,router,click}=await open('extensionCenter',catalog)
  expect(view.find('nav a[aria-label="Offline Reader"]').exists()).toBe(false)
  await view.get('[id="extension-'+entry.id+'"]').trigger('click');await flushPromises()
  await click('Enable…');await click('Enable and open');expect(router.currentRoute.value.name).toBe('extensionPanel')
  expect(view.get('nav a[aria-label="Offline Reader"]').attributes('aria-current')).toBe('page')
  await router.push({name:'extensionCenter'});await flushPromises();expect(close).toHaveBeenCalledOnce()
  await view.get('[id="extension-'+entry.id+'"]').trigger('click');await flushPromises()
  await click('Unpin');expect(view.find('nav a[aria-label="Offline Reader"]').exists()).toBe(false)
  window.dispatchEvent(new KeyboardEvent('keydown',{ctrlKey:true,key:'k'}));await flushPromises()
  await view.get('[role=combobox]').setValue('Offline Reader');await flushPromises()
  await view.get('[role=option]').trigger('click');await flushPromises()
  expect(router.currentRoute.value).toMatchObject({name:'extensionPanel',query:{panel:entry.id}})
  records.value=[{...entry,digest:'updated',granted:'known'}];await flushPromises()
  expect(router.currentRoute.value).toMatchObject({name:'extensionCenter',query:{entry:entry.id,panelStatus:'unavailable'}})
  expect(view.text()).toContain('review permissions again');expect(document.activeElement?.id).toBe('extension-'+entry.id)
})

it('keeps a verified update draft across settings categories and guards leaving the page', async () => {
  const calls = vi.fn(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas' || command === 'list_agents') return []
    if (command === 'check_app_update') return { Available:{current:'0.1.0',version:'0.2.0'} }
    if (command === 'preview_app_update') return { version:'0.2.0',sha256:'fixture',bytes:101,revision:'pinned',fixture:null }
    throw Error(command)
  })
  mockIPC(calls, { shouldMockEvents:true })
  const { view, router, click } = await open('settings',undefined,'#about')
  expect(view.get('#version').isVisible()).toBe(true)
  expect(view.get('#general').isVisible()).toBe(false)
  await click('Check for updates')
  await click('Preview and verify')
  const confirm = vi.spyOn(window,'confirm').mockReturnValue(false)
  try {
    await click('General')
    expect(confirm).not.toHaveBeenCalled()
    expect(view.get('#general').isVisible()).toBe(true)
    expect(view.get('#version').isVisible()).toBe(false)
    await router.push('/overview')
    expect(confirm).toHaveBeenCalledOnce()
    expect(router.currentRoute.value.name).toBe('settings')
    await click('About')
    expect(view.get('#version').isVisible()).toBe(true)
    expect(view.get('#version').text()).toContain('pinned')
    expect(calls.mock.calls.some(([command]) => command === 'confirm_app_update')).toBe(false)
  } finally { confirm.mockRestore() }
})

it('copies the actual feedback URL without navigating or using native IPC', async () => {
  mockIPC(command => {
    if (command === 'get_desktop_state') return state
    if (command === 'set_tray_language') return null
    if (command === 'get_overview_quotas' || command === 'list_agents') return []
    throw Error(command)
  }, { shouldMockEvents:true })
  const { view, router } = await open('settings',undefined,'#version')
  const writeText = vi.fn(async (_url:string) => {})
  const oldClipboard = Object.getOwnPropertyDescriptor(navigator,'clipboard')
  Object.defineProperty(navigator,'clipboard',{ configurable:true,value:{writeText} })
  try {
    const link = view.get('button[aria-label="Copy link: Report an issue"]')
    expect(link.isVisible()).toBe(true)
    const address = link.element.closest('.setting-row')!.querySelector('details')!
    expect(address.open).toBe(false)
    await link.trigger('click')
    await flushPromises()
    expect(writeText).toHaveBeenCalledWith('https://github.com/James-FS/AgentDeck/issues')
    expect(view.get('#version').text()).toContain('Copied')
    expect(router.currentRoute.value.hash).toBe('#version')
    writeText.mockRejectedValueOnce(new Error('denied'))
    await link.trigger('click')
    await flushPromises()
    expect(view.get('#version [role=alert]').text()).toContain('Select the address')
    expect(address.open).toBe(true)
    expect(address.querySelector('code')?.textContent).toBe('https://github.com/James-FS/AgentDeck/issues')
  } finally {
    if (oldClipboard) Object.defineProperty(navigator,'clipboard',oldClipboard)
    else Reflect.deleteProperty(navigator,'clipboard')
  }
})
