import { expect, test, type Page } from '@playwright/test'
import type { Agent, Binding, Distribution, Project, Entry_Serialize, Query_Deserialize } from '../../generated/bindings'

// Load the desktop routes without a WebView or a real client profile.
async function desktop(page: Page, language: 'zh' | 'en', theme: 'light' | 'dark', label = 'main', longTrend = false, scanFault = false, news = false, denseResources = false, monitorState: 'active'|'empty'|'paused' = 'active', pluginEvidence = false) {
  await page.addInitScript(({ language, theme, label, longTrend, scanFault, news, denseResources, monitorState, pluginEvidence }) => {
    localStorage.setItem('ui.language', language)
    localStorage.setItem('ui.theme', theme)
    localStorage.setItem('ui.material', 'glass')
    // Exercise the previous saved Trend preference in these existing scenarios.
    if(!localStorage.getItem('usage.analytics.dimension'))localStorage.setItem('usage.analytics.dimension','Trend')
    const instance = { id: 'codex:sample', client: 'Codex', name: 'Codex', root: 'D:\\sample\\.codex', discovery: 'Manual', capabilities: ['ReadUserSkills'] }
    const project = { id: 'sample', name: 'Desktop tools', root: 'D:\\sample\\tools', proof: 'Registered' }
    const targets: Project[] = Array.from({length:5},(_,n)=>({
      id:'project:fixture-'+n,name:'AgentDeck',root:'D:\\Fixtures\\Workspaces\\branch-'+n+'\\AgentDeck',proof:'Registered',
    }))
    const profiles: Agent[] = Array.from({length:3},(_,n)=>({
      id:'codex:fixture-'+n,client:'Codex',name:'Codex',root:'D:\\Fixtures\\Profiles\\profile-'+n+'\\.codex',discovery:'Manual',capabilities:['ReadUserSkills'],
    }))
    const links: Distribution[] = [{id:'link',library_item_id:'lib',instance_id:instance.id,scope:'User',status:'Linked',
      entry_path:instance.root+'\\skills\\check-types',expected_source_path:'D:\\sample\\library\\check-types',created:'2026-12-20 12:00:00'},
      ...targets.map((target,n)=>({id:'link-'+n,library_item_id:'lib',instance_id:instance.id,scope:target.id,status:'Linked',
        entry_path:target.root+'\\.agents\\skills\\check-types',expected_source_path:'D:\\sample\\library\\check-types',created:'2026-12-20 12:00:00'}))]
    const copies: Binding[] = profiles.map((profile,n)=>({id:'binding-'+n,instance_id:profile.id,target:profile.root+'\\skills\\check-types\\SKILL.md',
      source:'User',state:n%2?'Disabled':'Enabled',scope:'User',management:'Managed',operations:['Inspect']}))
    let removed:string[] = []
    const trend = [1250, 952, 1500, 0, 1100, 1720, 1420].map((output, index) => ({
      bucket: '2026-12-' + (20 + index), models: ['sample-model'], instance_id: instance.id, project_id: project.root,
      account_id: null, start_ms: 1798268400000, end_ms: 1798268410000,
      requests: 5, input_uncached: 700, output_total: output, cache_read: 600, cache_write: null, reasoning: 0,
      measured_tps: null, estimated_tps: null, unavailable: 5, avg_ttft_ms: null, avg_request_ms: null,
      measured_samples: 0, estimated_samples: 0, ttft_samples: 0, duration_samples: 0,
      cache_samples: 5, cache_input: 1300, cache_hits: 600, complete_tokens: 5,
    }))
    const today = trend[6]
    const quotas=[instance,...(denseResources?profiles:[])].map((profile,n)=>({
      instance_id: profile.id, status:'Available', account_id:null,
      state:{authorized:false,status:'Available',snapshot:{source:'Local',fetched_at_ms:today.end_ms,expires_at_ms:null,
        windows:[{period_ms:18000000,used_ratio:0.4+n*0.1,reset_at_ms:null}]}},
    }))
    const session = { ...today, bucket: JSON.stringify([instance.id, 'session-01']) }
    localStorage.setItem('usage.sessions.session', session.bucket)
    const skillNames = ['check-types', 'review-' + 'long-resource-name-'.repeat(5)]
    const entries = (['Plugin', 'Mcp'] as const).map((kind): Entry_Serialize => ({
      kind, binding_id: kind, resource_id: kind, instance_id: instance.id, origin: 'User', storage: 'Native', scope: 'User',
      proof: kind === 'Plugin' ? 'Manifest' : 'Configuration', status:'Normal', version:'sample-version', owner_binding:null,
      state: kind === 'Plugin' ? 'Unknown' : 'Enabled',
      plugin_configuration: kind === 'Plugin' ? { setting: 'Enabled', market: 'fixture-market', cache_version: '1.0', profile: null } : null,
      favorite: false, authored: false, path: instance.root, target: instance.root + '\\example.json',
      definition: kind === 'Plugin' ? { Plugin: { name: 'project-notes' } } : { Mcp: { key: 'local-docs', transport: 'Stdio' } },
    }))
    if (pluginEvidence) entries.push(...(['Disabled', 'Declared', 'Unspecified', 'Unavailable'] as const).map(setting => ({
      ...entries[0], binding_id: setting, resource_id: setting,
      definition: { Plugin: { name: setting === 'Declared' ? 'dsh-context' : 'plugin-' + setting.toLowerCase() } },
      plugin_configuration: setting === 'Declared'
        ? { setting, market: null, cache_version: null, profile: 'dev' }
        : { setting, market: 'fixture-market', cache_version: '1.0', profile: null },
    })))
    let newsEnabled=false
    const newsCalls:Array<{action:unknown,version:string}>=[]
    Object.assign(window, {
      isTauri: true, __AGENTDECK_NEWS__:news,
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
      __TAURI_INTERNALS__: {
        metadata: { currentWindow: { label }, currentWebview: { label } },
        transformCallback: () => 1,
        invoke: async (command: string, args: { id: string; query: Query_Deserialize & { dimension: string }; bindingId: string }) => {
          if (command.startsWith('plugin:event|')) return 1
          switch (command) {
            case 'plugin:window|is_maximized': return false
            case 'set_tray_language': return
            case 'news_panel': {
              if(!news)throw Error('News fixture not registered')
              const {action,version}=args as unknown as {action:unknown,version:string}
              newsCalls.push({action,version})
              sessionStorage.setItem('fixture.newsCalls',JSON.stringify(newsCalls))
              if(action==='Status')return {digest:'news-fixture-digest',enabled:newsEnabled}
              if(version!=='news-fixture-digest')throw Error('Digest mismatch')
              if(action==='Grant'){newsEnabled=true;return {digest:version,enabled:true}}
              if(action==='Revoke'){newsEnabled=false;return {digest:version,enabled:false}}
              if(action==='Close')return null
              if(newsEnabled&&action&&typeof action==='object'&&('Open' in action||'Resize' in action))return null
              throw Error('Missing grant')
            }
            case 'get_desktop_state': return {
              extensions: [{id:'sample.clock', name:'时钟', name_en:'Clock', version:'0.1.0', title:'显示时钟',
                title_en:'Show Clock', enabled:false, visible:false, failed:false, activity:false, icon:null,
                description:'桌面时钟',description_en:'A clock for your desktop.'}],
              collection_paused: monitorState==='paused', tray_ready: true, watcher_sources: [instance.root,...(denseResources ? profiles.map(p=>p.root) : [])],
              app_data_dir: 'D:\\sample\\data', last_scan_at: scanFault ? null : 1798272000000, last_usage_refresh_at: scanFault ? null : 1798272060000,
              refresh_error: scanFault ? 'Scan' : null,
              scan_failure: scanFault ? {kind:'InvalidRoot', context:'Codex · sample'} : null,
            }
            case 'list_agents': return [instance,...(denseResources ? profiles : [])]
            case 'inspect_instructions': return { client:'Codex', directory:null, resolved_project_root:null, scanned_at_ms:null, byte_limit:null, limit_source:null, notes:['CodexRuntime'], references:[], candidates:[{id:'rule:demo',path:instance.root+'\\AGENTS.md',scope:'Global',state:'Selected',bytes:48,included_bytes:48,duplicate_of:null}] }
            case 'list_projects': return [project,...(denseResources ? targets : [])]
            case 'count_project_documents': return 2
            case 'read_mcp_config_meta': return { format:'Json', token:'sample' }
            case 'get_live_monitor': {
              if(monitorState==='empty')return {today:0,latest:null,sessions:[]}
              const at = Date.now()-1000
              return { today:8800, latest:{ instance:instance.id, model:'test', last_record:at, first_ms:425, duration_ms:10000, tps:32 },
                sessions:[{ instance:instance.id, project:'Atlas', session:'session-01', model:'test', activity:{phase:monitorState==='paused'?'Started':'Completed',at},
                  points:[{at,tokens:2200,output:180}] }] }
            }
            case 'show_monitor': return
            case 'configure_panel': return (args as unknown as {pinned:boolean|null}).pinned === true
            case 'open_main_window': document.body.dataset.opened = (args as unknown as {route:string}).route; return
            case 'get_overview_quotas': return quotas
            case 'get_tray_summary':
            case 'get_overview_summary': return {
              trend, today, local_day: today.bucket, resources: { skills: 2, plugins: 1, mcp: 1, managed: 1, abnormal: 0 },
              attention: [], quotas,
            }
            case 'get_usage_summary':
              if (longTrend && args.query.dimension === 'Trend') return Array.from({length:90}, (_, i) => ({
                ...today, bucket:new Date(Date.UTC(2026,9,1+i)).toISOString().slice(0,10),
                output_total:i === 88 || i === 31 ? 8_342_393_640 : i,
              }))
              return args.query.dimension === 'Model' ? [{ ...today, bucket: 'sample-model' }] : trend
            case 'list_sessions': return [session]
            case 'get_session': return session
            case 'get_recent_performance': return null
            case 'list_session_performance': return { summary: session, next: null, records: [] }
            case 'list_resources': return { next: null, items: skillNames.map(name => ({
              name, ids: [name], description: 'Inspect a local working tree.', clients: ['Codex'], status: 'Normal',
            })) }
            case 'get_resource': return {
              summary: { id: args.id, name: args.id, kind: 'Skill', description: 'Inspect a local working tree.',
                path: instance.root + '\\skills\\' + args.id + '\\SKILL.md', version: 'a'.repeat(64), status: 'Normal', favorite: false, authored: false },
              bindings: denseResources && args.id===skillNames[0] ? copies : [],
            }
            case 'preview_skill': return { text:'# Preview · ' + args.id, entries:['SKILL.md'] }
            case 'list_library': return {
              root: 'D:\\sample\\library', folders: [],
              distributions: (denseResources ? links : links.slice(0,1)).filter(row=>!removed.includes(row.id)),
              items: [{ id:'lib', name:skillNames[0], kind:'Skill', origin:'Created', version:'1', created:'2026-12-20 12:00:00' },
                { id:'lib-two', name:'review-changes', kind:'Skill', origin:'LocalCopy', version:'2', created:'2026-12-21 12:00:00' },
                { id:'lib-three', name:'local-docs', kind:'Mcp', origin:'Created', version:'3', created:'2026-12-22 12:00:00' }],
            }
            case 'global_search': return [{id:'lib-three',title:'local-docs',subtitle:'Library',target_kind:'LibraryItem',target_id:'lib-three',target_route:'skills'}]
            case 'remove_distribution': {
              const id=(args as unknown as {distributionId:string}).distributionId
              removed.push(id)
              sessionStorage.setItem('fixture.removedDistributions',JSON.stringify(removed))
              return null
            }
            case 'check_health': return []
            case 'list_inventory': {
              sessionStorage.setItem('query.' + args.query.kind, JSON.stringify(args.query))
              const matches = entries.filter(item => item.kind === args.query.kind && args.query.keyword !== 'no-match')
              if (location.hash.startsWith('#/projects')) {
                return { items: matches.map(item => ({ ...item, scope:{Project:project}, origin:'Project' })), next:null }
              }
              return { items:matches, next:null }
            }
            case 'get_inventory_entry': return { entry: entries.find(item => item.binding_id === args.bindingId), components: [], owner: null }
            case 'list_operations': return [{ id: 'operation', target: instance.root, action: 'save', availability: 'Available', created: '2026-12-26 10:30:00' }]
            default: throw Error('Missing desktop fixture for ' + command)
          }
        },
      },
    })
  }, { language, theme, label, longTrend, scanFault, news, denseResources, monitorState, pluginEvidence })
}

