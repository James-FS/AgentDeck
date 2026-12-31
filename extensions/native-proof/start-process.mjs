import {spawn} from 'node:child_process'
import {once} from 'node:events'
/** Attach before any asynchronous setup to capture very short-lived processes. */
export function startProcess(file,args,options){
  const proc=spawn(file,args,options)
  return {proc,started:once(proc,'spawn')}
}
