// Pure panel data contract. No fetch, timer, native command, filesystem or user profile.
export const SOURCES = Object.freeze(['zhihu','weibo','baidu','bilibili','v2ex','ithome','github-trending'])
export const TTL = 30 * 60 * 1000
const token = (source, id) => source + ':' + id
const text = (s, cap) => typeof s === 'string' ? s.trim().slice(0, cap) : ''
export function parseV2ex(body) {
  if (typeof body !== 'string' || new TextEncoder().encode(body).length > 2097152) throw Error('size')
  const raw = JSON.parse(body)
  if (!Array.isArray(raw) || raw.length > 1000) throw Error('shape')
  const ids = new Set(), items = []
  for (const [index, item] of raw.entries()) {
    if (!item || !Number.isSafeInteger(item.id) || item.id <= 0 || !text(item.title, 300)) throw Error('shape')
    const id = String(item.id)
    if (ids.has(id)) continue
    ids.add(id)
    items.push({source:'v2ex', id, rank:index+1, title:text(item.title,300),
      url:'https://www.v2ex.com/t/'+id,
      ...(Number.isSafeInteger(item.replies) && item.replies >= 0 ? {replies:item.replies} : {})})
  }
  return items
}

const empty = () => ({version:1, boards:{}, saved:[], read:[], order:[...SOURCES], hidden:[]})
/** Screen-owned lifecycle. The transport is injected; this module grants no network or storage access. */
export function createBoards({readSource, clock=Date.now, previous}) {
  let data = previous ? structuredClone(previous) : empty()
  if (data.version !== 1) throw Error('version')
  let enabled=false, visible=false, count=0
  const pending=new Map(), queue=[], errors=new Map()
  const allowed=key=>enabled && visible && SOURCES.includes(key) && !data.hidden.includes(key)
  function stop(key) {
    for (const [id, task] of pending) if (!key || key===id) {
      pending.delete(id); task.controller.abort(); task.done('inactive')
    }
  }
  function pump() {
    while (count<3 && queue.length) {
      const task=queue.shift(), key=task.key
      if(pending.get(key)!==task || !allowed(key)) continue
      ++count
      ;(async()=>{
        try {
          const items=await readSource(key,task.controller.signal)
          if (pending.get(key)!==task || !allowed(key)) return
          if (!Array.isArray(items) || items.length>1000 || items.some(i=>i.source!==key || !i.id || !Number.isSafeInteger(i.rank) || i.rank<1)) throw Error('shape')
          const old=data.boards[key], ranks=new Map(old?.items.map(i=>[i.id,i.rank]))
          const unique=new Set()
          const ranked=items.filter(i=>!unique.has(i.id) && unique.add(i.id)).map(i=>({...i,
            change:!old?null:ranks.has(i.id)?ranks.get(i.id)-i.rank:'new'}))
          data.boards[key]={at:clock(),items:ranked}
          errors.delete(key); task.done('ok')
        } catch(e) {
          if (pending.get(key)!==task || !allowed(key)) return
          const kind=['restricted','rate-limit','size','shape','timeout','offline'].includes(e?.message)?e.message:'unavailable'
          errors.set(key,kind);task.done(kind)
        } finally {
          --count;if(pending.get(key)===task)pending.delete(key);pump()
        }
      })()
    }
  }
  const lookup=(source,id)=>data.boards[source]?.items.find(i=>i.id===id) || data.saved.find(i=>i.source===source && i.id===id)
  return {
    setActive(on,shown) { enabled=Boolean(on);visible=Boolean(shown);if(!enabled || !visible)stop() },
    setHidden(key,hidden) { if(!SOURCES.includes(key))throw Error('source')
      if(hidden){data.hidden=[...new Set([...data.hidden,key])];stop(key)}else data.hidden=data.hidden.filter(k=>k!==key) },
    reorder(keys) {if(keys.length!==SOURCES.length || new Set(keys).size!==keys.length || keys.some(k=>!SOURCES.includes(k)))throw Error('order');data.order=[...keys]},
    refresh(key,force=false) {
      if(!allowed(key))return Promise.resolve('inactive')
      if(pending.has(key))return pending.get(key).promise
      if(!force && data.boards[key] && clock()-data.boards[key].at<TTL)return Promise.resolve('cached')
      let done;const promise=new Promise(r=>{done=r})
      const task={key,controller:new AbortController(),done,promise};pending.set(key,task);queue.push(task);pump();return promise
    },
    save(source,id) {const item=lookup(source,id);if(!item)return false
      if(!data.saved.some(i=>i.source===source && i.id===id)){if(data.saved.length>=2000)throw Error('saved-full');data.saved.push({...item})}return true},
    remove(source,id) {data.saved=data.saved.filter(i=>i.source!==source || i.id!==id)},
    markedRead(source,id,opened) {if(!opened || !lookup(source,id))return
      const key=token(source,id);data.read=[...data.read.filter(i=>i!==key),key].slice(-2000)},
    clear() {stop();data=empty();errors.clear()},
    error(key) {return errors.get(key) ?? null},
    snapshot() {return structuredClone(data)}
  }
}
