// Two distinct modes: ordinary browser checks only the offline frame contract.
// Native mode launches the isolated proof binary on Windows, never an installed app.
import {spawn} from 'node:child_process'
import {once} from 'node:events'
import {createServer} from 'node:net'
import {mkdir,mkdtemp,writeFile,realpath} from 'node:fs/promises'
import {join,resolve,relative,isAbsolute} from 'node:path'
import {createRequire} from 'node:module'
import {fixtureServer,root} from './serve.mjs'
const require=createRequire(resolve(root,'src/package.json'))
const {chromium,expect}=require('@playwright/test')
const {createServer:vite}=require('vite')
const browserOnly=process.argv[2]==='--browser'
if(!browserOnly && process.platform!=='win32') throw Error('Native proof requires Windows WebView2')
const work=join(root,'work');await mkdir(work,{recursive:true})
const output=await mkdtemp(join(work,'exn-evidence-'))
const results={mode:browserOnly?'Chromium offline fixture':'Windows native WebView2',samples:[]}
process.chdir(join(root,'src'))
const {server,url}=await fixtureServer(vite)
async function checkFixture(panel,scale) {
  const frame=panel.frameLocator('iframe')
  await expect(panel.locator('body')).toHaveAttribute('data-ready','yes')
  await expect(frame.locator('#result')).toHaveAttribute('data-capabilities','views')
  const framePolicy=await panel.locator('iframe').evaluate(el=>({flags:el.sandbox.value,
    csp:el.srcdoc.includes("connect-src 'none'") && el.srcdoc.includes("frame-src 'none'")}))
  expect(framePolicy).toEqual({flags:'allow-scripts',csp:true})
  expect(await frame.locator('#lines').evaluate(()=>window.origin)).toBe('null')
  await frame.getByLabel('Lines').fill('local\nnotes\nlocal')
  await frame.getByRole('button',{name:'Unique lines'}).click()
  await expect(frame.locator('#result')).toHaveText('local\nnotes')
  await panel.screenshot({path:join(output,`panel-${scale}.png`)})
}
async function native(scale) {
  const dir=join(output,String(scale)),data=join(dir,'data'),profile=join(dir,'profile')
  for(const d of [data,profile,'codex','claude','harness'].map(x=>isAbsolute(x)?x:join(dir,x)))await mkdir(d,{recursive:true})
  const exe=await realpath(join(root,'work','exn-native-target','debug','agentdeck-p0.exe'))
  if(relative(work,exe).startsWith('..'))throw Error('Refusing unisolated executable')
  const probe=createServer();await new Promise(r=>probe.listen(0,'127.0.0.1',r));const {port}=probe.address()
  await new Promise(r=>probe.close(r));const endpoint='http://127.0.0.1:'+port
  const proc=spawn(exe,[],{windowsHide:true,stdio:['ignore','ignore','inherit'],env:{
    ...process.env,AGENTDECK_TEST_ROOT:data,AGENTDECK_P0_WEBVIEW:profile,CODEX_HOME:join(dir,'codex'),
    CLAUDE_CONFIG_DIR:join(dir,'claude'),DSH_HOME:join(dir,'harness'),WEBVIEW2_USER_DATA_FOLDER:profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--disable-background-networking --remote-debugging-port='+port+' --force-device-scale-factor='+scale
  }})
  let browser
  try{
    await once(proc,'spawn')
    await expect.poll(async()=>{if(proc.exitCode!==null)throw Error('debug process exited')
      return fetch(endpoint+'/json/list').then(r=>r.json()).then(t=>t.some(p=>p.url.startsWith(url.origin+'/'))).catch(()=>false)
    },{timeout:40000}).toBe(true)
    browser=await chromium.connectOverCDP(endpoint)
    const context=browser.contexts()[0],main=context.pages().find(p=>p.url().startsWith(url.origin))
    await main.locator('main').waitFor()
    const call=(cmd,args)=>main.evaluate(([cmd,args])=>window.__TAURI_INTERNALS__.invoke(cmd,args),[cmd,args])
    const state=()=>call('get_desktop_state')
    const initial=await state()
    expect(initial.app_data_dir).toBe(data)
    const pet=initial.extensions.find(e=>e.id==='agentdeck.chestnut') ?? initial.extensions[0]
    expect(pet.enabled).toBe(false)
    await call('manage_extension',{id:pet.id,action:'Enable'})
    await call('manage_extension',{id:pet.id,action:'Show'})
    await expect.poll(async()=>(await state()).extensions.find(e=>e.id===pet.id).visible,{timeout:15000}).toBe(true)
    const counts=[]
    const cdp=await browser.newBrowserCDPSession()
    const targets=async()=>(await cdp.send('Target.getTargets')).targetInfos
    for(let i=0;i<2;i++){
      await call('exn_fixture',{action:'Open'})
      await expect.poll(()=>context.pages().some(p=>p.url()===url.origin+'/exn-proof.html')).toBe(true)
      const panel=context.pages().find(p=>p.url()===url.origin+'/exn-proof.html')
      await checkFixture(panel,scale)
      await expect.poll(async()=>panel.workers().length).toBe(1)
      const panelTargets=(await targets()).filter(t=>t.url===url.origin+'/exn-proof.html')
      const frame=panel.frames().find(f=>f!==panel.mainFrame())
      const worker=panel.workers()[0]
      expect(await worker.evaluate(()=>typeof self.agentdeck)).toBe('undefined')
      // Assert only the public view interface is present. No credential
      // inspection, forged messages or calls to sensitive application commands.
      expect(await frame.evaluate(async()=>Object.keys(await window.agentdeck).sort())).toEqual(['initial','request'])
      const observedDpr=await panel.evaluate(()=>devicePixelRatio)
      expect(observedDpr).toBeCloseTo(scale,2)
      const closed=worker.waitForEvent('close',{timeout:10000})
      await call('exn_fixture',{action:'Close'});await closed
      await expect.poll(()=>call('exn_fixture',{action:'Exists'})).toBe(false)
      await expect.poll(async()=>(await targets()).some(t=>panelTargets.some(p=>p.targetId===t.targetId))).toBe(false)
      expect((await state()).extensions.find(e=>e.id===pet.id).visible).toBe(true)
      counts.push({observedDpr,workerClosed:true,panelClosed:true,petStillOpen:true})
    }
    await call('manage_extension',{id:pet.id,action:'Disable'})
    results.samples.push({scale,cycles:counts})
  }finally{if(browser) await browser.close().catch(()=>{});if(proc.exitCode===null){proc.kill();await Promise.race([once(proc,'exit'),new Promise(r=>setTimeout(r,2000))])}}
}
try{
  if(browserOnly){const b=await chromium.launch({executablePath:process.env.EXN_CHROMIUM || undefined});try{
    const p=await b.newPage();await p.goto(url.origin+'/exn-proof.html');await checkFixture(p,1)
    results.samples.push({offlineFrame:true,workerRoundTrip:true})
  }finally{await b.close()}}else for(const scale of [1,1.25,1.5])await native(scale)
  await writeFile(join(output,'result.json'),JSON.stringify(results,null,2));console.log(JSON.stringify(results))
}finally{await server.close()}