const pages = {
  overview: '.overview .share', skills: '.detail-hero', plugins: '.resource-detail', mcp: '.resource-detail',
  instructions: '.instruction-controls', clients: '.quota-block', projects: '.project-links',
  analytics: '.metrics-head', sessions: '.session-heading', history: '.operation', settings: '.settings-page',
  'skills?library=': '.library-actions',
}

for (const scale of [1, 1.25, 1.5]) {
  test('desktop layout and material stability at ' + scale * 100 + '%', async ({ browser }, info) => {
    const context = await browser.newContext({
      deviceScaleFactor: scale, viewport: { width: 1440 / scale, height: 900 / scale }, reducedMotion: 'reduce',
    })
    try {
      const page = await context.newPage()
      const errors: string[] = []
      page.on('pageerror', error => errors.push(error.message))
      await desktop(page, scale === 1.25 ? 'en' : 'zh', scale === 1 ? 'light' : 'dark')
      for (const [path, selector] of Object.entries(pages)) {
        await page.goto('/#/' + path)
        await expect(page.locator(selector).first()).toBeVisible()
        await expect(page.locator('[role=alert]')).toHaveCount(0)
        const chrome = page.locator('.window-actions')
        await expect(chrome.locator('button')).toHaveCount(3)
        await expect(page.locator('.activity-toggle')).toBeInViewport({ratio:1})
        expect(await chrome.evaluate(controls => {
          const area = controls.getBoundingClientRect()
          return [...document.querySelectorAll('main :is(h1,button,input,summary,select,a)')].filter(item => {
            const r = item.getBoundingClientRect()
            return r.width && r.bottom > 0 && r.top < area.bottom && r.right > area.left
          }).map(item => item.tagName)
        }), path).toEqual([])
        const dimensions = await page.evaluate(() => {
          const root = document.documentElement
          const panes = [...document.querySelectorAll<HTMLElement>(
            'main, .split > section, .totals, .trend-panel, .metrics-head, .session-workspace, .settings-page',
          )]
          const measure = () => panes.map(el => [el.offsetLeft, el.offsetTop, el.clientWidth, el.clientHeight, el.scrollHeight])
          const glass = measure()
          root.dataset.material = 'plain'
          const plain = measure()
          root.dataset.material = 'glass'
          return { glass, plain, overflow: panes.filter(el => el.scrollWidth > el.clientWidth + 1).map(el => el.className) }
        })
        expect(dimensions.glass, path).toEqual(dimensions.plain)
        expect(dimensions.overflow, path).toEqual([])
        await page.screenshot({ path: info.outputPath(path.includes('?') ? 'library.png' : path + '.png') })
      }
      const tray = await context.newPage()
      tray.on('pageerror', error => errors.push(error.message))
      await tray.setViewportSize({ width: 380, height: 480 })
      await desktop(tray, 'zh', 'light', 'popover')
      await tray.goto('/#/overview')
      await expect(tray.locator('.pop-kpi')).toBeVisible()
      await expect(tray.locator('.window-actions, .activity-dock')).toHaveCount(0)
      await expect(tray.locator('.pop-actions')).toBeInViewport({ ratio: 1 })
      await tray.screenshot({ path: info.outputPath('popover.png') })
      expect(errors).toEqual([])
    } finally {
      await context.close()
    }
  })
}

test('scan fault exposes a source and a recovery action without claiming success', async ({page},info) => {
  await desktop(page, 'zh', 'light', 'main', false, true)
  await page.goto('/#/extensionCenter')
  await page.locator('.activity-toggle').click()
  const panel = page.locator('#collection-details')
  await expect(panel).toContainText('Codex · sample')
  await expect(panel).toContainText('本次尚未完成')
  await expect(panel).not.toContainText('采集正常')
  await expect(panel.getByRole('button',{name:'刷新全部数据'})).toBeEnabled()
  await expect(page.locator('.extension-section h2 small')).toHaveText(['0','1'])
  await page.screenshot({path:info.outputPath('scan-fault.png')})
  await panel.getByRole('button',{name:'设置'}).click()
  await expect(page.locator('#background')).toBeInViewport()
  await expect(page.locator('#background')).toContainText('Codex · sample')
})

test('sidebar status shows both timestamps on demand without resizing content', async ({page}) => {
  await desktop(page, 'en', 'dark')
  await page.goto('/#/overview')
  const toggle = page.locator('.activity-toggle')
  const details = page.locator('#collection-details')
  await expect(toggle).toHaveText('Collection active')
  await expect(details).toBeHidden()
  for (const width of [1280,800]) {
    await page.setViewportSize({width,height:600})
    const canvas = await page.locator('main').boundingBox()
    expect(canvas!.height).toBe(600)
    await toggle.press('Enter')
    await expect(details).toBeInViewport({ratio:1})
    await expect(details.locator('time')).toHaveCount(2)
    expect(await page.locator('main').boundingBox()).toEqual(canvas)
    await page.keyboard.press('Escape')
    await expect(details).toBeHidden()
    await expect(toggle).toBeFocused()
    await toggle.click()
    await page.locator('.overview-header h1').click()
    await expect(details).toBeHidden()
  }
})

