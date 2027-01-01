// Package-side API: no fetch, browser navigation, localStorage, filesystem or host path.
import {createBoards,SOURCES} from './model.mjs'
export const channels=Object.freeze({
  zhihu:['知乎热榜','Zhihu','未连接资讯数据源','No active source connection'],
  weibo:['微博热搜','Weibo','未连接资讯数据源','No active source connection'],
  baidu:['百度热搜','Baidu','未连接资讯数据源','No active source connection'],
  bilibili:['哔哩哔哩全站排行榜','Bilibili Ranking','未连接资讯数据源','No active source connection'],
  v2ex:['V2EX 热门主题','V2EX Hot','未连接资讯数据源','No active source connection'],
  ithome:['IT之家日榜','IT Home Daily','官方日榜已核验；本机尚未连接','Daily board verified; not connected'],
  'github-trending':['GitHub 日榜','GitHub Trending','官方日榜已核验；本机尚未连接','Daily board verified; not connected'],
})
export async function newsSession(host={}) {
  let enabled=false,visible=false,epoch=0,op=Promise.resolve(),life=new AbortController()
  const readable=(host.readable??[]).filter(key=>SOURCES.includes(key))
  const automatic=readable.filter(key=>key!=='zhihu' && key!=='bilibili')
  const websites=host.websites??[]
  const readSource=(key,signal)=>{if(!readable.includes(key)||!host.readBoard)throw Error('restricted')
    return host.readBoard(key,signal)}
  const previous=await host.load?.()
  let model=createBoards({readSource,previous})
  function snapshot(){const data=model.snapshot();return {data,readable:[...readable],automatic:[...automatic],websites,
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
    const ticket=epoch;if(!enabled||!visible||!(force?readable:automatic).includes(key))return snapshot()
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
    case 'visibleBoard':return refresh(cmd.key)
    case 'refresh':return refresh(cmd.key,true)
    case 'visibleBoards':{
      const hidden=model.snapshot().hidden
      await Promise.all(automatic.filter(k=>!hidden.includes(k)).map(k=>refresh(k)));return snapshot()
    }
    case 'hidden':return change(()=>model.setHidden(cmd.key,!!cmd.hidden))
    case 'order':return change(()=>model.reorder(cmd.keys))
    case 'save':return change(()=>{if(!model.save(cmd.key,cmd.id))throw Error('unknown-item')})
    case 'remove':return change(()=>model.remove(cmd.key,cmd.id))
    case 'clear':if(cmd.confirmed!==true)throw Error('not-confirmed');invalidate();return change(()=>model.clear())
    case 'website':
      if(!websites.includes(cmd.key))throw Error('restricted')
      await host.openWebsite(cmd.key)
      return snapshot()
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
