import { getCurrentWindow } from '@tauri-apps/api/window'
import { commands, type OverlayPointer, type PlacementRequest } from '../../generated/bindings'
import bridge from './bridge.js?raw'

declare global { interface Window { readonly overlayProof: string } }
const access = { headers: { 'x-overlay-bridge': window.overlayProof } }

const frame = document.querySelector('iframe')!
const menu = document.querySelector('menu')!
const key = 'extension.position.' + getCurrentWindow().label
const locale = () => {
  const language = localStorage.getItem('ui.language')
  return (language === 'en' || language === 'zh' ? language : navigator.language.startsWith('zh') ? 'zh' : 'en')
}
const channel = new MessageChannel()
const port = channel.port1
const send = (type: string, value?: unknown) => port.postMessage({type, value})
let expiry: number
let moving: number
let valid = false
let entered = false
let summarySequence = 0

async function pointer(action: OverlayPointer) {
  const response = await commands.overlayPointer(action, devicePixelRatio, access)
  if (response.status === 'error') throw Error(response.error)
}
async function fail(error: unknown) {
  console.error('Overlay failed', error)
  clearTimeout(startup)
  await pointer('Failed')
}
async function configure(request: PlacementRequest) {
  const result = await commands.configureOverlay(request, devicePixelRatio, access)
  if (result.status === 'error') throw Error(result.error)
  const {x, y, below} = result.data
  localStorage.setItem(key, JSON.stringify({x,y}))
  send('placement', below)
  valid = true
}
async function summary(id: number) {
  const sequence = ++summarySequence
  const response = await commands.overlaySummary(access)
  if (response.status === 'error') {
    port.postMessage({type:'result', id, error:response.error})
    return
  }
  const {nextChangeMs, ...value} = response.data
  if (sequence === summarySequence) {
    clearTimeout(expiry)
    expiry = window.setTimeout(() => send('activity.summaryChanged'), Math.max(0, nextChangeMs! - Date.now()))
  }
  port.postMessage({type:'result', id, value})
}
function dismiss() {
  menu.hidden = true
  if (!entered) void pointer('Leave').catch(fail)
}
const hide = document.querySelector<HTMLButtonElement>('#hide')!
const reset = document.querySelector<HTMLButtonElement>('#reset')!
hide.onclick = () => { void pointer('Hide').catch(fail) }
reset.onclick = () => { dismiss(); void configure('Default').catch(fail) }
menu.onpointerleave = dismiss
document.documentElement.addEventListener('pointerleave', () => {
  if (!menu.hidden) dismiss()
})
document.addEventListener('contextmenu', event => event.preventDefault())
window.addEventListener('overlay-moved', () => {
  if (!valid) return
  clearTimeout(moving)
  moving = window.setTimeout(() => { void configure('Moved').catch(fail) }, 120)
})
let invalidate: number
window.addEventListener('activity-changed', () => {
  clearTimeout(invalidate)
  invalidate = window.setTimeout(() => send('activity.summaryChanged'), 35)
})
window.addEventListener('storage', event => {
  if (event.key === 'ui.language' || event.key === 'ui.theme') location.reload()
})

async function load() {
  const response = await commands.overlaySource(access)
  if (response.status === 'error') throw Error(response.error)
  const {page, main, view, command, hit, activity} = response.data
  const language = locale()
  hide.textContent = language === 'zh' ? '隐藏' : 'Hide'
  reset.textContent = language === 'zh' ? '重置位置' : 'Reset position'
  async function receive({data}: MessageEvent) {
    switch (data.type) {
      case 'ready': {
        const saved = localStorage.getItem(key)
        await configure(saved ? {Restore: JSON.parse(saved)} : 'Default')
        clearTimeout(startup)
        break
      }
      case 'enter': entered = true; await pointer('Enter'); break
      case 'leave':
        entered = false
        // The pointer can leave the hit rectangle without ever entering the
        // menu. Only a move from the frame onto the menu should keep it open.
        if (!menu.matches(':hover')) dismiss()
        break
      case 'drag': dismiss(); await pointer('Drag'); break
      case 'menu': menu.hidden = false; break
      case 'summary':
        if (activity) await summary(data.id)
        else port.postMessage({type:'result', id:data.id, error:'Unsupported'})
        break
      case 'failed': throw Error('Extension execution failed')
    }
  }
  port.onmessage = event => { void receive(event).catch(fail) }
  function connect(event: MessageEvent) {
    if (event.source !== frame.contentWindow || event.origin !== 'null' || event.data !== 'extension-connect') return
    window.removeEventListener('message', connect)
    frame.contentWindow!.postMessage({type:'connect', main, view, command, hit, locale:language}, '*', [channel.port2])
  }
  window.addEventListener('message', connect)
  const policy = "default-src 'none'; script-src 'unsafe-inline' data:; worker-src data:; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'"
  const theme = localStorage.getItem('ui.theme')
  const colors = theme === 'light' || theme === 'dark' ? theme : 'light dark'
  // Chromium paints an opaque canvas when the embedded page and its frame
  // have different color schemes, even if both CSS backgrounds are transparent.
  document.documentElement.style.colorScheme = colors
  frame.srcdoc = '<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="' + policy
    + '"><style>html,body{color-scheme:' + colors + '!important}</style><script>' + bridge + '</script>' + page
}
const startup = window.setTimeout(() => { void fail(Error('Extension did not open a view')) }, 10000)
void load().catch(fail)
