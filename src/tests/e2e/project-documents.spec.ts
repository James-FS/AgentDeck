import { expect, test, type Page } from '@playwright/test'
import type { DesktopState_Serialize, ProjectDocument, UsageGroup_Serialize } from '../../generated/bindings'

async function fixture(page: Page, theme = 'light', material = 'plain', language = 'en') {
  await page.addInitScript(({ theme, material, language }) => {
    localStorage.setItem('ui.theme', theme)
    localStorage.setItem('ui.material', material)
    localStorage.setItem('ui.language', language)
    type RecordRow = ProjectDocument
    const document: RecordRow = {
      id: 'doc:design', path: 'docs/architecture-and-acceptance-with-a-long-file-name.md', external: false, target:'D:\\isolated\\Workspace\\docs\\architecture-and-acceptance-with-a-long-file-name.md',
      properties: { alias: 'Design notes', pinned: true, category: 'Design', position: 0 }, status: 'Available',
    }
    let documents = [document]
    let nextSelection = 0
    const template = { id: 'template:1', title: 'General conventions', category: 'General', version: 'v1' }
    const instance = { id: 'codex:demo', client: 'Codex', root: 'D:\\isolated\\codex', name: 'Demo Codex', discovery: 'Manual', capabilities: [] }
    const now = Date.now()
    const summary = {
      bucket: '["codex","fixture-session"]', models: ['test-model'], start_ms: now - 5000, end_ms: now,
      instance_id: instance.id, account_id: null, project_id: 'D:\\isolated\\Workspace', requests: 4,
      input_uncached: 0, output_total: 540, cache_read: 0, cache_write: null, reasoning: null,
      measured_tps: 60, estimated_tps: 30, unavailable: 1, avg_ttft_ms: 1500, avg_request_ms: 4333.33,
      measured_samples: 2, estimated_samples: 1, ttft_samples: 2, duration_samples: 3,
      cache_samples: 0, cache_hits: null, cache_input: null, complete_tokens: 4,
      turn_samples:0, turn_ttft_samples:0, avg_turn_ms:null, avg_turn_ttft_ms:null, turn_tps:null,
    } satisfies UsageGroup_Serialize
    const historical = { record_key: 'd', occurred_at_ms: now, model: 'test-model', output_tokens: 90,
      effective_ms: null, ttft_ms: null, request_duration_ms: null, speed: null, evidence: 'HistoricalUnknown' }
    Object.assign(window, {
      isTauri: true,
      __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener() {} },
      __TAURI_INTERNALS__: {
        metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
        transformCallback: () => 1,
        invoke: async (command: string, args: Record<string, unknown>) => {
          switch (command) {
            case 'plugin:window|is_maximized': return false
            case 'list_projects': return [{ id: 'project:demo', root: 'D:\\isolated\\Workspace', name: 'Workspace', proof: 'Registered' }]
            case 'list_agents': return [instance]
            case 'list_sessions': return [summary]
            case 'get_session': return summary
            case 'list_session_performance': return { summary, records: [historical, {
              ...historical, record_key: 'c', output_tokens: 150, effective_ms: 5000, request_duration_ms: 5000,
              speed: 30, evidence: 'RequestDuration',
            }], next: null }
            case 'get_recent_performance': return { instance_id: instance.id, session_key: summary.bucket, record: historical }
            case 'inspect_instructions': return {
              client: 'Codex', directory: 'D:\\isolated\\Workspace', resolved_project_root: null, scanned_at_ms: 1767000000000,
              byte_limit: 32768, limit_source: null, notes: ['CodexRuntime'], references: [],
              candidates: [{ id: 'candidate', path: 'D:\\isolated\\Workspace\\AGENTS.md', scope: 'Project', state: 'Selected', bytes: 24, included_bytes: 24, duplicate_of: null }],
            }
            case 'list_instruction_templates': return [template]
            case 'get_instruction_template': return { summary: template, body: '# Local template' }
            case 'compose_instruction_templates': return { parts: [{ id: template.id, version: template.version }], text: '# Local template' }
            case 'list_inventory': return { items: [{ binding_id: 'fixture:skill', target: 'D:\\isolated\\codex\\skills\\demo', scope: 'User', definition: { Skill: { name: 'Demo skill' } } }], next: null }
            case 'preview_agent_profile': return { resources: [{ binding_id: 'fixture:skill', path: 'D:\\isolated\\codex\\skills\\demo', name: 'Demo skill', global: true, state: 'WouldChange' }], template: null }
            case 'list_project_documents': return documents
            case 'count_project_documents': return documents.length
            case 'choose_project_documents':
              if (++nextSelection === 1) return null
              return { token: 'selection', documents: [{ path: 'D:\\isolated\\reference.md', external: true }] }
            case 'confirm_project_documents':
              documents = [...documents, { ...document, id: 'doc:external', path: 'D:\\isolated\\reference.md', external: true, target:'D:\\isolated\\reference.md',
                properties: (args.properties as RecordRow['properties'][])[0] }]
              return ['doc:external']
            case 'unbind_project_document':
              documents = documents.filter(row => row.id !== args.id)
              return null
            case 'read_instruction':
            case 'read_project_document': return {
              path: 'D:\\isolated\\Workspace\\docs\\design.md', bytes: 210, version: 'a'.repeat(64),
              editable: command === 'read_project_document', template_tracking: null,
              text: '# Local design\n\n**Only local content**\n\n- First\n- Second\n\n[Reference](https://example.test/ref)\n\n![remote image](https://example.test/img)\n\n<img src="https://example.test/raw" onerror="window.xss=true">',
            }
            case 'get_desktop_state': return {
              extensions:[], collection_paused:false, autostart_enabled:false,autostart_supported:true,autostart_error:null,
              tray_ready:true,tray_reason:null,version:'0.1.0',app_data_dir:'D:\\isolated\\AgentDeck',
              watcher_sources:[instance.root],watcher_error:null,refresh_error:null,scan_failure:null,
              usage_failed:false,library_error:null,last_scan_at:null,last_usage_refresh_at:null,
            } satisfies DesktopState_Serialize
            default: return command.startsWith('plugin:event|') ? 1 : null
          }
        },
      },
    })
  }, { theme, material, language })
}

