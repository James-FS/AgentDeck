// From an isolated work/<run>/src only. Start that copy's hidden debug application.
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { inflateSync } from 'node:zlib'
import { mkdir, mkdtemp, readFile, writeFile, appendFile } from 'node:fs/promises'
import { createRequire } from 'node:module'
import { createServer } from 'node:net'
import { join, resolve, basename } from 'node:path'
import { clock } from './clock.mjs'
const run = resolve('..')
if (basename(resolve(run, '..')) !== 'work' || process.cwd() !== join(run,'src')) throw Error('Use an isolated work/<run>/src')
const require = createRequire(resolve('package.json'))
const { chromium, expect } = require('@playwright/test')
const { createServer:vite } = require('vite')
const config = JSON.parse(await readFile('../src-tauri/tauri.conf.json','utf8'))
const url = new URL(config.build.devUrl)
if (url.hostname !== 'localhost' || config.identifier !== 'dev.agentdeck.p0') throw Error('Expected a local debug configuration')
const evidence = await mkdtemp(join(run,'pet-proof-'))
console.log(evidence)
const server = await vite({configLoader:'runner',cacheDir:join(evidence,'cache'),server:{host:url.hostname,port:Number(url.port),strictPort:true}})
async function check(scale) {
  const out = join(evidence,String(scale))
  const data = join(out,'data'), profile = join(out,'profile'), codex = join(out,'codex')
  const sources = join(codex,'sessions')
  for (const dir of [join(data,'extensions'),profile,sources]) await mkdir(dir,{recursive:true})
  await writeFile(join(data,'extensions','clock.adext'),JSON.stringify(clock))
  const file = join(sources,'rollout-demo.jsonl')
  const json = value => JSON.stringify(value)+'\n'
  const activity = (type, path = file) => appendFile(path,json({type:'event_msg',timestamp:new Date().toISOString(),payload:{type,turn_id:'t'}}))
  await writeFile(file,json({type:'session_meta',payload:{id:'private-session'}}))
  const probe = createServer()
  await new Promise(resolve => probe.listen(0,'127.0.0.1',resolve))
  const {port} = probe.address()
  await new Promise(resolve=>probe.close(resolve))
  const endpoint='http://127.0.0.1:'+port
  const app = spawn(join(run,'target/debug/agentdeck-p0.exe'),[],{windowsHide:true,stdio:['ignore','ignore','inherit'],env:{
    ...process.env,AGENTDECK_TEST_ROOT:data,AGENTDECK_P0_WEBVIEW:profile,CODEX_HOME:codex,
    CLAUDE_CONFIG_DIR:join(out,'claude'),DSH_HOME:join(out,'harness'),
    WEBVIEW2_USER_DATA_FOLDER:profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--disable-background-networking --remote-debugging-port='+port+' --force-device-scale-factor='+scale,
  }})
  let browser
  try {
    await once(app,'spawn')
    await expect.poll(async()=>{
      if(app.exitCode!==null)throw Error('debug exit '+app.exitCode)
      const resp=await fetch(endpoint+'/json/list').catch(e=>{if(e.cause?.code==='ECONNREFUSED')return null;throw e})
      return resp && (await resp.json()).some(t=>t.url.startsWith(url.origin+'/'))
    },{timeout:20000}).toBe(true)
    browser=await chromium.connectOverCDP(endpoint)
    const context=browser.contexts()[0]
    await expect.poll(()=>context.pages().length).toBe(1)
    const [page]=context.pages()
    await page.waitForURL(url.origin+'/**')
    const errors=[]
    const observe=p=>{
      p.setDefaultTimeout(6000)
      p.on('console',m=>{ if(m.type()==='error'){ console.log('console',m.text().slice(0,220));errors.push(m.text().slice(0,220)) } })
      p.on('pageerror',e=>{ console.log('pageerror',e.message); errors.push(e.message) })
    }
    observe(page)
    context.on('page',observe)
    await page.locator('main').waitFor()
    const invoke=(p,cmd,args)=>p.evaluate(([c,a])=>window.__TAURI_INTERNALS__.invoke(c,a),[cmd,args])
    const call=(c,a)=>invoke(page,c,a)
    const status=async()=>(await call('get_desktop_state')).extensions[0]
    expect((await call('get_desktop_state')).app_data_dir).toBe(data)
    await call('register_agent',{client:'Codex',root:codex})
    await call('refresh_all')
    console.log('baseline',scale,await status().then(e=>[e.id,e.enabled,e.visible]))
    await page.evaluate(dpr=>{localStorage.setItem('ui.language','zh');localStorage.setItem('ui.theme',dpr===1.25?'dark':'light')},scale)
    await page.reload({waitUntil:'domcontentloaded'})
    await page.locator('main').waitFor()
    // A hidden WebView2 can expose the DOM before its first painted frame.
    await page.locator('.desktop-search').screenshot({path:join(out,'launcher.png')})
    await page.locator('.desktop-search').press('Control+k')
    const q=page.getByRole('dialog').getByRole('combobox')
    await q.fill('栗子')
    await expect(page.getByRole('dialog').getByRole('option').first()).toContainText('显示栗子')
    await q.press('Enter')
    const settings=page.locator('#extensions')
    await expect(settings).toBeInViewport()
    await settings.screenshot({path:join(out,'settings.png')})
    const chestnut=settings.locator('[id="extension-agentdeck.chestnut"]')
    const findOverlay=()=>context.pages().find(p=>p.url().endsWith('/overlay.html'))
    const launch=async()=>{
      await expect.poll(()=>!!findOverlay(),{timeout:8000}).toBe(true)
      const overlay=findOverlay()
      console.log('got overlay',overlay.url(),await overlay.evaluate(()=>[devicePixelRatio,innerWidth,innerHeight]))
      await expect.poll(async()=>{const s=await status();return s.failed?'failed':s.visible?'visible':'opening'},{timeout:12000}).toBe('visible')
      const frame=overlay.frameLocator('iframe')
      await expect(frame.locator('#buddy')).toBeVisible()
      return {overlay,frame}
    }
    await chestnut.getByRole('button',{name:'启用并显示'}).click()
    const {overlay,frame}=await launch()
    const pose=async s=>expect(frame.locator('#buddy')).toHaveAttribute('data-pose',s,{timeout:4500})
    await pose('idle')
    await expect(frame.locator('#hint strong')).toContainText('无记录')
    const shot=async name=>{
      const png=await overlay.screenshot({path:join(out,name+'.png'),omitBackground:true})
      // First pixel of a lossless RGBA screenshot: no previous or left neighbor.
      expect(png[25]).toBe(6)
      const payload=[]
      for(let i=8;i<png.length;) {
        const n=png.readUInt32BE(i)
        if(png.toString('ascii',i+4,i+8)==='IDAT') payload.push(png.subarray(i+8,i+8+n))
        i+=n+12
      }
      expect(inflateSync(Buffer.concat(payload))[4]).toBe(0)
    }
    await shot('idle')
    // No prior pointermove. Crossing the boundary must still dismiss the menu.
    await frame.locator('#buddy').evaluate(el=>el.dispatchEvent(new MouseEvent('contextmenu',{
      bubbles:true, cancelable:true, button:2, clientX:112, clientY:74
    })))
    await expect(overlay.locator('menu')).toBeVisible()
    await frame.locator('html').dispatchEvent('pointerleave')
    await expect(overlay.locator('menu')).toBeHidden()
    expect(await frame.locator('body').evaluate(()=>[window.origin,typeof window.overlayProof])).toEqual(['null','undefined'])
    expect(await invoke(overlay,'overlay_summary').then(()=>false,e=>String(e).includes('Unsupported'))).toBe(true)
    expect(await invoke(overlay,'get_live_monitor').then(()=>false,e=>String(e).includes('Unsupported'))).toBe(true)
    expect(await call('overlay_summary').then(()=>false,e=>String(e).includes('Unsupported'))).toBe(true)
    console.log('denied unrelated IPC')
    await activity('task_started')
    await call('refresh_usage',{fullRescan:false})
    await pose('work')
    await appendFile(file,json({type:'token_usage_record',timestamp:new Date().toISOString(),thread_id:'private-session',response_id:'a',usage:{input_tokens:94600,cached_input_tokens:0,output_tokens:400}}))
    await call('refresh_usage',{fullRescan:false})
    await expect(frame.locator('#hint strong')).toContainText('95,000')
    await frame.locator('#buddy').hover()
    await expect(frame.locator('#hint')).toBeVisible()
    await shot('work')
    console.log('work + 95000')
    const today = (await call('get_overview_summary')).today
    expect(today.input_uncached + today.cache_read + today.cache_write + today.output_total).toBe(95000)
    // Right-click just inside the hit area but above the menu, then move away.
    await overlay.mouse.click(112,74,{button:'right'})
    await expect(overlay.locator('menu')).toBeVisible()
    await overlay.mouse.move(112,22,{steps:5})
    await expect(overlay.locator('menu')).toBeHidden()
    // Re-enter and leave at the bottom edge in the same window.
    expect(await frame.locator('html').evaluate(()=>[innerWidth,innerHeight])).toEqual([224,232])
    await overlay.mouse.move(112,116,{steps:5})
    await overlay.mouse.move(112,158,{steps:4})
    await expect(frame.locator('#hint')).toBeVisible()
    await overlay.mouse.click(112,158,{button:'right'})
    await expect(overlay.locator('menu')).toBeVisible()
    await overlay.mouse.move(112,206,{steps:5})
    await expect(overlay.locator('menu')).toBeHidden()
    await frame.locator('#buddy').hover()
    await activity('task_complete')
    await call('refresh_usage',{fullRescan:false})
    await pose('celebrate')
    await overlay.waitForTimeout(340)
    await shot('jump')
    await pose('idle')
    await activity('task_started')
    await call('refresh_usage',{fullRescan:false})
    await pose('work')
    await activity('turn_aborted')
    await call('refresh_usage',{fullRescan:false})
    await pose('idle')
    const otherFile = join(sources,'rollout-other.jsonl')
    await writeFile(otherFile,json({type:'session_meta',payload:{id:'parallel'}}))
    await activity('task_started')
    await activity('task_started',otherFile)
    await call('refresh_usage',{fullRescan:false})
    await pose('work')
    await expect.poll(async()=>(await call('get_live_monitor')).sessions.filter(s=>s.activity?.phase==='Started').length).toBe(2)
    const buddy=frame.locator('#buddy')
    await buddy.evaluate(el=>{
      new MutationObserver(()=>{if(el.dataset.pose==='celebrate')el.dataset.jumped='yes'})
        .observe(el,{attributes:true,attributeFilter:['data-pose']})
    })
    await activity('task_complete')
    await activity('turn_aborted',otherFile)
    await call('refresh_usage',{fullRescan:false})
    await pose('idle')
    expect(await buddy.getAttribute('data-jumped')).toBeNull()
    console.log('No celebration after completion and abort in the same batch')
    await call('set_collection_paused',{paused:true})
    await pose('sleep')
    await frame.locator('#buddy').click()
    await pose('wave')
    await pose('sleep')
    await frame.locator('#buddy').click({button:'right'})
    await expect(overlay.locator('menu')).toBeVisible()
    await shot('menu')
    await overlay.locator('#reset').click()
    const ready=await status()
    expect(ready.enabled && ready.visible).toBe(true)
    await chestnut.getByRole('button',{name:'隐藏'}).click()
    await expect.poll(()=>overlay.isClosed()).toBe(true)
    await expect.poll(async()=>(await status()).visible).toBe(false)
    await page.keyboard.press('Control+k')
    await q.fill('显示栗子')
    await expect(page.getByRole('dialog').getByRole('option').first()).toContainText('显示栗子')
    await q.press('Enter')
    const second=await launch()
    await expect(second.frame.locator('#buddy')).toHaveAttribute('data-pose','sleep')
    await call('manage_extension',{id:'agentdeck.chestnut',action:'Show'})
    expect(context.pages().filter(p=>p.url().endsWith('/overlay.html'))).toHaveLength(1)
    await chestnut.getByRole('button',{name:'停用'}).click()
    await expect.poll(()=>second.overlay.isClosed()).toBe(true)
    await expect.poll(async()=>(await status()).enabled).toBe(false)
    await page.getByRole('link',{name:'返回扩展中心'}).click()
    await page.locator('[id="extension-sample.clock"]').click()
    const other=settings.locator('[id="extension-sample.clock"]')
    await other.getByRole('button',{name:'启用并显示'}).click()
    await expect.poll(()=>!!findOverlay(),{timeout:8000}).toBe(true)
    const clockView=findOverlay()
    const output=clockView.frameLocator('iframe').locator('output')
    await expect(output).toHaveAttribute('data-permission',/Unsupported/)
    await expect(output).not.toBeEmpty()
    await expect(other.getByRole('button',{name:'隐藏'})).toBeVisible()
    await other.getByRole('button',{name:'停用'}).click()
    await expect.poll(()=>clockView.isClosed()).toBe(true)
    expect((await call('get_desktop_state')).extensions.every(p=>!p.visible && !p.enabled)).toBe(true)
    console.log('Independent clock without activity permission passed')
    expect(errors).toEqual([])
    console.log('PASS',scale)
  } finally {
    if(browser)await browser.close()
    if(app.exitCode===null && app.signalCode===null){const done=once(app,'close');app.kill();await done}
  }
}
await server.listen()
try { for(const scale of [1,1.25,1.5])await check(scale) } finally {await server.close()}
