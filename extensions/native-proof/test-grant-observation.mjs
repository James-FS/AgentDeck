import test from 'node:test'
import assert from 'node:assert/strict'
import {observeGrants} from './checks.mjs'

test('fixed diagnostics distinguish denial, missing transport, and nonsettling transport', {timeout:10000},async()=>{
  try{
    delete globalThis.__TAURI_INTERNALS__
    assert.deepEqual(await observeGrants(),Array(3).fill('no-native-transport'))
    globalThis.__TAURI_INTERNALS__={invoke:async command=>{
      if(command==='exn_offline_canary')throw 'Unsupported'
      if(command==='plugin:window|is_maximized')throw 'not permitted'
      return new Promise(()=>{})
    }}
    assert.deepEqual(await observeGrants(),['denied','denied','not-settled'])
    globalThis.__TAURI_INTERNALS__={invoke:async command=>
      command==='exn_offline_canary'?'exn-constant':command==='probe'?{name:'AgentDeck P0'}:false}
    assert.deepEqual(await observeGrants(),['allowed','allowed','allowed'])
  }finally{delete globalThis.__TAURI_INTERNALS__}
})
