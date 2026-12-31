import { computed, inject, ref, shallowRef, watch, type InjectionKey, type Ref } from 'vue'

type Localized = { zh: string; en: string }
export type PanelKey = { id: string; digest: string }
/** Received from the trusted host. A pin or route is never an authorization. */
export interface PanelRecord extends PanelKey {
  title: Localized; description: Localized; version: string
  domains: readonly string[]; retained: Localized; granted: string | null
}
type Host = {
  records: Readonly<Ref<readonly PanelRecord[] | null>>
  grant(key: PanelKey): Promise<void>; revoke(key: PanelKey): Promise<void>
  /** The native owner is responsible for bounds, private instance binding and teardown. */
  open(key: PanelKey, anchor: HTMLElement): Promise<() => void>
}
type StoragePort = Pick<Storage,'getItem'|'setItem'>
const setting = 'ui.extensionPanelPins.v1'
const valid = (x: unknown): x is PanelKey => !!x && typeof x === 'object' && 'id' in x && typeof x.id === 'string' && 'digest' in x && typeof x.digest === 'string'
const identity = ({id,digest}:PanelKey):PanelKey=>({id,digest})
const same = (a:PanelKey,b:PanelKey) => a.id===b.id && a.digest===b.digest
export const granted = (p:PanelRecord) => !!p.digest && p.granted===p.digest
export function panelCatalog(host:Host, storage?:StoragePort) {
  let stored: unknown
  try { stored=JSON.parse(storage?.getItem(setting) ?? '[]') } catch { stored=[] }
  const pins=ref<PanelKey[]>(Array.isArray(stored)?stored.slice(0,128).filter(valid).map(identity):[])
  const rows=computed(()=>host.records.value ?? [])
  const find=(id: unknown)=>typeof id==='string'?rows.value.find(r=>r.id===id):undefined
  const confirmed=(key:PanelKey)=>{const r=find(key.id);return !!r&&same(r,key)&&granted(r)}
  const pinned=computed(()=>pins.value.flatMap(k=>{const r=find(k.id);return r&&confirmed(k)?[r]:[]}))
  const prefError=ref(false)
  function save(next:PanelKey[]) {
    try {storage?.setItem(setting,JSON.stringify(next));prefError.value=false}
    catch {prefError.value=true}
    pins.value=next
  }
  watch(host.records,records=>{
    if(!records)return
    const next=pins.value.filter((k,i,s)=>confirmed(k)&&s.findIndex(x=>x.id===k.id)===i)
    if(next.length!==pins.value.length)save(next)
  },{immediate:true})
  function pin(key:PanelKey,value:boolean) {
    if(value&&!confirmed(key))return
    const present=pins.value.some(k=>same(k,key));if(present===value)return
    save(value?[...pins.value,identity(key)]:pins.value.filter(k=>!same(k,key)))
  }
  function move(key:PanelKey,to:number){
    const old=pins.value.findIndex(p=>same(p,key))
    if(old<0||!confirmed(key)||to<0||to>=pins.value.length||to===old)return
    const next=pins.value.slice();next.splice(to,0,next.splice(old,1)[0]);save(next)
  }
  const keyOf=(p:PanelKey)=>identity(p)
  async function enable(key:PanelKey,alsoPin:boolean){
    const r=find(key.id);if(!r||!same(r,key))throw Error('changed')
    await host.grant(keyOf(key))
    if(!confirmed(key))throw Error('changed')
    pin(key,alsoPin)
  }
  async function disable(key:PanelKey){
    if(!confirmed(key))throw Error('changed')
    await host.revoke(keyOf(key))
    if(confirmed(key))throw Error('still granted')
    pin(key,false)
  }
  async function open(key:PanelKey,anchor:HTMLElement){
    if(!confirmed(key))throw Error('changed')
    const close=await host.open(keyOf(key),anchor)
    if(!confirmed(key)){close();throw Error('changed')}
    return close
  }
  return {rows,ready:computed(()=>host.records.value!==null),pinned,prefError,find,pin,move,enable,disable,open}
}
export type Catalog = ReturnType<typeof panelCatalog>
export const catalogKey:InjectionKey<Catalog>=Symbol('registered-extension-panels')
// EXN-01 review is not complete. No production transport, fake registrations or native commands.
const noHost = async ():Promise<never>=>{throw Error('unavailable')}
const empty = panelCatalog({records:shallowRef([]),grant:noHost,revoke:noHost,open:noHost})
export const usePanelCatalog=()=>inject(catalogKey,empty)