test('binds a selected external file, previews inert Markdown, and unbinds only that entry', async ({ page }) => {
  const requests: string[] = [], errors: string[] = []
  page.on('pageerror',error=>errors.push(error.message))
  await page.route('https://example.test/**', route => { requests.push(route.request().url()); return route.abort() })
  await fixture(page)
  await page.goto('/#/projects')
  await page.getByRole('link', { name: 'Open workspace · Workspace', exact:true }).click()
  await expect(page).toHaveURL(/#\/projects\?workspace=project:demo$/)
  await expect(page.getByRole('link', { name: 'Skills', exact: true }).and(page.locator('.workspace-overview a'))).toHaveAttribute('href', /workspace=project:demo&tab=skills/)
  await expect(page.locator('.workspace-overview a[href*="tab=mcp"]')).toHaveAttribute('href', /workspace=project:demo&tab=mcp/)
  await expect(page.getByRole('navigation', { name: 'Project workspace' }).getByRole('link', { name: 'Sessions' })).toHaveAttribute('href', /project=D:/)
  await page.getByRole('navigation', { name: 'Project workspace' }).getByRole('link', { name: 'Documents', exact: true }).click()
  await page.getByRole('button', { name: 'Design notes' }).click()
  await expect(page.locator('.markdown-preview')).toContainText('Only local content')
  await expect(page.locator('.markdown-preview a, .markdown-preview img, .markdown-preview script')).toHaveCount(0)
  await expect(page.locator('.markdown-preview')).toContainText('<img src=')
  expect(requests).toEqual([])
  await page.getByRole('button', { name: 'View source' }).click()
  await expect(page.locator('.document-source')).toContainText('**Only local content**')
  await page.getByRole('button', { name: 'Bind documents' }).click()
  await expect(page.getByRole('button', { name: 'Confirm binding' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Bind documents' }).click()
  await page.getByLabel('Display name').fill('External reference')
  await page.getByRole('button', { name: 'Confirm binding' }).click()
  await expect(page.getByRole('button', { name: /External reference/ })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Unbind', exact: true }).click()
  await page.getByRole('button', { name: 'Confirm unbinding' }).click()
  await expect(page.getByRole('button', { name: /External reference/ })).toHaveCount(0)
  await page.getByRole('link', { name: 'Back to projects' }).click()
  const menu = page.locator('.project-menu summary')
  await expect(page.getByRole('button', { name: 'Unregister', exact: true })).toHaveCount(0)
  await menu.press('Enter')
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Unregister', exact: true })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(menu).toBeFocused()
  await menu.click()
  await page.getByRole('button', { name: 'Unregister', exact: true }).click()
  await expect(page.getByText('Also removes 1 document bindings.', { exact: false })).toBeVisible()
  await expect(page.locator('.remove code')).toHaveText('D:\\isolated\\Workspace')
  await expect(page.locator('.remove .cancel')).toBeFocused()
  await page.locator('.remove .cancel').click()
  await expect(menu).toBeFocused()
  await expect(page.locator('.remove')).toHaveCount(0)
  expect(errors).toEqual([])
})

test('shows instruction bytes, template composition and read-only profile impact', async ({ page }, info) => {
  const errors:string[]=[];page.on('pageerror',error=>errors.push(error.message))
  await fixture(page, 'dark', 'glass')
  await page.goto('/#/projects?workspace=project:demo&tab=instructions')
  await expect(page.getByRole('combobox', { name: 'Instance', exact: true })).toHaveAttribute('data-value', 'codex:demo')
  await expect(page.getByRole('button', { name: /AGENTS.md/ })).toBeVisible()
  await page.getByRole('button', { name: 'Inspect files' }).click()
  await page.getByText('Estimated context overhead').click()
  await expect(page.getByText('Known startup candidates · 24 bytes')).toBeVisible()
  await page.getByRole('button', { name: /AGENTS.md/ }).click()
  await expect(page.locator('.markdown-preview')).toContainText('Only local content')
  await page.screenshot({ path: info.outputPath('instructions.png'), fullPage: true })
  await page.getByRole('link', { name: 'Documents', exact: true }).click()
  await expect(page).toHaveURL(/#\/projects\?workspace=project:demo&tab=documents$/)
  await page.getByRole('button', { name: 'Design notes' }).click()
  await page.getByRole('button', { name: 'View source' }).click()
  await page.getByRole('button', { name: 'Edit document' }).click()
  await page.getByRole('button', { name: 'Compose template' }).click()
  await page.getByRole('combobox', { name: 'Choose a fragment' }).click()
  await page.getByRole('option', { name: 'General conventions', exact: true }).click()
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('button', { name: 'Preview composition' }).click()
  await page.getByLabel('Track template and file versions').check()
  await page.getByRole('button', { name: 'Add to draft' }).click()
  await expect(page.locator('textarea')).toHaveValue(/# Local template/)
  await page.screenshot({ path: info.outputPath('template-draft.png'), fullPage: true })
  page.once('dialog', async dialog => dialog.dismiss())
  await page.getByRole('link', { name: 'Configuration profile' }).click()
  await expect(page.locator('textarea')).toHaveValue(/# Local template/)
  page.once('dialog', async dialog => dialog.accept())
  await page.getByRole('link', { name: 'Configuration profile' }).click()
  await page.getByRole('combobox', { name: 'Instance', exact: true }).click()
  await page.getByRole('option', { name: /Codex/ }).click()
  await page.getByRole('button', { name: 'Find resources' }).click()
  await page.getByRole('combobox', { name: 'Resource entry', exact: true }).click()
  await page.getByRole('option', { name: /Demo skill/ }).click()
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('button', { name: 'Preview impact' }).click()
  await expect(page.getByText('Would change', { exact: true })).toBeVisible()
  await expect(page.getByText(/affect its other projects/)).toBeVisible()
  await page.screenshot({ path: info.outputPath('profile.png'), fullPage: true })
  expect(errors).toEqual([])
})

test('explains session coverage and missing timing from indexed usage', async ({ page }, info) => {
  await fixture(page)
  await page.goto('/#/sessions')
  await page.getByRole('button', { name: /fixture-session/ }).click()
  await page.getByRole('button', { name: 'Performance', exact: true }).click()
  await expect(page.getByText('50% · 2 / 4')).toBeVisible()
  await expect(page.getByRole('table', { name: '' }).last().getByText('Historical record lacks timing evidence')).toBeVisible()
  await expect(page.getByText('Latest usage record · Codex')).toBeVisible()
  await page.locator('.performance-records').scrollIntoViewIfNeeded()
  await page.screenshot({ path: info.outputPath('session-performance.png'), fullPage: true })
})

const appearances = [
  ['light', 'plain', 'zh', 1280, 800, 1],
  ['dark', 'plain', 'en', 1440, 900, 1],
  ['light', 'glass', 'en', 1920, 1080, 1],
  ['dark', 'glass', 'zh', 960, 800, 1],
  ['light', 'plain', 'en', 961, 800, 1],
  ['dark', 'plain', 'zh', 800, 600, 1],
  ['light', 'glass', 'zh', 800, 600, 1.5],
  ['dark', 'glass', 'en', 1280, 800, 1.5],
] as const

for (const [theme, material, language, width, height, deviceScaleFactor] of appearances) {
  test(`project documents ${theme} ${material} ${language} ${width} DPR ${deviceScaleFactor}`, async ({ browser }, info) => {
    const context = await browser.newContext({ viewport: { width, height }, deviceScaleFactor })
    try {
      const page = await context.newPage()
      await fixture(page, theme, material, language)
      await page.goto('/#/projects?workspace=project:demo&tab=documents')
      await page.getByRole('button', { name: /Design notes/ }).focus()
      await page.keyboard.press('Enter')
      await expect(page.locator('.markdown-preview')).toContainText('Only local content')
      expect(await page.locator('main').evaluate(main => main.scrollWidth <= main.clientWidth)).toBe(true)
      await page.screenshot({ path: info.outputPath('project-documents.png'), fullPage: true })
    } finally {
      await context.close()
    }
  })
}
