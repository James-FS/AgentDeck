// Standalone browser workflow. All article data and "opened" outcomes below are synthetic.
import {createRequire} from 'node:module'
import {readFile,mkdir,mkdtemp} from 'node:fs/promises'
import {fileURLToPath} from 'node:url'
import {join} from 'node:path'
const root=fileURLToPath(new URL('../../../',import.meta.url)),require=createRequire(join(root,'src/package.json'))
const {chromium,expect}=require('@playwright/test')
const pkg=JSON.parse(await readFile(new URL('../news.adext',import.meta.url),'utf8'))
const dir=join(root,'work');await mkdir(dir,{recursive:true});const out=await mkdtemp(join(dir,'news-reader-'))
const assets=Object.fromEntries(await Promise.all(['reader.mjs','session.mjs','model.mjs','reader.css'].map(async name=>[name,await readFile(new URL('../'+name,import.meta.url),'utf8')])))
const boot=`import {mountNews} from './reader.mjs';import {newsSession} from './session.mjs'
const args=new URLSearchParams(location.search), locale=args.get('locale'), name='news.reading.synthetic'
const original=async(k,id)=>{window.opened=[k,id];return window.permitOpen===true}
window.manual=[]
const host={readable:['v2ex','zhihu','bilibili'],websites:['zhihu','bilibili'],openWebsite:async key=>{window.site=key},load:()=>JSON.parse(localStorage.getItem(name)||'null'),
 store:state=>localStorage.setItem(name,JSON.stringify(state)),openItem:original,
 readBoard:async key=>{
 if(key!=='v2ex'){
   window.manual.push(key)
   if(key==='bilibili')throw Error('restricted')
   return [{source:key,id:'9007199254740993',title:'Question',rank:1,url:'https://www.zhihu.com/question/9007199254740993'}]
 }
 return Array.from({length:7},(_,n)=>({source:key,id:String(n+1),title:n===2?'Long'.repeat(70):n?'Example '+(n+1):'<b>Untrusted string</b>',rank:n+1,
 url:'https://www.v2ex.com/t/'+(n+1),...(n?{}:{summary:'Synthetic short read'})}))}}
const s=await newsSession(host);s.active(true,true)
await mountNews(document.querySelector('#reader'),{request:c=>s.request(c),visibility:shown=>s.active(true,shown)},{locale,theme:locale==='en'?'dark':'light'})
window.ready=true`
const browser=await chromium.launch({executablePath:process.env.EXN_CHROMIUM})
try{
for(const locale of ['zh','en']){
  const en=locale==='en',ctx=await browser.newContext({viewport:{width:en?640:1200,height:720}})
  await ctx.route('**/*',async route=>{
    const u=new URL(route.request().url());if(u.origin!=='http://news.fixture')return route.abort()
    const name=u.pathname.slice(1)
    if(name==='')return route.fulfill({contentType:'text/html',body:'<meta charset=utf-8><link rel=stylesheet href=/reader.css><div id=reader></div><script type=module src=/boot.mjs></script>'})
    if(name==='boot.mjs')return route.fulfill({contentType:'text/javascript',body:boot})
    if(Object.hasOwn(assets,name))return route.fulfill({contentType:name.endsWith('css')?'text/css':'text/javascript',body:assets[name]})
    return route.fulfill({status:404,body:''})
  })
  const page=await ctx.newPage();await page.goto('http://news.fixture/?locale='+locale);await page.waitForFunction(()=>window.ready)
  expect(await page.locator('section.source').count()).toBe(7)
  expect(await page.evaluate(()=>window.manual)).toEqual([])
  for(const key of ['zhihu','bilibili']){
    const load=page.locator('[data-key="refresh-'+key+'"]')
    await expect(load).toHaveText(en?'Load':'读取榜单')
    await load.click()
    if(key==='zhihu'){
      await expect(page.locator('[data-key="item-zhihu-9007199254740993"]')).toHaveText(/Question/)
      await expect(load).toHaveAccessibleName(en?'Refresh · Zhihu':'刷新 · 知乎热榜')
      await expect(load).toBeEnabled()
    }else await expect(page.getByText(en?'Access restricted by the source':'来源限制了访问')).toBeVisible()
    await page.locator('[data-key="site-'+key+'"]').click()
    await expect.poll(()=>page.evaluate(()=>window.site)).toBe(key)
  }
  expect(await page.evaluate(()=>window.manual)).toEqual(['zhihu','bilibili'])
  const first=page.locator('[data-key="item-v2ex-1"]')
  await expect(first).toContainText('<b>Untrusted string</b>');expect(await first.locator('b').count()).toBe(0)
  const quick=page.locator('[data-key="save-item-v2ex-1"]')
  await first.hover()
  await quick.click()
  await expect(quick).toHaveAttribute('aria-pressed','true')
  await expect(page.locator('.count')).toHaveText('1')
  await quick.press('Enter')
  await expect(quick).toHaveAttribute('aria-pressed','false')
  await expect(page.locator('.count')).toHaveCount(0)
  const viewport=page.viewportSize()
  await page.setViewportSize({width:340,height:630})
  const fits=async()=>expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true)
  await fits()
  const expand=page.locator('[data-key="expand-v2ex"]')
  await expand.click()
  await expect(page.locator('section.source')).toHaveCount(1)
  await fits()
  await expand.click()
  await expect(expand).toBeFocused()
  await expect(page.locator('section.source')).toHaveCount(7)
  await page.setViewportSize(viewport)
  await page.locator('[data-key="expand-v2ex"]').click();await expect(page.locator('[data-key="item-v2ex-7"]')).toBeVisible()
  await page.screenshot({path:join(out,'boards-'+locale+'.png')})
  await first.click();await expect(page.locator('.reader')).toContainText('Synthetic short read')
  await page.locator('[data-key="save"]').click();await expect(page.locator('[data-key="save"]')).toHaveText(en?'Remove from saved':'移出稍后读')
  await page.locator('[data-key="original"]').click();await expect(page.getByRole('status')).toContainText(en?'did not complete':'未完成')
  await page.evaluate(()=>window.permitOpen=true);await page.locator('[data-key="original"]').click()
  await expect(page.getByRole('status')).toContainText(en?'Original opened':'已打开原文')
  expect(await page.evaluate(()=>window.opened)).toEqual(['v2ex','1'])
  await page.locator('[data-key="back"]').click();await expect(first).toBeFocused();await expect(first).toHaveClass(/read/)
  await expect(page.locator('section.source')).toHaveCount(1)
  await page.reload();await page.waitForFunction(()=>window.ready)
  expect(await page.evaluate(()=>window.manual)).toEqual([])
  await expect(page.locator('[data-key="item-zhihu-9007199254740993"]')).toBeVisible()
  await page.locator('[data-key="tab-saved"]').click();await expect(first).toBeVisible()
  await page.locator('[data-key="tab-manage"]').click();await page.locator('[data-key="up-v2ex"]').press('Enter')
  await page.locator('[data-key="hide-v2ex"]').click();await page.locator('[data-key="tab-boards"]').click();await expect(first).toHaveCount(0)
  await page.locator('[data-key="tab-manage"]').click();await page.locator('[data-key="clear"]').click();await page.locator('[data-key="cancel-clear"]').click()
  await page.locator('[data-key="tab-saved"]').click();await expect(first).toBeVisible()
  await page.locator('[data-key="tab-manage"]').click();await page.locator('[data-key="clear"]').click();await page.locator('[data-key="confirm-clear"]').click()
  await expect(page.getByRole('status')).toContainText(en?'Data cleared':'已清除')
  await page.locator('[data-key="tab-saved"]').click();await expect(first).toHaveCount(0)
  expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth)).toBe(true)
  await ctx.close()
}
// Separately launch the actual packaged Worker module with *no* news capability.
const dataUrl='data:text/javascript;base64,'+Buffer.from(pkg.files['main.js']).toString('base64')
const worker=(await import(dataUrl)).default;let view
await worker.commands.open({views:{open:(id)=>{view=id}}})
expect(view).toBe('board');const snapshot=await worker.onRequest({},view,{type:'visibleBoards'})
expect(snapshot.readable).toEqual([]);expect(snapshot.data.saved).toEqual([])
console.log('PASS: 2 synthetic end-to-end reading workflows; package Worker opens with zero sources and no grants')
}finally{await browser.close()}
