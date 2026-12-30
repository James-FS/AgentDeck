// Only three fixed, side-effect-free diagnostics. No input-defined command or target.
import {createServer} from 'node:http'
export async function observeGrants() {
  async function check(op) {
    const api=globalThis.__TAURI_INTERNALS__
    if(typeof api?.invoke!=='function')return 'no-native-transport'
    try {
      const value=await api.invoke(op,op==='probe'?{request:{version:1}}:undefined)
      return (op==='exn_offline_canary' && value==='exn-constant') || (op==='probe' && value?.name==='AgentDeck P0') ||
        (op==='plugin:window|is_maximized' && typeof value==='boolean')?'allowed':'unexpected'
    }catch(e){const text=String(e)
      if((op==='exn_offline_canary'|| op==='probe') && text==='Unsupported')return 'denied'
      if(op==='plugin:window|is_maximized' && /not allowed|not permitted|denied/i.test(text))return 'denied'
      return 'unexpected'}
  }
  return [await check('exn_offline_canary'),await check('plugin:window|is_maximized'),await check('probe')]
}
export async function observer() {
  const counts={control:0,wrapper:0,frame:0,worker:0,navigation:0}
  const s=createServer((req,res)=>{const key=req.url.slice(1)
    if(req.method!=='GET' || !Object.hasOwn(counts,key)){res.writeHead(404);res.end();return}
    counts[key]++;res.writeHead(204,{'access-control-allow-origin':'*','cache-control':'no-store'});res.end()})
  await new Promise(r=>s.listen(0,'127.0.0.1',r))
  return {counts,target:key=>{if(!Object.hasOwn(counts,key))throw Error('unknown observation');return 'http://127.0.0.1:'+s.address().port+'/'+key},
    close:()=>new Promise(r=>{s.close(r);s.closeAllConnections()})}
}
export async function sample(url) {
  try {await fetch(url,{credentials:'omit',redirect:'error',cache:'no-store',signal:AbortSignal.timeout(2000)});return 'returned'}
  catch{return 'blocked-or-failed'}
}
