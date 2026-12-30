<script setup lang="ts">
import { computed,nextTick,ref } from 'vue'
import { useRouter } from 'vue-router'
import { usePreferences } from '../../app/preferences'
import { usePanelCatalog,granted,type PanelRecord,type PanelKey } from './panelCatalog'
const props=defineProps<{enabledOnly:boolean}>(),ui=usePreferences(),panels=usePanelCatalog(),router=useRouter()
const rows=computed(()=>panels.rows.value.filter(r=>!props.enabledOnly||granted(r)))
const consent=ref<PanelKey>(),alsoPin=ref(true),busy=ref(false),failed=ref(false),drag=ref<PanelKey>()
const words=computed(()=>ui.locale==='zh'?{
  builtin:'内置 · 面板',enable:'启用…',open:'打开',disable:'停用',pin:'固定到侧栏',unpin:'取消固定',confirm:'启用并打开',cancel:'取消',access:'可连接的域名',none:'无',retained:'本地保存',stop:'停用会终止读取并移除侧栏入口，保留已有数据。',up:'上移',down:'下移',enabled:'已启用',off:'未启用',changed:'内容已更新，需重新确认',error:'操作未完成。请检查当前状态后重试。',prefError:'侧栏偏好本次已更改，但未能保存。'
}:{
  builtin:'Built-in · Panel',enable:'Enable…',open:'Open',disable:'Disable',pin:'Pin to sidebar',unpin:'Unpin',confirm:'Enable and open',cancel:'Cancel',access:'Allowed domains',none:'None',retained:'Stored locally',stop:'Disabling stops reads and removes the sidebar entry. Existing data is kept.',up:'Move up',down:'Move down',enabled:'Enabled',off:'Disabled',changed:'Package updated; review again',error:'Action did not finish. Check the current status and try again.',prefError:'Sidebar preferences changed for this session but could not be saved.'
})
const idx=(r:PanelKey)=>panels.pinned.value.findIndex(k=>k.id===r.id)
const route=(r:PanelKey)=>router.push({name:'extensionPanel',query:{panel:r.id}})
function review(r:PanelRecord){consent.value={id:r.id,digest:r.digest};alsoPin.value=true;failed.value=false;void nextTick(()=>document.getElementById('confirm-'+r.id)?.focus())}
function focus(id:string){void nextTick(()=>document.getElementById('extension-'+id)?.focus())}
function cancel(){const old=consent.value;consent.value=undefined;if(old)focus(old.id)}
async function confirm(){
  const k=consent.value;if(!k||busy.value)return
  busy.value=true;failed.value=false
  try{await panels.enable(k,alsoPin.value);consent.value=undefined;await route(k)}
  catch{failed.value=true;cancel()}finally{busy.value=false}
}
async function disable(r:PanelRecord){if(busy.value)return;busy.value=true;failed.value=false
  try{await panels.disable(r);focus(r.id)}catch{failed.value=true}finally{busy.value=false}}
function drop(r:PanelRecord){if(drag.value)panels.move(drag.value,idx(r));drag.value=undefined}
</script>
<template>
  <section v-if="rows.length" class="panel-rows">
    <div v-for="r in rows" :id="'extension-'+r.id" :key="r.id" class="panel-row" role="group" :aria-label="r.title[ui.locale]" tabindex="-1" @dragover.prevent @drop.prevent="drop(r)">
      <header><strong>{{r.title[ui.locale]}}</strong> <small>v{{r.version}} · {{words.builtin}}</small></header>
      <p>{{r.description[ui.locale]}}</p>
      <small>{{granted(r)?words.enabled:r.granted?words.changed:words.off}}</small>
      <div class="panel-actions" v-if="consent?.id!==r.id">
        <button v-if="!granted(r)" :disabled="busy" @click="review(r)">{{words.enable}}</button>
        <template v-else>
          <button @click="route(r)">{{words.open}}</button>
          <button @click="panels.pin(r,idx(r)<0)">{{idx(r)<0?words.pin:words.unpin}}</button>
          <template v-if="idx(r)>=0&&panels.pinned.value.length>1">
            <button :disabled="idx(r)===0" draggable="true" @dragstart="drag=r" @dragend="drag=undefined" @click="panels.move(r,idx(r)-1)">{{words.up}}</button>
            <button :disabled="idx(r)===panels.pinned.value.length-1" draggable="true" @dragstart="drag=r" @dragend="drag=undefined" @click="panels.move(r,idx(r)+1)">{{words.down}}</button>
          </template>
          <button :disabled="busy" @click="disable(r)">{{words.disable}}</button>
        </template>
      </div>
      <fieldset v-else @keydown.esc.prevent="cancel"><legend>{{r.title[ui.locale]}}</legend>
        <p>{{words.access}}: {{r.domains.join(', ')||words.none}}</p>
        <p>{{words.retained}}: {{r.retained[ui.locale]}}</p><p>{{words.stop}}</p>
        <label><input type="checkbox" v-model="alsoPin"> {{words.pin}}</label>
        <div class="panel-actions"><button :id="'confirm-'+r.id" :disabled="busy" @click="confirm">{{words.confirm}}</button><button :disabled="busy" @click="cancel">{{words.cancel}}</button></div>
      </fieldset>
    </div>
    <p v-if="failed" role="alert">{{words.error}}</p><p v-if="panels.prefError.value" role="alert">{{words.prefError}}</p>
  </section>
</template>
<style scoped>
.panel-row {min-width:0;border-top:1px solid var(--line);padding-block:var(--s-3);display:grid;gap:var(--s-1);overflow-wrap:anywhere}
.panel-row p {margin:0}.panel-actions {display:flex;flex-wrap:wrap;gap:var(--s-2)}.panel-row small {color:var(--quiet)}
fieldset {min-width:0;border:1px solid var(--line);display:grid;gap:var(--s-2)}
</style>