test('repeating an extension lookup returns to the permission controls', async ({ page }) => {
  await desktop(page, 'zh', 'light')
  await page.setViewportSize({ width:1024, height:660 })
  await page.goto('/#/overview')
  const section = page.locator('[id="extension-sample.clock"]')
  const jump = async () => {
    await page.keyboard.press('Control+k')
    const input = page.getByRole('dialog').getByRole('combobox')
    await input.fill('时钟')
    await expect(page.getByRole('dialog').getByRole('option').first()).toContainText('显示时钟')
    await input.press('Enter')
    await expect(section).toBeInViewport()
    await expect(section).toBeFocused()
    await expect(section.getByRole('button', { name:'启用并显示' })).toBeInViewport()
  }
  await expect(page.locator('main')).toBeVisible()
  await jump()
  await page.getByRole('link',{name:'返回扩展中心'}).click()
  await expect(page.locator('.extension-card')).toHaveCount(1)
  await expect(page.getByRole('button',{name:'启用并显示'})).toHaveCount(0)
  await jump()
  await page.goto('/#/settings#extensions')
  await expect(page.locator('#extensions').getByRole('link',{name:'扩展中心'})).toBeInViewport()
  await page.locator('#extensions').getByRole('link').click()
  await expect(page.getByRole('heading',{name:'扩展中心',exact:true})).toBeVisible()
})

for(const locale of ['zh','en'] as const){
  test('compact extension center caption, permissions and screenshot: '+locale,async({page},info)=>{
    await desktop(page,locale,locale==='en'?'dark':'light');await page.setViewportSize({width:640,height:600})
    await page.goto('/#/extensionCenter');const center=page.locator('.extension-center')
    await expect(center.locator('.extension-card')).toHaveCount(1)
    await expect(center.locator('.extension-card')).toBeInViewport({ratio:1})
    const [title,controls]=await Promise.all([center.locator('h1').boundingBox(),page.locator('.window-actions').boundingBox()])
    expect(title!.x+title!.width<=controls!.x || title!.y>=controls!.y+controls!.height).toBe(true)
    expect(await page.locator('main').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true)
    const image=info.outputPath('extension-center-'+locale+'.png')
    await page.screenshot({path:image});await info.attach('extension-center-'+locale,{path:image,contentType:'image/png'})
    await center.locator('.extension-card').click()
    await expect(center.getByRole('group',{name:locale==='zh'?'时钟':'Clock',exact:true}).getByRole('button')).toBeInViewport({ratio:1})
    await expect(center).toContainText(locale==='zh'?'不读取活动摘要':'No activity-summary access')
    expect(await page.locator('main').evaluate(el=>el.scrollWidth<=el.clientWidth)).toBe(true)
    await page.screenshot({path:info.outputPath('extension-detail-'+locale+'.png')})
  })
}

