<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { ArrowLeft, BookOpen, ChevronRight, GripVertical, Newspaper, Puzzle } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import { useDesktop } from '../../app/desktop'
import type { ExtensionAction, ExtensionInfo } from '../../generated/bindings'
import PanelDetails from './PanelDetails.vue'
import LocalExtensionDetails from './LocalExtensionDetails.vue'
import { granted, usePanelCatalog, type PanelKey } from './panelCatalog'
import { useExtensions } from './useExtensions'
import SettingGroup from '../../shared/SettingGroup.vue'
import ReferenceLink from '../../shared/ReferenceLink.vue'
import chestnutPreview from './assets/chestnut-preview.webp'
import newsPreviewZh from './assets/news-preview-zh.webp'
import newsPreviewEn from './assets/news-preview-en.webp'

const ui=usePreferences(),desktop=useDesktop(),route=useRoute(),router=useRouter()
const panels=usePanelCatalog(),native=isTauri()
const { entries:local, labels, pending, failure, run }=useExtensions()
const text=computed(()=>ui.locale==='zh'?{
  enabled:'已启用',available:'可用扩展',emptyEnabled:'暂无已启用的扩展。',emptyAvailable:'暂无其他可用扩展。',local:'内置 · 桌面浮窗',panel:'内置 · 面板',registeredLocal:'已注册 · 桌面浮窗',registeredPanel:'已注册 · 面板',
  details:'查看详情',off:'未启用',changed:'内容已更新，需重新确认',unavailable:'扩展不可用，请检查注册状态。',open:'打开',
  back:'返回扩展中心',author:'开发扩展',authorHint:'参照 .adext 示例在隔离 Debug 实例开发。正式版仅包含内置包。',guide:'扩展开发说明',
  preview:'预览 · 模拟数据',prefError:'侧栏偏好本次已更改，但未能保存。',
}:{
  enabled:'Enabled',available:'Available extensions',emptyEnabled:'No extensions enabled.',emptyAvailable:'No other extensions available.',local:'Built-in · Desktop overlay',panel:'Built-in · Panel',registeredLocal:'Registered · Desktop overlay',registeredPanel:'Registered · Panel',
  details:'View details',off:'Disabled',changed:'Package updated; review again',unavailable:'Extension unavailable. Check its registration.',open:'Open',
  back:'Back to Extension Center',author:'Develop extensions',authorHint:'Use the .adext example in an isolated Debug instance. Release builds contain only built-in packages.',guide:'Extension development guide',
  preview:'Preview · Sample data',prefError:'Sidebar preferences changed for this session but could not be saved.',
})
const items=computed(()=>[
  ...panels.rows.value.map(panel=>({
    kind:'panel' as const,panel,id:panel.id,name:panel.title[ui.locale],description:panel.description[ui.locale],version:panel.version,icon:null,
    enabled:granted(panel),type:panel.id==='agentdeck.news'?text.value.panel:text.value.registeredPanel,status:granted(panel)?text.value.enabled:panel.granted?text.value.changed:text.value.off,
    preview:panel.id==='agentdeck.news'?(ui.locale==='zh'?newsPreviewZh:newsPreviewEn):undefined,
  })),
  ...local.value.map(entry=>({
    kind:'local' as const,entry,id:entry.id,name:entry.displayName,description:entry.descriptionText,version:entry.version,icon:entry.icon,
    enabled:entry.enabled,type:entry.id==='agentdeck.chestnut'?text.value.local:text.value.registeredLocal,status:!entry.enabled?text.value.off:entry.visible?labels.value.visible:labels.value.hidden,
    preview:entry.id==='agentdeck.chestnut'?chestnutPreview:undefined,
  })),
])
type Item=typeof items.value[number]
const selected=computed(()=>typeof route.query.entry==='string'?items.value.find(item=>item.id===route.query.entry):undefined)
const catalogLoading=computed(()=>!desktop.state||!panels.ready.value)
const enabled=computed(()=>{
  const pinned=panels.pinned.value.map(p=>p.id)
  return items.value.filter(item=>item.enabled).sort((a,b)=>{
    const i=pinned.indexOf(a.id),j=pinned.indexOf(b.id)
    return (i<0?Number.MAX_SAFE_INTEGER:i)-(j<0?Number.MAX_SAFE_INTEGER:j)
  })
})
const available=computed(()=>items.value.filter(item=>!item.enabled))
const drag=ref<PanelKey>()
const pinIndex=(item:Item)=>item.kind==='panel'?panels.pinned.value.findIndex(p=>p.id===item.id&&p.digest===item.panel.digest):-1
function startDrag(item:Item,event:DragEvent){
  if(item.kind!=='panel'||pinIndex(item)<0)return
  drag.value={id:item.id,digest:item.panel.digest}
  if(event.dataTransfer){event.dataTransfer.effectAllowed='move';event.dataTransfer.setData('text/plain',item.id)}
}
function drop(item:Item){
  if(drag.value&&pinIndex(item)>=0)panels.move(drag.value,pinIndex(item))
  drag.value=undefined
}
async function localAction(entry:ExtensionInfo,action:ExtensionAction){
  if(pending.value||desktop.stateError)return
  const current=local.value.find(e=>e.id===entry.id)
  if(!current || (action==='Enable'?current.enabled:!current.enabled))return
  await run(current,action)
}
function open(item:Item){
  if(item.kind==='panel'){
    if(granted(item.panel))void router.push({name:'extensionPanel',query:{panel:item.id,returnFocus:item.id}})
  }else void localAction(item.entry,item.entry.visible?'Hide':'Show')
}
async function locate(id:unknown){
  if(typeof id!=='string'||!items.value.some(item=>item.id===id)||route.name!=='extensionCenter')return
  await nextTick()
  if(route.name!=='extensionCenter')return
  const row=document.getElementById('extension-'+id)
  row?.focus({preventScroll:true});row?.scrollIntoView({block:'nearest'})
}
function repeat(event:Event){if(route.query.entry===(event as CustomEvent<unknown>).detail)void locate(route.query.entry)}
onMounted(()=>window.addEventListener('focus-extension-entry',repeat))
onUnmounted(()=>window.removeEventListener('focus-extension-entry',repeat))
watch(()=>[route.query.entry,route.query.focus,catalogLoading.value,items.value.map(item=>item.id).join('|'),selected.value?.kind==='panel'?selected.value.panel.digest:undefined],()=>{void locate(route.query.entry??route.query.focus)},{flush:'post',immediate:true})
</script>

