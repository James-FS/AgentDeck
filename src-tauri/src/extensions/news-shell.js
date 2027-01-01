function start(instance) {
  const invoke = (op, value = '') => window.__TAURI_INTERNALS__.invoke('news_request', {instance, op, value})
  window.addEventListener('DOMContentLoaded', async () => {
    const frame = document.querySelector('iframe')
    const locale = localStorage.getItem('ui.language')
    const initial = {
      locale: locale === 'system' || !locale ? (navigator.language.startsWith('zh') ? 'zh' : 'en') : locale,
      material: localStorage.getItem('ui.material') || 'plain',
      theme: localStorage.getItem('ui.theme') || 'system'
    }
    const report = () => {
      document.body.textContent = initial.locale === 'zh' ? '资讯加载失败，请重新打开。' : 'News failed to load. Reopen the panel.'
    }
    try {
      const pkg = JSON.parse(await invoke('package'))
      const channel = new MessageChannel()
      const port = channel.port1
      window.addEventListener('pagehide', () => port.close(), {once:true})
      window.addEventListener('message', function connect(event) {
        if (event.origin !== 'null' || event.source !== frame.contentWindow || event.data !== 'ready') return
        window.removeEventListener('message', connect)
        frame.contentWindow.postMessage({main:pkg.files['main.js'],initial}, '*', [channel.port2])
      })
      port.onmessage = async ({data:{id,op,value}}) => {
        if(op==='failed'){report();return}
        try {
          if(!['read','load','store','original','website'].includes(op))throw Error('unsupported')
          if(op==='read' && (document.hidden || !pkg.manifest.permissions.boards.includes(value))) throw Error('inactive')
          if(op==='website' && !pkg.manifest.permissions.websites.includes(value))throw Error('restricted')
          const response=await invoke(op,value)
          port.postMessage({id,response})
        } catch (reason) {
          const error=op==='read' && reason==='Unsupported'?'restricted':
            op==='read' && reason==='Busy'?'rate-limit':'unavailable'
          port.postMessage({id,error})
        }
      }
      function bootstrap() {
        window.addEventListener('click',event=>{
          if(event.composedPath().some(node=>node instanceof HTMLAnchorElement))event.preventDefault()
        }, true)
        window.agentdeck=new Promise(resolve=>{
          window.addEventListener('message',function receive(event){
            if(event.source!==parent||!event.ports.length)return
            window.removeEventListener('message',receive)
            const port=event.ports[0]
            if ('__TAURI_INTERNALS__' in window || 'ipc' in window) {
              port.postMessage({op:'failed'})
              return
            }
            function run(plugin){
              let seq=0
              const pending=new Map()
              function call(op,value=''){
                return new Promise((resolve,reject)=>{
                  pending.set(++seq,{resolve,reject})
                  postMessage({host:true,op,value,id:seq})
                })
              }
              const ctx={
                read:key=>call('read',key),
                load:async()=>JSON.parse(await call('load')),
                store:data=>call('store',JSON.stringify(data)),
                openWebsite:key=>call('website',key),
                openItem:(source,id)=>call('original',JSON.stringify([source,id])),
                views:{open:()=>postMessage({ready:true})}
              }
              self.onmessage=async({data})=>{
                if(data.host){
                  const slot=pending.get(data.id);pending.delete(data.id)
                  if(data.error)slot.reject(Error(data.error));else slot.resolve(data.response)
                  return
                }
                try{postMessage({id:data.id,result:await plugin.onRequest(ctx,'board',data.payload)})}
                catch{postMessage({id:data.id,error:true})}
              }
              plugin.commands.open(ctx).catch(()=>postMessage({failed:true}))
            }
            const moduleUrl=s=>'data:text/javascript;charset=utf-8,'+encodeURIComponent(s)
            const worker=new Worker(moduleUrl('import plugin from '+JSON.stringify(moduleUrl(event.data.main))+';('+run.toString()+')(plugin)'),{type:'module'})
            let sequence=0
            const waiting=new Map()
            port.onmessage=({data})=>worker.postMessage({...data,host:true})
            worker.onerror=()=>port.postMessage({op:'failed'})
            worker.onmessage=({data})=>{
              if(data.failed){port.postMessage({op:'failed'});return}
              if(data.host){port.postMessage(data);return}
              if(data.ready){
                resolve({initial:event.data.initial,request(payload){
                  return new Promise((resolve,reject)=>{
                    waiting.set(++sequence,{resolve,reject})
                    worker.postMessage({id:sequence,payload})
                  })
                }})
                return
              }
              const slot=waiting.get(data.id);waiting.delete(data.id)
              if(data.error)slot.reject(Error('failed'));else slot.resolve(data.result)
            }
            window.addEventListener('pagehide',()=>{worker.terminate();port.close()},{once:true})
          })
          parent.postMessage('ready','*')
        })
      }
      frame.srcdoc='<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src \'none\'; script-src \'unsafe-inline\' data:; worker-src data:; style-src \'unsafe-inline\'; base-uri \'none\'; form-action \'none\'"><script>('+bootstrap.toString()+')()</script>'+pkg.files['board.html']
    }catch{report()}
  },{once:true})
}