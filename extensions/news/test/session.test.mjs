import assert from 'node:assert/strict'
import test from 'node:test'
import {newsSession} from '../session.mjs'
import {packageText} from '../build.mjs'
import {readFile} from 'node:fs/promises'
const entry={source:'v2ex',id:'123',rank:1,title:'Fixture',url:'https://www.v2ex.com/t/123',summary:'Synthetic short read'}
test('no grants by default; fixture-only reads, save/reload, declined original, clear rollback',async()=>{
  let disk,fail=false,opened=false,count=0
  const host={load:()=>disk,store:data=>{if(fail)throw Error('storage');disk=structuredClone(data)},readable:['v2ex'],
    readBoard:()=>{count++;return [entry]},openItem:(_key,_id)=>opened}
  const s=await newsSession(host)
  await assert.rejects(s.request({type:'visibleBoards'}),/inactive/);assert.equal(count,0)
  s.active(true,true);await s.request({type:'visibleBoards'});await s.request({type:'visibleBoards'});assert.equal(count,1)
  await s.request({type:'save',key:'v2ex',id:'123'})
  const resumed=await newsSession(host);resumed.active(true,true)
  assert.equal(resumed.snapshot().data.saved.length,1)
  await assert.rejects(resumed.request({type:'original',key:'v2ex',id:'123'}),/unavailable/)
  assert.deepEqual(resumed.snapshot().data.read,[]);opened=true
  await resumed.request({type:'original',key:'v2ex',id:'123'});assert.deepEqual(resumed.snapshot().data.read,['v2ex:123'])
  fail=true;await assert.rejects(resumed.request({type:'clear',confirmed:true}),/storage/);assert.equal(resumed.snapshot().data.saved.length,1)
  fail=false;await resumed.request({type:'clear',confirmed:true});assert.equal(disk.saved.length,0)
  const offline=await newsSession();offline.active(true,true);assert.deepEqual((await offline.request({type:'visibleBoards'})).readable,[])
})
test('candidate is deterministic, contains no fixture content and requests no host permission',async()=>{
  const first=await packageText();assert.equal(first,await packageText())
  assert.equal(first,await readFile(new URL('../news.adext',import.meta.url),'utf8'));const p=JSON.parse(first)
  assert.deepEqual(p.manifest.permissions,{});assert.equal(p.manifest.contributes.views.board.surface,'panel')
  assert.ok(!first.includes('Synthetic short read'));assert.ok(!first.includes('__TAURI_INTERNALS__'))
})

test('disable interrupts a storage transaction and prevents a queued preference write',async()=>{
  let disk,entered,commit,writes=0
  const started=new Promise(r=>entered=r)
  const host={store:async(data,{signal})=>{writes++;await new Promise(r=>{commit=r;entered()});if(signal.aborted)throw Error('revoked');disk=data}}
  const s=await newsSession(host);s.active(true,true)
  const one=s.request({type:'hidden',key:'v2ex',hidden:true}),two=s.request({type:'hidden',key:'baidu',hidden:true})
  const verdict=Promise.allSettled([one,two]);await started;s.active(false,false);commit()
  assert.deepEqual((await verdict).map(x=>x.status),['rejected','rejected']);assert.equal(writes,1)
  assert.equal(disk,undefined);assert.deepEqual(s.snapshot().data.hidden,[])
})
test('clear invalidates older queued preferences without erasing a future action',async()=>{
  let saved
  const s=await newsSession({store:(data,{signal})=>{if(signal.aborted)throw Error('inactive');saved=structuredClone(data)}});s.active(true,true)
  const prior=s.request({type:'hidden',key:'v2ex',hidden:true}),clear=s.request({type:'clear',confirmed:true})
  const settled=await Promise.allSettled([prior,clear]);assert.deepEqual(settled.map(x=>x.status),['rejected','fulfilled'])
  assert.deepEqual(saved.hidden,[]);await s.request({type:'hidden',key:'baidu',hidden:true});assert.deepEqual(saved.hidden,['baidu'])
})

