<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { ArrowDown, ArrowUp, Globe, Newspaper, Pin, Puzzle, ShieldCheck } from 'lucide-vue-next'
import { usePreferences } from '../../app/preferences'
import SettingGroup from '../../shared/SettingGroup.vue'
import SettingRow from '../../shared/SettingRow.vue'
import { usePanelCatalog, granted, type PanelRecord, type PanelKey } from './panelCatalog'

const props=defineProps<{panel:PanelRecord}>()
const ui=usePreferences(), panels=usePanelCatalog(), router=useRouter()
const consent=ref<PanelKey>(), alsoPin=ref(true), busy=ref(false), failed=ref(false)
const reviewBox=ref<HTMLElement>(), hero=ref<HTMLElement>()
let mounted=true
onBeforeUnmount(()=>{mounted=false})
const words=computed(()=>ui.locale==='zh'?{
  builtin:'内置 · 面板',registered:'已注册 · 面板',enable:'启用…',open:'打开',disable:'停用',pin:'固定到侧栏',unpin:'取消固定',confirm:'启用并打开',cancel:'取消',
  permissions:'权限与数据', access:'可连接的域名',none:'无',retained:'本地保存',stop:'停用会终止读取并移除侧栏入口，保留已有数据。',
  placement:'侧栏入口',pinned:'在侧栏中显示',up:'上移',down:'下移',enabled:'已启用',off:'未启用',changed:'内容已更新，需重新确认',
  error:'操作未完成。请检查当前状态后重试。',
}:{
  builtin:'Built-in · Panel',registered:'Registered · Panel',enable:'Enable…',open:'Open',disable:'Disable',pin:'Pin to sidebar',unpin:'Unpin',confirm:'Enable and open',cancel:'Cancel',
  permissions:'Permissions and data',access:'Allowed domains',none:'None',retained:'Stored locally',stop:'Disabling stops reads and removes the sidebar entry. Existing data is kept.',
  placement:'Sidebar entry',pinned:'Show in the sidebar',up:'Move up',down:'Move down',enabled:'Enabled',off:'Disabled',changed:'Package updated; review again',
  error:'Action did not finish. Check the current status and try again.',
})
const index=computed(()=>panels.pinned.value.findIndex(p=>p.id===props.panel.id&&p.digest===props.panel.digest))
const status=computed(()=>granted(props.panel)?words.value.enabled:props.panel.granted?words.value.changed:words.value.off)
watch(()=>[props.panel.id,props.panel.digest],()=>{consent.value=undefined; failed.value=false})
function review(){
  if(busy.value || granted(props.panel)) return
  consent.value={id:props.panel.id,digest:props.panel.digest}
  alsoPin.value=true
  failed.value=false
  void nextTick(()=>{reviewBox.value?.focus({preventScroll:true});reviewBox.value?.scrollIntoView({block:'nearest'})})
}
function cancel(){
  if(busy.value)return
  consent.value=undefined
  void nextTick(()=>hero.value?.focus({preventScroll:true}))
}
function stillHere(k:PanelKey){
  return mounted&&props.panel.id===k.id&&props.panel.digest===k.digest
    &&router.currentRoute.value.name==='extensionCenter'&&router.currentRoute.value.query.entry===k.id
}
function open(k:PanelKey){
  if(!stillHere(k))return
  void router.push({name:'extensionPanel',query:{panel:k.id,returnEntry:k.id}})
}
async function confirm(){
  const k=consent.value
  if(!k||busy.value||!stillHere(k))return
  busy.value=true;failed.value=false
  try{
    await panels.enable(k,alsoPin.value)
    consent.value=undefined
    open(k)
  }catch{
    if(stillHere(k)){failed.value=true;consent.value=undefined;void nextTick(()=>hero.value?.focus({preventScroll:true}))}
  }finally{busy.value=false}
}
async function disable(){
  if(busy.value)return
  const k={id:props.panel.id,digest:props.panel.digest}
  busy.value=true;failed.value=false
  try{await panels.disable(k);if(stillHere(k))void nextTick(()=>hero.value?.focus({preventScroll:true}))}
  catch{if(stillHere(k))failed.value=true}
  finally{busy.value=false}
}
</script>

