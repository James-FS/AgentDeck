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