<template>
  <article class="extension-center">
    <header data-tauri-drag-region="deep"><h1>{{ ui.t.extensionCenter }}</h1></header>
    <p v-if="route.query.panelStatus==='unavailable'" role="status">{{ui.locale==='zh'?'面板不可用，请检查注册或重新确认权限。':'This panel is unavailable. Check its registration or review permissions again.'}}</p>
    <p v-if="!native">{{ ui.t.desktop.desktopOnly }}</p>
    <p v-else-if="desktop.stateError" role="alert">{{ ui.t.desktop.errors.Event }}</p>
    <p v-else-if="catalogLoading" role="status">{{ ui.t.desktop.loading }}</p>
    <template v-else>
      <p v-if="failure" role="alert">{{ failure }}</p>
      <p v-if="panels.prefError.value" role="alert">{{ text.prefError }}</p>
      <template v-if="typeof route.query.entry==='string'">
        <RouterLink class="extension-back" :to="{name:'extensionCenter',query:selected?{focus:selected.id}:{}}"><ArrowLeft :size="16" aria-hidden="true"/>{{ text.back }}</RouterLink>
        <PanelDetails v-if="selected?.kind==='panel'" :key="selected.id+':'+selected.panel.digest" :panel="selected.panel"/>
        <LocalExtensionDetails v-else-if="selected?.kind==='local'" :key="selected.id" :entry="selected.entry" :pending="pending" @action="localAction"/>
        <p v-else role="status">{{ text.unavailable }}</p>
      </template>
      <template v-else>
        <section class="extension-section" aria-labelledby="enabled-extensions">
          <h2 id="enabled-extensions">{{ text.enabled }} <small>{{ enabled.length }}</small></h2>
          <p v-if="!enabled.length" class="extension-empty">{{ text.emptyEnabled }}</p>
          <div v-else class="extension-enabled-list">
            <div v-for="item in enabled" :key="item.id" class="extension-enabled-row" @dragover.prevent @drop.prevent="drop(item)">
              <span v-if="pinIndex(item)>=0&&panels.pinned.value.length>1" class="extension-drag" draggable="true" aria-hidden="true" @dragstart="startDrag(item,$event)" @dragend="drag=undefined"><GripVertical :size="16"/></span>
              <RouterLink :id="'extension-'+item.id" class="extension-entry" :to="{name:'extensionCenter',query:{entry:item.id}}">
                <span class="extension-mark"><img v-if="item.icon" :src="'data:image/png;base64,'+item.icon" width="32" height="32" alt=""/><component v-else :is="item.id==='agentdeck.news'?Newspaper:Puzzle" :size="22" aria-hidden="true"/></span>
                <span class="extension-entry-copy"><strong>{{item.name}}</strong><small>{{item.type}} · <span class="extension-state-active">{{item.status}}</span></small></span>
                <ChevronRight :size="16" aria-hidden="true"/>
              </RouterLink>
              <button type="button" :disabled="item.kind==='local'&&pending" :aria-label="(item.kind==='panel'?text.open:item.entry.visible?labels.hide:item.entry.displayTitle)+' · '+item.name" @click="open(item)">{{item.kind==='panel'?text.open:item.entry.visible?labels.hide:item.entry.displayTitle}}</button>
              <p v-if="item.kind==='local'&&item.entry.failed" role="alert">{{ labels.failed }}</p>
            </div>
          </div>
        </section>
        <section class="extension-section" aria-labelledby="available-extensions">
          <h2 id="available-extensions">{{ text.available }} <small>{{ available.length }}</small></h2>
          <p v-if="!available.length" class="extension-empty">{{ text.emptyAvailable }}</p>
          <div v-else class="extension-gallery">
            <RouterLink v-for="item in available" :id="'extension-'+item.id" :key="item.id" class="extension-card" :to="{name:'extensionCenter',query:{entry:item.id}}">
              <div v-if="item.preview" class="extension-preview">
                <img :src="item.preview" width="600" height="240" alt=""/>
                <small>{{ text.preview }}</small>
              </div>
              <div v-else class="extension-card-mark"><img v-if="item.icon" :src="'data:image/png;base64,'+item.icon" width="48" height="48" alt=""/><component v-else :is="item.id==='agentdeck.news'?Newspaper:Puzzle" :size="32" aria-hidden="true"/></div>
              <div class="extension-card-copy">
                <div class="extension-card-title"><strong>{{ item.name }}</strong><small>v{{ item.version }}</small></div>
                <small>{{ item.type }} · {{ item.status }}</small>
                <p>{{ item.description }}</p>
                <small v-if="item.preview" class="extension-compact-preview-label">{{ text.preview }}</small>
                <span class="extension-card-cta">{{ text.details }} <ChevronRight :size="14" aria-hidden="true"/></span>
              </div>
            </RouterLink>
          </div>
        </section>
        <SettingGroup :title="text.author">
          <template #description>{{text.authorHint}}</template>
          <ReferenceLink :title="text.guide" :icon="BookOpen" url="https://github.com/James-FS/AgentDeck/blob/main/extensions/chestnut/README.md"/>
        </SettingGroup>
      </template>
    </template>
  </article>
