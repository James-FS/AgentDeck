import { afterEach, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import History from '../../features/history/History.vue'
import type { Error_Serialize, JournalEntry, Preview_Serialize } from '../../generated/bindings'

afterEach(() => {
  clearMocks()
  vi.unstubAllGlobals()
  localStorage.clear()
})

const operation = (id: string, availability: JournalEntry['availability'] = 'Available'): JournalEntry => ({
  id, target: 'target:' + id, created: '2026-12-24T12:00:00Z', action: 'save', availability,
  before_version: 'digest-before-hidden', after_version: 'digest-after-hidden',
})

const preview: Preview_Serialize = {
  current_version: 'opaque-version', external_change: false, redacted: false, changed_lines: 2,
  changes: [{ left_line: 2, right_line: 3, removed: 'disk\r\n', added: 'backup\n' }],
}

async function openHistory(desktop = true) {
  vi.stubGlobal('isTauri', desktop)
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} })
  localStorage.setItem('ui.language', 'en')
  const view = mount(History, { props: { page: 'history' }, global: { plugins: [createPinia()] } })
  await flushPromises()
  const button = (label: string) => view.findAll('button').find(item => item.text() === label)!
  const click = async (label: string) => {
    await button(label).trigger('click')
    await flushPromises()
  }
  return { view, button, click }
}

it('shows desktop guidance without invoking IPC in a browser', async () => {
  const calls = vi.fn()
  mockIPC(calls)
  const { view } = await openHistory(false)
  expect(view.text()).toContain('Open the desktop app to view activity.')
  expect(calls).not.toHaveBeenCalled()
  view.unmount()
})

it('pages by 50, filters by target, refreshes, and explains unavailable backups', async () => {
  const entries = Array.from({ length: 50 }, (_, i) => operation(String(i)))
  const rest = [operation('missing', 'Missing'), operation('corrupt', 'Corrupted'), operation('expired', 'Expired')]
  const calls = vi.fn((command, args) => {
    if (command === 'list_operations') return args.targetId ? rest : args.offset === 50 ? rest : entries
    throw Error(command)
  })
  mockIPC(calls)
  const { view, button, click } = await openHistory()
  expect(calls).toHaveBeenLastCalledWith('list_operations', { targetId: null, offset: 0 })
  expect(view.findAll('button.operation')).toHaveLength(50)
  expect(view.text()).toContain('Backup available')
  expect(view.text()).toContain(entries[0].created)
  await click('Next')
  expect(calls).toHaveBeenLastCalledWith('list_operations', { targetId: null, offset: 50 })
  for (const [index, message] of ['backup file is missing', 'backup failed verification', 'backup is past its retention limit'].entries()) {
    await view.findAll('button.operation')[index].trigger('click')
    expect(view.get('article').text()).toContain(message)
    expect(button('Preview restore').attributes('disabled')).toBeDefined()
  }
  expect(view.text()).not.toContain('digest-before-hidden')
  await click('Previous')
  expect(calls).toHaveBeenLastCalledWith('list_operations', { targetId: null, offset: 0 })
  await view.get('input[aria-label="Target ID"]').setValue('  target:missing  ')
  await flushPromises()
  await click('Refresh')
  expect(calls).toHaveBeenLastCalledWith('list_operations', { targetId: 'target:missing', offset: 0 })
  view.unmount()
})

it('restores a checked external change with the actual token and records the result', async () => {
  const calls = vi.fn((command) => {
    if (command === 'list_operations') return [operation('op-1')]
    if (command === 'preview_restore') return { ...preview, external_change: true }
    if (command === 'restore_backup') return 'restored-operation'
    throw Error(command)
  })
  mockIPC(calls)
  const { view, button, click } = await openHistory()
  await view.get('button.operation').trigger('click')
  await click('Preview restore')
  expect(calls).toHaveBeenLastCalledWith('preview_restore', { operationId: 'op-1' })
  expect(view.get('article').text()).toContain('Changed lines: 2')
  expect(view.get('article').text()).toContain('On disk, will be overwritten · Line 2')
  expect(view.get('article').text()).toContain('In backup, will be restored · Line 3')
  expect(view.findAll('pre').map(pre => pre.text())).toEqual(['disk␍␊', 'backup␊'])
  expect(view.get('[role="alert"]').text()).toContain('external change')
  expect(button('Confirm restore').attributes('disabled')).toBeDefined()
  await view.get('input[type="checkbox"]').setValue(true)
  await click('Confirm restore')
  expect(calls).toHaveBeenCalledWith('restore_backup', {
    operationId: 'op-1', expectedCurrentVersion: 'opaque-version', force: true,
  })
  expect(calls).toHaveBeenLastCalledWith('list_operations', { targetId: null, offset: 0 })
  expect(view.get('[role="status"]').text()).toContain('restored-operation')
  view.unmount()
})