<template>
  <section class="extension-detail">
    <div :id="'extension-'+panel.id" ref="hero" class="extension-detail-hero" :aria-label="panel.title[ui.locale]" role="group" tabindex="-1">
      <div class="extension-detail-mark"><component :is="panel.id==='agentdeck.news'?Newspaper:Puzzle" :size="28" aria-hidden="true"/></div>
      <div class="extension-detail-copy">
        <h2>{{ panel.title[ui.locale] }}</h2>
        <small>v{{ panel.version }} · {{ panel.id==='agentdeck.news'?words.builtin:words.registered }} · <span :class="{ 'extension-state-active':granted(panel) }">{{ status }}</span></small>
        <p>{{ panel.description[ui.locale] }}</p>
      </div>
      <div v-if="!consent" class="extension-detail-actions">
        <button v-if="!granted(panel)" type="button" class="primary" :disabled="busy" @click="review">{{ words.enable }}</button>
        <template v-else>
          <button type="button" class="primary" :disabled="busy" @click="open(panel)">{{ words.open }}</button>
          <button type="button" :disabled="busy" @click="disable">{{ words.disable }}</button>
        </template>
      </div>
    </div>
    <p v-if="failed" role="alert">{{ words.error }}</p>

    <fieldset v-if="consent" ref="reviewBox" class="panel-consent" tabindex="-1" @keydown.esc.prevent="cancel">
      <legend>{{ words.permissions }} · {{ panel.title[ui.locale] }}</legend>
      <div class="permission-copy"><strong>{{ words.access }}</strong><p>{{ panel.domains.join(', ')||words.none }}</p></div>
      <div class="permission-copy"><strong>{{ words.retained }}</strong><p>{{ panel.retained[ui.locale] }}</p></div>
      <p>{{ words.stop }}</p>
      <label><input type="checkbox" v-model="alsoPin" :disabled="busy"/> {{ words.pin }}</label>
      <div class="panel-actions">
        <button type="button" class="primary" :disabled="busy" @click="confirm">{{words.confirm}}</button>
        <button type="button" :disabled="busy" @click="cancel">{{words.cancel}}</button>
      </div>
    </fieldset>
    <SettingGroup v-else :title="words.permissions">
      <SettingRow :title="words.access" :icon="Globe"><template #description>{{ panel.domains.join(', ')||words.none }}</template></SettingRow>
      <SettingRow :title="words.retained" :icon="ShieldCheck"><template #description><p>{{ panel.retained[ui.locale] }}</p><p>{{ words.stop }}</p></template></SettingRow>
    </SettingGroup>
    <SettingGroup v-if="granted(panel)" :title="words.placement">
      <SettingRow :title="words.pinned" :icon="Pin">
        <template #action>
          <button type="button" :disabled="busy" @click="panels.pin(panel,index<0)">{{ index<0?words.pin:words.unpin }}</button>
          <template v-if="index>=0&&panels.pinned.value.length>1">
            <button type="button" :disabled="busy||index===0" @click="panels.move(panel,index-1)"><ArrowUp :size="14" aria-hidden="true"/>{{ words.up }}</button>
            <button type="button" :disabled="busy||index===panels.pinned.value.length-1" @click="panels.move(panel,index+1)"><ArrowDown :size="14" aria-hidden="true"/>{{ words.down }}</button>
          </template>
        </template>
      </SettingRow>
    </SettingGroup>
  </section>
</template>
<style scoped>
.panel-consent { min-width:0; border:1px solid var(--line); border-radius:var(--r-sm); display:grid; gap:var(--s-3); padding:var(--s-4); margin-block:var(--s-4); overflow-wrap:anywhere }
.panel-consent:focus-visible { outline-width:1px; outline-offset:2px }
.panel-consent legend,.permission-copy strong { color:var(--ink); font-weight:600; font-size:var(--body) }
.panel-consent p { margin:0; font-size:var(--meta) }
.panel-consent label { display:flex; gap:var(--s-2); align-items:center }
.permission-copy p { margin-top:var(--s-1); color:var(--quiet) }
.panel-actions { display:flex; flex-wrap:wrap; gap:var(--s-2) }
</style>
