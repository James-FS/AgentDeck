import test from 'node:test'
import assert from 'node:assert/strict'
import {startProcess} from './start-process.mjs'
import {observer} from './checks.mjs'
import {once} from 'node:events'
test('captures spawn even if the caller performs asynchronous setup afterwards',{timeout:3000},async()=>{
  const {proc,started}=startProcess(process.execPath,['-e',''],{stdio:'ignore'})
  const exit=once(proc,'exit');const o=await observer()
  try{await started;assert.ok(proc.pid);assert.equal((await exit)[0],0)}finally{await o.close()}
})
test('missing isolated executable is a rejection, not an unbounded wait',{timeout:3000},async()=>{
  const {started}=startProcess('agentdeck-not-a-real-executable-for-proof',[],{stdio:'ignore'})
  await assert.rejects(started,{code:'ENOENT'})
})