test('extension-center link and search both respect a cancelled draft navigation', async ({page}) => {
  await desktop(page,'en','dark')
  await page.setViewportSize({width:800,height:600})
  await page.goto('/#/skills')
  await page.getByRole('button',{name:'Edit',exact:true}).click()
  const draft=page.locator('textarea')
  await draft.fill('Keep this local edit')
  page.once('dialog',dialog=>dialog.dismiss())
  await page.getByRole('link',{name:'Extension Center',exact:true}).click()
  await expect(draft).toHaveValue('Keep this local edit')
  await page.keyboard.press('Control+k')
  const input=page.getByRole('dialog').getByRole('combobox')
  await input.fill('clock')
  page.once('dialog',dialog=>dialog.dismiss())
  await input.press('Enter')
  await expect(page).toHaveURL(/#\/skills/)
  await expect(draft).toHaveValue('Keep this local edit')
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('command menu restores focus and the keyboard can move across resource rows', async ({ page }) => {
  await desktop(page, 'en', 'light')
  await page.goto('/#/skills')
  const rows = page.locator('.resource')
  await rows.first().focus()
  await page.keyboard.press('ArrowDown')
  await expect(rows.nth(1)).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('.detail-hero h1')).toHaveText(/long-resource-name/)
  await page.keyboard.press('Control+k')
  await expect(page.getByRole('dialog').getByRole('combobox')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(rows.nth(1)).toBeFocused()
  await page.keyboard.press('Control+k')
  await page.keyboard.press('ArrowUp')
  await expect(page.getByRole('dialog').getByRole('option', { selected: true })).toHaveText('Settings')
  await page.keyboard.press('Enter')
  await expect(page.locator('.settings-nav')).toBeVisible()
  await page.getByRole('button', { name: 'About', exact:true }).click()
  await expect(page.locator('.settings-category-heading')).toBeFocused()
  await expect(page.locator('.settings-nav button').first()).toBeInViewport({ ratio: 1 })
})

for (const scale of [1, 1.25, 1.5]) {
  test('analytics shows three complete detail rows at 1280 × 800, DPR ' + scale, async ({ browser }) => {
    const page = await browser.newPage({ viewport: { width:1280, height:800 }, deviceScaleFactor:scale })
    try {
      await desktop(page, scale === 1.25 ? 'en' : 'zh', scale === 1 ? 'light' : 'dark')
      await page.goto('/#/analytics')
      await expect(page.locator('#usage-controls')).toBeHidden()
      const rows = page.locator('table.metrics tbody tr')
      await expect(rows).toHaveCount(7)
      for (const material of ['plain','glass']) {
        await page.evaluate(value => { document.documentElement.dataset.material = value }, material)
        const limit = await page.locator('main').evaluate(el => el.getBoundingClientRect().bottom)
        expect(await rows.nth(2).evaluate(el => el.getBoundingClientRect().bottom)).toBeLessThanOrEqual(limit)
        await expect(rows.nth(2)).toBeInViewport({ratio:1})
      }
      await expect(rows.first()).toHaveAttribute('aria-current','true')
      await expect(rows.first()).toContainText('2026-12-26')
    } finally {
      await page.close()
    }
  })
}

test('project lookup focuses an offscreen result after closing search and keeps the menu above the footer', async ({ page }) => {
  await desktop(page,'en','light')
  await page.setViewportSize({width:800,height:600})
  await page.goto('/#/overview')
  await page.evaluate(() => {
    const api = (window as Window & { __TAURI_INTERNALS__: { invoke:(command:string, args:Record<string,unknown>)=>Promise<unknown> } }).__TAURI_INTERNALS__
    const invoke = api.invoke
    const projects = Array.from({length:22}, (_,i) => ({
      name:'Workspace ' + i, root:'D:/fixture/' + i, id:'project-' + i, proof:'Registered',
    }))
    Object.assign(api, { invoke(command:string, args:Record<string,unknown>) {
      if (command === 'list_projects') return Promise.resolve(projects)
      if (command === 'global_search') return Promise.resolve([{
        id:'hit', title:'Workspace 21', subtitle:'D:/fixture/21', target_kind:'Project', target_id:'project-21', target_route:'projects',
      }])
      return invoke(command,args)
    } })
  })
  await page.locator('nav a[href="#/projects"]').click()
  const menu = page.locator('.project-menu').nth(6)
  await menu.locator('summary').click()
  await expect(menu.locator('button')).toBeInViewport({ratio:1})
  await menu.locator('button').click()
  await expect(page.locator('.remove .cancel')).toBeFocused()
  for (const repeat of [false,true]) {
    if (repeat) await page.locator('.directory-search input').fill('not present')
    await page.keyboard.press('Control+k')
    await page.locator('dialog input').fill('Workspace 21')
    await page.locator('dialog [role=option]').click()
    const link = page.locator('.located .project-name')
    await expect(link).toHaveText('Workspace 21')
    await expect(link).toBeFocused()
    await expect(link).toBeInViewport({ratio:1})
    await expect(page.locator('.remove')).toHaveCount(0)
  }
})

test('project tabs keep project scope, global filters and pending MCP edits separate', async ({page}) => {
  await desktop(page,'en','light')
  await page.addInitScript(() => {
    localStorage.setItem('inventory.mcp.keyword', 'global only')
    localStorage.setItem('inventory.mcp.scope', 'User')
    localStorage.setItem('inventory.mcp.favorite', 'true')
  })
  await page.goto('/#/projects')
  await page.locator('.project-name').click()
  const hub = page.getByRole('navigation', {name:'Project workspace'})
  await expect(hub.getByRole('link')).toHaveCount(7)
  await expect(hub.locator('#project-documents small')).toHaveText('2')
  await expect(hub.locator('#project-skills small')).toHaveText('0')
  await hub.getByRole('link',{name:'Skills',exact:true}).click()
  await expect(page.locator('.project-inventory')).toBeVisible()
  await page.locator('.project-inventory input').first().fill('check')
  await expect.poll(() => page.evaluate(() => JSON.parse(sessionStorage.getItem('query.Skill')!))).toMatchObject({
    scope:{Project:'sample'}, origin:'Project', keyword:'check',
  })
  await hub.getByRole('link',{name:'MCP'}).click()
  const projectSearch = page.locator('.project-inventory input').first()
  await projectSearch.fill('no-match')
  await expect(page.locator('.project-inventory .inventory-empty')).toContainText('No matching resources')
  await page.locator('.project-inventory').getByRole('button',{name:'Clear filters'}).press('Enter')
  await expect(projectSearch).toHaveValue('')
  await expect(projectSearch).toBeFocused()
  await page.locator('.resource-heading button.primary').click()
  expect(await page.evaluate(() => JSON.parse(sessionStorage.getItem('query.Mcp')!))).toMatchObject({
    scope:{Project:'sample'}, keyword:'', favorite:false, offset:0,
  })
  await page.locator('textarea').fill('draft')
  await expect(page.locator('.project-inventory .filters input').first()).toBeDisabled()
  await expect(page.locator('.project-inventory .inventory-entry')).toBeDisabled()
  page.once('dialog', d => d.dismiss())
  await page.locator('.project-inventory article .heading-line .ghost').click()
  await expect(page.locator('textarea')).toHaveValue('draft')
  page.once('dialog', d => d.dismiss())
  await hub.getByRole('link',{name:'Skills'}).click()
  await expect(page.locator('textarea')).toHaveValue('draft')
  page.once('dialog', d => d.accept())
  await hub.getByRole('link',{name:'Project overview'}).click()
  await expect(page.locator('.workspace-overview')).toBeVisible()
  expect(await page.evaluate(() => ['keyword','scope','favorite'].map(k=>localStorage.getItem('inventory.mcp.'+k)))).toEqual(['global only','User','true'])
})

test('project usage uses the root and returns from a drill-down to the original project tab', async ({page}) => {
  await desktop(page,'en','dark')
  await page.goto('/#/projects?workspace=sample&tab=skills')
  const hub = page.getByRole('navigation', {name:'Project workspace'})
  await hub.getByRole('link',{name:'Analytics'}).click()
  const root = 'D:\\sample\\tools'
  await expect(page.locator('.period-sessions')).toBeVisible()
  expect(await page.evaluate(() => localStorage.getItem('usage.analytics.project'))).toBe(root)
  await page.locator('.period-sessions').click()
  await expect(page.locator('.session-heading')).toBeVisible()
  expect(await page.evaluate(() => localStorage.getItem('usage.sessions.project'))).toBe(root)
  await page.locator('.origin').click()
  await expect(page.locator('.period-sessions')).toBeFocused()
  await page.locator('.origin').click()
  await expect(hub.locator('a[aria-current=page]')).toHaveText('Skills')
  await hub.getByRole('link',{name:'Sessions'}).click()
  await expect(page.locator('.session-heading')).toBeVisible()
  await page.locator('.origin').click()
  await expect(hub.locator('a[aria-current=page]')).toHaveText('Skills')
})

test('trend selection leaves totals alone, drills into UTC sessions and restores the chosen period', async ({ page }) => {
  await desktop(page,'en','light')
  await page.goto('/#/analytics')
  const selected = page.locator('.chart-point[aria-pressed=true]')
  const link = page.locator('.period-sessions')
  await expect(page.locator('.chart-point[tabindex="0"]')).toHaveCount(1)
  await expect(selected).toHaveAttribute('data-bucket','2026-12-26')
  await expect(page.locator('.peak-value')).toContainText('3,020')
  await page.locator('[data-bucket="2026-12-22"]').click()
  await expect(page).toHaveURL(/#\/analytics$/)
  await selected.press('ArrowRight')
  await expect(selected).toBeFocused()
  await expect(page.locator('tr[aria-current] th')).toHaveText('2026-12-23')
  await expect(page.locator('.total-tokens strong')).toHaveText('17,042')
  await expect(page.locator('.period-summary')).toContainText('1,300 Token')
  await selected.press('Tab')
  await expect(link).toBeFocused()
  await link.press('Enter')
  await expect(page.locator('.session-heading')).toBeVisible()
  const params = new URLSearchParams(new URL(page.url()).hash.split('?')[1])
  expect(params.get('start')).toBe('2026-12-23T00:00:00.000')
  expect(params.get('end')).toBe('2026-12-24T00:00:00.000')
  await page.locator('a.origin').click()
  await expect(link).toBeFocused()
  await expect(selected).toHaveAttribute('data-bucket','2026-12-23')
  await selected.press('Home')
  await expect(selected).toHaveAttribute('data-bucket','2026-12-20')
  await selected.press('End')
  await expect(selected).toHaveAttribute('data-bucket','2026-12-26')
})

test('overview shows one main reading for today, preserves local day bounds and supports return to today', async ({ page }) => {
  await desktop(page,'en','dark')
  await page.goto('/#/overview')
  await expect(page.locator('.single-model .share')).toContainText('100%')
  await expect(page.locator('.distribution h2')).toHaveText('Today’s usage share')
  await expect(page.locator('.share-track')).toHaveCount(0)
  await expect(page.locator('.day-inline')).not.toContainText('2,720')
  await expect(page.locator('.distribution')).not.toContainText('2,720')
  await page.locator('.chart-point[aria-pressed=true]').press('ArrowLeft')
  await expect(page.locator('.hero-link')).toContainText('2,720')
  await expect(page.locator('.day-inline')).toContainText('3,020')
  await expect(page.locator('.distribution h2')).toHaveText('2026-12-25 usage share')
  const range = await page.evaluate(() => [25,26].map(day => new Date(2026,11,day).toISOString().slice(0,-1)))
  await page.locator('.day-sessions').click()
  await expect(page.locator('.session-heading')).toBeVisible()
  const params = new URLSearchParams(new URL(page.url()).hash.split('?')[1])
  expect([params.get('start'),params.get('end')]).toEqual(range)
  await page.locator('a.origin').click()
  await expect(page.locator('.day-sessions')).toBeFocused()
  await page.getByRole('button',{name:'Back to today'}).click()
  await expect(page.locator('.chart-point[aria-pressed=true]')).toHaveAttribute('data-bucket','2026-12-26')
  await expect(page.locator('.distribution h2')).toHaveText('Today’s usage share')
})

test('collapsed criteria stay removable and invalid dates remain editable', async ({ page }) => {
  await desktop(page,'en','light')
  await page.goto('/#/analytics#usage-controls')
  const start = page.locator('#usage-controls input[type=datetime-local]').first()
  const end = page.locator('#usage-controls input[type=datetime-local]').last()
  await expect(start).toBeFocused()
  await start.fill('2026-12-26T12:00')
  await end.fill('2026-12-26T11:00')
  await expect(page.locator('.filter-toggle')).toBeDisabled()
  await end.press('Escape')
  await expect(start).toBeVisible()
  await start.fill('2026-12-20T12:00')
  await page.getByRole('combobox', { name: 'Agent', exact: true }).click()
  await page.getByRole('option', { name: 'Codex', exact: true }).click()
  await page.getByLabel('Model',{exact:true}).fill('sample-model')
  await page.getByLabel('Model',{exact:true}).press('Escape')
  await expect(page.locator('.filter-toggle')).toBeFocused()
  await expect(page.locator('.applied-filter')).toHaveCount(2)
  await page.getByRole('button',{name:'Remove filter · Model · sample-model'}).click()
  await expect(page.locator('.applied-filter')).toHaveText('Agent · Codex')
  const href = await page.locator('.period-sessions').getAttribute('href')
  expect(new URLSearchParams(href!.split('?')[1]).get('agent')).toBe('codex:sample')
  await page.locator('.clear-filters').click()
  await expect(page.locator('.date-range')).toContainText('20:00')
  await expect(page.locator('.date-range')).toHaveAttribute('title', /2026-12-20 12:00/)
  await page.locator('.date-range').click()
  await expect(start).toBeFocused()
})

test('short windows keep details reachable, return to trend and expose metric explanations by keyboard', async ({ page }) => {
  await page.setViewportSize({ width:800, height:600 })
  await desktop(page,'en','dark')
  await page.goto('/#/analytics')
  const row = page.locator('table.metrics tbody tr').first()
  await row.locator('a').focus()
  await expect(row.locator('th')).toBeInViewport({ratio:1})
  const rect = await row.evaluate(el => el.getBoundingClientRect())
  expect(rect.top).toBeGreaterThanOrEqual(await page.locator('main > header').evaluate(el => el.getBoundingClientRect().bottom))
  expect(rect.bottom).toBeLessThanOrEqual(await page.locator('main').evaluate(el => el.getBoundingClientRect().bottom))
  await expect(row.locator('a')).toBeInViewport({ratio:1})
  await expect(row.locator('th')).toBeInViewport({ratio:1})
  expect(await page.locator('main').evaluate(el => el.scrollWidth - el.clientWidth)).toBe(0)
  await page.getByRole('button',{name:'Cache',exact:true}).click()
  const help = page.getByRole('button',{name:'About this metric'})
  await help.press('Space')
  await expect(page.locator('.metric-help')).toContainText('eligible input tokens')
  await help.press('Space')
  await expect(page.locator('.metric-help')).toBeHidden()
  await page.getByRole('button',{name:'Back to trend'}).press('Enter')
  await expect(page.locator('.trend-panel')).toBeFocused()
  await expect(page.locator('.timeline')).toBeInViewport({ratio:1})
})

test('long trends keep a ten-digit peak and the selected detail in view across paging and return', async ({ page }) => {
  await desktop(page,'en','dark','main',true)
  await page.setViewportSize({width:800,height:600})
  await page.goto('/#/analytics')
  const selected = page.locator('.chart-point[aria-pressed=true]')
  async function aligned() {
    const date = await selected.getAttribute('data-bucket')
    await expect(page.locator('tr[aria-current] th')).toHaveText(date!)
    const bounds = await page.locator('.inspector .scroll').evaluate(pane => {
      const row = pane.querySelector('tr[aria-current]')!.getBoundingClientRect()
      return {
        above: pane.querySelector('thead th')!.getBoundingClientRect().bottom - row.top,
        below: row.bottom - (pane.getBoundingClientRect().top + pane.clientHeight),
      }
    })
    expect(bounds.above).toBeLessThanOrEqual(1)
    expect(bounds.below).toBeLessThanOrEqual(1)
  }
  async function peakFits() {
    await expect(page.locator('.peak-value')).toHaveText('Peak · 8,342,394,940')
    const fits = await page.locator('.timeline').evaluate(chart => {
      const label = chart.querySelector('.peak-value')!.getBoundingClientRect()
      const area = chart.getBoundingClientRect()
      return label.width > 0 && label.left >= area.left - 1 && label.right <= area.right + 1
    })
    expect(fits).toBe(true)
  }
  await peakFits()
  await selected.press('Home')
  await aligned()
  await selected.press('End')
  await aligned()
  await page.locator('.chart-pager button').first().click()
  await peakFits()
  await aligned()
  await page.locator('.chart-pager button').last().click()
  await aligned()
  await selected.press('Home')
  const day = await selected.getAttribute('data-bucket')
  await page.locator('.period-sessions').click()
  await page.locator('a.origin').click()
  await expect(page.locator('.period-sessions')).toBeFocused()
  await expect(selected).toHaveAttribute('data-bucket', day!)
  await aligned()
})

test('distribution merges ranking and table, shows 3 complete rows at 1280×800, and restores expansion and sort on return', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 })
  await desktop(page, 'zh', 'light')
  await page.addInitScript(() => {
    const api = (window as Window & { __TAURI_INTERNALS__: { invoke: (command: string, args: Record<string, unknown>) => Promise<unknown> } }).__TAURI_INTERNALS__
    const orig = api.invoke
    const base = {
      models: [], instance_id: 'codex:sample', project_id: 'D:\\sample\\tools', account_id: null,
      start_ms: 1798268400000, end_ms: 1798268410000, cache_write: null, reasoning: 120,
      measured_tps: null, estimated_tps: null, unavailable: 5, avg_ttft_ms: null, avg_request_ms: null,
      measured_samples: 0, estimated_samples: 0, ttft_samples: 0, duration_samples: 0,
      turn_samples: 0, turn_ttft_samples: 0, avg_turn_ms: null, avg_turn_ttft_ms: null, turn_tps: null,
      complete_tokens: 5,
    }
    const models = [
      { ...base, bucket: 'gpt-5-codex-very-long-model-identifier-01', requests: 12, input_uncached: 4000, cache_read: 6000, output_total: 2500, cache_samples: 12, cache_input: 10000, cache_hits: 6000 },
      { ...base, bucket: 'claude-sonnet-4', requests: 8, input_uncached: 2000, cache_read: 1000, output_total: 1200, cache_samples: 8, cache_input: 3000, cache_hits: 1000 },
      { ...base, bucket: 'deepseek-r1', requests: 5, input_uncached: 800, cache_read: 400, output_total: 600, cache_samples: 5, cache_input: 1200, cache_hits: 400 },
      { ...base, bucket: null, requests: 2, input_uncached: null, cache_read: 0, output_total: 300, cache_samples: 0, cache_input: null, cache_hits: null },
    ]
    api.invoke = async (command: string, args: Record<string, unknown>) => {
      if (command === 'get_usage_summary' && (args.query as { dimension: string }).dimension === 'Model') return models
      if (command === 'get_quota' || command === 'refresh_quota') throw Error('Unexpected quota call on analytics')
      return orig(command, args)
    }
  })
  await page.goto('/#/analytics')
  await page.getByRole('button', { name: '模型', exact: true }).click()
  await expect(page.locator('.ranking')).toHaveCount(0)
  const rows = page.locator('table.comparison tbody tr.summary-row')
  await expect(rows).toHaveCount(4)
  const limit = await page.locator('main').evaluate(el => el.getBoundingClientRect().bottom)
  expect(await rows.nth(2).evaluate(el => el.getBoundingClientRect().bottom)).toBeLessThanOrEqual(limit)
  await expect(rows.nth(2)).toBeInViewport({ ratio: 1 })
  // Expand first row, toggle sort to ascending, drill into sessions, then return
  await rows.first().click()
  await expect(page.locator('.detail-row')).toHaveCount(1)
  await page.getByRole('button', { name: /切换排序 · 总 Token/ }).click()
  await expect(rows.first()).toContainText('未知模型')
  const openLink = rows.first().locator('a.row-action')
  await openLink.click()
  await expect(page.locator('.session-heading')).toBeVisible()
  await page.locator('a.origin').click()
  await expect(page.locator('table.comparison')).toBeVisible()
  await expect(page.locator('.detail-row')).toHaveCount(1)
  await expect(rows.first()).toContainText('未知模型')
})

test('session filters release space and switching metrics keeps the controls in view', async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 600 })
  await desktop(page, 'en', 'dark')
  await page.goto('/#/sessions')
  const workspace = page.locator('.session-workspace')
  // A restored session opens in compact detail and temporarily folds filters.
  // Explicitly open them to retain the expanded-to-collapsed size assertion.
  const toggle=page.locator('.filter-toggle')
  if(await toggle.getAttribute('aria-expanded')==='false')await toggle.click()
  await expect(page.locator('#usage-controls')).toBeVisible()
  const height = await workspace.evaluate(el => el.clientHeight)
  await page.getByRole('button', { name: 'Hide filters' }).click()
  expect(await workspace.evaluate(el => el.clientHeight)).toBeGreaterThan(height)
  const performance = page.getByRole('button', { name: 'Performance', exact: true })
  await performance.click()
  await expect(page.locator('.performance-records')).toBeAttached()
  await expect(performance).toBeInViewport({ ratio: 1 })
  await expect(performance).toBeFocused()
})

