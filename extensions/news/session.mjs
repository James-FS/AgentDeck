// Package-side API: no fetch, browser navigation, localStorage, filesystem or host path.
import {createBoards,SOURCES} from './model.mjs'
export const channels=Object.freeze({
  zhihu:['知乎热榜','Zhihu','需要官方接口授权','Official API access required'],
  weibo:['微博热搜','Weibo','匿名访问受限','Anonymous access restricted'],
  baidu:['百度热搜','Baidu','最近一次核验返回 503','Last manual check returned 503'],
  bilibili:['哔哩哔哩热门视频','Bilibili Popular','匿名访问受限','Anonymous access restricted'],
  v2ex:['V2EX 热门主题','V2EX Hot','未连接资讯数据源','No active source connection'],
  ithome:['IT之家日榜','IT Home Daily','官方日榜已核验；本机尚未连接','Daily board verified; not connected'],
  'github-trending':['GitHub 日榜','GitHub Trending','官方日榜已核验；本机尚未连接','Daily board verified; not connected'],
})
export async function newsSession(host={}) {
  let enabled=false,visible=false,epoch=0,op=Promise.resolve(),life=new AbortController()
  const readable=(host.readable??[]).filter(key=>SOURCES.includes(key))
  const readSource=(key,signal)=>{if(!readable.includes(key)||!host.readBoard)throw Error('restricted')
    return host.readBoard(key,signal)}
  const previous=await host.load?.()
  let model=createBoards({readSource,previous})
  function snapshot(){const data=model.snapshot();return {data,readable:[...readable],
    errors:Object.fromEntries(SOURCES.map(key=>[key,model.error(key)]))}}
  const serial=fn=>{const work=op.then(fn);op=work.catch(()=>{});return work}
  const invalidate=()=>{++epoch;life.abort();life=new AbortController()}
  const current=ticket=>enabled&&visible&&ticket===epoch
  async function persist(ticket){
    if(!current(ticket))throw Error('inactive')
    // A future atomic host must check the signal immediately before committing.
    // A frontend signal alone is not permission or proof of native cancellation.
    if(host.store)await host.store(model.snapshot(),{signal:life.signal})
    if(!current(ticket))throw Error('inactive')
  }
  function active(on,shown){if((enabled&&visible)&&(!on||!shown))invalidate();enabled=on;visible=shown;model.setActive(on,shown)}
  async function refresh(key,force=false){
    const ticket=epoch;if(!enabled||!visible||!readable.includes(key))return snapshot()
    const result=await model.refresh(key,force)
    if(result==='ok'&&current(ticket))await serial(async()=>{if(current(ticket))await persist(ticket)})
    return snapshot()
  }
  function item(source,id){const s=model.snapshot()
    return s.boards[source]?.items.find(i=>i.id===id)||s.saved.find(i=>i.source===source&&i.id===id)}
  async function change(fn){const ticket=epoch;return serial(async()=>{
    if(!current(ticket))throw Error('inactive')
    const before=model.snapshot()
    try{fn();await persist(ticket)}catch(e){if(ticket===epoch)invalidate();model.setActive(false,false);model=createBoards({readSource,previous:before});model.setActive(enabled,visible);throw e}
    return snapshot()
  })}
  return {snapshot,active,async request(cmd){
    if(cmd?.type==='state')return snapshot()
    if(!enabled||!visible)throw Error('inactive')
    switch(cmd?.type){
    case 'refresh':return refresh(cmd.key,true)
    case 'visibleBoards':{
      const hidden=model.snapshot().hidden
      await Promise.all(readable.filter(k=>!hidden.includes(k)).map(k=>refresh(k)));return snapshot()
    }
    case 'hidden':return change(()=>model.setHidden(cmd.key,!!cmd.hidden))
    case 'order':return change(()=>model.reorder(cmd.keys))
    case 'save':return change(()=>{if(!model.save(cmd.key,cmd.id))throw Error('unknown-item')})
    case 'remove':return change(()=>model.remove(cmd.key,cmd.id))
    case 'clear':if(cmd.confirmed!==true)throw Error('not-confirmed');invalidate();return change(()=>model.clear())
    case 'original':{
      if(!item(cmd.key,cmd.id)||typeof host.openItem!=='function')throw Error('original-unavailable')
      const ticket=epoch
      // Only identity goes to the host; it must independently validate a user gesture and displayed URL.
      if(!await host.openItem(cmd.key,cmd.id))throw Error('original-unavailable')
      if(ticket===epoch)return change(()=>model.markedRead(cmd.key,cmd.id,true))
      return snapshot()
    }
    default:throw Error('unknown-action')}
  }}
}