test('desktop package uses the public board bridge and preserves the offline fixture',async()=>{
  const desktop=JSON.parse(await packageText(true))
  assert.deepEqual(desktop.manifest.permissions,{boards:['ithome','github-trending','v2ex','weibo','baidu','zhihu','bilibili'],websites:['zhihu','bilibili'],storage:true,original:true})
  const plugin=(await import('data:text/javascript,'+encodeURIComponent(desktop.files['main.js']))).default
  let disk,reads=0
  const host={load:async()=>disk,store:async data=>{disk=data},views:{open:async view=>assert.equal(view,'board')},
    read:async key=>{assert.equal(key,'v2ex');reads++;return JSON.stringify([{id:123,title:'Local fixture'}])}}
  await plugin.commands.open(host)
  const request=cmd=>plugin.onRequest(host,'board',cmd)
  assert.equal(reads,0)
  await request({type:'visibleBoard',key:'v2ex'})
  await request({type:'visibleBoard',key:'v2ex'})
  assert.equal(reads,1)
  assert.equal(disk.boards.v2ex.items[0].id,'123')
  await request({type:'visibility',shown:false})
  await assert.rejects(request({type:'refresh',key:'v2ex'}),/inactive/)
  assert.equal(reads,1)
})

test('desktop search boards use identified feeds and official links require an explicit action',async()=>{
  const pkg=JSON.parse(await packageText(true))
  const plugin=(await import('data:text/javascript,'+encodeURIComponent(pkg.files['main.js']))).default
  const calls=[],sites=[]
  let disk
  const host={views:{open:async()=>{}},load:async()=>null,store:async data=>{disk=data},
    read:async key=>{
      calls.push(key)
      const content=[{word:'headline'}]
      return JSON.stringify(key==='weibo'?{data:content}:{success:true,data:{cards:[{content:[{content}]}]}})
    },openWebsite:async key=>sites.push(key)}
  await plugin.commands.open(host)
  const request=cmd=>plugin.onRequest(host,'board',cmd)
  for(const key of ['weibo','baidu','zhihu','bilibili'])await request({type:'visibleBoard',key})
  assert.deepEqual(calls,['weibo','baidu'])
  assert.deepEqual(sites,[])
  assert.equal(disk.boards.weibo.items[0].url,'https://s.weibo.com/weibo?q=headline')
  assert.equal(disk.boards.baidu.items[0].url,'https://www.baidu.com/s?wd=headline')
  await assert.rejects(request({type:'website',key:'file:///x'}),/restricted/)
  await request({type:'website',key:'zhihu'})
  await request({type:'website',key:'bilibili'})
  assert.deepEqual(sites,['zhihu','bilibili'])
})

test('manual rankings keep exact identifiers, ignore supplied links and preserve the last good board',async()=>{
  const pkg=JSON.parse(await packageText(true))
  const plugin=(await import('data:text/javascript,'+encodeURIComponent(pkg.files['main.js']))).default
  const calls=[]
  const responses={
    zhihu:'{"data":[{"target":{"type":"ad"}},{"target":{"type":"question","id":1900000000000000123,"title":"Question","url":"https://example.org"}}]}',
    bilibili:'{"code":0,"data":{"list":[{"bvid":"BV0123456789","title":"Video","uri":"file:///x"}]}}'
  }
  let disk
  const host={views:{open:async()=>{}},load:async()=>null,store:async data=>{disk=data},
    read:async key=>{calls.push(key);return responses[key]}}
  await plugin.commands.open(host)
  const request=(type,key)=>plugin.onRequest(host,'board',{type,key})
  for(const key of Object.keys(responses))await request('visibleBoard',key)
  assert.deepEqual(calls,[])
  for(const key of Object.keys(responses))await request('refresh',key)
  assert.deepEqual(calls,['zhihu','bilibili'])
  assert.equal(disk.boards.zhihu.items[0].rank,2)
  assert.equal(disk.boards.zhihu.items[0].url,'https://www.zhihu.com/question/1900000000000000123')
  assert.equal(disk.boards.bilibili.items[0].url,'https://www.bilibili.com/video/BV0123456789')
  responses.zhihu='{"error":{"code":401}}'
  responses.bilibili='{"code":-352}'
  for(const key of Object.keys(responses)){
    const result=await request('refresh',key)
    assert.equal(result.errors[key],'restricted')
    assert.deepEqual(result.data.boards[key],disk.boards[key])
  }
  responses.zhihu='{"data":[{"target":{"type":"question","title":"Bad","id":1.25}}]}'
  responses.bilibili='{"code":0,"data":{"list":[{"title":"Bad","bvid":"BV12345678/x"}]}}'
  for(const key of Object.keys(responses))assert.equal((await request('refresh',key)).errors[key],'shape')
})