</template>

<style>
.extension-center { display:grid; align-content:start; gap:var(--s-4); max-width:960px; padding:var(--gutter); container-type:inline-size }
.extension-center > header { padding:0; padding-inline-end:var(--caption-width,0px) }
.extension-center > p { margin:0 }
.extension-center .extension-section { min-width:0 }
.extension-section h2 { display:flex; gap:var(--s-2); align-items:baseline; font-size:var(--title); margin:0 0 var(--s-3); font-weight:600 }
.extension-section h2 small { font-variant-numeric:tabular-nums; font-weight:400 }
.extension-empty { color:var(--quiet); margin:0; padding-block:var(--s-1) }
.extension-enabled-list { border:1px solid var(--line); border-radius:var(--r-sm); background:var(--panel) }
.extension-enabled-row { display:flex; gap:var(--s-2); align-items:center; flex-wrap:wrap; padding:var(--s-2) var(--s-3); min-width:0 }
.extension-enabled-row+.extension-enabled-row { border-top:1px solid var(--line) }
.extension-enabled-row > p { flex-basis:100%; margin:0 }
.extension-entry { display:flex; flex:1 1 230px; min-width:0; align-items:center; gap:var(--s-3); padding:var(--s-2); border-radius:var(--r-xs); color:var(--ink); text-decoration:none }
.extension-entry:hover { background:var(--hover) }
.extension-entry-copy { display:grid; flex:1; min-width:0; gap:var(--s-1) }
.extension-entry-copy strong { font-size:var(--body); overflow-wrap:anywhere }
.extension-entry-copy small { font-size:var(--meta); overflow-wrap:anywhere }
.extension-mark,.extension-detail-mark { display:grid; place-items:center; flex:none; color:var(--quiet) }
.extension-mark img,.extension-detail-mark img,.extension-card-mark img { object-fit:contain; image-rendering:pixelated }
.extension-drag { display:grid; place-items:center; flex:none; cursor:grab; color:var(--quiet); padding-block:var(--s-2) }
.extension-gallery { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(260px,100%),1fr)); gap:var(--s-3) }
.extension-card { min-width:0; max-width:460px; display:flex; flex-direction:column; border:1px solid var(--line); border-radius:var(--r-sm); background:var(--panel); color:var(--ink); text-decoration:none; overflow:hidden }
.extension-card:hover { background:var(--hover); border-color:var(--line-strong) }
.extension-preview { position:relative; border-bottom:1px solid var(--line); aspect-ratio:2.5; overflow:hidden; background:var(--surface) }
.extension-preview img { display:block; width:100%; height:100%; object-fit:cover }
.extension-preview small { position:absolute; bottom:var(--s-2); right:var(--s-2); border:1px solid var(--line); background:var(--panel); color:var(--quiet); border-radius:var(--r-xs); padding:2px 5px; font-size:var(--small) }
.extension-card-mark { display:grid; place-items:center; aspect-ratio:2.5; color:var(--quiet); border-bottom:1px solid var(--line); background:var(--surface) }
.extension-card-copy { display:grid; flex:1; gap:var(--s-1); min-width:0; padding:var(--s-3) }
.extension-card-title { display:flex; flex-wrap:wrap; align-items:baseline; gap:var(--s-2) }
.extension-card-title strong { font-size:var(--body); font-weight:600 }
.extension-compact-preview-label { display:none }
.extension-card-copy p { margin:var(--s-1) 0; color:var(--quiet); font-size:var(--meta); overflow-wrap:anywhere }
.extension-card-cta { display:flex; align-items:center; gap:var(--s-1); color:var(--accent); font-size:var(--meta); margin-top:auto; padding-top:var(--s-2) }
.extension-back { display:flex; gap:var(--s-1); align-items:center; width:max-content; max-width:100%; color:var(--quiet); font-size:var(--meta); text-decoration:none }
.extension-back:hover { color:var(--ink) }
.extension-detail { min-width:0 }
.extension-detail-hero { display:flex; gap:var(--s-3); align-items:flex-start; flex-wrap:wrap; padding-block:var(--s-2); min-width:0 }
.extension-detail-hero:focus-visible { outline-width:1px; outline-offset:2px; border-radius:var(--r-xs) }
.extension-detail-mark { width:48px; height:48px }
.extension-detail-copy { flex:1 1 250px; min-width:0; overflow-wrap:anywhere }
.extension-detail-copy h2 { margin:0; font-size:var(--title); color:var(--ink); font-weight:600 }
.extension-detail-copy p { margin:var(--s-1) 0 0 }
.extension-detail-actions { display:flex; gap:var(--s-2); flex-wrap:wrap; align-items:center; margin-inline-start:auto }
.extension-state-active { color:var(--accent) }
@container (max-width:560px) {
  .extension-gallery { grid-template-columns:1fr }
  .extension-card { display:grid; grid-template-columns:minmax(90px,32%) minmax(0,1fr); align-items:center; max-width:none }
  .extension-preview,.extension-card-mark { margin:var(--s-3) 0 var(--s-3) var(--s-3); border:1px solid var(--line); border-radius:var(--r-xs) }
  .extension-preview small { display:none }
  .extension-compact-preview-label { display:block; font-size:var(--small) }
}
@container (max-width:340px) {
  .extension-card { display:flex }
  .extension-preview,.extension-card-mark { margin:0; border:0; border-bottom:1px solid var(--line); border-radius:0 }
  .extension-preview small { display:block }
  .extension-compact-preview-label { display:none }
}
</style>
