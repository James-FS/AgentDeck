// Two distinct modes: ordinary browser checks only the offline frame contract.
// Native mode launches the isolated proof binary on Windows, never an installed app.
import {startProcess} from './start-process.mjs'
import {once} from 'node:events'
import {observeGrants,observer,sample,imageSample} from './checks.mjs'
import {createServer} from 'node:net'
import {mkdir,mkdtemp,writeFile,realpath} from 'node:fs/promises'
import {join,resolve,relative,isAbsolute} from 'node:path'
import {createRequire} from 'node:module'
import {fixtureServer,root} from './serve.mjs'
const require=createRequire(resolve(root,'src/package.json'))
const {chromium,expect}=require('@playwright/test')
const {createServer:vite}=require('vite')
function workerClosing(worker) {
  // Worker in locked Playwright 1.56 is an event emitter, not Page.waitForEvent.
  return new Promise((resolve,reject)=>{
    const expired=setTimeout(()=>{worker.off('close',finish);reject(Error('native Worker stayed alive'))},10000)
    function finish(){clearTimeout(expired);resolve()}
    worker.once('close',finish)
  })
}
const browserOnly=process.argv[2]==='--browser'
if(!browserOnly && process.platform!=='win32') throw Error('Native proof requires Windows WebView2')
const work=join(root,'work');await mkdir(work,{recursive:true})
const output=await mkdtemp(join(work,'exn-evidence-'))
const results={mode:browserOnly?'Chromium offline fixture':'Windows native WebView2',samples:[]}
process.chdir(join(root,'src'))
const {server,url}=await fixtureServer(vite)
async function checkFixture(panel,scale,cycle=0) {
  const frame=panel.frameLocator('iframe')
  await expect(panel.locator('body')).toHaveAttribute('data-ready','yes')
  await expect(frame.locator('#result')).toHaveAttribute('data-capabilities','views')
  const framePolicy=await panel.locator('iframe').evaluate(el=>({flags:el.sandbox.value,
    csp:el.srcdoc.includes("connect-src 'none'") && el.srcdoc.includes("frame-src 'none'")}))
  expect(framePolicy).toEqual({flags:'allow-scripts',csp:true})
  expect(await frame.locator('#lines').evaluate(()=>window.origin)).toBe('null')
  const evidence={scale,cycle,phase:'normal-worker',normalWorker:false,typed:false,trusted:false,rendered:false}
  results.samples.push(evidence)
  const area=frame.getByLabel('Lines'),button=frame.getByRole('button',{name:'Unique lines'}),out=frame.locator('#result')
  try {
    const active=panel.frames().find(f=>f!==panel.mainFrame())
    // A normal, package-declared in-memory request separates Worker delivery from
    // OS input. It must pass in addition to a genuine UI activation, never instead.
    evidence.normalWorker=await active.evaluate(async()=>{
      const api=await window.agentdeck
      return Promise.race([api.request('one\ntwo\none').then(v=>v==='one\ntwo'),new Promise(r=>setTimeout(()=>r(false),3000))])
    })
    expect(evidence.normalWorker).toBe(true)
    for(const mode of ['keyboard','mouse']){
      evidence.phase=mode+'-input'
      const from=mode==='mouse'?'local\nnotes\nlocal':'alpha\nbeta\nalpha'
      const to=mode==='mouse'?'local\nnotes':'alpha\nbeta'
      await area.fill(from)
      await expect(area).toHaveValue(from);evidence.typed=true
      evidence.phase=mode+'-activate'
      if(mode==='keyboard'){await button.focus();await button.press('Enter')}else{await button.click()}
      await expect(out).toHaveAttribute('data-clicked','trusted');evidence.trusted=true
      await expect(out).toHaveText(to);evidence.rendered=true
    }
    evidence.phase='complete'
  } finally {
    evidence.resultFlags=await out.evaluate(el=>({clicked:el.dataset.clicked??null,
      phase:el.dataset.phase??null,inputLength:Number(el.dataset.length??-1),outputLength:el.textContent.length})).catch(()=>null)
    await panel.screenshot({path:join(output,`panel-${scale}-${cycle}.png`),timeout:3500}).catch(()=>{})
  }
}
async function native(scale) {
  const dir=join(output,String(scale)),data=join(dir,'data'),profile=join(dir,'profile')
  for(const d of [data,profile,'codex','claude','harness'].map(x=>isAbsolute(x)?x:join(dir,x)))await mkdir(d,{recursive:true})
  const exe=await realpath(join(root,'work','exn-native-target','debug','agentdeck-p0.exe'))
  if(relative(work,exe).startsWith('..'))throw Error('Refusing unisolated executable')
  const probe=createServer();await new Promise(r=>probe.listen(0,'127.0.0.1',r));const {port}=probe.address()
  await new Promise(r=>probe.close(r));const endpoint='http://127.0.0.1:'+port
  // A spawn event is one-shot. Start the observer first; subscribe synchronously
  // after launching the child, before the first await. Otherwise it can hang forever.
  const observed=await observer()
  let proc,started
  try{({proc,started}=startProcess(exe,[],{windowsHide:true,stdio:['ignore','ignore','inherit'],env:{
    ...process.env,AGENTDECK_EXN_VISIBLE:'1',AGENTDECK_TEST_ROOT:data,AGENTDECK_P0_WEBVIEW:profile,CODEX_HOME:join(dir,'codex'),
    CLAUDE_CONFIG_DIR:join(dir,'claude'),DSH_HOME:join(dir,'harness'),WEBVIEW2_USER_DATA_FOLDER:profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--disable-background-networking --remote-debugging-port='+port+' --force-device-scale-factor='+scale
  }}))}catch(error){await observed.close();throw error}
  const stage={scale,phase:'spawn',processExited:false,cdpVersionReachable:false,targetCount:0,matchingTargets:0,kinds:[]}
  stage.observer=observed.counts;results.samples.push(stage)
  let browser,deadline,last=''
  const checkpoint=()=>{
    const phase=stage.phase+':'+(stage.cycles?.at(-1)?.phase??'')+':'+(results.samples.at(-1)?.phase??'')
    if(last===phase)return
    last=phase
    console.log('EXN native:',scale,phase)
  }
  const timer=setInterval(checkpoint,2000)
  async function exercise(){
    await started
    stage.phase='loopback-vite'
    expect((await fetch(url.origin+'/index.html',{signal:AbortSignal.timeout(3000)})).status).toBe(200)
    const metadata=async path=>{
      if(proc.exitCode!==null){stage.processExited=true;throw Error('isolated app exited: '+proc.exitCode)}
      try{const r=await fetch(endpoint+path,{signal:AbortSignal.timeout(1200)})
        if(!r.ok){stage.status=r.status;return null}return await r.json()
      }catch(e){stage.connection=String(e.cause?.code??e.name).slice(0,40);return null}}
    stage.phase='webview2-debug-port'
    await expect.poll(async()=>{const v=await metadata('/json/version')
      stage.cdpVersionReachable=typeof v?.webSocketDebuggerUrl==='string'
      if(stage.cdpVersionReachable)stage.browserVersion=String(v.Browser).slice(0,80)
      return stage.cdpVersionReachable
    },{timeout:30000,message:'real WebView2 must expose its loopback debugger'}).toBe(true)
    stage.phase='webview2-app-target'
    await expect.poll(async()=>{const ts=await metadata('/json/list');if(!Array.isArray(ts))return false
      stage.targetCount=ts.length;stage.matchingTargets=ts.filter(t=>t.url?.startsWith(url.origin+'/')).length
      stage.kinds=[...new Set(ts.map(t=>{try{return new URL(t.url).protocol}catch{return 'empty'}}))]
      return stage.matchingTargets>0
    },{timeout:15000,message:'native app must load the configured isolated origin'}).toBe(true)
    stage.phase='native-tests'
    browser=await chromium.connectOverCDP(endpoint)
    const context=browser.contexts()[0];let main=context.pages().find(p=>p.url().startsWith(url.origin))
    context.setDefaultTimeout(10000)
    await main.locator('main').waitFor()
    const call=(cmd,args)=>main.evaluate(([cmd,args])=>window.__TAURI_INTERNALS__.invoke(cmd,args),[cmd,args])
    const state=()=>call('get_desktop_state')
    const initial=await state()
    expect(initial.app_data_dir).toBe(data)
    const pet=initial.extensions.find(e=>e.id==='agentdeck.chestnut')
    expect(pet).toBeTruthy();expect(pet.enabled).toBe(false)
    const control=action=>call('exn_fixture',{action})
    const record=await call('exn_fixture_manifest')
    expect(record.id).toBe('fixtures.text');expect(record.digest).toMatch(/^[a-f0-9]{64}$/)
    const denied=async op=>{let verdict='allowed';try{await op()}catch(e){verdict=String(e)}expect(verdict).toContain('Unsupported')}
    stage.phase='before-grant';await denied(()=>control('Open'))
    expect(await main.evaluate(observeGrants)).toEqual(['allowed','allowed','allowed'])
    expect(await main.evaluate(sample,observed.target('control'))).toBe('returned');expect(observed.counts.control).toBe(1)
    stage.controlImage=await main.evaluate(imageSample,observed.target('controlImage'));expect(observed.counts.controlImage).toBe(1)
    await call('manage_extension',{id:pet.id,action:'Enable'});await call('manage_extension',{id:pet.id,action:'Show'})
    const petView=()=>context.pages().find(p=>p.url().endsWith('/overlay.html'))
    await expect.poll(()=>Boolean(petView()),{timeout:12000}).toBe(true)
    const buddy=petView().frameLocator('iframe').locator('#buddy')
    await expect(buddy).toBeVisible();expect(await petView().evaluate(observeGrants)).toEqual(['denied','denied','denied'])
    stage.phase='popover';await control('ShowPopover')
    const findPopover=async()=>{for(const p of context.pages())if(p!==main && p!==petView() && await p.evaluate(()=>globalThis.__TAURI_INTERNALS__?.metadata?.currentWebview?.label).catch(()=>null)==='popover')return p}
    await expect.poll(async()=>Boolean(await findPopover()),{timeout:12000}).toBe(true)
    const pop=await findPopover();await expect(pop.locator('main.popover')).toBeVisible()
    expect(await pop.evaluate(observeGrants)).toEqual(['denied','denied','allowed'])
    const cdp=await browser.newBrowserCDPSession(),targets=async()=>(await cdp.send('Target.getTargets')).targetInfos
    const match=u=>u.startsWith(url.origin+'/exn-proof.html#'+record.digest+'.')
    stage.cycles=[];stage.observer=observed.counts;let last,retiredPage,retiredIds=[]
    for(let i=0;i<2;i++){
      const cycle={index:i,checks:{},targetIds:[],observer:observed.counts,phase:'open'};stage.cycles.push(cycle)
      stage.phase='open-'+i;await control('Grant');await Promise.all([control('Open'),control('Open')])
      await expect.poll(()=>context.pages().filter(p=>match(p.url())).length,{timeout:12000}).toBe(1)
      const panel=context.pages().find(p=>match(p.url()))
      expect(panel.url()).not.toBe(last);last=panel.url()
      if(retiredPage){expect(retiredPage.isClosed()).toBe(true);cycle.previousPageStillClosed=true}
      cycle.phase='normal-worker-and-input'
      await checkFixture(panel,scale,i)
      expect(await panel.locator('body').getAttribute('data-digest')).toBe(record.digest)
      await expect(panel.locator('body')).toHaveAttribute('data-instance','acknowledged')
      expect(await panel.frameLocator('iframe').locator('html').evaluate(()=>typeof window.exnInstance)).toBe('undefined')
      cycle.generationCheck=await panel.evaluate(async()=>{
        const invoke=(generation,instance)=>globalThis.__TAURI_INTERNALS__.invoke('exn_active_panel',{generation,instance})
        const generation=Number(location.hash.split('.')[1])
        const checks={}
        try{checks.current=await invoke(generation,window.exnInstance)}catch{checks.current=false}
        // Normal validation of synthetic stale form state; never export the native tag.
        try{await invoke(generation+1,window.exnInstance);checks.stale='accepted'}catch(e){checks.stale=String(e)}
        try{await invoke(generation,'fixture-placeholder');checks.placeholder='accepted'}catch(e){checks.placeholder=String(e)}
        return checks
      })
      expect(cycle.generationCheck).toEqual({current:true,stale:'Unsupported',placeholder:'Unsupported'})
      await expect.poll(()=>panel.workers().length).toBe(1)
      const ids=(await targets()).filter(t=>t.url===panel.url()).map(t=>t.targetId);cycle.targetIds=ids
      expect(ids.length).toBeGreaterThan(0);expect(ids.some(id=>retiredIds.includes(id))).toBe(false);cycle.distinctInstance=true
      const frame=panel.frames().find(f=>f!==panel.mainFrame()),worker=panel.workers()[0]
      expect(await frame.evaluate(async()=>Object.keys(await window.agentdeck).sort())).toEqual(['initial','request'])
      expect(await frame.evaluate(()=>['__TAURI_INTERNALS__','ipc'].filter(key=>key in window))).toEqual([])
      const checks=cycle.checks
      for(const [key,scope] of [['wrapper',panel],['frame',frame],['worker',worker]]){
        cycle.phase=key+'-application-and-core-grants'
        let timer
        // Bound the host's CDP evaluation in addition to each promise inside the view.
        // A view that exposes a transport but never settles is NOT a rejection.
        const values=await Promise.race([
          scope.evaluate(observeGrants).catch(()=>['evaluation-error']),
          new Promise(resolve=>{timer=setTimeout(()=>resolve(['evaluation-timed-out']),7500)})
        ]).finally(()=>clearTimeout(timer))
        checks[key]=values
        console.log('EXN authorization:',key,JSON.stringify(values))
        if(key==='wrapper')expect(values).toEqual(['denied','denied','denied'])
        else {
          expect(values).toHaveLength(3)
          expect(values.every(v=>v==='denied'||v==='no-native-transport')).toBe(true)
        }
        cycle.phase=key+'-empty-observer'
        const verdict=await scope.evaluate(sample,observed.target(key))
        cycle[key+'Fetch']=verdict;expect(verdict).toBe('blocked-or-failed');expect(observed.counts[key]).toBe(0)
        if(key!=='worker'){
          const imageKey=key==='frame'?'frameImage':'shellImage'
          cycle[imageKey]=await scope.evaluate(imageSample,observed.target(imageKey))
          expect(cycle[imageKey]).not.toBe('loaded');expect(observed.counts[imageKey]).toBe(0)
        }
      }
      cycle.phase='frame-navigation'
      cycle.frameNavigation=await frame.evaluate(target=>{
        const a=document.createElement('a');a.href=target;a.textContent='Offline navigation observation';document.body.append(a);a.click();a.remove();return true
      },observed.target('frameNavigation')).catch(()=>false)
      expect(cycle.frameNavigation).toBe(true);await new Promise(r=>setTimeout(r,500))
      expect(observed.counts.frameNavigation).toBe(0)
      expect(await panel.frameLocator('iframe').locator('#result').count()).toBe(1)
      cycle.phase='navigation';await panel.goto(observed.target('navigation'),{waitUntil:'commit',timeout:2500}).catch(()=>{})
      expect(observed.counts.navigation).toBe(0);expect(match(panel.url())).toBe(true)
      const dpr=await panel.evaluate(()=>devicePixelRatio);cycle.dpr=dpr;expect(dpr).toBeCloseTo(scale,2)
      await frame.evaluate(async()=>{const api=await window.agentdeck;void api.request({kind:'deferred-proof'}).then(()=>{document.documentElement.dataset.request='finished'})})
      await expect(panel.frameLocator('iframe').locator('html')).toHaveAttribute('data-request','pending')
      cycle.pendingOnRevoke=true;stage.phase='revoke-'+i;cycle.phase='revoke';const closed=workerClosing(worker)
      await control('Revoke');await closed;cycle.workerClosed=true
      await expect.poll(()=>control('Exists')).toBe(false);await denied(()=>control('Open'))
      await expect.poll(async()=>(await targets()).some(t=>ids.includes(t.targetId))).toBe(false)
      retiredPage=panel;retiredIds=ids;cycle.panelClosed=panel.isClosed();expect(cycle.panelClosed).toBe(true)
      await expect(buddy).toBeVisible()
      await buddy.click({button:'right'})
      const menu=petView().locator('menu')
      await expect(menu).toBeVisible()
      await petView().mouse.move(2,2)
      await expect(menu).toBeHidden()
      cycle.petMenu=true;cycle.phase='complete'
    }
    // Use the existing desktop close and tray-monitor 'Open main window' flow,
    // not a mocked window or externally controlled process.
    stage.phase='main-close-with-panel';await control('Grant');await control('Open')
    await expect.poll(()=>context.pages().filter(p=>match(p.url())).length).toBe(1)
    const beforeMainClose=context.pages().find(p=>match(p.url()))
    await expect(beforeMainClose.locator('body')).toHaveAttribute('data-ready','yes')
    await expect.poll(()=>beforeMainClose.workers().length).toBe(1)
    const pendingClose=workerClosing(beforeMainClose.workers()[0]),oldMain=main;pendingClose.catch(()=>{})
    await main.evaluate(()=>window.__TAURI_INTERNALS__.invoke('plugin:window|close')).catch(()=>{})
    await pendingClose;await expect.poll(()=>beforeMainClose.isClosed()).toBe(true)
    await expect.poll(()=>oldMain.isClosed()).toBe(true)
    stage.mainCloseReleased=true;await expect(buddy).toBeVisible()
    stage.phase='tray-monitor-open' // locale independent command behind the existing monitor button
    await pop.evaluate(()=>window.__TAURI_INTERNALS__.invoke('open_main_window',{route:null}))
    await expect.poll(()=>context.pages().filter(p=>p!==pop&&p!==petView()&&!match(p.url())&&p.url().startsWith(url.origin)).length).toBe(1)
    main=context.pages().find(p=>p!==pop&&p!==petView()&&!match(p.url())&&p.url().startsWith(url.origin))
    await main.locator('main').waitFor();await expect.poll(()=>control('Exists')).toBe(false)
    stage.trayMonitorReopened=true
    await control('Revoke')
    await control('ClosePopover');await expect.poll(async()=>Boolean(await findPopover())).toBe(false)
    await call('manage_extension',{id:pet.id,action:'Disable'});stage.phase='finished';stage.observer=observed.counts
  }
  try{
    await Promise.race([exercise(),new Promise((_,reject)=>{deadline=setTimeout(()=>{stage.timedOut=true;reject(Error('Native proof timed out at '+stage.phase))},135000)})])
  }finally{
    clearTimeout(deadline);clearInterval(timer);checkpoint()
    // Never let cleanup suppress partial synthetic evidence. Kill only our spawned app.
    await writeFile(join(output,'result.json'),JSON.stringify(results,null,2))
    if(proc.pid && proc.exitCode===null && !proc.killed){const end=once(proc,'exit').catch(()=>{});proc.kill();await Promise.race([end,new Promise(r=>setTimeout(r,2000))])}
    if(browser)await Promise.race([browser.close().catch(()=>{}),new Promise(r=>setTimeout(r,2500))])
    await observed.close()
  }
}
try{
  if(browserOnly){const b=await chromium.launch({executablePath:process.env.EXN_CHROMIUM || undefined});try{
    const p=await b.newPage();await p.goto(url.origin+'/exn-proof.html');await checkFixture(p,1)
    await expect.poll(()=>p.workers().length).toBe(1)
    const closing=workerClosing(p.workers()[0]);await p.close();await closing
    const invalid=await b.newPage();await invalid.goto(url.origin+'/exn-proof.html#'+'0'.repeat(64)+'.1')
    await expect(invalid.locator('body')).toHaveAttribute('data-authorization','denied')
    expect(await invalid.locator('iframe').getAttribute('srcdoc')).toBeNull()
    results.samples.push({offlineFrame:true,workerRoundTrip:true,mismatchedBytesRejected:true,workerCloseObserved:true})
  }finally{await b.close()}}else for(const scale of [1,1.25,1.5])await native(scale)
  console.log(JSON.stringify(results))
}finally{await writeFile(join(output,'result.json'),JSON.stringify(results,null,2));await server.close()}