it.each([false, true])('restores redacted previews with an opaque token (external change %s)', async external_change => {
  const calls = vi.fn((command) => {
    if (command === 'list_operations') return [operation('op-1')]
    if (command === 'preview_restore') return {
      ...preview, current_version: null, redacted: true, external_change,
      changes: [{ left_line: 2, right_line: 2, removed: '[REDACTED:current]', added: '[REDACTED:backup]' }],
    }
    if (command === 'config_concurrency_token') return 'opaque-config-token'
    if (command === 'restore_backup') return 'config-restored'
    throw Error(command)
  })
  mockIPC(calls)
  const { view, button, click } = await openHistory()
  await view.get('button.operation').trigger('click')
  await click('Preview restore')
  expect(view.get('article').text()).toContain('Sensitive configuration differences are redacted.')
  expect(view.get('article').text()).toContain('[REDACTED:current]')
  expect(view.get('article').text()).toContain('[REDACTED:backup]')
  expect(view.get('article').text()).toContain('opaque concurrency token')
  expect(view.get('article').text()).not.toContain('digest-after-hidden')
  if (external_change) {
    expect(button('Confirm restore').attributes('disabled')).toBeDefined()
    await view.get('input[type="checkbox"]').setValue(true)
  }
  await click('Confirm restore')
  expect(calls.mock.calls.map(([command]) => command)).toEqual([
    'list_operations', 'preview_restore', 'config_concurrency_token', 'restore_backup', 'list_operations',
  ])
  expect(calls).toHaveBeenCalledWith('config_concurrency_token', { operationId: 'op-1' })
  expect(calls).toHaveBeenCalledWith('restore_backup', {
    operationId: 'op-1', expectedCurrentVersion: 'opaque-config-token', force: external_change,
  })
  expect(view.text()).not.toContain('opaque-config-token')
  view.unmount()
})

it.each(['Missing', 'Corrupted', 'wrong token'])('stops sensitive restore on %s', async failure => {
  const calls = vi.fn((command) => {
    if (command === 'list_operations') return [operation('op-1')]
    if (command === 'preview_restore') return { ...preview, redacted: true, current_version: null }
    if (command === 'config_concurrency_token') return failure === 'wrong token'
      ? 'wrong-token' : Promise.reject(failure)
    if (command === 'restore_backup') return Promise.reject({ ExternalConflict: 'hidden-version' })
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openHistory()
  await view.get('button.operation').trigger('click')
  await click('Preview restore')
  await click('Confirm restore')
  if (failure === 'wrong token') {
    expect(calls).toHaveBeenLastCalledWith('restore_backup', {
      operationId: 'op-1', expectedCurrentVersion: 'wrong-token', force: false,
    })
    expect(view.get('[role="alert"]').text()).toContain('changed externally')
  } else {
    expect(calls.mock.calls.some(([command]) => command === 'restore_backup')).toBe(false)
    expect(view.get('[role="alert"]').text()).toContain(failure.toLowerCase())
  }
  expect(view.text()).not.toContain('hidden-version')
  expect(view.find('section[aria-label="Differences"]').exists()).toBe(false)
  view.unmount()
})

it('ignores an old preview upon selection and shows backup guidance for failed verification', async () => {
  let resolveStale!: (value: Preview_Serialize) => void
  const calls = vi.fn((command, args) => {
    if (command === 'list_operations') return [operation('old'), operation('new')]
    if (command === 'preview_restore') return args.operationId === 'old'
      ? new Promise(resolve => { resolveStale = resolve }) : preview
    if (command === 'restore_backup') return Promise.reject({
      VerificationFailed: { backup_id: 'recover-this', current_version: 'sensitive-hash' },
    } satisfies Error_Serialize)
    throw Error(command)
  })
  mockIPC(calls)
  const { view, click } = await openHistory()
  const rows = view.findAll('button.operation')
  await rows[0].trigger('click')
  await click('Preview restore')
  await rows[1].trigger('click')
  resolveStale({ ...preview, changed_lines: 99 })
  await flushPromises()
  expect(view.find('pre').exists()).toBe(false)
  await click('Preview restore')
  await click('Confirm restore')
  expect(calls).toHaveBeenLastCalledWith('restore_backup', {
    operationId: 'new', expectedCurrentVersion: 'opaque-version', force: false,
  })
  expect(view.get('[role="alert"]').text()).toContain('Backup ID: recover-this')
  expect(view.get('[role="alert"]').text()).toContain('recovery')
  expect(view.text()).not.toContain('sensitive-hash')
  expect(view.find('pre').exists()).toBe(false)
  view.unmount()
})
