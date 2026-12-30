import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { finished, resting, bubble, times, keyframes, sleepAfterMs } from '../src/state.ts'
import extension from '../src/main.ts'

const sample = { asOfMs:100, localDay:'2026-12-28', collection:'ready', today:{state:'known',tokens:94600}, task:'quiet', lastCompletedAtMs:null }
const end = {...sample, asOfMs:200, lastCompletedAtMs:150}
const active = {...sample, task:'active'}
test('celebrate only a newly observed completion, once', () => {
  assert.equal(finished(undefined,end),false)
  assert.equal(finished(active,end),true)
  assert.equal(finished(end,end),false)
  assert.equal(finished(active,{...end,lastCompletedAtMs:99}),false)
  assert.equal(finished(active,{...end,lastCompletedAtMs:100}),false)
  assert.equal(finished(active,{...end,lastCompletedAtMs:201}),false)
  assert.equal(finished(active,{...end,lastCompletedAtMs:200}),true)
  assert.equal(finished(active,{...sample,asOfMs:200,today:{state:'known',tokens:99000}}),false)
  assert.equal(finished(active,{...sample,task:'unconfirmed'}),false)
  const parallel = {...end,task:'active'}
  assert.equal(finished(active,parallel),false)
  assert.equal(finished(parallel,{...end,asOfMs:300}),false)
  assert.equal(finished(parallel,{...end,asOfMs:300,lastCompletedAtMs:260}),true)
})
test('pause, read errors and the first healthy snapshot cannot replay activity', () => {
  for (const collection of ['paused','unavailable']) {
    assert.equal(finished({...sample,collection},end),false)
    assert.equal(finished(sample,{...end,collection}),false)
  }
  assert.equal(resting({...active,collection:'paused'},false),'sleep')
  assert.equal(resting({...active,collection:'unavailable'},false),'idle')
  assert.equal(resting(undefined,false),'idle')
  assert.equal(resting(active,true),'work')
  assert.equal(resting({...sample,task:'unconfirmed'},false),'idle')
  assert.equal(resting(sample,true),'sleep')
  assert.equal(sleepAfterMs,300000)
})
test('distinguish zero, absent, unavailable, pending, and active', () => {
  assert.deepEqual(bubble({...sample,today:{state:'known',tokens:0}},false),['今日  0 Token','待机中'])
  assert.equal(bubble({...sample,today:{state:'empty'}},false)[0],'今日  无记录')
  assert.equal(bubble({...sample,today:{state:'unavailable'}},false)[0],'今日  —')
  assert.equal(bubble(undefined,true)[1],'Unavailable')
  assert.equal(bubble({...sample,task:'unconfirmed'},false)[1],'未见结束')
  assert.deepEqual(bubble(active,true),['Today  94,600 Token','Running'])
})
test('the atlas, animation sequence, and reduced-motion frames agree', () => {
  const png = readFileSync(new URL('../ui/poses.png',import.meta.url))
  assert.deepEqual([png.readUInt32BE(16),png.readUInt32BE(20),png[25]],[512,320,6])
  assert.deepEqual(Object.keys(times),['idle','work','celebrate','sleep','wave'])
  for(const [pose,frames] of Object.entries(times)){
    assert.equal(frames.length,8)
    assert.ok(frames[keyframes[pose]]>0)
  }
  assert.equal(times.celebrate.reduce((a,b)=>a+b),1200)
  assert.equal(times.wave.reduce((a,b)=>a+b),1000)
})
test('entry runs against the public contract alone',async()=>{
  const ctx={views:{async open(id,initial){assert.equal(id,'buddy');assert.equal(initial,null)}},
    activity:{async summary(){return active}}}
  await extension.commands.show(ctx)
  assert.equal(await extension.onRequest(ctx,'buddy','summary'),active)
  await assert.rejects(extension.onRequest(ctx,'buddy','other'), /Unknown request/)
})
