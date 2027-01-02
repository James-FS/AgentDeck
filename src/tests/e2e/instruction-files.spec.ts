import { expect, test, type Page } from '@playwright/test'
import type { Agent, DesktopState_Serialize, InstructionQuery_Deserialize as Query, InstructionScan_Serialize as Scan } from '../../generated/bindings'

const codex: Agent = { id:'codex:one', name:'Codex', client:'Codex', root:'D:\\fixtures\\work\\.codex', discovery:'Manual', capabilities:[] }
const personal: Agent = { ...codex, id:'codex:two', root:'D:\\fixtures\\personal\\.codex' }
const claude: Agent = { ...codex, id:'claude:one', name:'Claude Code', client:'ClaudeCode', root:'D:\\fixtures\\.claude' }
const harness: Agent = { ...codex, id:'harness:one', name:'DeepSeek Harness', client:'DeepSeekHarness', root:'D:\\fixtures\\.dsh' }

async function fixture(page:Page, agents:Agent[], stored?:string, language='en', theme='light', material='plain', delayed=false, failListOnce=false) {
  await page.addInitScript(({agents,stored,language,theme,material,delayed,failListOnce})=>{
    localStorage.setItem('ui.language',language)
    localStorage.setItem('ui.theme',theme)
    localStorage.setItem('ui.material',material)
    if (stored !== undefined) localStorage.setItem('instructions.user.instance',stored)
    let listFailed = false
    const queries:Query[] = []
    const reads:{query:Query,id:string}[] = []
    const writes:unknown[] = []
    const deferred:Record<string,()=>void> = {}
    Object.assign(window, { fixtureInstructions:{queries,reads,writes,deferred}, isTauri:true,
      __TAURI_EVENT_PLUGIN_INTERNALS__:{unregisterListener(){}},
      __TAURI_INTERNALS__:{ metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}}, transformCallback:()=>1,
        invoke:async(command:string,args:{query:Query,id:string,draft?:unknown,existing?:unknown})=>{
          if(command.startsWith('plugin:event|')) return 1
          switch(command){
            case 'plugin:window|is_maximized':return false
            case 'set_tray_language':return
            case 'get_desktop_state':return { extensions:[],collection_paused:false,autostart_enabled:false,autostart_supported:true,autostart_error:null,tray_ready:true,tray_reason:null,version:'0.1.0',app_data_dir:'D:\\fixtures\\AgentDeck',watcher_sources:agents.map(agent=>agent.root),watcher_error:null,refresh_error:null,scan_failure:null,usage_failed:false,library_error:null,last_scan_at:null,last_usage_refresh_at:null } satisfies DesktopState_Serialize
            case 'list_agents':
              if (failListOnce && !listFailed) { listFailed=true; throw Error('Fixture registry unavailable') }
              return agents
            case 'list_projects':return [{id:'project:demo',root:'D:\\fixtures\\Workspace',name:'Workspace',proof:'Registered'}]
            case 'list_sessions':return []
            case 'count_project_documents':return 0
            case 'list_inventory':return {items:[],next:null}
            case 'inspect_instructions':{
              queries.push(args.query)
              const agent=agents.find(agent=>agent.id===args.query.instance_id)!
              if(delayed && agent.id==='codex:one')await new Promise<void>(resolve=>{deferred.scan=resolve})
              const isClaude=agent.client==='ClaudeCode'
              const filename=isClaude?'CLAUDE.md':'AGENTS.md'
              const project=args.query.project_id !== null
              const path=project?'D:\\fixtures\\Workspace':agent.root
              return {client:agent.client,directory:project?path:null,resolved_project_root:project?path:null,scanned_at_ms:1798600000000,byte_limit:project?32768:null,limit_source:null,notes:[isClaude?'ClaudeRuntime':'CodexRuntime'],references:[],candidates:[
                { id:`${agent.id}:first`, path:path+'\\'+filename,scope:project?'Project':'Global',state:'Selected',bytes:128,included_bytes:128,duplicate_of:null },
                { id:null,path:path+'\\missing-'+filename,scope:project?'Project':'Global',state:'Missing',bytes:null,included_bytes:null,duplicate_of:null },
                { id:`${agent.id}:other`,path:path+'\\nested\\'+filename,scope:project?'Directory':'Global',state:'Shadowed',bytes:256,included_bytes:null,duplicate_of:null },
              ]} satisfies Scan
            }
            case 'read_instruction':{
              reads.push({query:args.query,id:args.id})
              if(delayed && args.id==='codex:two:first')await new Promise<void>(resolve=>{deferred.preview=resolve})
              return {path:'D:\\fixtures\\rules.md',bytes:128,version:'a'.repeat(64),editable:false,template_tracking:null,text:'# Preview '+args.id}
            }
            case 'list_instruction_templates':return [{id:'template:one',title:'Reusable conventions',category:'General',version:'v1'}]
            case 'get_instruction_template':return {summary:{id:args.id,title:'Reusable conventions',category:'General',version:'v1'},body:'# Template'}
            case 'save_instruction_template':writes.push({existing:args.existing,draft:args.draft});return {id:'template:one',title:'Reusable conventions',category:'General',version:'v2'}
            default:throw Error('Missing fixture for '+command)
          }
        },
      },
    })
  }, {agents,stored,language,theme,material,delayed,failListOnce})
}

