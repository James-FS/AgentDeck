// Pure panel data contract. No fetch, timer, native command, filesystem or user profile.
export const SOURCES = Object.freeze(['zhihu','weibo','baidu','bilibili','v2ex','ithome','github-trending'])
export const TTL = 30 * 60 * 1000
const token = (source, id) => source + ':' + id
const text = (s, cap) => typeof s === 'string' ? s.trim().slice(0, cap) : ''
function boardJson(body,reviver) {
  if (typeof body !== 'string' || new TextEncoder().encode(body).length > 2097152) throw Error('size')
  try {return JSON.parse(body,reviver)}catch{throw Error('shape')}
}

// Zhihu question IDs exceed Number.MAX_SAFE_INTEGER. Keep the exact JSON token.
function questionId(key,value,context){
  return key==='id' && typeof value==='number' ? context.source : value
}

export function parseRanking(source,body){
  const zhihu=source==='zhihu'
  if(!zhihu && source!=='bilibili')throw Error('source')
  const raw=boardJson(body,zhihu?questionId:undefined)
  if(zhihu ? raw?.error : [-352,-412,-101].includes(raw?.code))throw Error('restricted')
  if(!zhihu && raw?.code!==0)throw Error('shape')
  const rows=zhihu?raw?.data:raw.data?.list
  if(!Array.isArray(rows)||!rows.length||rows.length>1000)throw Error('shape')
  const items=[]
  for(const [index,row] of rows.entries()){
    const item=zhihu?row?.target:row
    if(zhihu && typeof item?.type==='string' && item.type!=='question')continue
    const id=zhihu?item?.id:item?.bvid
    const title=text(item?.title,300)
    if(!title || typeof id!=='string' || !(zhihu ? item.type==='question' && /^[1-9]\d{0,19}$/.test(id) : /^BV[a-zA-Z0-9]{10}$/.test(id)))throw Error('shape')
    items.push({source,id,rank:index+1,title,
      url:(zhihu?'https://www.zhihu.com/question/':'https://www.bilibili.com/video/')+id})
  }
  if(!items.length)throw Error('shape')
  return items
}

export function parseSearchBoard(source,body){
  const raw=boardJson(body)
  let rows,base,param
  if(source==='baidu'){
    if(raw?.success!==true)throw Error('shape')
    rows=raw.data?.cards?.[0]?.content?.[0]?.content
    base='https://www.baidu.com/s'
    param='wd'
  }else if(source==='weibo'){
    rows=raw?.data
    base='https://s.weibo.com/weibo'
    param='q'
  }else throw Error('source')
  if(!Array.isArray(rows)||!rows.length||rows.length>1000)throw Error('shape')
  const result=[],seen=new Set()
  for(const row of rows){
    if(source==='baidu' && row?.isTop===true)continue
    const word=typeof row?.word==='string'?row.word.trim():''
    if(!word||new TextEncoder().encode(word).length>256||/[\u0000-\u001f\u007f-\u009f]/.test(word))throw Error('shape')
    if(seen.has(word))continue
    seen.add(word)
    const url=new URL(base)
    url.searchParams.set(param,word)
    result.push({source,id:word,rank:result.length+1,title:word,url:url.href})
  }
  if(!result.length)throw Error('shape')
  return result
}

export function parseV2ex(body) {
  const raw = boardJson(body)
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

// The cache contains only the displayed metadata, never raw responses or author/body objects.
function dto(key,i) {
  if (!i || i.source!==key || typeof i.id!=='string' || !i.id || i.id.length>256 || !text(i.title,300) ||
      !Number.isSafeInteger(i.rank) || i.rank<1 || typeof i.url!=='string' || i.url.length>2048)throw Error('shape')
  let url;try{url=new URL(i.url)}catch{throw Error('shape')}
  if(url.protocol!=='https:' || url.username || url.password || url.port)throw Error('shape')
  return {source:key,id:i.id,rank:i.rank,title:text(i.title,300),url:url.href,
    ...(text(i.summary,700)?{summary:text(i.summary,700)}:{}),
    ...(Number.isSafeInteger(i.replies) && i.replies>=0?{replies:i.replies}:{}),
    ...(key==='github-trending' && Number.isSafeInteger(i.starsToday) && i.starsToday>=0?{starsToday:i.starsToday}:{})}
}
const validOrder=keys=>Array.isArray(keys) && keys.length===SOURCES.length &&
  new Set(keys).size===keys.length && keys.every(k=>SOURCES.includes(k))
const empty = () => ({version:1, boards:{}, saved:[], read:[], order:[...SOURCES], hidden:[]})
function restore(input) {
  if(input.version!==1)throw Error('version')
  if(!input.boards || typeof input.boards!=='object' || !validOrder(input.order) ||
      !Array.isArray(input.hidden) || input.hidden.some(k=>!SOURCES.includes(k)) ||
      !Array.isArray(input.saved) || input.saved.length>2000 || !Array.isArray(input.read) || input.read.length>2000)throw Error('shape')
  const data=empty();data.order=[...input.order];data.hidden=[...new Set(input.hidden)]
  const copy=(key,item)=>({...dto(key,item),change:item.change==='new' || Number.isSafeInteger(item.change)?item.change:null})
  for(const [key,board] of Object.entries(input.boards)){
    if(!SOURCES.includes(key) || !Number.isSafeInteger(board?.at) || !Array.isArray(board.items) || board.items.length>1000)throw Error('shape')
    data.boards[key]={at:board.at,items:board.items.map(i=>copy(key,i))}
  }
  const saved=new Set()
  for(const i of input.saved){
    if(!SOURCES.includes(i?.source))throw Error('shape')
    const item=copy(i.source,i),k=token(item.source,item.id)
    if(!saved.has(k)){saved.add(k);data.saved.push(item)}
  }
  if(input.read.some(k=>typeof k!=='string' || k.length>300 || !SOURCES.some(s=>k.startsWith(s+':'))))throw Error('shape')
  data.read=[...new Set(input.read)];return data
}
/** Screen-owned lifecycle. The transport is injected; this module grants no network or storage access. */
export function createBoards({readSource, clock=Date.now, previous}) {
  let data = previous ? restore(previous) : empty()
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
          if (!Array.isArray(items) || items.length>1000) throw Error('shape')
          const old=data.boards[key], ranks=new Map(old?.items.map(i=>[i.id,i.rank]))
          const unique=new Set()
          const ranked=items.map(i=>dto(key,i)).filter(i=>!unique.has(i.id) && unique.add(i.id)).map(i=>({...i,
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
  const lookup=(source,id)=>(SOURCES.includes(source)?data.boards[source]?.items.find(i=>i.id===id):undefined) || data.saved.find(i=>i.source===source && i.id===id)
  return {
    setActive(on,shown) { enabled=Boolean(on);visible=Boolean(shown);if(!enabled || !visible)stop() },
    setHidden(key,hidden) { if(!SOURCES.includes(key))throw Error('source')
      if(hidden){data.hidden=[...new Set([...data.hidden,key])];stop(key)}else data.hidden=data.hidden.filter(k=>k!==key) },
    reorder(keys) {if(!validOrder(keys))throw Error('order');data.order=[...keys]},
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
