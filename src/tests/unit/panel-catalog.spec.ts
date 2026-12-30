import { describe,it,expect,vi,beforeEach,afterEach } from 'vitest'
import { ref,defineComponent,h,nextTick } from 'vue'
import { mount,flushPromises,type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory,createRouter,RouterView } from 'vue-router'
import { createPinia } from 'pinia'
import { catalogKey,panelCatalog,type PanelKey,type PanelRecord } from '../../features/extensions/panelCatalog'
import Rows from '../../features/extensions/PanelRows.vue'
import Page from '../../features/extensions/ExtensionPanel.vue'
const record=(id:string):PanelRecord=>({id,digest:'v1',granted:null,version:'1.0',title:{zh:id,en:id},description:{zh:'离线',en:'Local panel'},domains:['example.invalid'],retained:{zh:'偏好',en:'Preferences'}})
function fixture(initial:PanelRecord[]|null,storage:Pick<Storage,'getItem'|'setItem'>=localStorage) {
  const records=ref<PanelRecord[]|null>(initial)
  function update(k:PanelKey,newGrant:string|null){
    records.value=records.value?.map(r=>r.id===k.id&&r.digest===k.digest?{...r,granted:newGrant}:r)??null
  }
  const release=vi.fn(),open=vi.fn(async (_k:PanelKey,_node:HTMLElement)=>release)
  const grant=vi.fn(async(k:PanelKey)=>update(k,k.digest)),revoke=vi.fn(async(k:PanelKey)=>update(k,null))
  return {records,open,grant,revoke,release,c:panelCatalog({records,open,grant,revoke},storage)}
}
let wrapper:VueWrapper|undefined
beforeEach(()=>{localStorage.clear();localStorage.setItem('ui.language','en')})
afterEach(()=>{wrapper?.unmount();wrapper=undefined;document.body.replaceChildren()})
describe('Registered panel UX; no production bridge',()=>{
  it('pins are presentation, never grants; defers cleanup until registration arrives and drops changed digests',async()=>{
    const f=fixture(null);const a=record('one'),b=record('two')
    f.c.pin(a,true);expect(f.c.pinned.value).toEqual([])
    f.records.value=[a,b];await f.c.enable(a,true);await f.c.enable(b,true)
    const fresh=fixture(null)
    expect(fresh.c.pinned.value).toEqual([]);expect(fresh.grant).not.toHaveBeenCalled()
    fresh.records.value=[{...a,granted:a.digest},{...b,granted:b.digest}]
    await nextTick();expect(fresh.c.pinned.value.map(r=>r.id)).toEqual(['one','two'])
    fresh.c.move(b,0);expect(fresh.c.pinned.value.map(r=>r.id)).toEqual(['two','one'])
    fresh.c.pin(a,false);expect(fresh.c.find('one')?.granted).toBe('v1')
    fresh.records.value=[{...b,digest:'v2',granted:b.digest}]
    await nextTick();expect(fresh.c.pinned.value).toEqual([])
    await expect(fresh.c.enable(b,true)).rejects.toThrow();expect(fresh.grant).not.toHaveBeenCalled()
  })
  it('persists no package properties and reports a pref write error without granting anything',async()=>{
    const a=record('one'),setItem=vi.fn((_key:string,_value:string)=>{throw Error('full')})
    const f=fixture([{...a,granted:a.digest}],{getItem:()=>'{',setItem});f.c.pin(a,true)
    expect(f.c.prefError.value).toBe(true);expect(JSON.parse(setItem.mock.calls[0][1])).toEqual([{id:'one',digest:'v1'}]);expect(f.grant).not.toHaveBeenCalled()
  })
  it('releases a late view if contents changed during open',async()=>{
    const a=record('one');const f=fixture([{...a,granted:a.digest}])
    let resolve!:(close:()=>void)=>void;const close=vi.fn()
    f.open.mockImplementationOnce(()=>new Promise<typeof f.release>(r=>{resolve=r as (close:()=>void)=>void}))
    const pending=f.c.open(a,document.createElement('div'));f.records.value=[{...a,digest:'changed'}];resolve(close)
    await expect(pending).rejects.toThrow();expect(close).toHaveBeenCalledOnce()
  })
  it('from actual center rows: cancel issues nothing, grant/open failure, retry, leave, unpin, reorder, revoke and expired route',async()=>{
    const a=record('one'),b=record('two'),f=fixture([a,b])
    const center=defineComponent(()=>()=>h(Rows,{enabledOnly:false}))
    const router=createRouter({history:createMemoryHistory(),routes:[{name:'extensionCenter',path:'/center',component:center},{name:'extensionPanel',path:'/panel',component:Page}]})
    await router.push({name:'extensionCenter'})
    wrapper=mount(defineComponent(()=>()=>h(RouterView)),{attachTo:document.body,global:{plugins:[createPinia(),router],provide:{[catalogKey as symbol]:f.c}}})
    const button=(label:string,row?:string)=>{const scope=row?wrapper!.get('#extension-'+row):wrapper!;return scope.findAll('button').find(b=>b.text()===label)!}
    const click=async(label:string,row?:string)=>{await button(label,row).trigger('click');await flushPromises()}
    await click('Enable…','one');expect(wrapper.text()).toContain('example.invalid');await click('Cancel');expect(f.grant).not.toHaveBeenCalled();expect(f.open).not.toHaveBeenCalled()
    f.open.mockRejectedValueOnce(Error('not opened'));await click('Enable…','one');await click('Enable and open')
    expect(wrapper.text()).toContain('enabled but could not open');expect(f.c.pinned.value.map(r=>r.id)).toEqual(['one'])
    await click('Retry');expect(f.open).toHaveBeenCalledTimes(2);await router.push({name:'extensionCenter'});await flushPromises();expect(f.release).toHaveBeenCalledOnce()
    await click('Unpin','one');expect(button('Open','one').exists()).toBe(true);await click('Pin to sidebar','one')
    await click('Enable…','two');await click('Enable and open');await router.push({name:'extensionCenter'});await flushPromises()
    await click('Move up','two');expect(f.c.pinned.value.map(r=>r.id)).toEqual(['two','one'])
    await click('Disable','two');expect(f.c.pinned.value.map(r=>r.id)).toEqual(['one']);expect(button('Enable…','two').exists()).toBe(true)
    await router.push({name:'extensionPanel',query:{panel:'two'}});await flushPromises();expect(router.currentRoute.value).toMatchObject({name:'extensionCenter',query:{entry:'two',panelStatus:'unavailable'}})
    await router.push({name:'extensionPanel',query:{panel:'unknown'}});await flushPromises();expect(router.currentRoute.value.name).toBe('extensionCenter')
  })
})
