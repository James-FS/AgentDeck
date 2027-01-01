// Vite test root only; not included in the release app. Package files are
// embedded by the fixture launcher; no storage, networking, shell or host API.
import bytes from './exn-fixture.json'
const digest=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(bytes))),n=>n.toString(16).padStart(2,'0')).join('')
const grant=location.hash.slice(1)
if((globalThis.__TAURI_INTERNALS__ && !grant) || (grant && (!/^[a-f0-9]{64}\.\d+$/.test(grant) || grant.split('.')[0]!==digest))){
  document.body.dataset.authorization='denied';throw Error('Offline package not authorized')
}
if(globalThis.__TAURI_INTERNALS__){
  // Only the trusted wrapper can acknowledge its native instance. Never send its
  // value to an iframe, Worker, IPC result, location, diagnostic or screenshot.
  if(typeof window.exnInstance!=='string' || !await globalThis.__TAURI_INTERNALS__.invoke('exn_active_panel',{instance:window.exnInstance,generation:Number(grant.split('.')[1])})){
    document.body.dataset.authorization='denied';throw Error('Inactive offline instance')
  }
  document.body.dataset.instance='acknowledged'
}
document.body.dataset.digest=digest
const pkg=JSON.parse(bytes)
const frame = document.querySelector('iframe')
const [[command]] = Object.entries(pkg.manifest.contributes.commands)
const [[view, {surface, entry}]] = Object.entries(pkg.manifest.contributes.views)
if (surface !== 'panel' || Object.keys(pkg.manifest.permissions).length) throw Error('Offline fixtures only')
const csp = "default-src 'none'; script-src 'unsafe-inline' data:; worker-src data:; connect-src 'none'; img-src 'none'; style-src 'unsafe-inline'; frame-src 'none'; base-uri 'none'; form-action 'none'"
const channel = new MessageChannel()
window.addEventListener('pagehide', () => channel.port1.close(), {once:true})
window.addEventListener('hashchange',()=>{channel.port1.close();frame.remove();delete document.body.dataset.ready;document.body.dataset.authorization='denied'},{once:true})
window.addEventListener('message', function ready(event) {
  if (event.origin !== 'null' || event.source !== frame.contentWindow || event.data !== 'fixture-ready') return
  window.removeEventListener('message', ready)
  frame.contentWindow.postMessage({kind:'fixture', main:pkg.files[pkg.manifest.main], command, view}, '*', [channel.port2])
})
channel.port1.onmessage = ({data}) => {
  if (data === 'ready') document.body.dataset.ready = 'yes'
}
frame.srcdoc = '<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="'+csp+'"><script>'+
  '('+(function bootstrap() {
    // This panel has no navigation grant. Keep link activations in the reader
    // from replacing its document with a WebView2 cancellation page.
    const blockLink = event => {
      if (event.composedPath().some(node => node instanceof HTMLAnchorElement || node instanceof HTMLAreaElement)) {
        event.preventDefault()
      }
    }
    window.addEventListener('click', blockLink, true)
    window.addEventListener('auxclick', blockLink, true)
    window.agentdeck = new Promise(resolve => {
      window.addEventListener('message', function connect(e) {
        if (e.source !== parent || e.data?.kind !== 'fixture' || e.ports.length !== 1) return
        window.removeEventListener('message', connect)
        const port=e.ports[0], {main, command, view} = e.data
        // Opaque-origin worker and an explicit object-capability surface.
        const start = async function(extension,command,view) {
          const ctx = Object.freeze({views: Object.freeze({open(id,initial) {
            if (id !== view) throw Error('Undeclared view')
            postMessage({type:'ready',initial})
          }})})
          self.onmessage = async ({data}) => {
            if(data.payload?.kind==='deferred-proof')postMessage({type:'pending'})
            postMessage({type:'result',id:data.id,value:await extension.onRequest(ctx,view,data.payload)})
          }
          await extension.commands[command](ctx)
        }
        const moduleUrl=s=>'data:text/javascript;charset=utf-8,'+encodeURIComponent(s)
        const worker=new Worker(moduleUrl('import plugin from '+JSON.stringify(moduleUrl(main))+';('+start.toString()+')(plugin,'+JSON.stringify(command)+','+JSON.stringify(view)+')'), {type:'module'})
        let sequence=0; const requests=new Map()
        worker.onmessage=({data})=>{
          if(data.type==='pending')document.documentElement.dataset.request='pending'
          if(data.type==='ready') {
            resolve(Object.freeze({initial:data.initial,request(payload) {
              return new Promise(done=>{requests.set(++sequence,done);worker.postMessage({id:sequence,payload})})
            }}));port.postMessage('ready')
          } else if(data.type==='result' && requests.has(data.id)) {requests.get(data.id)(data.value);requests.delete(data.id)}
        }
        window.addEventListener('pagehide',()=>{worker.terminate();requests.clear();port.close()},{once:true})
      })
      parent.postMessage('fixture-ready','*')
    })
  }).toString() + ')()<\/script>'+pkg.files[entry]