const calls=(page:Page)=>page.evaluate(()=> (window as any).fixtureInstructions as {queries:Query[],reads:{query:Query,id:string}[],writes:unknown[]})
async function choose(page:Page,name:RegExp) {
  const selector = page.getByRole('combobox',{name:'Instance',exact:true})
  // Wait for either resolved entry point without waiting on a disappearing locator.
  await page.locator('.instance-picker, form.instruction-controls .deck-select-trigger:not([disabled])').first().waitFor({state:'visible'})
  if (await selector.isVisible()) {
    await selector.click()
    await page.getByRole('option',{name}).click()
  } else {
    await page.locator('.instance-picker').getByRole('button',{name}).click()
  }
}

test('only supported instance scans automatically, hides missing paths, and requires a deliberate preview',async({page})=>{
  const errors:string[]=[];page.on('pageerror',error=>errors.push(error.message))
  await fixture(page,[codex,harness])
  await page.goto('/#/instructions')
  await expect(page.getByRole('heading',{name:'Instruction files',exact:true})).toBeVisible()
  await expect(page.getByRole('combobox',{name:'Instance',exact:true})).toHaveAttribute('data-value',codex.id)
  await expect(page.getByRole('button',{name:/AGENTS.md.*Expected inclusion/})).toBeVisible()
  expect((await calls(page)).queries).toEqual([{instance_id:codex.id,project_id:null,directory:'',target_file:null}])
  expect((await calls(page)).reads).toEqual([])
  await expect(page.getByRole('button',{name:/missing-AGENTS/})).toHaveCount(0)
  await page.getByRole('button',{name:'Show missing (1)'}).click()
  await expect(page.getByRole('button',{name:/missing-AGENTS/})).toBeVisible()
  await page.getByRole('button',{name:/missing-AGENTS/}).click()
  await expect(page.getByText('Preview unavailable for this candidate.')).toBeVisible()
  expect((await calls(page)).reads).toEqual([])
  await page.getByRole('button',{name:'Hide missing'}).click()
  await expect(page.getByText('Preview unavailable for this candidate.')).toHaveCount(0)
  await page.getByRole('button',{name:/AGENTS.md.*Expected inclusion/}).click()
  await expect(page.locator('.markdown-preview')).toContainText('Preview codex:one:first')
  expect((await calls(page)).reads[0]?.query.project_id).toBeNull()
  await page.getByText('Estimated context overhead').click()
  await expect(page.getByText('Known startup candidates · 128 bytes')).toBeVisible()
  await choose(page,/DeepSeek Harness/)
  await expect(page.getByText('DeepSeek Harness · Inspection unavailable',{exact:true})).toBeVisible()
  await expect(page.getByRole('button',{name:'Inspect files'})).toBeDisabled()
  await expect(page.locator('.markdown-preview')).toHaveCount(0)
  expect((await calls(page)).queries).toHaveLength(1)
  expect((await calls(page)).writes).toEqual([])
  expect(errors).toEqual([])
})

