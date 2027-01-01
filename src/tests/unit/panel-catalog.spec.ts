import { describe,it,expect,vi,beforeEach,afterEach } from 'vitest'
import { ref,defineComponent,h,nextTick } from 'vue'
import { mount,flushPromises,type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory,createRouter,RouterView } from 'vue-router'
import { createPinia } from 'pinia'
import { catalogKey,panelCatalog,type PanelKey,type PanelRecord } from '../../features/extensions/panelCatalog'
import Center from '../../features/extensions/ExtensionCenter.vue'
import { useDesktop } from '../../app/desktop'
import type { DesktopState_Serialize } from '../../generated/bindings'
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
beforeEach(()=>{localStorage.clear();localStorage.setItem('ui.language','en');vi.stubGlobal('isTauri',true);Object.defineProperty(Element.prototype,'scrollIntoView',{configurable:true,value:vi.fn()})})
afterEach(()=>{wrapper?.unmount();wrapper=undefined;document.body.replaceChildren();vi.unstubAllGlobals()})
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
  async function openCenter(f:ReturnType<typeof fixture>, entry?:string, loaded=true) {
    const router=createRouter({history:createMemoryHistory(),routes:[{name:'extensionCenter',path:'/center',component:Center},{name:'extensionPanel',path:'/panel',component:Page}]})
    await router.push({name:'extensionCenter',query:entry?{entry}:{}})
    const pinia=createPinia()
    const desktop=useDesktop(pinia)
    const initial:DesktopState_Serialize={extensions:[],version:'0.1.0',collection_paused:false,autostart_enabled:false,autostart_supported:true,autostart_error:null,tray_ready:true,tray_reason:null,app_data_dir:'/fixture',watcher_sources:[],watcher_error:null,refresh_error:null,last_scan_at:null,last_usage_refresh_at:null,scan_failure:null,usage_failed:false,library_error:null}
    if(loaded)desktop.state=initial
    wrapper=mount(defineComponent(()=>()=>h(RouterView)),{attachTo:document.body,global:{plugins:[pinia,router],provide:{[catalogKey as symbol]:f.c}}})
    await flushPromises()
    const view=wrapper
    const button=(label:string)=>view.findAll('button').find(b=>b.text()===label)!
    const click=async(label:string)=>{await button(label).trigger('click');await flushPromises()}
    const detail=async(id:string)=>{await view.get('#extension-'+id).trigger('click');await flushPromises();expect(router.currentRoute.value.query.entry).toBe(id)}
    return {router,view,button,click,detail,desktop,initial}
  }
  it('from actual center: catalog, cancel, grant/open failure, retry, return, unpin, reorder, revoke and expired route',async()=>{
    const a=record('one'),b=record('two'),f=fixture([a,b])
    const {router,view,button,click,detail}=await openCenter(f)
    expect(view.findAll('.extension-card')).toHaveLength(2)
    expect(view.findAll('.extension-enabled-row')).toHaveLength(0)
    expect(f.grant).not.toHaveBeenCalled()
    await detail('one')
    await click('Enable…');expect(view.text()).toContain('example.invalid');await click('Cancel');expect(f.grant).not.toHaveBeenCalled();expect(f.open).not.toHaveBeenCalled()
    f.open.mockRejectedValueOnce(Error('not opened'));await click('Enable…');await click('Enable and open')
    expect(view.text()).toContain('enabled but could not open');expect(f.c.pinned.value.map(r=>r.id)).toEqual(['one'])
    await click('Retry');expect(f.open).toHaveBeenCalledTimes(2)
    await view.get('.panel-host header a').trigger('click');await flushPromises()
    expect(router.currentRoute.value.query.entry).toBe('one');expect(f.release).toHaveBeenCalledOnce()
    await click('Unpin');expect(button('Open').exists()).toBe(true);await click('Pin to sidebar')
    await view.get('.extension-back').trigger('click');await flushPromises()
    expect(view.findAll('.extension-card')).toHaveLength(1)
    expect(view.findAll('.extension-enabled-row')).toHaveLength(1)
    expect(document.activeElement?.id).toBe('extension-one')
    await detail('two');await click('Enable…');await click('Enable and open')
    await view.get('.panel-host header a').trigger('click');await flushPromises()
    await click('Move up');expect(f.c.pinned.value.map(r=>r.id)).toEqual(['two','one'])
    await view.get('.extension-back').trigger('click');await flushPromises()
    const rows=view.findAll('.extension-enabled-row')
    expect(rows.map(row=>row.get('.extension-entry').attributes('id'))).toEqual(['extension-two','extension-one'])
    await rows[0].get('.extension-drag').trigger('dragstart',{dataTransfer:{setData:vi.fn()}})
    await rows[1].trigger('drop');await flushPromises()
    expect(f.c.pinned.value.map(r=>r.id)).toEqual(['one','two'])
    await detail('two')
    await click('Disable');expect(f.c.pinned.value.map(r=>r.id)).toEqual(['one']);expect(button('Enable…').exists()).toBe(true)
    await router.push({name:'extensionPanel',query:{panel:'two'}});await flushPromises();expect(router.currentRoute.value).toMatchObject({name:'extensionCenter',query:{entry:'two',panelStatus:'unavailable'}})
    await router.push({name:'extensionPanel',query:{panel:'unknown'}});await flushPromises();expect(router.currentRoute.value.name).toBe('extensionCenter')
    const row=view.get('.extension-enabled-row')
    await row.get('button').trigger('click');await flushPromises()
    expect(router.currentRoute.value.query).toMatchObject({panel:'one',returnFocus:'one'})
    await view.get('.panel-host header a').trigger('click');await flushPromises()
    expect(router.currentRoute.value.query.focus).toBe('one')
    expect(document.activeElement?.id).toBe('extension-one')
  })
  it('focuses an existing panel deep link when the desktop state arrives without any overlays',async()=>{
    const f=fixture([record('one')])
    const {view,desktop,initial}=await openCenter(f,'one',false)
    expect(view.find('#extension-one').exists()).toBe(false)
    desktop.state=initial
    await flushPromises()
    expect(view.find('#extension-one').exists()).toBe(true)
    expect(document.activeElement?.id).toBe('extension-one')
  })
  it('does not reuse a confirmation after the package digest changes',async()=>{
    const a=record('one'),f=fixture([a])
    const {view,click}=await openCenter(f,'one')
    await click('Enable…')
    expect(view.get('fieldset').text()).toContain('example.invalid')
    f.records.value=[{...a,digest:'v2',domains:['updated.invalid']}]
    await flushPromises()
    expect(view.find('fieldset').exists()).toBe(false)
    expect(f.grant).not.toHaveBeenCalled()
    await click('Enable…')
    expect(view.get('fieldset').text()).toContain('updated.invalid')
  })
  it('a confirmed grant that finishes after navigation never steals the new detail',async()=>{
    const a=record('one'),b=record('two'),f=fixture([a,b])
    const {router,view,click,button}=await openCenter(f,'one')
    let finish!:()=>void
    f.grant.mockImplementationOnce(()=>new Promise<void>(resolve=>{finish=()=>{f.records.value=[{...a,granted:a.digest},b];resolve()}}))
    await click('Enable…')
    await button('Enable and open').trigger('click')
    await flushPromises()
    await router.push({name:'extensionCenter',query:{entry:'two'}})
    await flushPromises()
    finish();await flushPromises()
    expect(f.grant).toHaveBeenCalledWith({id:'one',digest:'v1'})
    expect(f.open).not.toHaveBeenCalled()
    expect(router.currentRoute.value.query.entry).toBe('two')
    expect(view.find('#extension-two').exists()).toBe(true)
  })
  it('never portrays a missing registration as an available or installable extension',async()=>{
    const f=fixture([record('one')]);const {router,view}=await openCenter(f,'unregistered-id')
    expect(view.text()).toContain('Extension unavailable.')
    expect(f.grant).not.toHaveBeenCalled()
    await router.push({name:'extensionCenter'});await flushPromises()
    expect(view.findAll('.extension-card')).toHaveLength(1)
    expect(view.find('#extension-unregistered-id').exists()).toBe(false)
    expect(view.text()).not.toContain('Install')
  })
})
