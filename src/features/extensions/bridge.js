// Injected into a sandboxed, opaque-origin frame, never into the workbench.
// Only a MessagePort crosses the frame boundary; main runs in its own worker.
(() => {
  function startWorker(extension, command, view) {
    const pending = new Map()
    let seq = 0
    const ctx = {
      views: {
        async open(id, initial) {
          if (id !== view) throw Error('Undeclared view')
          postMessage({type:'open', initial})
        }
      },
      activity: {
        summary() {
          return new Promise((resolve, reject) => {
            pending.set(++seq, {resolve, reject})
            postMessage({type:'summary', id:seq})
          })
        }
      }
    }
    self.onmessage = async ({data}) => {
      if (data.type === 'result') {
        const request = pending.get(data.id)
        pending.delete(data.id)
        if (data.error) request.reject(Error(data.error))
        else request.resolve(data.value)
      } else if (data.type === 'request') {
        try {
          const value = await extension.onRequest(ctx, view, data.payload)
          postMessage({type:'reply', id:data.id, value})
        } catch (error) {
          postMessage({type:'reply', id:data.id, error:String(error)})
        }
      }
    }
    extension.commands[command](ctx).catch(() => postMessage({type:'failed'}))
  }

  let mount
  window.agentdeck = new Promise(resolve => { mount = resolve })
  function connect(event) {
    if (event.source !== parent || event.data?.type !== 'connect') return
    window.removeEventListener('message', connect)
    const port = event.ports[0]
    const {main, view, command, locale, hit} = event.data
    const send = type => port.postMessage({type})
    const pending = new Map()
    const listeners = new Map()
    let seq = 0
    window.addEventListener('error', () => send('failed'))
    window.addEventListener('unhandledrejection', () => send('failed'))

    const logic = 'data:text/javascript;charset=utf-8,' + encodeURIComponent(main)
    const entry = 'import extension from ' + JSON.stringify(logic) + ';(' + startWorker.toString()
      + ')(extension,' + JSON.stringify(command) + ',' + JSON.stringify(view) + ')'
    // A blob:null module worker cannot load in an opaque-origin WebView2 frame.
    const url = 'data:text/javascript;charset=utf-8,' + encodeURIComponent(entry)
    const worker = new Worker(url, {type:'module'})
    worker.onerror = () => send('failed')
    worker.onmessage = ({data}) => {
      if (data.type === 'open') {
        mount({
          initial:data.initial, locale,
          on(name, callback) { listeners.set(name, callback) },
          request(payload) {
            return new Promise((resolve, reject) => {
              pending.set(++seq, {resolve, reject})
              worker.postMessage({type:'request', id:seq, payload})
            })
          }
        })
        queueMicrotask(() => send('ready'))
      } else if (data.type === 'reply') {
        const request = pending.get(data.id)
        pending.delete(data.id)
        if (data.error) request.reject(Error(data.error))
        else request.resolve(data.value)
      } else if (data.type === 'summary' || data.type === 'failed') {
        port.postMessage(data)
      }
    }
    port.onmessage = ({data}) => {
      if (data.type === 'result') worker.postMessage(data)
      else listeners.get(data.type)?.(data.value)
    }

    let start
    let dragging = false
    let inside = false
    const over = e => e.clientX >= hit.x && e.clientX < hit.x + hit.width &&
      e.clientY >= hit.y && e.clientY < hit.y + hit.height
    function track(value) {
      if (inside !== value) {
        inside = value
        send(value ? 'enter' : 'leave')
      }
    }
    addEventListener('pointerdown', e => {
      dragging = false
      if (e.button === 0 && over(e)) start = {x:e.clientX, y:e.clientY}
    }, true)
    addEventListener('pointermove', e => {
      if (start && (e.buttons & 1) && Math.hypot(e.clientX-start.x, e.clientY-start.y) >= 6) {
        dragging = true
        start = null
        send('drag')
      } else track(over(e))
    }, true)
    document.documentElement.addEventListener('pointerleave', () => { start = null; track(false) })
    addEventListener('pointerup', () => { start = null }, true)
    addEventListener('click', e => {
      if (dragging) { e.stopImmediatePropagation(); e.preventDefault() }
    }, true)
    addEventListener('contextmenu', e => {
      e.preventDefault()
      if (!over(e)) return
      // A stationary right click can be the first pointer event in the frame.
      track(true)
      send('menu')
    }, true)
  }
  window.addEventListener('message', connect)
  parent.postMessage('extension-connect', '*')
})()
