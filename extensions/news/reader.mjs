// Render untrusted strings as text nodes only. All interactions use source keys/item IDs.
import {channels} from './session.mjs'
export async function mountNews(root,bridge,{locale='zh',theme='system',material='plain'}={}){
  const L=(zh,en)=>locale==='en'?en:zh, channel=k=>channels[k]?.[locale==='en'?1:0]??k
  const doc=root.ownerDocument,el=(tag,txt,cls)=>{const node=doc.createElement(tag);if(txt!=null)node.textContent=String(txt);if(cls)node.className=cls;return node}
  let state=await bridge.request({type:'state'}),tab='boards',selected=null,mode='boards',scroll=0,backKey='',notice='',destroyed=false,serial=0
  const busy=new Set()
  function button(label,action,key,options={}){
    const b=el('button',label);b.type='button';if(key)b.dataset.key=key
    if(options.pressed!=null)b.setAttribute('aria-pressed',String(options.pressed))
    if(options.pending)b.setAttribute('aria-disabled','true')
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
  function select(i,key){scroll=doc.scrollingElement?.scrollTop??0;backKey=key;selected={key:i.source,id:i.id};mode='reader';notice='';draw();doc.defaultView.scrollTo(0,0);focus('back')}
  function back(){selected=null;mode=tab;draw();doc.defaultView?.scrollTo(0,scroll);focus(backKey)}
  function switchTab(value){expanded='';tab=value;mode=value;selected=null;notice='';draw();doc.defaultView.scrollTo(0,0);focus('tab-'+value)}
  const paths={
    boards:'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
    saved:'M6 21V5q0-2 2-2h8q2 0 2 2v16l-6-4z',
    manage:'M3 7h3m5 0h10M3 17h10m5 0h3M6 7a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0M13 17a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0',
    refresh:'M20 10a8 8 0 0 0-14-3L4 10m0-5v5h5m-5 4a8 8 0 0 0 14 3l2-3m0 5v-5h-5',
    site:'M14 4h6v6m0-6-10 10m0-9H5q-2 0-2 2v12q0 2 2 2h12q2 0 2-2v-5',
    right:'m9 6 6 6-6 6',back:'M20 12H4m7-7-7 7 7 7',up:'m6 15 6-6 6 6',down:'m6 9 6 6 6-6',
    clock:'M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18m0 4v5l3 2',
    star:'m12 3 2.8 5.8 6.3.9-4.55 4.5 1.1 6.3L12 17.5l-5.65 3 1.1-6.3-4.55-4.5 6.3-.9z',
    reply:'M21 11.5a9 8.5 0 0 1-13 7.6L3 21l1.5-5A9 8.5 0 1 1 21 11.5Z',
    bilibili:'M8 2l3 4m5-4-3 4M5 6h14q3 0 3 3v9q0 3-3 3H5q-3 0-3-3V9q0-3 3-3M8 12v3m8-3v3',
    'github-trending':'M8 21v-4c-4-1-5-3-5-6 0-1.6.5-3 1.6-4C4 5 4 4 4.6 2.5 6.5 2.6 8 3.6 9 4.3a14 14 0 0 1 6 0c1-.7 2.5-1.7 4.4-1.8C20 4 20 5 19.4 7c1.1 1 1.6 2.4 1.6 4 0 3-1 5-5 6v4M8 19c-5 1-4-2-6-2',
    weibo:'M17 11c5 1 5 7-1 9C8 23 0 19 3 13c2-4 9-10 9-5l-1 2c5-2 7-2 6 1ZM8 16c0-3 6-4 6-1s-6 4-6 1M16 3a6 6 0 0 1 6 6m-6-3a3 3 0 0 1 3 3'
  }
  function icon(name){
    const svg=doc.createElementNS('http://www.w3.org/2000/svg','svg'),path=doc.createElementNS(svg.namespaceURI,'path')
    svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true')
    path.setAttribute('d',paths[name]);svg.append(path);return svg
  }
  function mark(key){
    const badge=el('span',null,'mark '+key)
    badge.setAttribute('aria-hidden','true')
    badge.append(paths[key]?icon(key):({ithome:'IT',zhihu:'知',v2ex:'V₂',baidu:'度'})[key])
    return badge
  }
  function tool(name,label,action,key,disabled=false,pending=false){
    const b=button('',action,key,{disabled,pending})
    b.className='tool';b.title=label;b.setAttribute('aria-label',label);b.append(icon(name));return b
  }
  function toggleSaved(i){
    return send({type:isSaved(i)?'remove':'save',key:i.source,id:i.id},'save')
  }
  function row(i){
    const key='item-'+i.source+'-'+i.id,b=button('',()=>select(i,key),key)
    const line=el('div',null,'entry'),saved=isSaved(i)
    b.className='row'+(isRead(i)?' read':'');b.title=i.title
    if(mode==='saved')b.append(mark(i.source),el('small',channel(i.source),'origin'))
    else b.append(el('span',i.rank,'rank r'+i.rank))
    b.append(el('span',i.title,'title'))
    if(i.change==='new')b.append(el('small',L('新','New'),'new'))
    else if(i.change)b.append(el('small',(i.change>0?'↑':'↓')+Math.abs(i.change),i.change>0?'rise':'fall'))
    if(Number.isInteger(i.starsToday)||Number.isInteger(i.replies)){
      const stars=Number.isInteger(i.starsToday),stat=el('small',null,'stat')
      stat.title=stars?L('今日新增星数','Stars today'):L('回复数','Replies')
      stat.append(icon(stars?'star':'reply'),(stars?'+':'')+(i.starsToday??i.replies).toLocaleString(locale))
      b.append(stat)
    }
    const label=saved?L('移出稍后读','Remove from saved'):L('稍后读','Save for later')
    const save=tool('saved',label,()=>toggleSaved(i),'save-'+key)
    save.classList.add('bookmark');save.setAttribute('aria-pressed',String(saved))
    save.setAttribute('aria-label',label+' · '+i.title)
    line.append(b,save);return line
  }
  function failure(kind){
    if(kind==='shape')return L('榜单格式已变化','Unexpected response format')
    if(kind==='restricted')return L('来源限制了访问','Access restricted by the source')
    if(kind==='rate-limit')return L('请求过于频繁，请稍后再试','Too many requests. Try later.')
    return L('读取失败，请检查网络或系统代理','Request failed. Check the network or system proxy.')
  }
  let expanded='',gridScroll=0
  function toggleBoard(key){
    if(!expanded)gridScroll=doc.scrollingElement.scrollTop
    expanded=expanded?'':key
    draw();doc.defaultView.scrollTo(0,expanded?0:gridScroll);focus('expand-'+key)
  }
  function boards(main){
    const order=state.data.order.filter(k=>!state.data.hidden.includes(k))
    if(!order.length){
      const empty=el('section',null,'empty')
      empty.append(icon('boards'),el('p',L('已隐藏全部榜单。','All boards are hidden.')),button(L('管理榜单','Manage boards'),()=>switchTab('manage')))
      main.append(empty);return
    }
    const grid=el('div',null,expanded?'full':'board-grid');main.append(grid)
    if(expanded){
      const exit=button(L('全部热榜','All boards'),()=>toggleBoard(expanded),'expand-'+expanded)
      exit.prepend(icon('back'));grid.append(exit)
    }
    for(const key of expanded?[expanded]:order){
      const section=el('section',null,'source'),head=el('div',null,'source-top'),board=state.data.boards[key]
      const available=state.readable.includes(key),manual=available&&!state.automatic.includes(key)
      const task='refresh-'+key,loading=busy.has(task)
      const refresh=()=>{if(busy.has(task))return;void send({type:'refresh',key},task);draw()}
      section.setAttribute('aria-label',channel(key));section.setAttribute('aria-busy',String(loading))
      const heading=el('div',null,'source-heading'),meta=el('div',null,'source-meta')
      heading.append(el('h2',channel(key)))
      meta.append(el('span',loading?L('读取中…','Loading…'):!available?L('未连接','Not connected'):manual?L('手动读取','Manual refresh'):L('自动刷新','Auto refresh')))
      if(board){
        const at=new Date(board.at),showDate=at.toDateString()!==new Date().toDateString()
        const stamp=el('time',null)
        stamp.dateTime=at.toISOString()
        stamp.title=at.toLocaleString(locale)
        stamp.append(icon('clock'),L('上次成功','Last success')+' '+new Intl.DateTimeFormat(locale,{...(showDate?{month:'short',day:'numeric'}:{}),hour:'2-digit',minute:'2-digit',hour12:false}).format(at))
        meta.append(stamp)
      }
      heading.append(meta);head.append(mark(key),heading)
      if(state.websites.includes(key))head.append(tool('site',L('打开官网','Open site'),()=>send({type:'website',key},'site-'+key),'site-'+key,busy.has('site-'+key)))
      if(available && (!manual||board)){
        const label=loading?L('读取中…','Loading…'):L('刷新','Refresh')
        const reload=tool('refresh',label+' · '+channel(key),refresh,task,false,loading)
        reload.classList.add('reload');head.append(reload)
      }
      section.append(head)
      const error=state.errors[key]
      if(error&&!loading){
        const warning=el('p',failure(error)+(board?L('，显示上次成功结果。','; showing last successful results.'):'') ,'warning')
        warning.setAttribute('role','alert');section.append(warning)
      }
      if(!board||!board.items.length){
        const empty=el('div',null,'placeholder')
        if(manual&&!board){
          empty.append(el('p',L('仅手动读取，无需登录。','Manual refresh only. No sign-in required.')))
          const load=button(loading?L('读取中…','Loading…'):L('读取榜单','Load'),refresh,task,{pending:loading})
          load.prepend(icon('refresh'));empty.append(load)
        }else if(!error||loading){
          empty.append(el('p',!available?channels[key][locale==='en'?3:2]:loading?L('正在读取…','Loading…'):board?L('榜单为空。','This board is empty.'):L('尚无成功快照。','No successful snapshot yet.')))
        }
        section.append(empty)
      }
      if(board){
        const list=el('div',null,'items')
        for(const item of expanded?board.items:board.items.slice(0,5))list.append(row(item))
        section.append(list)
        if(!expanded&&board.items.length>5){
          const footer=el('footer')
          const all=button(L('查看全部','View all')+' ('+board.items.length+')',()=>toggleBoard(key),'expand-'+key)
          all.append(icon('right'));footer.append(all);section.append(footer)
        }
      }
      grid.append(section)
    }
  }
  function reader(main){const i=selected&&find(selected.key,selected.id)
    const exit=button(L('返回','Back'),back,'back');exit.prepend(icon('back'));main.append(exit)
    if(!i){main.append(el('p',L('该条目已不在当前榜单中。','This item is no longer available.')));return}
    const sec=el('section',null,'detail'),by=el('div',null,'byline')
    by.append(mark(i.source),channel(i.source)+' · #'+i.rank);sec.append(by,el('h3',i.title))
    sec.append(el('p',i.summary??L('此条目只有标题，详情请看原文。','Only a headline is available. Open the original for details.')))
    if(Number.isInteger(i.replies))sec.append(el('small',i.replies+L(' 条回复',' replies')))
    const actions=el('div',null,'actions'),host=new URL(i.url).hostname
    actions.append(button((['weibo','baidu'].includes(i.source)?L('搜索热词','Search topic'):L('打开原文','Open original'))+' · '+host,()=>send({type:'original',key:i.source,id:i.id},'open',L('已打开原文','Original opened')),'original'),
      button(isSaved(i)?L('移出稍后读','Remove from saved'):L('稍后读','Save for later'),()=>toggleSaved(i),'save'))
    actions.firstChild.prepend(icon('site'));actions.lastChild.prepend(icon('saved'))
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
      group.append(mark(key),el('strong',channel(key)),button(hidden?L('显示','Show'):L('隐藏','Hide'),()=>send({type:'hidden',key,hidden:!hidden},'hidden-'+key),'hide-'+key),
        tool('up',L('上移','Up'),()=>move(key,state.data.order[n-1]),'up-'+key,n===0),
        tool('down',L('下移','Down'),()=>move(key,state.data.order[n+1]),'down-'+key,n===state.data.order.length-1))
      group.classList.toggle('hidden',hidden)
      main.append(group)
    }
    const clear=button(L('清除资讯数据','Clear reading data'),()=>{mode='confirm';draw();focus('cancel-clear')},'clear');main.append(clear)
  }
  function draw(){
    const focused=doc.activeElement?.dataset?.key
    const main=el('main'),head=el('header'),nav=el('nav')
    head.append(el('h1',L('资讯中心','News')),nav)
    for(const [value,name] of [['boards',L('热榜','Boards')],['saved',L('稍后读','Saved')],['manage',L('管理榜单','Manage boards')]]){
      const b=button(name,()=>switchTab(value),'tab-'+value,{pressed:tab===value})
      b.prepend(icon(value))
      if(value==='saved'&&state.data.saved.length)b.append(el('span',state.data.saved.length,'count'))
      if(value==='manage')head.append(b)
      else nav.append(b)
    }
    main.append(head)
    const status=el('p',notice,'notice');status.setAttribute('role','status');main.append(status)
    const body=el('div',null,mode);main.append(body)
    if(mode==='reader')reader(body)
    else if(mode==='manage')manage(body)
    else if(mode==='confirm'){
      body.append(el('h2',L('清除本机资讯数据？','Clear this device’s reading data?')),el('p',L('稍后读、已读、榜单快照及排序将被清除。','This removes saved items, read markers, snapshots and board order.')),
      button(L('取消','Cancel'),()=>{mode='manage';draw();focus('clear')},'cancel-clear'),
      button(L('确认清除','Confirm clear'),async()=>{mode='manage';await send({type:'clear',confirmed:true},'clear',L('已清除','Data cleared'));focus('clear')},'confirm-clear'))
    }else if(mode==='saved'){
      if(!state.data.saved.length){
        const empty=el('div',null,'empty')
        empty.append(icon('saved'),el('p',L('尚无稍后读条目。','No saved items yet.')),button(L('浏览热榜','Browse boards'),()=>switchTab('boards')))
        body.append(empty)
      }
      for(const i of state.data.saved)body.append(row(i))
    }else boards(body)
    root.replaceChildren(main);if(focused)focus(focused)
  }
  async function visible(){const token=++serial
    if(doc.visibilityState==='hidden'){await bridge.visibility?.(false);return}
    await bridge.visibility?.(true)
    if(token!==serial || destroyed)return
    const keys=state.automatic.filter(key=>!state.data.hidden.includes(key))
    const requests=keys.map(key=>send({type:'visibleBoard',key},'refresh-'+key))
    draw()
    await Promise.all(requests)
  }
  function preferences(next={}){locale=next.locale??locale;theme=next.theme??theme;material=next.material??material
    root.dataset.material=material;doc.documentElement.style.colorScheme=theme==='system'?'light dark':theme;root.lang=locale==='en'?'en':'zh-CN';draw()}
  function close(){destroyed=true;++serial;doc.removeEventListener('visibilitychange',visible);doc.defaultView?.removeEventListener('pagehide',close);void bridge.visibility?.(false)}
  doc.addEventListener('visibilitychange',visible);doc.defaultView?.addEventListener('pagehide',close,{once:true})
  preferences();await visible();return {preferences,close}
}
