// Run from src/ after cargo build --locked in an isolated CARGO_TARGET_DIR.
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { utimesSync, renameSync, linkSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createServer } from 'vite'
import { chromium, expect } from '@playwright/test'
import { createServer as socket } from 'node:net'
import { DatabaseSync } from 'node:sqlite'

const target = process.env.CARGO_TARGET_DIR
const root = mkdtempSync(join(target, 'native-'))
const home = join(root, '.codex')
const custom = join(root, 'second')
const invalid = join(root, 'invalid')
mkdirSync(invalid)
writeFileSync(join(invalid,'config.toml'), 'invalid = [AGENTDECK_SECRET_SENTINEL')
const profile = join(root, 'webview')
const file = join(home, 'skills', 'fixture', 'SKILL.md')
for (const dir of [home, custom]) {
  mkdirSync(join(dir, 'skills', 'fixture'), { recursive: true })
  writeFileSync(join(dir, 'skills', 'fixture', 'SKILL.md'), '---\nname: native-test\ndescription: isolated sample\n---\n# Do not execute\n')
}
writeFileSync(join(home, 'config.toml'), "[[skills.config]]\npath = '" + file.toUpperCase() + "'\nenabled = false\n")
mkdirSync(join(custom,'skills','linked'))
linkSync(file,join(custom,'skills','linked','SKILL.md'))
function manifest(dirs = [home,custom,invalid]) {
  return dirs.flatMap(dir => readdirSync(dir,{recursive:true}).sort().map(entry => {
    const path = join(dir, entry)
    const {mtimeNs,size} = statSync(path,{bigint:true})
    return {path,mtime:String(mtimeNs),size:String(size),hash:statSync(path).isFile()
      ? createHash('sha256').update(readFileSync(path)).digest('hex') : null}
  }))
}
const before = manifest()
writeFileSync(join(root,'before.json'), JSON.stringify(before,null,2))
const vite = await createServer({
  cacheDir: join(root, 'vite-cache'),
  configLoader: 'runner',
  server: {host:'localhost',port:5173,strictPort:true}
})
await vite.listen()
const env = {...process.env, CODEX_HOME: join(root, 'unused')}