test('multiple instances require a choice, then remember it without leaking into project scope',async({page})=>{
  await fixture(page,[codex,personal,claude],'removed-instance')
  await page.goto('/#/instructions')
  await expect(page.getByText('Choose a client to inspect')).toBeVisible()
  expect((await calls(page)).queries).toEqual([])
  await choose(page,/personal/)
  await expect(page.getByRole('button',{name:/AGENTS.md.*Expected inclusion/})).toBeVisible()
  await expect(page.getByRole('combobox',{name:'Instance',exact:true})).toHaveAttribute('data-value',personal.id)
  await page.getByRole('link',{name:'Inspect project instructions'}).click()
  await expect(page).toHaveURL(/#\/projects$/)
  await page.goto('/#/projects?workspace=project:demo&tab=instructions')
  await expect(page.getByText('Choose a client to inspect')).toBeVisible()
  await expect(page.locator('.instance-picker')).toBeVisible()
  await choose(page,/Claude Code/)
  await expect(page.getByRole('button',{name:/CLAUDE.md.*Expected inclusion/})).toBeVisible()
  await page.getByLabel('Working directory').fill('src')
  await page.getByLabel('Target file (optional)').fill('src/main.ts')
  await expect(page.getByRole('button',{name:/CLAUDE.md.*Expected inclusion/})).toHaveCount(0)
  await page.getByRole('button',{name:'Inspect files'}).click()
  await expect(page.getByRole('button',{name:/CLAUDE.md.*Expected inclusion/})).toBeVisible()
  expect((await calls(page)).queries.at(-1)).toEqual({instance_id:claude.id,project_id:'project:demo',directory:'src',target_file:'src/main.ts'})
  await page.getByRole('link',{name:'Instruction files',exact:true}).first().click()
  await expect(page.getByRole('combobox',{name:'Instance',exact:true})).toHaveAttribute('data-value',personal.id)
  await expect(page.getByRole('button',{name:/AGENTS.md.*Expected inclusion/})).toBeVisible()
  expect((await calls(page)).queries.at(-1)).toEqual({instance_id:personal.id,project_id:null,directory:'',target_file:null})
})

test('late scans and previews cannot replace a newer instance or selection',async({page})=>{
  await fixture(page,[codex,personal],undefined,'en','light','plain',true)
  await page.goto('/#/instructions')
  await choose(page,/work/)
  await expect.poll(()=>calls(page).then(value=>value.queries.length)).toBe(1)
  await choose(page,/personal/)
  await expect(page.getByRole('button',{name:/AGENTS.md.*Expected inclusion/})).toBeVisible()
  await page.evaluate(()=> (window as any).fixtureInstructions.deferred.scan())
  await expect(page.locator('.candidate-rows')).toContainText('personal')
  await expect(page.locator('.candidate-rows')).not.toContainText('work')
  await page.getByRole('button',{name:/AGENTS.md.*Expected inclusion/}).click()
  await expect.poll(()=>calls(page).then(value=>value.reads.length)).toBe(1)
  await page.getByRole('button',{name:/AGENTS.md.*Shadowed/}).click()
  await expect(page.locator('.markdown-preview')).toContainText('Preview codex:two:other')
  await page.evaluate(()=> (window as any).fixtureInstructions.deferred.preview())
  await expect(page.locator('.markdown-preview')).toContainText('Preview codex:two:other')
})

test('narrow bilingual template editor preserves tab drafts and saves only explicitly',async({page},info)=>{
  await page.setViewportSize({width:640,height:600})
  await fixture(page,[codex,personal],undefined,'zh','dark','glass')
  await page.goto('/#/instructions')
  await expect(page.getByRole('heading',{name:'指令文件',exact:true})).toBeVisible()
  await page.screenshot({path:info.outputPath('instructions-start.png')})
  await page.locator('.instance-picker').getByRole('button',{name:/personal/}).click()
  const row = page.getByRole('button',{name:/AGENTS.md.*预计纳入/})
  await row.click()
  await expect(page.locator('.markdown-preview')).toContainText('Preview codex:two:first')
  await expect(page.getByRole('button',{name:'返回文件列表'})).toBeFocused()
  await expect(row).not.toBeVisible()
  await page.screenshot({path:info.outputPath('instructions-reader.png')})
  await page.getByRole('button',{name:'返回文件列表'}).click()
  await expect(row).toBeFocused()
  await page.getByRole('button',{name:'模板',exact:true}).click()
  await page.getByRole('button',{name:/Reusable conventions/}).click()
  await page.getByLabel('Markdown 源码').fill('# 没有保存的草稿')
  await page.getByRole('button',{name:'文件',exact:true}).click()
  await page.getByRole('button',{name:'模板',exact:true}).click()
  await expect(page.getByLabel('Markdown 源码')).toHaveValue('# 没有保存的草稿')
  expect((await calls(page)).writes).toEqual([])
  await page.screenshot({path:info.outputPath('template-draft.png')})
  await page.getByRole('button',{name:'保存片段'}).click()
  await expect.poll(()=>calls(page).then(value=>value.writes)).toEqual([{existing:{id:'template:one',version:'v1'},draft:{title:'Reusable conventions',category:'General',body:'# 没有保存的草稿'}}])
  expect(await page.locator('main').evaluate(el=>el.scrollWidth-el.clientWidth)).toBeLessThanOrEqual(1)
})

test('registry failure is retryable and empty or unsupported registries do not pretend to scan',async({page})=>{
  await fixture(page,[],undefined,'en','light','plain',false,true)
  await page.goto('/#/instructions')
  await expect(page.getByRole('alert')).toBeVisible()
  await page.getByRole('button',{name:'Retry',exact:true}).click()
  await expect(page.getByText('No registered clients',{exact:true})).toBeVisible()
  await expect(page.getByRole('link',{name:'Manage clients'})).toBeVisible()
  expect((await calls(page)).queries).toEqual([])
})

test('a registry with only an unsupported provider has a clear empty state',async({page})=>{
  await fixture(page,[harness])
  await page.goto('/#/instructions')
  await expect(page.getByText('No clients support instruction inspection',{exact:true})).toBeVisible()
  expect((await calls(page)).queries).toEqual([])
})
