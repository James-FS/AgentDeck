<script setup lang="ts">
import {ref,watch} from 'vue'
import {useRoute,useRouter} from 'vue-router'
import {usePreferences} from '../../app/preferences'
import {granted,usePanelCatalog} from './panelCatalog'
const route=useRoute(),router=useRouter(),ui=usePreferences(),panels=usePanelCatalog()
const anchor=ref<HTMLElement>(),status=ref<'loading'|'open'|'failed'>('loading'),attempt=ref(0)
watch(()=>[route.query.panel,panels.ready.value,panels.find(route.query.panel)?.digest,panels.find(route.query.panel)?.granted,anchor.value,attempt.value] as const,
 async([id,ready,,,el],_,cleanup)=>{
  if(!ready||route.name!=='extensionPanel')return
  const row=panels.find(id)
  if(!row||!granted(row)){
    await router.replace({name:'extensionCenter',query:{...(typeof id==='string'&&row?{entry:id}:{}),panelStatus:'unavailable'}});return
  }
  if(!el)return
  let active=true,close:(()=>void)|undefined
  cleanup(()=>{active=false;close?.()})
  status.value='loading'
  try{
    const dispose=await panels.open(row,el)
    if(!active){dispose();return}
    close=dispose;status.value='open'
  }catch{if(active)status.value='failed'}
 },{immediate:true,flush:'post'})
const zh=()=>ui.locale==='zh'
</script>
<template>
  <section class="panel-host">
    <h1>{{panels.find(route.query.panel)?.title[ui.locale]||ui.t.extensionCenter}}</h1>
    <p v-if="status==='failed'" role="alert">{{zh()?'面板仍已启用，但打开失败。':'The panel is enabled but could not open.'}}
      <button @click="attempt++">{{zh()?'重试':'Retry'}}</button>
      <RouterLink :to="{name:'extensionCenter',query:{entry:route.query.panel}}">{{ui.t.extensionCenter}}</RouterLink>
    </p>
    <p v-else-if="status==='loading'" role="status">{{ui.t.desktop.loading}}</p>
    <div ref="anchor" class="panel-anchor"/>
  </section>
</template>
<style scoped>.panel-host {padding:var(--gutter);display:grid;grid-template-rows:auto auto 1fr;min-height:100%}.panel-anchor {min-width:0;min-height:0}</style>