delete env.AGENTDECK_P0_FIXTURE
let app, browser, page
async function launch(testRoot, webview) {
  // Never attach to the previous hidden WebView while its subprocess exits.
  const port = socket()
  await new Promise(resolve => port.listen(0,'127.0.0.1',resolve))
  const debugPort = port.address().port
  await new Promise(resolve=>port.close(resolve))
  env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port='+debugPort
  env.AGENTDECK_TEST_ROOT = testRoot
  env.AGENTDECK_P0_WEBVIEW = webview
  app = spawn(join(target,'debug','agentdeck-p0.exe'),[],{env,windowsHide:true,stdio:'inherit'})
  const url = 'http://127.0.0.1:'+debugPort
  await expect.poll(async () => {
    if (app.exitCode !== null) throw Error('app exited '+app.exitCode)
    const response = await fetch(url+'/json/list').catch(() => null)
    return response && (await response.json()).some(x => x.url.startsWith('http://localhost:5173'))
  },{timeout:20000}).toBe(true)
  browser = await chromium.connectOverCDP(url)
  const context = browser.contexts()[0]
  const isApp = p => p.url().startsWith('http://localhost:5173')
  await expect.poll(() => context.pages().some(isApp)).toBe(true)
  page = context.pages().find(isApp)
  await page.waitForLoadState('domcontentloaded')
  page.on('pageerror',e => console.error(e.message))
}
async function stop() {
  await browser.close()
  const exited = new Promise(resolve=>app.once('exit',resolve))
  app.kill()
  await exited
}
console.log('Isolated native test', root)
try {
  await launch(root,profile)
  // Query only the snapshot: listAgents itself would trigger discovery and mask startup bugs.
  await expect.poll(() => page.evaluate(async () => {
    const {commands} = await import('/generated/bindings.ts')
    return commands.listResources({keyword:'native-test',favorite:false,authored:false,offset:0})
  })).toMatchObject({status:'ok',data:{items:[{name:'native-test'}]}})
  await page.evaluate(() => {localStorage.setItem('ui.language','en'); location.hash='/skills'})
  await page.reload()
  await expect(page.locator('article')).toContainText('Disabled in config')
  await page.getByRole('button',{name:'Rebuild index'}).click()
  await expect(page.locator('article')).toContainText('Disabled in config')
  await expect(page.locator('article')).toContainText('native-test')
  // Invalid wire inputs must be rejected before any instance is recorded.
  const registration = await page.evaluate(async root => {
    const {commands} = await import('/generated/bindings.ts')
    const missing = await window.__TAURI_INTERNALS__.invoke('register_agent',{root})
      .then(() => 'accepted', reason => String(reason))
    const invalid = await window.__TAURI_INTERNALS__.invoke('register_agent',{root,client:'NotAClient'})
      .then(() => 'accepted', reason => String(reason))
    return {missing,invalid,agents:await commands.listAgents()}
  },custom)
  expect(registration.missing).toMatch(/client/i)
  expect(registration.invalid).toMatch(/NotAClient/)
  expect(registration.agents.data.map(a=>a.client)).toEqual(['Codex'])
  console.log('Required and invalid client checks passed')
  await page.locator('.skill-extra summary').click()
  await page.getByPlaceholder('Client config root').fill(custom)
  await page.getByRole('button',{name:'Register'}).click()
  await expect(page.locator('article')).toContainText('Copies')
  const copies = await page.evaluate(async () => {
    const {commands} = await import('/generated/bindings.ts')
    const result = await commands.listResources({keyword:'',favorite:false,authored:false,offset:0})
    return Promise.all(result.data.items[0].ids.map(async id => (await commands.getResource(id)).data))
  })
  expect(copies).toHaveLength(2)
  expect(copies.map(c => c.bindings.length).sort()).toEqual([1,2])
  const shared = copies.find(c => c.bindings.length === 2)
  expect(new Set(shared.bindings.map(b => b.instance_id)).size).toBe(2)
  expect(shared.bindings.map(b => b.state).sort()).toEqual(['Disabled','Unconfigured'])
  const copyNumber = copies.findIndex(c => c.bindings.length === 1) + 1
  await page.getByRole('button',{name:String(copyNumber),exact:true}).click()
  await expect(page.locator('article')).toContainText('second')
  const result = await page.evaluate(async () => {
    const {commands} = await import('/generated/bindings.ts')
    return {agents:await commands.listAgents(), error:await commands.getResource('fake')}
  })
  expect(result.agents.data.map(a => a.client)).toEqual(['Codex','Codex'])
  expect(result.agents.data.map(a => a.discovery).sort()).toEqual(['DefaultHome','Manual'])
  expect(result.error).toEqual({status:'error',error:{kind:'NotFound',context:expect.stringMatching(/^Skill #[a-f0-9]{12}$/)}})
  const failure = await page.evaluate(async path => {
    const {commands} = await import('/generated/bindings.ts')
    return commands.registerAgent('Codex',path)
  },invalid)
  expect(failure).toEqual({status:'error',error:{kind:'InvalidConfig',context:expect.stringMatching(/^Codex #[a-f0-9]{12} \/ config\.toml$/)}})
  expect(JSON.stringify(failure)).not.toContain('SENTINEL')
  console.log(JSON.stringify({failure,bindings:copies.map(c=>c.bindings.length)}))
  await page.getByPlaceholder('Client config root').fill(invalid)
  await page.getByRole('button',{name:'Register'}).click()
  await expect(page.getByRole('alert')).toContainText('Invalid configuration · '+failure.error.context)
  await page.locator('article').getByRole('button',{name:'Favorite'}).click()
  await expect(page.locator('article').getByRole('button',{name:'Favorite'})).toHaveAttribute('aria-pressed','true')
  await page.reload()
  await expect(page.locator('article')).toContainText('second')
  await expect(page.locator('article').getByRole('button',{name:'Favorite'})).toHaveAttribute('aria-pressed','true')
  await page.getByPlaceholder('Search resources').fill('does-not-exist')
  await expect(page.getByText('No matching resources')).toBeVisible()
  const after = manifest()
  writeFileSync(join(root,'after.json'), JSON.stringify(after,null,2))
  expect(after).toEqual(before)
  // Each change is made by this test, outside the read-only scan window.
  function checkWindow(label,dirs) {
    const input = manifest(dirs)
    writeFileSync(join(root,label+'-before.json'),JSON.stringify(input,null,2))
    return () => {
      const output = manifest(dirs)
      writeFileSync(join(root,label+'-after.json'),JSON.stringify(output,null,2))
      expect(output).toEqual(input)
    }
  }
  const config = join(home,'config.toml')
  const skillDir = join(home,'skills')
  const longDir = join(skillDir,'x'.repeat(353-join(skillDir,'SKILL.md').length-1))
  const longFile = join(longDir,'SKILL.md')
  expect(longFile).toHaveLength(353)
  function add(dir,name,description) {
    mkdirSync(dir,{recursive:true})
    writeFileSync(join(dir,'SKILL.md'),'---\nname: '+name+'\ndescription: '+description+'\n---\n')
  }
  // A refresh may commit between IPC calls. Observe one list result at a time
  // until the expected generation is visible, then verify its physical details.
  async function currentNames() {
    return page.evaluate(async () => {
      const {commands} = await import('/generated/bindings.ts')
      const result = await commands.listResources({keyword:'',favorite:false,authored:false,offset:0})
      if (result.status === 'error') throw Error(JSON.stringify(result.error))
      return result.data.items.flatMap(group=>group.ids.map(()=>group.name)).sort()
    })
  }
  async function snapshot(){
    return page.evaluate(async () => {
      const {commands} = await import('/generated/bindings.ts')
      const items = await commands.listResources({keyword:'',favorite:false,authored:false,offset:0})
      if (items.status === 'error') throw Error(JSON.stringify(items.error))
      return Promise.all(items.data.items.flatMap(group=>group.ids).map(async id => {
        const detail = await commands.getResource(id)
        if (detail.status === 'error') throw Error(JSON.stringify(detail.error))
        return detail.data
      }))
    })
  }
  const favorites = copies[copyNumber-1].summary.id
  const oldDir = join(skillDir,'old')
  add(oldDir,'remove-startup','before')
  add(longDir,'long-skill','first')
  writeFileSync(config,"[[skills.config]]\npath = '"+longFile.toUpperCase().replaceAll('\\','/')+"'\nenabled = false\n")
  const firstCheck = checkWindow('manual-add')
  await page.getByPlaceholder('Search resources').fill('')
  await page.getByRole('button',{name:'Refresh',exact:true}).click()
  await expect(page.getByRole('button',{name:'Refresh',exact:true})).toBeEnabled()
  const first = await snapshot()
  const long = first.find(x => x.summary.name === 'long-skill')
  expect(long.bindings[0].state).toBe('Disabled')
  expect(first).toHaveLength(4)
  firstCheck()
  await stop()
  renameSync(oldDir,join(root,'outside-startup'))
  add(longDir,'long-skill','changed at startup')
  add(join(skillDir,'new'),'startup-add','second')
  writeFileSync(config,"[[skills.config]]\npath = '\\\\?\\"+longFile+"'\nenabled = false\n")
  const startupCheck = checkWindow('restart')
  await launch(root,join(root,'profile-reopen'))
  // No call to listAgents, refreshSkills or rebuildSkills from the probe on restart.
  await expect.poll(currentNames)
    .toEqual(['long-skill','native-test','native-test','startup-add'])
  const reopened = await snapshot()
  const changed = reopened.find(x=>x.summary.id === long.summary.id)
  expect(changed.summary.description).toBe('changed at startup')
  expect(changed.bindings[0].state).toBe('Disabled')
  expect(reopened.find(x=>x.summary.id === favorites).summary.favorite).toBe(true)
  expect(reopened.flatMap(x=>x.bindings)).toHaveLength(5)
  startupCheck()
  await page.evaluate(() => {localStorage.setItem('ui.language','en'); location.hash='/skills'})
  await page.reload()
  const refresh = page.getByRole('button',{name:'Refresh',exact:true})
  await expect(refresh).toBeEnabled()
  renameSync(join(skillDir,'new'),join(root,'outside-manual'))
  add(longDir,'long-skill','changed manually')
  add(join(skillDir,'manual'),'manual-add','third')
  // Use an exactly representable NTFS instant for the baseline and both rewrites.
  const fixedTime = 1700000000
  for (const path of [longFile, config]) utimesSync(path, fixedTime, fixedTime)
  const manualCheck = checkWindow('manual-delta')
  await refresh.click()
  await expect(refresh).toBeEnabled()
  const manual = await snapshot()
  expect(manual.map(x=>x.summary.name).sort()).toEqual(['long-skill','manual-add','native-test','native-test'])
  expect(manual.find(x=>x.summary.id === long.summary.id).summary.description).toBe('changed manually')
  expect(manual.find(x=>x.summary.id === favorites).summary.favorite).toBe(true)
  expect(manual.flatMap(x=>x.bindings)).toHaveLength(5)
  await refresh.click()
  await expect(refresh).toBeEnabled()
  expect(await snapshot()).toEqual(manual)
  manualCheck()
  const selectLong = () => page.locator('button.resource').filter({hasText:'long-skill'}).click()
  await selectLong()
  const pref = name => page.locator('article').getByRole('button',{name,exact:true})
  for (const name of ['Favorite','Self-made']) {
    await pref(name).click()
    await expect(pref(name)).toHaveAttribute('aria-pressed','true')
  }
  function rewrite(path, from, to) {
    const identity = () => {
      const {dev,ino,size,mtimeNs} = statSync(path,{bigint:true})
      return [dev,ino,size,mtimeNs].map(String)
    }
    const hash = () => createHash('sha256').update(readFileSync(path)).digest('hex')
    const before = identity()
    const previous = hash()
    const original = readFileSync(path,'utf8')
    expect(original).toContain(from)
    const changed = original.replace(from,to)
    expect(Buffer.byteLength(changed)).toBe(Buffer.byteLength(original))
    writeFileSync(path,changed)
    utimesSync(path,fixedTime,fixedTime)
    const after = identity()
    expect(after).toEqual(before)
    const current = hash()
    expect(current).not.toBe(previous)
    console.log(JSON.stringify({input:path===config?'config.toml':'SKILL.md',before,after,previous,current}))
    return current
  }
  function verifyDigest(rows,description,version,state) {
    const item = rows.find(x=>x.summary.id===long.summary.id)
    expect(item.summary).toMatchObject({description,version,favorite:true,authored:true})
    expect(item.bindings).toHaveLength(1)
    expect(item.bindings[0]).toMatchObject({id:long.bindings[0].id,state})
  }
  const edited = rewrite(longFile,'changed manually','updated manually')
  rewrite(config,'enabled = false','enabled = true ')
  const digestCheck = checkWindow('digest-manual')
  await refresh.click()
  await expect(refresh).toBeEnabled()
  await expect(page.locator('article')).toContainText('updated manually')
  await expect(page.locator('article')).toContainText('Enabled in config')
  verifyDigest(await snapshot(),'updated manually',edited,'Enabled')
  digestCheck()
  await stop()
  const restarted = rewrite(longFile,'updated manually','updated on start')
  rewrite(config,'enabled = true ','enabled = false')
  const restartDigestCheck = checkWindow('digest-startup')
  await launch(root,join(root,'profile-digest-reopen'))
  // The read-only command observes startup without initiating a refresh.
  await expect.poll(async () => (await snapshot()).find(x=>x.summary.id===long.summary.id).summary.version).toBe(restarted)
  const committed = await snapshot()
  verifyDigest(committed,'updated on start',restarted,'Disabled')
  await page.evaluate(() => { localStorage.setItem('ui.language','en'); location.hash='/skills' })
  await page.reload()
  await expect(page.getByRole('button',{name:'Refresh',exact:true})).toBeEnabled()
  await selectLong()
  await expect(page.locator('article')).toContainText('updated on start')
  await expect(page.locator('article')).toContainText('Disabled in config')
  for (const name of ['Favorite','Self-made']) await expect(pref(name)).toHaveAttribute('aria-pressed','true')
  restartDigestCheck()
  console.log('Digest-only edits detected on manual refresh and process restart, IDs and preferences preserved')
  add(join(skillDir,'uncommitted'),'rollback-skill','must not appear')
  writeFileSync(join(custom,'config.toml'),'invalid = [AGENTDECK_SECRET_SENTINEL')
  const failureCheck = checkWindow('rollback')
  await page.getByRole('button',{name:'Refresh',exact:true}).click()
  await expect(page.getByRole('alert')).toContainText('Invalid configuration')
  expect(await snapshot()).toEqual(committed)
  failureCheck()
  await stop()
  const empty = join(root,'empty')
  mkdirSync(empty)
  await launch(empty,join(root,'profile-empty'))
  await page.evaluate(() => { location.hash='/skills' })
  await expect(page.locator('fieldset button').first()).toBeEnabled()
  expect(await snapshot()).toEqual([])
  await stop()
  const late = join(empty,'.codex')
  add(join(late,'skills','later'),'late-add','after empty snapshot')
  const emptyCheck = checkWindow('empty-reopen',[late])
  await launch(empty,join(root,'profile-empty-reopen'))
  await expect.poll(currentNames).toEqual(['late-add'])
  emptyCheck()
  console.log('Empty snapshot and automatic discovery after restart passed')
  await stop()

  // A separate database keeps the Codex-only regression counts intact.
  const multi = join(root,'multiclient')
  const claudeRoot = join(multi,'.claude')
  const harnessRoot = join(multi,'.dsh')
  const manualRoot = join(multi,'manual')
  add(join(multi,'.codex','skills','codex-default'),'codex-default','codex discovery')
  add(join(claudeRoot,'skills','claude-default'),'claude-default','claude discovery')
  mkdirSync(join(harnessRoot,'skills'),{recursive:true})
  writeFileSync(join(harnessRoot,'skills','harness-default.md'),
    '---\nname: harness-default\ndescription: harness flat skill\n---\n')
  add(join(manualRoot,'skills','shared'),'shared-skill','same physical file')
  const multiCheck = checkWindow('multiclient',[
    join(multi,'.codex'),claudeRoot,harnessRoot,manualRoot
  ])
  const clients = ['ClaudeCode','Codex','DeepSeekHarness']
  await launch(multi, join(root,'profile-multiclient'))
  await expect.poll(currentNames).toEqual(['claude-default','codex-default','harness-default'])
  await page.evaluate(() => { localStorage.setItem('ui.language','en'); location.hash='/skills' })
  await page.reload()
  await page.locator('.skill-extra summary').click()
  const registrationClient = page.getByRole('combobox',{name:'Client to register'})
  const registrationRoot = page.getByRole('textbox',{name:'Client config root'})
  const instanceFilter = page.getByRole('combobox',{name:'All instances'})
  await expect(registrationClient).toBeEnabled()
  const readAgents = () => page.evaluate(async () => {
    const {commands} = await import('/generated/bindings.ts')
    return commands.listAgents()
  })
  const registered = {defaults:await readAgents(),results:[]}
  for (const client of ['ClaudeCode','DeepSeekHarness','Codex']) {
    await registrationClient.selectOption(client)
    await registrationRoot.fill(manualRoot)
    await page.getByRole('button',{name:'Register',exact:true}).click()
    await expect(registrationRoot).toHaveValue('')
    registered.results.push(await readAgents())
  }
  expect(registered.defaults.status).toBe('ok')
  expect(registered.defaults.data.map(a => a.client).sort()).toEqual(clients)
  expect(registered.defaults.data.map(a => a.discovery)).toEqual(Array(3).fill('DefaultHome'))
  expect(registered.results.map(r => r.status)).toEqual(Array(3).fill('ok'))
  expect(registered.results.map(r => r.data.length)).toEqual([4,5,6])
  const manuals = registered.results.at(-1).data.filter(a => a.discovery === 'Manual')
  expect(manuals.map(a => a.client).sort()).toEqual(clients)
  expect(new Set(manuals.map(a => a.root)).size).toBe(1)
  expect(new Set(manuals.map(a => a.id)).size).toBe(3)

  const multiRows = await snapshot()
  const multiShared = multiRows.find(row => row.summary.name === 'shared-skill')
  expect(multiRows).toHaveLength(4)
  expect(multiShared.bindings).toHaveLength(3)
  expect(new Set(multiShared.bindings.map(b => b.id)).size).toBe(3)
  expect(new Set(multiShared.bindings.map(b => b.target)).size).toBe(1)
  for (const agent of manuals) {
    expect(multiShared.bindings.find(b => b.instance_id === agent.id)).toMatchObject({
      source:'Custom', scope:'User', state:agent.client === 'Codex' ? 'Unconfigured' : 'Unknown'
    })
    await instanceFilter.selectOption(agent.id)
    await expect(page.locator('button.resource')).toHaveCount(1)
    await expect(page.locator('article')).toContainText('shared-skill')
    await expect(page.locator('article')).toContainText('Configuration unknown')
  }
  for (const [name,client] of [
    ['claude-default','ClaudeCode'],['codex-default','Codex'],['harness-default','DeepSeekHarness']
  ]) {
    const item = multiRows.find(row => row.summary.name === name)
    expect(item.bindings).toHaveLength(1)
    expect(item.bindings[0]).toMatchObject({
      instance_id:registered.defaults.data.find(a => a.client === client).id, source:'User'
    })
  }
  await stop()

  const db = new DatabaseSync(join(multi,'skills.db'),{readOnly:true})
  try {
    const stored = db.prepare('SELECT id FROM agents ORDER BY id').all()
    expect(stored.map(a => a.id)).toEqual(registered.results.at(-1).data.map(a => a.id).sort())
    const storedBindings = db.prepare('SELECT data FROM bindings WHERE skill=? ORDER BY id')
      .all(multiShared.summary.id).map(row => JSON.parse(row.data))
    expect(storedBindings).toEqual([...multiShared.bindings].sort((a,b) => a.id.localeCompare(b.id)))
  } finally {
    db.close()
  }
  await launch(multi,join(root,'profile-multiclient-reopen'))
  await expect.poll(currentNames).toEqual(['claude-default','codex-default','harness-default','shared-skill'])
  expect(await snapshot()).toEqual(multiRows)
  multiCheck()
  console.log('Three-client default discovery, explicit same-root registration, SQLite bindings and restart passed')
  console.log('Windows 353 chars, process restart, add/edit/remove, manual refresh, stable IDs, preferences, rollback and all manifests passed')
  console.log(JSON.stringify(result))
  console.log('Native Vue / Tauri IPC / SQLite / fixture manifest passed')
  await browser.close()
} finally {
  app.kill()
  await vite.close()
}