test('cancelling a jump from Skills keeps the unsaved editor intact', async ({ page }) => {
  await desktop(page, 'en', 'light')
  await page.goto('/#/skills')
  await page.getByRole('button', { name: 'Edit', exact: true }).click()
  const draft = page.locator('textarea')
  await draft.fill('Local unsaved changes')
  await page.keyboard.press('Control+k')
  page.once('dialog', dialog => dialog.dismiss())
  await page.getByRole('dialog').getByRole('option', { name: 'Overview' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(draft).toHaveValue('Local unsaved changes')
  await expect(draft).toBeFocused()
})

test('Skills keeps collection actions in the list and only previews the selected file on request', async ({ page }) => {
  await desktop(page,'en','light')
  await page.setViewportSize({width:800,height:600})
  await page.goto('/#/skills')
  const list = page.locator('.split > section').first()
  const detail = page.locator('.split > section').last()
  await expect(detail.locator('.primary')).toHaveText('Edit')
  await expect(detail.locator('.add-skill')).toHaveCount(0)
  await expect(detail.locator('.preview .body')).toHaveCount(0)
  await expect(detail.locator('.file-info dl')).toBeHidden()
  await detail.locator('.preview summary').press('Enter')
  await expect(detail.locator('.preview .body')).toContainText('Preview · check-types')
  await list.locator('button.resource').last().click()
  await expect(detail.locator('.preview .body')).toHaveCount(0)
  await page.getByRole('separator').press('Home')
  const add = list.locator('.add-skill summary')
  await add.press('Enter')
  const menu = list.locator('.add-skill .add-menu')
  await expect(menu).toBeInViewport({ratio:1})
  const bounds = await list.evaluate(el => el.getBoundingClientRect())
  const rect = await menu.evaluate(el => el.getBoundingClientRect())
  expect(rect.left).toBeGreaterThanOrEqual(bounds.left)
  expect(rect.right).toBeLessThanOrEqual(bounds.right)
  await menu.getByRole('button',{name:'Create Skill'}).click()
  await expect(page.getByLabel('New Skill name')).toBeVisible()
  await page.getByRole('button',{name:'Back to Skills snapshot'}).click()
  await add.click()
  await menu.getByRole('button',{name:'Import from folder'}).click()
  await expect(page.locator('.library-filters details[open] form').first()).toBeVisible()
})

test('narrow split captions keep comparison, editor and history labels clear of window controls', async ({ page }) => {
  await desktop(page,'en','light')
  await page.setViewportSize({width:800,height:600})
  for (const route of ['plugins', 'mcp', 'history']) {
    await page.goto('/#/' + route)
    if (route === 'plugins') await page.locator('.resource-tools button').first().click()
    if (route === 'mcp') await page.locator('.resource-tools button.primary').click()
    const heading = page.locator('.split > section:last-child > header')
    await expect(heading).toBeVisible()
    await page.locator('.divider').press('End')
    await expect(page.locator('.split > section').last()).toHaveCSS('width','220px')
    const start = await page.locator('.window-actions').evaluate(el => el.getBoundingClientRect().left)
    const end = await heading.evaluate(el => Math.max(...[...el.children].map(child => child.getBoundingClientRect().right)))
    expect(end).toBeLessThanOrEqual(start)
  }
})

test('resource inventory separates evidence, configuration, transport and runtime state', async ({ page }) => {
  await desktop(page,'en','dark')
  await page.goto('/#/plugins')
  const detail = page.locator('article.resource-detail')
  await expect(detail.locator('.entry-facts')).toContainText('Plugin manifest')
  await expect(detail.locator('.resource-status')).toContainText('Enabled in user config')
  await expect(detail.locator('.entry-facts')).toContainText('fixture-market')
  await expect(detail.locator('.entry-facts')).toContainText('Cached version')
  await expect(detail.locator('.scan-note')).toContainText('Runtime loading unverified')
  await expect(detail.locator('.file-info dl')).toBeHidden()
  await detail.locator('.file-info summary').press('Enter')
  await expect(detail.locator('.file-info dl')).toContainText('sample-version')
  await expect(detail.locator('.file-info dl')).toBeVisible()
  await page.locator('nav a[href="#/mcp"]').click()
  await expect(detail.locator('.entry-facts')).toContainText('Standard input/output')
  await expect(detail.locator('.entry-facts')).toContainText('Not tested')
  await expect(detail.locator('.file-info dl')).toBeHidden()
  await expect(detail.locator('.resource-tools button.primary')).toHaveCount(1)
})

for (const locale of ['zh', 'en'] as const) {
  test('plugin settings use proven local states and omit unknown row labels: ' + locale, async ({page}, info) => {
    await desktop(page, locale, locale === 'zh' ? 'light' : 'dark', 'main', false, false, false, false, 'active', true)
    await page.setViewportSize({width:1280,height:800})
    const errors: string[] = []
    page.on('pageerror', error => errors.push(error.message))
    await page.goto('/#/plugins')
    const rows = page.locator('.inventory-entry')
    const detail = page.locator('article.resource-detail')
    await expect(rows).toHaveCount(5)
    await expect(rows.locator('.resource-status')).toHaveCount(3)
    const missing = rows.filter({hasText:'plugin-unspecified'})
    const unavailable = rows.filter({hasText:'plugin-unavailable'})
    await expect(missing.locator('.resource-status')).toHaveCount(0)
    await expect(unavailable.locator('.resource-status')).toHaveCount(0)
    for (const width of [1280,800,640]) {
      await page.setViewportSize({width,height:width === 1280 ? 800 : 600})
      await missing.click()
      await expect(detail.locator('.resource-status')).toHaveText(locale === 'zh' ? '用户配置未指定' : 'No explicit user setting')
      await expect(detail.locator('.scan-note')).toHaveText(locale === 'zh' ? '未验证实际加载' : 'Runtime loading unverified')
      expect(await page.locator('.split > section').evaluateAll(sections =>
        sections.filter(section => section.scrollWidth > section.clientWidth + 1).map(section => section.className)
      )).toEqual([])
      await page.screenshot({path:info.outputPath('plugin-status-' + width + '.png')})
      await unavailable.click()
      await expect(detail.locator('.resource-status')).toHaveText(locale === 'zh' ? '启停配置未能确认' : 'Plugin setting unverified')
      await rows.filter({hasText:'dsh-context'}).click()
      await expect(detail.locator('.resource-status')).toHaveText(locale === 'zh' ? '已在配置中声明' : 'Declared in profile')
      await expect(detail.locator('.entry-facts')).toContainText('dev')
      await expect(detail.locator('.entry-facts')).not.toContainText('fixture-market')
    }
    expect(errors).toEqual([])
  })
}

for (const locale of ['zh', 'en'] as const) {
  test('empty inventory clears search without broadening scope · ' + locale, async ({page}) => {
    await desktop(page, locale, locale === 'zh' ? 'light' : 'dark')
    await page.setViewportSize({width:640,height:600})
    await page.goto('/#/plugins')
    const search = page.getByRole('textbox',{name:locale === 'zh' ? '搜索资源' : 'Search resources'})
    const scope = page.getByRole('combobox',{name:locale === 'zh' ? '范围' : 'Scope'})
    await scope.click()
    await page.getByRole('option',{name:locale === 'zh' ? '用户范围' : 'User scope',exact:true}).click()
    await expect(page.locator('.inventory-entry')).toHaveCount(1)
    await search.fill('no-match')
    const empty = page.locator('.inventory-empty')
    await expect(empty.getByRole('status')).toHaveText(locale === 'zh' ? '没有匹配的资源' : 'No matching resources')
    const clear = empty.getByRole('button',{name:locale === 'zh' ? '清除筛选' : 'Clear filters'})
    await clear.press('Enter')
    await expect(search).toBeFocused()
    await expect(search).toHaveValue('')
    await expect(page.locator('.inventory-entry')).toHaveCount(1)
    await expect(page.locator('.resource-detail .resource-status')).toHaveText(locale === 'zh' ? '用户配置启用' : 'Enabled in user config')
    expect(await page.evaluate(() => JSON.parse(sessionStorage.getItem('query.Plugin')!))).toMatchObject({
      kind:'Plugin', scope:'User', origin:null, keyword:'', favorite:false, authored:false, offset:0,
    })
    expect(await page.locator('.split > section').evaluateAll(sections =>
      sections.filter(section=>section.scrollWidth > section.clientWidth + 1).length)).toBe(0)
    if (locale === 'zh') {
      await page.goto('/#/overview')
      await expect(page.locator('.distribution h2')).toHaveText('今日用量占比')
      await page.locator('.chart-point[aria-pressed=true]').press('ArrowLeft')
      await expect(page.locator('.distribution h2')).toHaveText('2026-12-25 用量占比')
      await page.getByRole('button',{name:'回到今天'}).click()
      await expect(page.locator('.distribution h2')).toHaveText('今日用量占比')
    }
  })
}

test('library keeps target paths folded and exposes the full removal target before confirmation', async ({ page }) => {
  await desktop(page,'en','light')
  await page.goto('/#/skills?library=')
  const search = page.getByRole('textbox',{name:'Search managed resources'})
  const detail = page.locator('article.resource-detail')
  await expect(detail.locator('.entry-path code')).toBeHidden()
  await expect(detail.locator('.distributions')).toContainText('Codex')
  await detail.getByRole('button',{name:'Remove distribution'}).click()
  await expect(detail.locator('.confirm')).toBeFocused()
  await expect(detail.locator('.confirm')).toContainText('D:\\sample\\.codex\\skills\\check-types')
  await expect(search).toBeDisabled()
  await detail.getByRole('button',{name:'Cancel'}).click()
  await search.fill('review')
  await expect(detail.getByRole('heading',{name:'review-changes'})).toBeVisible()
  await expect(detail.locator('.no-targets')).toBeVisible()
  await search.fill('no-match')
  await expect(detail.locator('.remove-source')).toHaveCount(0)
  await search.clear()
  await expect(detail.locator('.entry-path')).toBeVisible()
})

test('same-name distribution and skill targets stay identifiable, and only the reviewed target is removed', async ({page}) => {
  await desktop(page,'en','dark','main',false,false,false,true)
  await page.setViewportSize({width:640,height:600})
  await page.goto('/#/skills')
  const bindings=page.locator('.binding-list .binding')
  await expect(bindings).toHaveCount(3)
  for(let i=0;i<3;i++) {
    await expect(bindings.nth(i).locator('summary')).toContainText('profile-'+i)
    await expect(bindings.nth(i).locator('code')).toBeHidden()
  }
  await page.goto('/#/skills?library=')
  const rows=page.locator('.distributions li')
  await expect(rows).toHaveCount(6)
  for(let i=0;i<5;i++) {
    const row=rows.nth(i+1)
    await expect(row.locator('summary')).toContainText('branch-'+i)
    await expect(row.locator('code')).toBeHidden()
  }
  const divider=page.getByRole('separator')
  for(const key of ['Home','End']) {
    await divider.press(key)
    expect(await page.locator('.split > section').evaluateAll(sections=>
      sections.every(section=>section.scrollWidth<=section.clientWidth+1))).toBe(true)
  }
  const row=rows.nth(3)
  await row.locator('summary').press('Enter')
  await expect(row.locator('code')).toHaveText('D:\\Fixtures\\Workspaces\\branch-2\\AgentDeck\\.agents\\skills\\check-types')
  const remove=row.getByRole('button',{name:'Remove distribution'})
  await remove.press('Enter')
  const confirm=page.locator('.confirm')
  await expect(confirm).toContainText('D:\\Fixtures\\Workspaces\\branch-2\\AgentDeck\\.agents\\skills\\check-types')
  await expect(confirm).toBeFocused()
  await confirm.getByRole('button',{name:'Cancel'}).click()
  await expect(remove).toBeFocused()
  expect(await page.evaluate(()=>sessionStorage.getItem('fixture.removedDistributions'))).toBeNull()
  await remove.press('Enter')
  await confirm.getByRole('button',{name:'Remove distribution'}).click()
  await expect(rows).toHaveCount(5)
  expect(await page.evaluate(()=>JSON.parse(sessionStorage.getItem('fixture.removedDistributions')!))).toEqual(['link-2'])
  await expect(rows.filter({hasText:'branch-2'})).toHaveCount(0)
})

test('cancelling a library jump keeps the original confirmation and accepting discards it', async ({ page }) => {
  await desktop(page,'en','light')
  await page.goto('/#/skills?library=')
  await page.getByRole('textbox',{name:'Search managed resources'}).fill('review')
  await page.locator('.remove-source').click()
  const confirm = page.locator('.confirm')
  await expect(confirm).toContainText('review-changes')
  await expect(confirm).toContainText('0 distributions')
  async function jump(accept:boolean) {
    await page.keyboard.press('Control+k')
    await page.locator('dialog input').fill('local-docs')
    page.once('dialog', d => accept ? d.accept() : d.dismiss())
    await page.locator('dialog [role=option]').click()
    await expect(page.locator('dialog')).toHaveCount(0)
  }
  await jump(false)
  await expect(confirm).toContainText('review-changes')
  await expect(page.locator('article h1')).toHaveText('review-changes')
  await jump(true)
  await expect(page.locator('article h1')).toHaveText('local-docs')
  await expect(confirm).toHaveCount(0)
  await expect(page.locator('.remove-source')).toBeEnabled()
  await page.locator('.remove-source').click()
  await expect(confirm).toContainText('local-docs')
  await expect(confirm).not.toContainText('review-changes')
})

test('toolbar menus dismiss when tabbing past them and restore focus on Escape', async ({ page }) => {
  await desktop(page, 'en', 'dark')
  await page.setViewportSize({ width: 800, height: 600 })
  for (const [path, selector] of [['skills', '.scan-actions details'], ['skills', '.add-skill'], ['analytics', '.maintenance']]) {
    await page.goto('/#/' + path)
    const menu = page.locator(selector)
    const trigger = menu.locator('summary')
    await trigger.press('Enter')
    await page.keyboard.press('Tab')
    await expect(menu.locator('button').first()).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(trigger).toBeFocused()
    await expect(menu).not.toHaveAttribute('open')
    await trigger.press('Enter')
    await menu.locator('button:enabled').last().focus()
    await page.keyboard.press('Tab')
    await expect(menu).not.toHaveAttribute('open')
  }
})

test('wrapped library tools leave the focused batch controls visible', async ({ page }) => {
  await desktop(page, 'en', 'dark')
  await page.setViewportSize({ width: 800, height: 600 })
  await page.goto('/#/skills?library=')
  await page.getByRole('separator').press('End')
  await page.getByRole('button', { name: 'Batch actions' }).click()
  const detail = page.locator('.split > section').last()
  await detail.evaluate(el => { el.scrollTop = el.scrollHeight })
  await detail.getByRole('button', { name: 'Load native Skills' }).focus()
  for (let i = 0; i < 4; ++i) {
    await page.keyboard.press('Shift+Tab')
    const focused = detail.locator(':focus')
    await expect(focused).toBeVisible()
    expect(await focused.evaluate(el => {
      const rect = el.getBoundingClientRect()
      return el.contains(document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2))
    })).toBe(true)
  }
})

test('reduced transparency disables glass blur without changing the preference', async ({ page }) => {
  await desktop(page, 'en', 'light')
  await page.goto('/#/settings')
  const header = page.locator('main > header')
  await expect(header).toHaveCSS('backdrop-filter', /blur/)
  const cdp = await page.context().newCDPSession(page)
  await cdp.send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-transparency', value: 'reduce' }] })
  await expect(header).toHaveCSS('backdrop-filter', 'none')
  await expect(page.getByRole('switch',{name:'Liquid Glass'})).toHaveAttribute('aria-checked', 'true')
  await expect(page.locator('#glass-description span')).toBeVisible()
})

test('live monitor changes time and metric, supports keyboard inspection and opens the matching session', async ({page}) => {
  await desktop(page,'en','dark')
  await page.goto('/#/monitor')
  await expect(page.locator('.readings')).toContainText('425 ms')
  await expect(page.locator('.caption strong')).toContainText('2,200')
  await page.getByRole('button',{name:'Output',exact:true}).click()
  await page.getByRole('button',{name:'15 min',exact:true}).click()
  await expect(page.locator('.caption strong')).toContainText('180')
  const chart = page.getByRole('slider')
  await chart.focus()
  await chart.press('Home')
  await chart.press('ArrowRight')
  await expect(chart).toHaveAttribute('aria-valuenow','1')
  await chart.locator('div').nth(10).hover()
  await expect(chart).toHaveAttribute('aria-valuenow','10')
  await page.locator('h1').hover()
  await expect(chart).toHaveAttribute('aria-valuenow','1')
  await chart.press('ArrowRight')
  await expect(chart).toHaveAttribute('aria-valuenow','2')
  await page.locator('.recent a').click()
  await expect(page.locator('.session-heading')).toContainText('session-01')
  await page.locator('a.origin').click()
  await expect(page.locator('.readings')).toBeVisible()
})

test('short monitor window exposes a complete recent session and tray distinguishes the two timing windows', async ({browser}) => {
  const ctx=await browser.newContext({viewport:{width:640,height:600}})
  try {
    const monitor=await ctx.newPage()
    await desktop(monitor,'en','dark')
    await monitor.goto('/#/monitor')
    await expect(monitor.locator('.readings')).toContainText('Output rate · last 60s')
    await expect(monitor.locator('.turn')).toContainText('Latest complete turn')
    const firstRow=monitor.locator('.recent tbody tr').first()
    await expect(firstRow).toBeVisible()
    const rowBounds=(await firstRow.boundingBox())!
    // The table is intentionally horizontally scrollable on a narrow window.
    // The first row must be complete vertically and its session identity visible.
    expect(rowBounds.y).toBeGreaterThanOrEqual(52)
    expect(rowBounds.y+rowBounds.height).toBeLessThanOrEqual(600)
    await expect(firstRow.getByRole('link')).toBeInViewport({ratio:1})
    const tray=await ctx.newPage()
    await tray.setViewportSize({width:380,height:480})
    await desktop(tray,'en','dark','popover',false,false,false,true)
    await tray.goto('/#/overview')
    await expect(tray.locator('.pulse')).toContainText('Output rate · last 60s')
    await expect(tray.locator('.turn-summary')).toContainText('Latest complete turn')
    await expect(tray.locator('.turn-summary')).toBeInViewport({ratio:1})
    await expect(tray.locator('.pop-actions')).toBeInViewport({ratio:1})
    const quotaRegion=tray.locator('.pop-quota')
    await expect(quotaRegion.locator('.quota-row')).toHaveCount(4)
    expect(await quotaRegion.evaluate(e=>e.scrollHeight>e.clientHeight)).toBe(true)
    await quotaRegion.focus()
    await quotaRegion.press('End')
    await expect.poll(()=>quotaRegion.evaluate(e=>e.scrollTop)).toBeGreaterThan(0)
    await expect(tray.locator('.pulse')).toBeInViewport({ratio:1})
    await expect(tray.locator('.pop-actions')).toBeInViewport({ratio:1})
    await tray.locator('.pulse').press('Enter')
    await expect(tray.locator('body')).toHaveAttribute('data-opened','monitor')
  } finally { await ctx.close() }
})

test('monitor preserves measured zero, missing timing and paused session state', async ({browser}) => {
  const ctx=await browser.newContext({viewport:{width:800,height:600}})
  try {
    const empty=await ctx.newPage()
    await desktop(empty,'en','light','main',false,false,false,false,'empty')
    await empty.goto('/#/monitor')
    await expect(empty.locator('.readings > div').nth(1).locator('strong')).toHaveText('0')
    await expect(empty.locator('.readings > div').first().locator('strong')).toContainText('—')
    await expect(empty.locator('.turn')).toContainText('No complete timing yet')
    await expect(empty.locator('.bars')).toContainText('No usage recorded in this window')
    await expect(empty.locator('.recent tbody tr')).toHaveCount(0)
    const paused=await ctx.newPage()
    await desktop(paused,'en','dark','main',false,false,false,false,'paused')
    await paused.goto('/#/monitor')
    await expect(paused.locator('.live-state')).toHaveText('Collection paused')
    await expect(paused.locator('.recent tbody')).toContainText('No end event')
    await expect(paused.locator('.recent tbody')).not.toContainText('Running')
    await expect(paused.locator('.turn')).toContainText('Latest complete turn')
  } finally { await ctx.close() }
})

test('the same tray panel pins, collapses and opens usage, monitor and quota details', async ({page}) => {
  await desktop(page,'zh','light','popover')
  await page.setViewportSize({width:380,height:548})
  await page.goto('/#/overview')
  await expect(page.locator('.pop-kpi')).toContainText('2,720')
  await expect(page.locator('.pulse')).toContainText('425 ms')
  await expect(page.locator('.popover input')).toHaveCount(0)
  for (const [element,route] of [['.pop-kpi','analytics'],['.pulse','monitor'],['.quota-link','settings#quota'],['button.identity','settings#quota']]) {
    await page.locator(element).first().click()
    await expect(page.locator('body')).toHaveAttribute('data-opened',route)
  }
  await page.getByRole('button',{name:'置顶',exact:true}).click()
  await page.getByRole('button',{name:'迷你模式'}).click()
  await expect(page.locator('.mini')).toContainText('40%')
  await expect(page.locator('.pop-actions')).toHaveCount(0)
  await page.getByRole('button',{name:'展开监控'}).click()
  await page.getByRole('button',{name:'取消置顶'}).click()
  await expect(page.getByRole('button',{name:'迷你模式'})).toHaveCount(0)
  await expect(page.locator('.pop-actions')).toBeVisible()
})


test('client quota and scoped navigation preserve the instance through analytics and session drilldown', async ({ page }) => {
  await desktop(page,'en','light')
  await page.goto('/#/clients')
  await expect(page.locator('.quota-row')).toBeVisible()
  await page.locator('.client-actions a').first().click()
  await expect(page.locator('.metrics-head')).toBeVisible()
  await expect(page.locator('.applied-filter')).toContainText('Codex')
  const client = new URLSearchParams(new URL(page.url()).hash.split('?')[1]).get('client')
  expect(client).toBe('codex:sample')
  await page.getByRole('button',{name:'Performance',exact:true}).click()
  await expect(page.locator('.chart-heading h2')).toHaveText('Performance trend')
  await page.locator('.period-sessions').click()
  await expect(page.locator('.session-heading')).toBeVisible()
  await expect(page.locator('.metrics-switch').getByRole('button',{name:'Performance',exact:true})).toHaveAttribute('aria-pressed','true')
  await page.locator('.filter-toggle').click()
  await expect(page.locator('.date-range')).toContainText('UTC')
  await expect(page.locator('.date-range')).toContainText('2026-12-')
  await page.locator('.origin').click()
  await expect(page.locator('.period-sessions')).toBeFocused()
  await page.locator('.origin').click()
  await expect(page.locator('.entity.located h2')).toBeFocused()
  await page.locator('.client-actions a').last().click()
  await expect(page.locator('.session-heading')).toBeVisible()
  // Use a synthetic clipboard to verify the exact ID without writing the OS clipboard.
  await page.evaluate(() => Object.defineProperty(navigator,'clipboard',{ configurable:true, value:{
    writeText:async (value:string) => { document.body.dataset.copiedSession = value },
  } }))
  await page.getByRole('button',{name:'Copy session ID'}).click()
  await expect(page.locator('body')).toHaveAttribute('data-copied-session','session-01')
  await page.locator('.origin').click()
  await expect(page.locator('.entity.located h2')).toBeFocused()
})

test('compact settings retain the category chooser and navigate existing anchors', async ({ page }) => {
  await desktop(page,'en','dark')
  await page.setViewportSize({width:640,height:600})
  await page.goto('/#/settings#version')
  const chooser=page.getByRole('combobox',{name:'Settings category'})
  await expect(chooser).toBeInViewport({ratio:1})
  await expect(page.getByRole('heading',{name:'About',exact:true})).toBeVisible()
  await expect(page.getByRole('button',{name:'Check for updates'})).toBeVisible()
  await expect(page.getByRole('switch',{name:'Liquid Glass'})).toHaveCount(0)
  await chooser.press('Enter')
  await page.getByRole('option',{name:'General',exact:true}).click()
  await expect(page).toHaveURL(/#\/settings#general$/)
  await expect(chooser).toBeInViewport({ratio:1})
  await expect(page.getByRole('radiogroup',{name:'Language'})).toBeVisible()
  await page.goto('/#/settings#extensions')
  await expect(page.locator('#extensions').getByRole('link',{name:'Extension Center'})).toBeInViewport()
  await expect(chooser).toBeInViewport({ratio:1})
  await page.goto('/#/settings#paths')
  await expect(page.locator('#paths')).toBeVisible()
  await expect(page.getByRole('heading',{name:'Collection and data'})).toBeVisible()
  expect(await page.locator('main').evaluate(el=>el.scrollWidth-el.clientWidth)).toBe(0)
})

test('built-in news gallery requires explicit digest-bound review and restores its detail after closing', async ({page})=>{
  await desktop(page,'en','light','main',false,false,true)
  await page.setViewportSize({width:800,height:600})
  await page.goto('/#/extensionCenter')
  const card=page.locator('[id="extension-agentdeck.news"]')
  const calls=()=>page.evaluate(()=>JSON.parse(sessionStorage.getItem('fixture.newsCalls')||'[]') as {action:unknown,version:string}[])
  await expect(page.locator('.extension-card')).toHaveCount(2)
  await expect(card.locator('img')).toBeVisible()
  await expect(card).toContainText('Sample data')
  await card.click()
  await expect(page.getByRole('button',{name:'Enable…'})).toBeVisible()
  await expect(page.getByText('api.zhihu.com',{exact:false})).toBeVisible()
  await page.getByRole('button',{name:'Enable…'}).click()
  await expect(page.locator('fieldset')).toContainText('Existing data is kept.')
  await page.getByRole('button',{name:'Cancel'}).click()
  expect((await calls()).map(call=>call.action)).toEqual(['Status'])
  await page.getByRole('button',{name:'Enable…'}).click()
  await page.getByRole('button',{name:'Enable and open'}).click()
  await expect(page).toHaveURL(/extensionPanel\?panel=agentdeck.news&returnEntry=agentdeck.news/)
  await expect.poll(async()=> (await calls()).some(call=>call.version==='news-fixture-digest'&&typeof call.action==='object'&&call.action!==null&&'Open' in call.action)).toBe(true)
  expect((await calls()).filter(call=>call.action==='Grant')).toEqual([{action:'Grant',version:'news-fixture-digest'}])
  await expect(page.locator('nav a[aria-label="News"]')).toHaveAttribute('aria-current','page')
  await page.locator('.panel-host header a').click()
  await expect(page).toHaveURL(/extensionCenter\?entry=agentdeck.news/)
  await expect.poll(async()=> (await calls()).some(call=>call.action==='Close'&&call.version==='news-fixture-digest')).toBe(true)
  await expect(card).toBeFocused()
  await page.getByRole('button',{name:'Unpin',exact:true}).click()
  await expect(page.locator('nav a[aria-label="News"]')).toHaveCount(0)
  await page.getByRole('button',{name:'Disable',exact:true}).click()
  await expect(page.getByRole('button',{name:'Enable…'})).toBeVisible()
  expect((await calls()).filter(call=>call.action==='Revoke')).toEqual([{action:'Revoke',version:'news-fixture-digest'}])
  await page.getByRole('link',{name:'Back to Extension Center'}).click()
  await expect(page.locator('.extension-card')).toHaveCount(2)
  await expect(card).toBeFocused()
  await expect(page.getByRole('button',{name:/install|download/i})).toHaveCount(0)
})
