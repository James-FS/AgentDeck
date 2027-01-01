import assert from 'node:assert/strict'
import test from 'node:test'
import {createBoards,parseV2ex,parseSearchBoard,SOURCES,TTL} from '../model.mjs'
const json=s=>JSON.stringify(s)
const row=(id,title='A')=>({id,title,replies:0,content:'body that must not be copied'})
const add=(s,id,rank=1)=>({source:s,id,rank,title:'Sample',url:'https://www.v2ex.com/t/1'})
const hold=()=>{let resolve;const p=new Promise(r=>{resolve=r});return {p,resolve}}
test('bounded source sample, canonical topic link, optional original replies and stable source rank',()=>{
  assert.deepEqual(parseV2ex(json([row(2),row(2),row(5)])).map(i=>[i.id,i.rank,i.url,i.replies,i.content]),[
    ['2',1,'https://www.v2ex.com/t/2',0,undefined],['5',3,'https://www.v2ex.com/t/5',0,undefined]])
  for(const x of [json({message:'error'}),json([row(0)]),json([row(3,' ')]),'x'.repeat(2097153)])assert.throws(()=>parseV2ex(x))
  assert.deepEqual(parseV2ex('[]'),[])
})
test('first snapshot, source-local movements, no automatic retry, old baseline survives failure',async()=>{
  let now=1, response=[add('v2ex','A'),add('v2ex','B',3)],n=0
  const m=createBoards({clock:()=>now,readSource:async()=>{n++;if(response instanceof Error)throw response;return response}})
  assert.equal(await m.refresh('v2ex'),'inactive');assert.equal(n,0);m.setActive(true,true);await m.refresh('v2ex')
  assert.equal(m.snapshot().boards.v2ex.items[0].change,null)
  assert.equal(await m.refresh('v2ex'),'cached');assert.equal(n,1)
  now+=TTL;response=Error('rate-limit');assert.equal(await m.refresh('v2ex'),'rate-limit')
  assert.equal(m.snapshot().boards.v2ex.at,1);assert.equal(m.error('v2ex'),'rate-limit');assert.equal(n,2)
  response=[add('v2ex','B',1),add('v2ex','C',2)]
  await m.refresh('v2ex',true);assert.deepEqual(m.snapshot().boards.v2ex.items.map(i=>i.change),[2,'new'])
})
test('max three, coalesces in-flight source, cancels queued hidden source and ignores late clear',async()=>{
  const calls=[],m=createBoards({readSource:(key,signal)=>{const task=hold();calls.push({key,signal,...task});return task.p}});m.setActive(true,true)
  const work=SOURCES.map(s=>m.refresh(s));assert.equal(calls.length,3);assert.equal(m.refresh(SOURCES[0]),work[0])
  m.setHidden(SOURCES[3],true);assert.equal(await work[3],'inactive')
  calls[0].resolve([]);assert.equal(await work[0],'ok');assert.equal(calls[3].key,SOURCES[4])
  m.clear();assert.ok(calls.slice(1).every(c=>c.signal.aborted))
  for(const c of calls)c.resolve([add(c.key,'late')])
  await Promise.all(work);await new Promise(queueMicrotask);assert.deepEqual(m.snapshot().boards,{})
})
test('hidden, closed or disabled invalidates outstanding result even across quick reactivation',async()=>{
  for(const op of [m=>m.setHidden('v2ex',true),m=>m.setActive(true,false),m=>m.setActive(false,true)]){
    const c=hold();const m=createBoards({readSource:()=>c.p});m.setActive(true,true)
    const p=m.refresh('v2ex');op(m);m.setActive(true,true);m.setHidden('v2ex',false)
    c.resolve([add('v2ex','late')]);assert.equal(await p,'inactive');await new Promise(queueMicrotask)
    assert.deepEqual(m.snapshot().boards,{})
  }
})
test('saved item survives movement off board and local restore; mark read only after successful open',async()=>{
  let rows=[add('v2ex','A')];const m=createBoards({readSource:()=>rows});m.setActive(true,true);await m.refresh('v2ex')
  m.save('v2ex','A');m.save('v2ex','A');m.markedRead('v2ex','A',false)
  rows=[];await m.refresh('v2ex',true);assert.equal(m.snapshot().saved.length,1);assert.deepEqual(m.snapshot().read,[])
  const c=createBoards({previous:m.snapshot()});c.markedRead('v2ex','A',true);c.markedRead('v2ex','A',true)
  assert.deepEqual(c.snapshot().read,['v2ex:A']);c.remove('v2ex','A');assert.deepEqual(c.snapshot().saved,[])
  c.reorder([...SOURCES].reverse());assert.equal(c.snapshot().order.at(-1),SOURCES[0]);assert.throws(()=>c.reorder(['v2ex']))
})

test('keep only declared metadata across persistence; malformed versions and source shapes fail closed',async()=>{
  const m=createBoards({readSource:()=>[{...add('v2ex','1'),author:'unused',body:'unused',headers:{extra:'discard'}}]})
  m.setActive(true,true);await m.refresh('v2ex')
  const prev=m.snapshot();assert.ok(!('body' in prev.boards.v2ex.items[0]))
  prev.boards.v2ex.items[0].author='extra';assert.ok(!('author' in createBoards({previous:prev}).snapshot().boards.v2ex.items[0]))
  assert.throws(()=>createBoards({previous:{...prev,version:2}}),/version/)
  assert.throws(()=>createBoards({previous:{...prev,order:['v2ex']}}),/shape/)
  assert.throws(()=>createBoards({previous:{...prev,boards:{other:{at:10,items:[]}}}}),/shape/)
  assert.equal(m.save('unknown','1'),false)
})
test('a failed board cannot contaminate a different source; tied ranks preserve upstream order',async()=>{
  const m=createBoards({readSource:key=>key==='v2ex'?[add(key,'1',2),add(key,'2',2)]:Promise.reject(Error('offline'))})
  m.setActive(true,true);assert.deepEqual(await Promise.all([m.refresh('v2ex'),m.refresh('baidu')]),['ok','offline'])
  assert.deepEqual(m.snapshot().boards.v2ex.items.map(i=>i.id),['1','2']);assert.equal(m.snapshot().boards.baidu,undefined)
})

test('search boards ignore injected links, skip pinned content and encode the full query',()=>{
  const content=[{isTop:true,word:'pin'},{word:' A & B ',url:'file:///bad'},{word:'A & B'},{word:'热'}]
  const baidu=items=>json({success:true,data:{cards:[{content:[{content:items}]}]}})
  const items=parseSearchBoard('baidu',baidu(content))
  assert.deepEqual(items.map(i=>[i.rank,i.id,i.url]),[
    [1,'A & B','https://www.baidu.com/s?wd=A+%26+B'],[2,'热','https://www.baidu.com/s?wd=%E7%83%AD']])
  assert.equal(parseSearchBoard('weibo',json({data:[{word:'#a/b?'}]}))[0].url,'https://s.weibo.com/weibo?q=%23a%2Fb%3F')
  for (const body of [baidu([content[0]]),baidu([{word:42}]),baidu([{word:'a\nb'}]),json({success:false}),'<html>'])
    assert.throws(()=>parseSearchBoard('baidu',body),/shape/)
  assert.throws(()=>parseSearchBoard('weibo',json({data:[]})),/shape/)
})
