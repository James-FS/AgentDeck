// Render untrusted strings as text nodes only. All interactions use source keys/item IDs.
import {channels} from './session.mjs'
export async function mountNews(root,bridge,{locale='zh',theme='system',material='plain'}={}){
  const L=(zh,en)=>locale==='en'?en:zh, channel=k=>channels[k]?.[locale==='en'?1:0]??k
  const doc=root.ownerDocument,el=(tag,txt,cls)=>{const node=doc.createElement(tag);if(txt!=null)node.textContent=String(txt);if(cls)node.className=cls;return node}
  let state=await bridge.request({type:'state'}),tab='boards',selected=null,mode='boards',scroll=0,backKey='',notice='',destroyed=false,serial=0
  const expanded=new Set(),busy=new Set()
  function button(label,action,key,options={}){
    const b=el('button',label);b.type='button';if(key)b.dataset.key=key
    if(options.pressed!=null)b.setAttribute('aria-pressed',String(options.pressed))
    b.disabled=!!options.disabled;b.addEventListener('click',action);return b
  }
  const focus=(key)=>[...root.querySelectorAll('[data-key]')].find(n=>n.dataset.key===key)?.focus({preventScroll:true})
  const isRead=i=>state.data.read.includes(i.source+':'+i.id),find=(k,id)=>
    state.data.boards[k]?.items.find(i=>i.id===id)??state.data.saved.find(i=>i.source===k&&i.id===id)
  const isSaved=i=>state.data.saved.some(x=>x.source===i.source&&x.id===i.id)
  async function send(cmd,task='',label=''){
    if(destroyed || (task&&busy.has(task)))return
    if(task)busy.add(task)
    // Views always re-read the authoritative snapshot after overlapping commands complete.
    try{await bridge.request(cmd);if(!destroyed){state=await bridge.request({type:'state'});notice=label}}
    catch{notice=L('操作未完成，已保留先前的数据。','Action did not complete. Previous data was kept.')}
    finally{if(task)busy.delete(task);if(!destroyed)draw()}
  }
  function select(i,key){scroll=doc.scrollingElement?.scrollTop??0;backKey=key;selected={key:i.source,id:i.id};mode='reader';notice='';draw();focus('back')}
  function back(){selected=null;mode=tab;draw();doc.defaultView?.scrollTo(0,scroll);focus(backKey)}
  function switchTab(value){tab=value;mode=value;selected=null;notice='';draw();focus('tab-'+value)}
  function row(i){
    const key='item-'+i.source+'-'+i.id,b=button('',()=>select(i,key),key)
    b.className='row'+(isRead(i)?' read':'');b.append(el('span',i.rank,'rank'),el('span',i.title,'title'))
    let change=i.change==='new'?L('新','New'):Number.isInteger(i.change)&&i.change!==0?(i.change>0?'↑':'↓')+Math.abs(i.change):''
    b.append(el('small',change,'trend'));if(Number.isSafeInteger(i.starsToday))b.append(el('small',L('今日新增 ','Stars today: ')+i.starsToday));return b
  }
  function boards(main){const grid=el('div',null,'board-grid');main.append(grid)
    const order=state.data.order.filter(k=>!state.data.hidden.includes(k))
    if(!order.length){grid.append(el('p',L('已隐藏全部榜单。','All boards are hidden.')),button(L('管理榜单','Manage boards'),()=>switchTab('manage')));return}
    for(const key of order){const section=el('section',null,'source'),head=el('div',null,'source-top'),board=state.data.boards[key]
      head.append(el('h2',channel(key)));section.append(head)
      const available=state.readable.includes(key)
      if(available)head.append(button(L('刷新','Refresh'),()=>send({type:'refresh',key},'refresh-'+key),'refresh-'+key,{disabled:busy.has('refresh-'+key)}))
      if(board) section.append(el('time',L('上次成功：','Updated: ')+new Intl.DateTimeFormat(locale,{hour:'2-digit',minute:'2-digit'}).format(new Date(board.at))))
      if(state.errors[key])section.append(el('p',L('本次刷新失败','Refresh failed')+(board?L('，显示上次成功结果。','; showing last successful results.'):'')))
      else if(!available)section.append(el('p',channels[key][locale==='en'?3:2]))
      else if(!board)section.append(el('p',L('尚无成功快照。','No successful snapshot yet.')))
      if(board){if(!board.items.length)section.append(el('p',L('榜单为空。','This board is empty.')))
        for(const i of (expanded.has(key)?board.items:board.items.slice(0,5)))section.append(row(i))
        if(board.items.length>5)section.append(button(expanded.has(key)?L('收起','Show less'):L('展开全部','Show all'),()=>{expanded.has(key)?expanded.delete(key):expanded.add(key);draw();focus('expand-'+key)},'expand-'+key))
      }
      grid.append(section)
    }
  }
  function reader(main){const i=selected&&find(selected.key,selected.id)
    main.append(button(L('返回','Back'),back,'back'))
    if(!i){main.append(el('p',L('该条目已不在当前榜单中。','This item is no longer available.')));return}
    const sec=el('section',null,'reader');sec.append(el('small',channel(i.source)+' · #'+i.rank),el('h3',i.title))
    sec.append(el('p',i.summary??L('此条目只有标题，详情请看原文。','Only a headline is available. Open the original for details.')))
    if(Number.isInteger(i.replies))sec.append(el('small',i.replies+L(' 条回复',' replies')))
    const actions=el('div',null,'actions'),host=new URL(i.url).hostname
    actions.append(button(L('打开原文','Open original')+' · '+host,()=>send({type:'original',key:i.source,id:i.id},'open',L('已打开原文','Original opened')),'original'),
      button(isSaved(i)?L('移出稍后读','Remove from saved'):L('稍后读','Save for later'),()=>send({type:isSaved(i)?'remove':'save',key:i.source,id:i.id},'save'),'save'))
    sec.append(actions);main.append(sec)
  }
  const move=(from,to)=>{const keys=[...state.data.order];const a=keys.indexOf(from),b=keys.indexOf(to)
    if(a<0||b<0||a===b)return;keys.splice(a,1);keys.splice(b,0,from);return send({type:'order',keys},'order')}
  function manage(main){
    main.append(el('p',L('隐藏榜单会暂停该来源的刷新。用按钮或拖动调整顺序。','Hidden boards stop refreshing. Use buttons or drag to reorder.')))
    let drag=''
    for(const [n,key] of state.data.order.entries()){
      const group=el('div',null,'settings-row');group.draggable=true
      group.ondragstart=()=>{drag=key};group.ondragover=e=>e.preventDefault();group.ondrop=e=>{e.preventDefault();void move(drag,key);drag=''}
      const hidden=state.data.hidden.includes(key)
      group.append(el('strong',channel(key)),button(hidden?L('显示','Show'):L('隐藏','Hide'),()=>send({type:'hidden',key,hidden:!hidden},'hidden-'+key),'hide-'+key),
        button(L('上移','Up'),()=>move(key,state.data.order[n-1]),'up-'+key,{disabled:n===0}),
        button(L('下移','Down'),()=>move(key,state.data.order[n+1]),'down-'+key,{disabled:n===state.data.order.length-1}))
      main.append(group)
    }
    const clear=button(L('清除资讯数据','Clear reading data'),()=>{mode='confirm';draw();focus('cancel-clear')},'clear');main.append(clear)
  }
  function draw(){
    const focused=doc.activeElement?.dataset?.key
    const main=el('main'),head=el('header');head.append(el('h1',L('资讯','News')))
    for(const [value,name] of [['boards',L('热榜','Boards')],['saved',L('稍后读','Saved')],['manage',L('管理榜单','Manage boards')]])
      head.append(button(name,()=>switchTab(value),'tab-'+value,{pressed:tab===value}))
    main.append(head)
    const status=el('p',notice,'notice');status.setAttribute('role','status');main.append(status)
    if(mode==='reader')reader(main)
    else if(mode==='manage')manage(main)
    else if(mode==='confirm'){
      main.append(el('h2',L('清除本机资讯数据？','Clear this device’s reading data?')),el('p',L('稍后读、已读、榜单快照及排序将被清除。','This removes saved items, read markers, snapshots and board order.')),
      button(L('取消','Cancel'),()=>{mode='manage';draw();focus('clear')},'cancel-clear'),
      button(L('确认清除','Confirm clear'),async()=>{mode='manage';await send({type:'clear',confirmed:true},'clear',L('已清除','Data cleared'));focus('clear')},'confirm-clear'))
    }else if(mode==='saved'){
      if(!state.data.saved.length)main.append(el('p',L('尚无稍后读条目。','No saved items yet.')))
      for(const i of state.data.saved)main.append(row(i))
    }else boards(main)
    root.replaceChildren(main);if(focused)focus(focused)
  }
  async function visible(){const token=++serial
    if(doc.visibilityState==='hidden'){await bridge.visibility?.(false);return}
    await bridge.visibility?.(true);if(token===serial && !destroyed)await send({type:'visibleBoards'})
  }
  function preferences(next={}){locale=next.locale??locale;theme=next.theme??theme;material=next.material??material
    root.dataset.material=material;doc.documentElement.style.colorScheme=theme==='system'?'light dark':theme;root.lang=locale==='en'?'en':'zh-CN';draw()}
  function close(){destroyed=true;++serial;doc.removeEventListener('visibilitychange',visible);doc.defaultView?.removeEventListener('pagehide',close);void bridge.visibility?.(false)}
  doc.addEventListener('visibilitychange',visible);doc.defaultView?.addEventListener('pagehide',close,{once:true})
  preferences();await visible();return {preferences,close}
}
