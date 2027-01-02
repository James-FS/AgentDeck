import type { Page } from '@playwright/test'
import type { Agent, DesktopState_Serialize, Project, QuotaSummary_Serialize, UsageGroup_Serialize, UsageQuery_Deserialize } from '../../../generated/bindings'

// Native UI contract fixture only. Every identity, path, time, token and quota is synthetic.
export async function densityFixture(page:Page,locale:'zh'|'en'='zh',theme:'light'|'dark'='light',material:'plain'|'glass'='plain'){
  await page.addInitScript(({locale,theme,material})=>{
    localStorage.setItem('ui.language',locale)
    localStorage.setItem('ui.theme',theme)
    localStorage.setItem('ui.material',material)
    const profiles:Agent[]=[
      {id:'codex:work',client:'Codex',name:'Codex Work',root:'D:\\Fixtures\\Agents\\work\\.codex',discovery:'Manual',capabilities:['ReadUserSkills','ReadSkillControls']},
      {id:'codex:personal',client:'Codex',name:'Codex Personal',root:'D:\\Fixtures\\Agents\\personal\\.codex',discovery:'Manual',capabilities:['ReadUserSkills']},
      {id:'claude-code:team',client:'ClaudeCode',name:'Claude Code Team',root:'D:\\Fixtures\\Agents\\team\\.claude',discovery:'Environment',capabilities:['ReadUserSkills']},
      {id:'deepseek-harness:lab',client:'DeepSeekHarness',name:'DeepSeek Harness Lab',root:'D:\\Fixtures\\Agents\\lab\\.dsh',discovery:'Manual',capabilities:['ReadUserSkills']},
      ...Array.from({length:8},(_,i)=>({id:'codex:fixture-'+i,client:'Codex' as const,name:'Codex Fixture '+(i+1),root:'D:\\Fixtures\\Profiles\\Instance-'+(i+1)+'\\.codex',discovery:'Manual' as const,capabilities:['ReadUserSkills' as const]})),
    ]
    const projects:Project[]=[
      {id:'project:work',root:'D:\\Code\\AgentDeck',name:'AgentDeck',proof:'Registered'},
      {id:'project:archive',root:'D:\\Archive\\AgentDeck',name:'AgentDeck',proof:'Registered'},
      {id:'project:team',root:'E:\\Team\\Code\\AgentDeck',name:'AgentDeck',proof:'ClientRecord'},
      {id:'project:docs',root:'D:\\Code\\Docs',name:'Docs',proof:'Registered'},
    ]
    const base=Date.parse('2026-12-30T00:00:00Z')
    const hour=3600000
    const agents=['codex:work','codex:personal','claude-code:team','deepseek-harness:lab','antigravity:cli','zcode','workbuddy:cn','codex:fixture-2']
    function usage(i:number):UsageGroup_Serialize{
      const instance=agents[i%agents.length]
      const project=projects[i%projects.length]?.root??null
      const count=i===0?4:2+i
      return {bucket:JSON.stringify([instance,'fixture-session-'+String(i+1).padStart(2,'0')]),models:['fixture-model-'+(i%7+1)],
        start_ms:base+(i%2)*24*hour+(8+i)*hour,end_ms:base+(i%2)*24*hour+(9+i)*hour,
        instance_id:instance,project_id:project,account_id:i%2?'fixture-team':'fixture-work',requests:count,
        input_uncached:350+i*31,output_total:1000+i*530,cache_read:200+i*20,cache_write:0,reasoning:25,
        measured_tps:45+i,estimated_tps:null,unavailable:0,avg_ttft_ms:400,avg_request_ms:10000,
        measured_samples:count,estimated_samples:0,ttft_samples:count,duration_samples:count,cache_samples:count,cache_hits:200+i*20,cache_input:550+i*51,complete_tokens:count,
        turn_samples:1,turn_ttft_samples:1,avg_turn_ms:78000,avg_turn_ttft_ms:450,turn_tps:15+i,
      }
    }
    const sessions=Array.from({length:12},(_,i)=>usage(i))
    const fullFirst={...sessions[0],start_ms:sessions[0].start_ms!-hour,end_ms:sessions[0].end_ms!+hour,output_total:sessions[0].output_total!+800}
    const now=Date.now(), makeQuota=(id:string,account:string|null,status:'Available'|'Expired'|'Unavailable',ratios:number[]):QuotaSummary_Serialize=>({
      instance_id:id,account_id:account,status,state:{authorized:status!=='Unavailable',status,
      snapshot:status==='Unavailable'?null:{source:'Official',fetched_at_ms:now-50000,expires_at_ms:now+(status==='Expired'?-1000:600000),
        windows:ratios.map((used_ratio,i)=>({used_ratio,period_ms:i===0?5*hour:7*24*hour,reset_at_ms:now+(i===0?2:48)*hour}))}}
    })
    const quotas:QuotaSummary_Serialize[]=[
      makeQuota(profiles[0].id,'fixture-business','Available',[.22,.71]),
      makeQuota(profiles[0].id,'fixture-personal','Available',[.91,.32]),
      makeQuota(profiles[0].id,'fixture-archive','Expired',[.58,.86]),
      makeQuota(profiles[1].id,'fixture-personal','Available',[.45,.12]),
      makeQuota(profiles[2].id,'fixture-team','Available',[.62,.39]),
      makeQuota(profiles[3].id,null,'Unavailable',[]),
      ...profiles.slice(4,8).map((agent,i)=>makeQuota(agent.id,null,'Available',[.16+i*.13,.28+i*.1])),
    ]
    function family(id:string){
      const prefix=id.split(':',1)[0]
      return ['codex','claude-code','deepseek-harness','antigravity','workbuddy','zcode','kimi-code','opencode','gemini-cli'].includes(prefix)?prefix:'instance:'+id
    }
    function matching(q:UsageQuery_Deserialize){
      return sessions.filter(s=>(!q.instance_id||q.instance_id===s.instance_id)
        &&(!q.client_family||q.client_family===family(s.instance_id!))
        &&(!q.client_instance||q.client_instance===s.instance_id)
        &&(!q.project_id||q.project_id===s.project_id)
        &&(!q.model||s.models.includes(q.model))
        &&(q.start_ms===null||s.end_ms!>=q.start_ms)
        &&(q.end_ms===null||s.end_ms!<q.end_ms)
        &&(!q.weekday_hour||q.weekday_hour===bucket(s,'Heatmap',0)))
    }
    function bucket(s:UsageGroup_Serialize,dimension:UsageQuery_Deserialize['dimension'],offset:number){
      const d=new Date(s.end_ms!+(dimension==='LocalDay'?offset*60000:0))
      if(dimension==='Session')return s.bucket!
      if(dimension==='Agent')return s.instance_id!
      if(dimension==='Client')return family(s.instance_id!)
      if(dimension==='ClientInstance')return JSON.stringify([family(s.instance_id!),s.instance_id])
      if(dimension==='Project')return s.project_id!
      if(dimension==='Account')return s.account_id!
      if(dimension==='Model')return s.models[0]
      if(dimension==='Heatmap')return d.getUTCDay()+'-'+String(d.getUTCHours()).padStart(2,'0')
      if(dimension==='Hour')return d.toISOString().slice(0,13)
      if(dimension==='Month')return d.toISOString().slice(0,7)
      return d.toISOString().slice(0,10)
    }
    function aggregate(rows:UsageGroup_Serialize[],key:string):UsageGroup_Serialize {
      const sum=(k:'requests'|'input_uncached'|'output_total'|'cache_read'|'cache_write'|'reasoning'|'cache_samples'|'cache_hits'|'cache_input'|'complete_tokens'|'measured_samples'|'duration_samples'|'ttft_samples'|'turn_samples'|'turn_ttft_samples')=>rows.reduce((total,r)=>total+(r[k]??0),0)
      return {...rows[0],bucket:key,models:[...new Set(rows.flatMap(r=>r.models))],start_ms:Math.min(...rows.map(r=>r.start_ms!)),end_ms:Math.max(...rows.map(r=>r.end_ms!)),
        requests:sum('requests'),input_uncached:sum('input_uncached'),output_total:sum('output_total'),cache_read:sum('cache_read'),cache_write:sum('cache_write'),reasoning:sum('reasoning'),
        cache_samples:sum('cache_samples'),cache_hits:sum('cache_hits'),cache_input:sum('cache_input'),complete_tokens:sum('complete_tokens'),
        measured_samples:sum('measured_samples'),duration_samples:sum('duration_samples'),ttft_samples:sum('ttft_samples'),turn_samples:sum('turn_samples'),turn_ttft_samples:sum('turn_ttft_samples')}
    }
    function group(q:UsageQuery_Deserialize){
      const map=new Map<string,UsageGroup_Serialize[]>()
      for(const s of matching(q)){
        const key=bucket(s,q.dimension,q.utc_offset_minutes)
        const rows=map.get(key)??[];rows.push(s);map.set(key,rows)
      }
      return [...map.entries()].sort(([a],[b])=>a.localeCompare(b)).map(([k,rows])=>aggregate(rows,k))
    }
    const state:DesktopState_Serialize={extensions:[],collection_paused:false,autostart_enabled:false,autostart_supported:true,autostart_error:null,tray_ready:true,tray_reason:null,version:'0.1.0',app_data_dir:'D:\\Fixtures\\AgentDeck',watcher_sources:profiles.map(p=>p.root),watcher_error:null,refresh_error:null,scan_failure:null,usage_failed:false,library_error:null,last_scan_at:base,last_usage_refresh_at:base+hour}
    const trend=group({start_ms:null,end_ms:null,dimension:'Trend',utc_offset_minutes:0})
    const overview={local_day:'2026-12-31',today:trend.at(-1),trend,resources:{skills:24,plugins:8,mcp:6,managed:4,abnormal:0},attention:[],quotas}
    Object.assign(window,{
      isTauri:true,
      __TAURI_EVENT_PLUGIN_INTERNALS__:{unregisterListener(){}},
      __TAURI_INTERNALS__:{
        metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},transformCallback:()=>1,
        invoke:async(command:string,args:Record<string,unknown>)=>{
          if(command.startsWith('plugin:event|'))return 1
          const calls=JSON.parse(sessionStorage.getItem('density.calls')||'[]');calls.push({command,args});sessionStorage.setItem('density.calls',JSON.stringify(calls))
          switch(command){
          case 'plugin:window|is_maximized':return false
          case 'get_desktop_state':return state
          case 'set_tray_language':return null
          case 'list_agents':return profiles
          case 'list_projects':return projects
          case 'get_overview_quotas':return quotas
          case 'get_overview_summary':case 'get_tray_summary':return overview
          case 'get_usage_summary':return group(args.query as UsageQuery_Deserialize)
          case 'get_client_usage_summary':return {clients:group({...args.query as UsageQuery_Deserialize,dimension:'Client'}),instances:group({...args.query as UsageQuery_Deserialize,dimension:'ClientInstance'})}
          case 'get_trend_clients':case 'get_trend_models':{
            const q=args.query as UsageQuery_Deserialize
            const map=new Map<string,{bucket:string,client?:string,model?:string,tokens:number}>()
            for(const row of matching(q)){
              const key=bucket(row,q.dimension,q.utc_offset_minutes)
              const name=command==='get_trend_clients'?family(row.instance_id!):row.models[0]
              const id=JSON.stringify([key,name])
              const item=map.get(id)??{bucket:key,...(command==='get_trend_clients'?{client:name}:{model:name}),tokens:0}
              item.tokens+=(row.input_uncached??0)+(row.output_total??0)+(row.cache_read??0)+(row.cache_write??0)
              map.set(id,item)
            }
            return [...map.values()]
          }
          case 'list_sessions':{
            const q=args.query as UsageQuery_Deserialize
            if(args.offset)return []
            const list=matching(q)
            return [...list].sort((a,b)=>q.order_by_tokens?b.output_total!-a.output_total!:b.end_ms!-a.end_ms!)
          }
          case 'get_session':return args.sessionId===fullFirst.bucket?fullFirst:sessions.find(s=>s.bucket===args.sessionId)??null
          case 'list_session_performance':return {summary:sessions[0],records:[],next:null}
          case 'get_recent_performance':return null
          case 'count_project_documents':return 2
          case 'list_inventory':return {items:[],next:null}
          case 'global_search':return []
          case 'get_live_monitor':return {today:null,latest:null,sessions:[]}
          default:throw Error('Missing density fixture for '+command)
          }
        },
      },
    })
  },{locale,theme,material})
}
