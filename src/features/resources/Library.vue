<script setup lang="ts">
import { RefreshCw } from 'lucide-vue-next'
import SearchField from '../../shared/SearchField.vue'
import DeckSelect from '../../shared/DeckSelect.vue'
import ClientIcon from '../../shared/ClientIcon.vue'
import { clientOf, distinctPathLabels, instanceLabel, skillTargetLabels } from '../../shared/display'
import ChooseDirectory from "../../shared/ChooseDirectory.vue"
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { savedText, usePreferences } from '../../app/preferences'
import { protectDraft, useDesktop } from '../../app/desktop'
import { libraryError, operationError, templateError } from '../../app/translations'
import {
  commands, type Agent, type Project, type LocalImport_Serialize, type ConflictMode, type HealthIssue, type Library, type LibraryError,
  type LinkConflict, type RepairAction, type Scope, type BatchItemResult_Serialize, type BatchDetail_Serialize,
  type Client, type Detail_Serialize, type FileDelta, type GithubCandidate_Deserialize, type GithubSource,
  type ImportPreview, type UpdatePreview, type TemplateTransport, type TemplatePreview_Serialize, type McpTemplate_Serialize,
  type PluginCapabilities, type NativeAction, type NativePlan_Serialize, type NativeResult_Serialize, type NativeTarget_Serialize,
  type Distribution, type RemovalPreview, type ToggleRequest,
} from '../../generated/bindings'
import SplitView from '../../shared/SplitView.vue'

const emit = defineEmits<{ registered:[agents:Agent[]] }>()
const props = defineProps<{ agents: Agent[]; target?: string; distribution?: string; addTask?: 'copy'|'create' }>()
const state = useDesktop()
const ui = usePreferences()
const t = computed(() => ui.t.libraryUi)
const words = computed(() => ui.t.resourceUi)
const desktop = isTauri()
const snapshot = ref<Library>()
const keyword = ref('')
const listed = computed(() => {
  const match = keyword.value.trim().toLowerCase()
  return snapshot.value?.items.filter(row => row.name.toLowerCase().includes(match))
})
const distributionCounts = computed(() => {
  const counts = new Map<string, number>()
  for (const row of snapshot.value!.distributions) {
    counts.set(row.library_item_id, (counts.get(row.library_item_id) ?? 0) + 1)
  }
  return counts
})
const selected = savedText('library.selected')
const item = computed(() => listed.value?.find(value => value.id === selected.value) ?? listed.value?.[0])
const distributions = computed(() => snapshot.value?.distributions.filter(d => d.library_item_id === item.value?.id) ?? [])
const distributionLabels = computed(() => {
  const paths=distributions.value.map(row=>row.entry_path)
  return item.value?.kind === 'Skill' ? skillTargetLabels(paths,item.value.name) : distinctPathLabels(paths)
})
const root = ref('')
const path = ref('')
const name = ref('')
const instance = ref('')
const scope = ref<Scope>('User')
const scopeValue = computed({
  get: () => scope.value === 'User' ? 'User' : `project:${scope.value.Project}`,
  set: (value: string) => {
    scope.value = value === 'User' ? 'User' : { Project: value.slice('project:'.length) }
  },
})
const projects = ref<Project[]>([])
const forgetId = ref('')
const projectRoot = computed(() => {
  const value = scope.value
  if (value !== 'User') return projects.value.find(p => p.id === value.Project)?.root
})
async function loadProjects() {
  const result = await commands.listProjects()
  if (result.status === 'error') panelError.value = ui.t[result.error.kind]
  else {
    projects.value = result.data
    scope.value = 'User'
    if (!result.data.length) panelError.value = ui.t.layout.emptyProject
  }
}
async function keepFolder() {
  const result = await commands.registerFolder(path.value.trim())
  if (result.status === 'error') error.value = result.error
  else {
    path.value = ''
    await changed()
  }
}
async function forgetFolder(id:string) {
  const result = await commands.forgetFolder(id)
  if (result.status === 'error') error.value = result.error
  else {
    forgetId.value = ''
    await changed()
  }
}
async function copyFolder(id:string) {
  const result = await commands.copyFolder(id)
  if (result.status === 'error') error.value = result.error
  else {
    openPanel('source')
    await changed(result.data.id)
  }
}
const candidate = ref<LocalImport_Serialize>()
const registerHint = ref(false)
const registerClient = ref<Client>('Codex')
watch(path, () => {
  candidate.value = undefined
  registerHint.value = false
  dropError.value = undefined
}, { flush:'sync' })
async function inspect() {
  const result = await commands.inspectImport(path.value.trim())
  if (result.status === 'error') error.value = result.error
  else candidate.value = result.data
}
async function registerHere(root: string) {
  const result = await commands.registerAgent(registerClient.value,root)
  if (result.status === 'error') panelError.value = ui.t[result.error.kind] + ' · ' + result.error.context
  else {
    emit('registered',result.data)
    path.value = ''
    notice.value = 'success'
    state.summary++
  }
}
const dropError = ref<'dragFailed' | 'invalidDrop'>()
const error = ref<LibraryError>()
const notice = ref<'success' | 'alreadyLinked'>()
const health = ref<HealthIssue[]>()
const busy = ref(false)

type Target = { itemId: string; instanceId: string; scope: Scope }
type Pending = { kind: 'replace'; target: Target; conflict: Exclude<LinkConflict, 'UnrelatedOrOtherManaged'> }
  | { kind: 'remove'; id: string; path: string }
  | { kind: 'removeMcp'; id: string; plan: RemovalPreview }
  | { kind: 'delete'; id: string; name: string; count: number }
  | { kind: 'repair'; id: string; action: RepairAction }
const pending = ref<Pending>()
const healthRows = computed(() => health.value?.map(issue => {
  const type = Object.keys(issue)[0] as keyof HealthIssue
  const id = issue[type]!
  const distribution = snapshot.value?.distributions.find(value => value.id === id)
  return { type, id, distribution }
}))

let active = true
let stopDrop: (() => void) | undefined
onMounted(async () => {
  if (!desktop) return
  try {
    const unlisten = await getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (!active || payload.type !== 'drop' || busy.value || pending.value) return
      registerHint.value = false
      if (payload.paths.length !== 1 || !/^(?:[a-z]:[\\/]|\\\\|\/)/i.test(payload.paths[0])) {
        dropError.value = 'invalidDrop'
        return
      }
      dropError.value = undefined
      path.value = payload.paths[0]
      void run(inspect)
    })
    if (active) stopDrop = unlisten
    else unlisten()
  } catch {
    if (active) dropError.value = 'dragFailed'
  }
})
onBeforeUnmount(() => {
  active = false
  stopDrop?.()
})

async function run(action: () => Promise<void>) {
  busy.value = true
  error.value = undefined
  notice.value = undefined
  panelError.value = ''
  operationId.value = ''
  try {
    await action()
  } finally {
    if (active) busy.value = false
  }
}

let listRevision = 0
async function load(preferred = selected.value) {
  const request = ++listRevision
  const result = await commands.listLibrary()
  if (!active || request !== listRevision) return
  if (result.status === 'error') {
    snapshot.value = undefined
    error.value = result.error
    return
  }
  snapshot.value = result.data
  selected.value = result.data.items.some(value => value.id === preferred) ? preferred : (result.data.items[0]?.id ?? '')
}

async function updateRoot() {
  const result = await commands.registerLibraryRoot(root.value.trim())
  if (!active) return
  if (result.status === 'error') error.value = result.error
  else {
    root.value = ''
    await changed()
  }
}

async function add(kind: 'copy' | 'create') {
  const result = await (kind === 'copy' ? commands.importResource(path.value.trim()) : commands.createLibrarySkill(name.value.trim()))
  if (!active) return
  if (result.status === 'error') error.value = result.error
  else {
    if (kind === 'copy') path.value = ''
    else name.value = ''
    await changed(result.data.id)
  }
}

async function changed(preferred = selected.value, status: 'success' | 'alreadyLinked' = 'success') {
  if (preferred !== selected.value) keyword.value = ''
  health.value = undefined
  notice.value = status
  await load(preferred)
}

function select(id: string) {
  selected.value = id
  openPanel('source')
  error.value = undefined
  notice.value = undefined
}

async function distribute(target: Target, mode: ConflictMode) {
  const result = await commands.distributeResource(target.itemId, target.instanceId, target.scope, mode)
  if (!active) return
  if (result.status === 'ok') {
    await changed(target.itemId, 'AlreadyLinked' in result.data ? 'alreadyLinked' : 'success')
  } else if (mode === 'Reject' && typeof result.error === 'object'
    && (result.error.Conflict === 'IdenticalCopy' || result.error.Conflict === 'DifferentCopy')) {
    pending.value = { kind: 'replace', target, conflict: result.error.Conflict }
  } else error.value = result.error
}

async function checkHealth() {
  health.value = undefined
  const result = await commands.checkHealth()
  if (!active) return
  if (result.status === 'ok') health.value = result.data
  else error.value = result.error
}

async function requestRemoval({ id, status, entry_path }: Distribution) {
  if (status !== 'Configured') {
    pending.value = { kind: 'remove', id, path:entry_path }
    return
  }
  const result = await commands.previewRemoveMcpDistribution(id)
  if (!active) return
  if (result.status === 'ok') pending.value = { kind: 'removeMcp', id, plan: result.data }
  else panelError.value = templateError(ui.t, result.error)
}

async function commit(action: Pending) {
  pending.value = undefined
  if (action.kind === 'replace') {
    await distribute(action.target, 'BackupAndReplace')
    return
  }
  if (action.kind === 'removeMcp') {
    const result = await commands.removeMcpDistribution(action.id, action.plan.target_token)
    if (!active) return
    if (result.status === 'ok') {
      operationId.value = result.data
      health.value = undefined
      await load(selected.value)
    } else panelError.value = templateError(ui.t, result.error)
    return
  }
  const result = await (action.kind === 'remove' ? commands.removeDistribution(action.id)
    : action.kind === 'delete' ? commands.deleteLibraryItem(action.id)
    : commands.repairDistribution(action.id, action.action))
  if (!active) return
  if (result.status === 'error') error.value = result.error
  else {
    await changed()
    if (active && action.kind === 'repair' && !error.value) await checkHealth()
  }
}

function pendingText(action: Pending) {
  if (action.kind === 'replace') return t.value.conflicts[action.conflict] + ' ' + t.value.acceptImpact
  if (action.kind === 'remove') return t.value.removeImpact
  if (action.kind === 'removeMcp') return v.value.mcpRemoveImpact(action.plan.server_name)
  if (action.kind === 'delete') return t.value.deleteImpact + ' ' + t.value.count(action.count)
  return action.action === 'Recreate' ? t.value.recreateImpact : t.value.forgetImpact
}

function pendingLabel(action: Pending) {
  if (action.kind === 'replace') return t.value.acceptCopy
  if (action.kind === 'remove' || action.kind === 'removeMcp') return t.value.remove
  if (action.kind === 'delete') return t.value.delete
  return action.action === 'Recreate' ? t.value.recreate : t.value.forget
}

type Panel = 'source' | 'batch' | 'github' | 'template' | 'capabilities'
const panel = ref<Panel>('source')
const v = computed(() => ui.t.libraryNext)
const operationId = ref('')
const panelError = ref('')
const clients: Client[] = ['Codex', 'ClaudeCode', 'DeepSeekHarness']
const clientNames = computed(() => ({
  Codex: ui.t.clientCodex, ClaudeCode: ui.t.clientClaudeCode, DeepSeekHarness: ui.t.clientDeepSeekHarness,
}))
function openPanel(next: Panel) {
  plan.value = undefined
  undoId.value = undefined
  nativePlan.value = undefined
  nativeResult.value = undefined
  panel.value = next
  panelError.value = ''
  operationId.value = ''
  error.value = undefined
  notice.value = undefined
}

const checkedManaged = ref<string[]>([])
const checkedNative = ref<string[]>([])
const checkedBindings = ref<string[]>([])
const nativeDetails = ref<Detail_Serialize[]>([])
const nativeNext = ref<number | null>(null)
const batch = ref<BatchItemResult_Serialize[]>()
const batchBindings = computed(() => nativeDetails.value.flatMap(detail => detail.bindings))
async function loadNative(offset = 0) {
  const result = await commands.listResources({ keyword: '', favorite: false, authored: false, offset })
  if (!active) return
  if (result.status === 'error') {
    panelError.value = ui.t[result.error.kind] + ' · ' + result.error.context
    return
  }
  const details = await Promise.all(result.data.items.flatMap(group => group.ids).map(id => commands.getResource(id)))
  if (!active) return
  nativeNext.value = result.data.next
  nativeDetails.value = []
  for (const detail of details) {
    if (detail.status === 'ok') nativeDetails.value.push(detail.data)
    else panelError.value = ui.t[detail.error.kind] + ' · ' + detail.error.context
  }
}
type BatchAction = 'distribute' | 'authored' | 'import' | 'enable' | 'disable'
const plan = ref<BatchAction>()
const confirmation = ref<HTMLElement>()
watch(confirmation, element => element?.focus())
const removalButtons = new Map<string, HTMLButtonElement>()
function rememberRemovalButton(id:string, element:unknown) {
  if (element instanceof HTMLButtonElement) removalButtons.set(id, element)
  else removalButtons.delete(id)
}
async function cancelPending() {
  const action = pending.value
  pending.value = undefined
  if (action?.kind === 'remove' || action?.kind === 'removeMcp') {
    await nextTick()
    removalButtons.get(action.id)?.focus()
  }
}
const undoId = ref<number>()
const undone = ref<number[]>([])
const batchTargets = computed(() => {
  if (plan.value === 'distribute') return checkedManaged.value.map(id => {
    const name = snapshot.value?.items.find(item => item.id === id)?.name ?? id
    return name + ' → ' + (projectRoot.value ? projectRoot.value + ' · ' : '') + (props.agents.find(a => a.id === instance.value)?.root ?? instance.value)
  })
  if (plan.value === 'authored') return checkedNative.value.map(id =>
    nativeDetails.value.find(d => d.summary.id === id)?.summary.path ?? id)
  return checkedBindings.value.map(id => batchBindings.value.find(b => b.id === id)?.target ?? id)
})
function linkedPath(id:string) {
  return snapshot.value?.distributions.find(d => d.id === id)?.entry_path
}
function undoImpact(detail:BatchDetail_Serialize) {
  if (detail === 'Authored') return ui.t.undoAuthored
  if (detail === 'Unchanged') return ui.t.unchanged
  if (detail.Imported) return ui.t.undoCopy
  return detail.Operation ? ui.t.undoToggle : t.value.removeImpact
}
async function undoItem(outcome:BatchItemResult_Serialize,index:number) {
  undoId.value = undefined
  const detail = outcome.detail
  if (detail === 'Unchanged') return
  if (detail === 'Authored') {
    const result = await commands.batchSetAuthored([outcome.target_id],false)
    if (result.status === 'error') { error.value = result.error; return }
    const row = result.data[0]
    if (row.status !== 'Succeeded') { panelError.value = batchDetail(row.detail); return }
  } else if (detail.Operation) {
    const preview = await commands.previewRestore(detail.Operation)
    if (preview.status === 'error') { panelError.value = operationError(ui.t,preview.error); return }
    if (preview.data.external_change) { panelError.value = ui.t.historyExternal; return }
    let token = preview.data.current_version
    if (token === null) {
      const meta = await commands.configConcurrencyToken(detail.Operation)
      if (meta.status === 'error') { panelError.value = operationError(ui.t,meta.error); return }
      token = meta.data
    }
    const result = await commands.restoreBackup(detail.Operation,token,false)
    if (result.status === 'error') { panelError.value = operationError(ui.t,result.error); return }
    operationId.value = result.data
  } else if (detail.Imported || detail.Distribution) {
    const result = await (detail.Imported ? commands.undoImport(detail.Imported) : commands.removeDistribution(detail.Distribution!))
    if (result.status === 'error') { error.value = result.error; return }
    health.value = undefined
  } else return
  undone.value.push(index)
  state.summary++
  if (detail === 'Authored' || detail.Operation) await loadNative()
  else await load()
}
const togglePreview = ref<{ toggles:ToggleRequest[]; failed:BatchItemResult_Serialize[] }>({toggles:[],failed:[]})
async function previewToggle(action:'enable'|'disable') {
  const failed: BatchItemResult_Serialize[] = []
  const toggles: ToggleRequest[] = []
  const versions = await Promise.all(checkedBindings.value.map(async id => ({
    id, result: await commands.bindingVersion(id),
  })))
  if (!active) return
  for (const { id, result } of versions) {
    if (result.status === 'ok') toggles.push({ binding_id: id, expected_version: result.data, enabled: action === 'enable' })
    else failed.push({ target_id: id, status: 'Failed', detail: { WriteError: result.error } })
  }
  togglePreview.value = { toggles, failed }
  plan.value = action
}
async function batchAction(action: BatchAction) {
  plan.value = undefined
  undone.value = []
  undoId.value = undefined
  batch.value = undefined
  const { toggles, failed } = action === 'enable' || action === 'disable' ? togglePreview.value : { toggles:[], failed:[] }
  togglePreview.value = { toggles:[], failed:[] }
  if ((action === 'enable' || action === 'disable') && !toggles.length) {
    batch.value = failed
    return
  }
  const result = await (action === 'distribute' ? commands.batchDistribute(checkedManaged.value.map(id => ({
    library_item_id: id, instance_id: instance.value, scope: scope.value, conflict_mode: 'Reject',
  }))) : action === 'authored' ? commands.batchSetAuthored(checkedNative.value, true)
    : action === 'import' ? commands.batchImportNative(checkedBindings.value)
      : commands.batchSetBindingEnabled(toggles))
  if (!active) return
  batch.value = result.status === 'ok' ? [...failed, ...result.data] : failed
  if (result.status === 'error') error.value = result.error
  else if (action === 'distribute' || action === 'import') await load()
  else if (action === 'enable' || action === 'disable') {
    await loadNative()
    state.summary++
  }
}
function batchDetail(detail: BatchDetail_Serialize) {
  const labels = v.value.details
  if (detail === 'Unchanged') return ui.t.unchanged
  if (detail === 'Authored') return labels.Authored
  if (detail.LibraryError) return libraryError(ui.t, detail.LibraryError)
  if (detail.WriteError) return operationError(ui.t, detail.WriteError)
  if (detail.Operation) return labels.Operation + ' · ' + detail.Operation
  if (detail.Imported) return labels.Imported + ' · ' + detail.Imported
  if (detail.Distribution) return labels.Distribution + ' · ' + detail.Distribution
  return labels.AlreadyLinked + ' · ' + detail.AlreadyLinked
}

type GithubOrigin = GithubSource & { transport: 'LocalSnapshot' | 'GithubHttps' }
function githubOrigin(origin: string): GithubOrigin | undefined {
  if (!origin.startsWith('{')) return
  const value: GithubOrigin = JSON.parse(origin)
  return value
}
function originLabel(origin: string) {
  const github = githubOrigin(origin)
  return github ? [github.repo, github.subpath, github.commit,
    github.transport === 'GithubHttps' ? v.value.githubOnline : v.value.githubOffline].filter(Boolean).join(' · ')
    : (t.value.origins[origin] ?? origin)
}
const repo = ref('')
const subpath = ref('')
const commitSha = ref('')
const localSnapshot = ref('')
const updateId = ref('')
type GithubPlan =
  | { kind: 'import'; candidate: GithubCandidate_Deserialize; preview: ImportPreview }
  | { kind: 'update'; candidate: GithubCandidate_Deserialize; preview: UpdatePreview }
const githubPlan = ref<GithubPlan>()
watch([repo, subpath, commitSha, localSnapshot], () => { githubPlan.value = undefined })
function openGithub(next?: { id: string; origin: string }) {
  openPanel('github')
  const origin = next ? githubOrigin(next.origin) : undefined
  updateId.value = next?.id ?? ''
  repo.value = origin?.repo ?? ''
  subpath.value = origin?.subpath ?? ''
  commitSha.value = ''
  localSnapshot.value = ''
  githubPlan.value = undefined
}
async function previewGithub() {
  githubPlan.value = undefined
  const candidate: GithubCandidate_Deserialize = {
    source: { repo: repo.value.trim(), subpath: subpath.value.trim(), commit: commitSha.value.trim() },
    snapshot: localSnapshot.value.trim() || null,
  }
  if (updateId.value) {
    const result = await commands.previewLibraryUpdate(updateId.value, candidate)
    if (!active) return
    if (result.status === 'ok') githubPlan.value = { kind: 'update', candidate: { ...candidate, source: result.data.target }, preview: result.data }
    else error.value = result.error
  } else {
    const result = await commands.previewGithubImport(candidate)
    if (!active) return
    if (result.status === 'ok') githubPlan.value = { kind: 'import', candidate: { ...candidate, source: result.data.source }, preview: result.data }
    else error.value = result.error
  }
}
async function applyGithub(plan: GithubPlan) {
  githubPlan.value = undefined
  if (plan.kind === 'import') {
    const result = await commands.importGithubCandidate(plan.candidate, plan.preview.version)
    if (!active) return
    if (result.status === 'error') error.value = result.error
    else {
      openPanel('source')
      await changed(result.data.id)
    }
  } else {
    const result = await commands.applyLibraryUpdate(plan.candidate, plan.preview, true)
    if (!active) return
    if (result.status === 'error') error.value = result.error
    else {
      openPanel('source')
      operationId.value = result.data
      await changed(plan.preview.item_id)
    }
  }
}
function deltaText(delta: FileDelta) {
  if (delta.Added !== undefined) return ui.t.compareAdded + ' · ' + delta.Added
  if (delta.Removed !== undefined) return ui.t.compareRemoved + ' · ' + delta.Removed
  return ui.t.libraryNext.nativeUpdate + ' · ' + delta.Modified
}

const templateId = ref('')
const templateVersion = ref<string | null>(null)
const templateDraft = reactive({ transport: 'Stdio' as TemplateTransport, command: '', cwd: '', url: '', args: '', env: '', headers: '' })
const templateTarget = ref('')
const templatePlan = ref<TemplatePreview_Serialize>()
watch(templateTarget, () => { templatePlan.value = undefined })
const templateReady = ref(true)
const templateDirty = ref(false)
function editDraft() {
  templatePlan.value = undefined
  templateDirty.value = true
}
function loadTemplateForm(template: McpTemplate_Serialize) {
  Object.assign(templateDraft, {
    transport: template.transport, command: template.command ?? '', cwd: template.cwd ?? '', url: template.url ?? '',
    args: template.args.join('\n'), env: template.required_env.join('\n'), headers: template.required_headers.join('\n'),
  })
}
async function openTemplate(existing?: { id: string; version: string }) {
  openPanel('template')
  templateId.value = ''
  templateVersion.value = null
  templatePlan.value = undefined
  templateTarget.value = ''
  templateDirty.value = false
  templateReady.value = !existing
  loadTemplateForm({ transport: 'Stdio', command: null, cwd: null, url: null, args: [], required_env: [], required_headers: [] })
  if (!existing) return
  const result = await commands.getMcpTemplate(existing.id)
  if (!active) return
  if (result.status === 'error') error.value = result.error
  else {
    templateId.value = existing.id
    templateVersion.value = existing.version
    templateReady.value = true
    loadTemplateForm(result.data)
  }
}
function entries(text: string) {
  return text.split('\n').map(line => line.trim()).filter(Boolean)
}
async function saveTemplate() {
  templatePlan.value = undefined
  const stdio = templateDraft.transport === 'Stdio'
  const result = await commands.saveMcpTemplate(templateId.value || null, templateVersion.value, {
    transport: templateDraft.transport, command: stdio ? templateDraft.command.trim() || null : null,
    cwd: stdio ? templateDraft.cwd.trim() || null : null, url: stdio ? null : templateDraft.url.trim() || null,
    args: stdio ? entries(templateDraft.args) : [], required_env: entries(templateDraft.env),
    required_headers: entries(templateDraft.headers),
  })
  if (!active) return
  if (result.status === 'error') error.value = result.error
  else {
    templateId.value = result.data.id
    templateVersion.value = result.data.version
    templateDirty.value = false
    await changed(result.data.id)
  }
}
async function previewTemplate() {
  templatePlan.value = undefined
  const result = await commands.previewMcpTemplateDistribution(templateId.value, templateTarget.value, 'User')
  if (!active) return
  if (result.status === 'ok') templatePlan.value = result.data
  else panelError.value = templateError(ui.t, result.error)
}
async function distributeTemplate(plan: TemplatePreview_Serialize) {
  if (plan.unsupported_fields.length) return
  templatePlan.value = undefined
  const result = await commands.distributeMcpTemplate(
    templateId.value, templateTarget.value, 'User', plan.template_version, plan.target_token, true,
  )
  if (!active) return
  if (result.status === 'ok') {
    operationId.value = result.data
    health.value = undefined
    await load(templateId.value)
  } else panelError.value = templateError(ui.t, result.error)
}

const capabilityClient = ref<Client>('Codex')
const capability = ref<PluginCapabilities>()
const pluginAgents = computed(() => props.agents.filter(a => a.client === capabilityClient.value))
const pluginInstance = ref('')
const nativeExecutable = ref('')
const nativeTargets = ref<NativeTarget_Serialize[]>()
const nativePlan = ref<NativePlan_Serialize>()
const nativeResult = ref<NativeResult_Serialize>()
watch(capabilityClient, () => {
  capability.value = undefined
  pluginInstance.value = ''
  nativeExecutable.value = ''
  nativeTargets.value = undefined
  nativeResult.value = undefined
})
watch([pluginInstance, nativeExecutable], () => { nativePlan.value = undefined })

async function readCapabilities() {
  capability.value = undefined
  const result = await commands.pluginNativeCapabilities(capabilityClient.value)
  if (!active) return
  if (result.status === 'ok') capability.value = result.data
  else error.value = result.error
}

async function loadPluginTargets() {
  nativeTargets.value = undefined
  if (!pluginInstance.value) return
  const result = await commands.listNativePluginTargets(pluginInstance.value)
  if (!active) return
  if (result.status === 'ok') nativeTargets.value = result.data
  else error.value = result.error
}

async function previewNative(target: NativeTarget_Serialize, action: NativeAction) {
  nativeResult.value = undefined
  const result = await commands.previewNativePluginAction({
    instance_id: pluginInstance.value, id: target.id, profile: target.profile, action,
    executable: nativeExecutable.value.trim(),
  })
  if (!active) return
  if (result.status === 'ok') nativePlan.value = result.data
  else error.value = result.error
}

async function applyNative(plan: NativePlan_Serialize) {
  nativePlan.value = undefined
  const result = await commands.applyNativePluginAction(plan, true)
  if (!active) return
  if (result.status === 'ok') {
    nativeResult.value = result.data
    await loadPluginTargets()
    if (active && !error.value && result.data.index_refreshed) await readCapabilities()
  } else error.value = result.error
}

const dirty = computed(() => !!(busy.value || pending.value || plan.value || undoId.value !== undefined || forgetId.value || root.value || path.value || name.value
  || templateDirty.value || templatePlan.value || githubPlan.value || nativePlan.value
  || panel.value === 'github' && (repo.value || subpath.value || commitSha.value || localSnapshot.value)))
protectDraft(() => dirty.value)
const missingTarget = ref(false)
async function loadTarget() {
  await load(props.target || selected.value)
  if (!props.target) { missingTarget.value = false; return }
  missingTarget.value = !snapshot.value?.items.some(item => item.id === props.target)
    || !!props.distribution && !snapshot.value.distributions.some(link => link.id === props.distribution)
  if (!missingTarget.value) {
    openPanel('source')
    await checkHealth()
  }
}
if (desktop) {
  void run(loadTarget)
  let refreshed = state.resources
  watch([() => state.resources, dirty], async () => {
    if (dirty.value || refreshed === state.resources) return
    refreshed = state.resources
    await loadTarget()
  })
}
</script>

<template>
  <template v-if="!desktop">
    <header><h1>{{ t.title }}</h1></header>
    <article><p>{{ t.desktop }}</p></article>
  </template>
  <div v-else class="library-page">
    <header class="library-actions" data-tauri-drag-region="deep">
      <slot/>
      <div :aria-label="v.actions" role="group">
        <button v-if="panel !== 'source'" :disabled="busy || !!pending" @click="openPanel('source')">{{ v.back }}</button>
        <button :aria-pressed="panel === 'batch'" :disabled="busy || !!pending" @click="openPanel('batch')">{{ v.batch }}</button>
        <button :aria-pressed="panel === 'github' && !updateId" :disabled="busy || !!pending" @click="openGithub()">{{ v.github }}</button>
        <button :aria-pressed="panel === 'template' && !templateId" :disabled="busy || !!pending" @click="run(() => openTemplate())">{{ v.templateNew }}</button>
        <button :aria-pressed="panel === 'capabilities'" :disabled="busy || !!pending" @click="openPanel('capabilities')">{{ v.capabilities }}</button>
      </div>
    </header>
    <SplitView>
    <template #list>
      <header>
        <h1>{{ t.title }}</h1>
        <button class="ghost list-refresh" :disabled="busy || !!pending" @click="run(() => load())"><RefreshCw :size="14" aria-hidden="true"/>{{ ui.t.inventoryRefresh }}</button>
      </header>
      <fieldset class="filters library-filters" :disabled="busy || !!pending">
        <SearchField v-model="keyword" class="library-search" :label="words.searchLibrary"/>
        <details><summary>{{ t.root }}</summary>
          <p v-if="snapshot">{{ t.root }} · {{ snapshot.root }}</p>
          <form @submit.prevent="run(updateRoot)">
            <label>{{ t.newRoot }}<input v-model="root" :aria-label="t.newRoot" required></label>
            <ChooseDirectory @selected="root = $event"/>
            <button :disabled="!root.trim()">{{ t.registerRoot }}</button>
          </form>
        </details>
        <details :open="props.addTask === 'copy' || !!path || !!dropError"><summary>{{ ui.t.layout.folder }}</summary>
          <form @submit.prevent="!(registerHint && candidate?.client_root) && run(() => add('copy'))">
            <p>{{ t.dragHint }}</p>
            <label>{{ t.importPath }}<input v-model="path" :aria-label="t.importPath" required @input="registerHint = false"></label>
            <ChooseDirectory @selected="path = $event; run(inspect)"/>
            <p v-if="candidate">{{ candidate.kind }} · {{ path }}</p>
            <p>{{ t.importImpact }}</p>
            <button :disabled="!path.trim() || (registerHint && !!candidate?.client_root)">{{ t.import }}</button>
            <button type="button" :disabled="!path.trim()" @click="registerHint = true; if (!candidate) run(inspect)">{{ t.registerInPlace }}</button>
            <div v-if="registerHint && candidate?.client_root">
              <p>{{ ui.t.registerScope }}</p><code>{{ candidate.client_root }}</code>
              <label>{{ ui.t.clients }}
                <DeckSelect
                  v-model="registerClient"
                  :label="ui.t.clients"
                  :options="clients.map(kind => ({ value: kind, label: ui.t[`client${kind}`] }))"
                />
              </label>
              <button type="button" @click="run(() => registerHere(candidate!.client_root!))">{{ ui.t.confirmRoot }}</button>
              <button type="button" @click="registerHint = false">{{ ui.t.cancel }}</button>
            </div>
            <p v-else-if="registerHint && candidate">{{ t.registerHint }}</p>
            <div v-if="registerHint && candidate">
              <p>{{ ui.t.keepImpact }}</p>
              <button type="button" @click="run(keepFolder)">{{ ui.t.keepFolder }}</button>
            </div>
            <p v-if="dropError" role="alert">{{ t[dropError] }}</p>
          </form>
        </details>
        <details v-if="snapshot && snapshot.folders?.length">
          <summary>{{ ui.t.folders }} · {{ snapshot.folders.length }}</summary>
          <section v-for="folder in snapshot.folders" :key="folder.id" class="folder">
            <p>{{ folder.kind }} · {{ folder.path }}</p>
            <template v-if="forgetId === folder.id">
              <p>{{ ui.t.forgetImpact }}</p>
              <button @click="run(() => forgetFolder(folder.id))">{{ ui.t.confirmUnregister }}</button>
              <button @click="forgetId = ''">{{ ui.t.cancel }}</button>
            </template>
            <template v-else>
              <button @click="run(() => copyFolder(folder.id))">{{ t.import }}</button>
              <button @click="forgetId = folder.id">{{ ui.t.unregister }}</button>
            </template>
          </section>
        </details>
        <details :open="props.addTask === 'create'"><summary>{{ t.create }}</summary>
          <form @submit.prevent="run(() => add('create'))">
            <label>{{ t.name }}<input v-model="name" :aria-label="t.name" required></label>
            <button :disabled="!name.trim()">{{ t.create }}</button>
          </form>
        </details>
      </fieldset>
      <p v-if="busy" class="p-4" role="status">{{ t.loading }}</p>
      <p v-if="snapshot && !snapshot.items.length" class="empty-state">{{ t.empty }}</p>
      <p v-else-if="listed && !listed.length" class="empty-state">{{ ui.t.empty }}</p>
      <button v-for="value in listed" :key="value.id" class="resource catalog-row" :disabled="busy || !!pending"
        :aria-pressed="item?.id === value.id" @click="select(value.id)">
        <strong :title="value.name">{{ value.name }}</strong>
        <span>{{ value.kind === 'Plugin' ? ui.t.inventoryKinds.Plugin
          : value.kind === 'Mcp' ? ui.t.inventoryKinds.Mcp : ui.t.inventoryKinds.Skill }}
          · {{ originLabel(value.origin) }}</span>
        <small>{{ t.count(distributionCounts.get(value.id) ?? 0) }}</small>
      </button>
    </template>
    <template #detail>
      <article :class="{ 'resource-detail': panel === 'source' }">
        <p v-if="error" role="alert">{{ libraryError(ui.t, error) }}</p>
        <p v-if="missingTarget" role="alert">{{ ui.t.desktop.missingTarget }}</p>
        <p v-if="panelError" role="alert">{{ panelError }}</p>
        <p v-if="operationId" role="status">{{ ui.t.historyOperation }} · {{ operationId }}</p>
        <p v-if="notice" role="status">{{ t[notice] }}</p>
        <template v-if="panel === 'source'">
        <template v-if="item">
          <div class="resource-heading">
            <h1>{{ item.name }}</h1>
            <div class="resource-tools">
              <button v-if="githubOrigin(item.origin)" :disabled="busy || !!pending" @click="openGithub(item)">{{ v.update }}</button>
              <button v-if="item.kind === 'Mcp'" class="primary" :disabled="busy || !!pending" @click="run(() => openTemplate(item))">{{ v.templateEdit }}</button>
            </div>
          </div>
          <div class="resource-facts library-meta">
            <span>{{ item.kind === 'Plugin' ? ui.t.inventoryKinds.Plugin : item.kind === 'Mcp' ? ui.t.inventoryKinds.Mcp : ui.t.inventoryKinds.Skill }}</span>
            <span>{{ githubOrigin(item.origin)?.repo ?? originLabel(item.origin) }}</span>
            <span>{{ t.count(distributions.length) }}</span>
          </div>
          <section class="resource-block">
            <div class="distribution-heading">
              <h2 class="resource-subhead">{{ t.distributions }}</h2>
              <button class="ghost" :disabled="busy || !!pending" @click="run(checkHealth)">{{ t.health }}</button>
            </div>
            <p v-if="!distributions.length" class="no-targets">{{ words.noTargets }}</p>
            <ul v-else class="distributions" :aria-label="t.distributions">
              <li v-for="distribution in distributions" :key="distribution.id" :aria-current="distribution.id === props.distribution" :class="{ located: distribution.id === props.distribution }">
                <div class="resource-facts">
                  <span :title="distribution.instance_id">
                    <ClientIcon :client="clientOf(distribution.instance_id)" :label="instanceLabel(distribution.instance_id)"/>
                    <strong>{{ agents.find(a => a.id === distribution.instance_id)?.name ?? instanceLabel(distribution.instance_id) }}</strong>
                  </span>
                  <span>{{ distribution.scope === 'User' ? ui.t.inventoryUserScope : ui.t.projects }}</span>
                  <span>{{ distribution.status === 'Configured' ? words.configured : words.linked }}</span>
                </div>
                <details class="entry-path">
                  <summary :title="distribution.entry_path" :aria-label="words.entry + ' · ' + distributionLabels.get(distribution.entry_path)">{{ distributionLabels.get(distribution.entry_path) }}</summary>
                  <code>{{ distribution.entry_path }}</code>
                </details>
                <button :ref="el => rememberRemovalButton(distribution.id, el)" class="ghost" :disabled="busy || !!pending" @click="run(() => requestRemoval(distribution))">{{ t.remove }}</button>
              </li>
            </ul>
          </section>
          <fieldset v-if="item.kind === 'Skill'" :disabled="busy || !!pending" class="detail-fields distribute-form">
            <legend>{{ words.newTarget }}</legend>
            <label>{{ t.instance }}
              <DeckSelect
                v-model="instance"
                :label="t.instance"
                :options="[
                  { value: '', label: t.pickInstance },
                  ...agents.map(agent => ({ value: agent.id, label: `${agent.name} · ${agent.root}`, title: `${agent.name} · ${agent.root}` })),
                ]"
              />
            </label>
            <button type="button" @click="run(loadProjects)">{{ ui.t.projectList }}</button>
            <label>{{ ui.t.inventoryScope }}
              <DeckSelect
                v-model="scopeValue"
                :label="ui.t.inventoryScope"
                :options="[
                  { value: 'User', label: ui.t.inventoryUserScope },
                  ...projects.map(project => ({ value: `project:${project.id}`, label: `${project.name} · ${project.root}`, title: `${project.name} · ${project.root}` })),
                ]"
              />
            </label>
            <p v-if="projectRoot">{{ ui.t.sharedProject }}<br>{{ projectRoot }}</p>
            <button class="primary" :disabled="!instance" @click="run(() => distribute({ itemId: item!.id, instanceId: instance, scope }, 'Reject'))">
              {{ t.distribute }}
            </button>
          </fieldset>
          <p v-else-if="item.kind === 'Plugin'">{{ t.distributePlugin }}</p>
          <details class="file-info" :key="item.id">
            <summary>{{ words.info }}</summary>
            <dl>
              <dt>{{ ui.t.source }}</dt><dd>{{ originLabel(item.origin) }}</dd>
              <dt>{{ ui.t.compareIndexed }}</dt><dd><code>{{ item.version }}</code></dd>
              <dt>{{ words.created }}</dt><dd>{{ item.created }}</dd>
            </dl>
          </details>
          <button class="destructive remove-source" :disabled="busy || !!pending"
            @click="pending = { kind: 'delete', id: item.id, name: item.name, count: distributions.length }">{{ t.delete }}</button>
        </template>
        <div v-if="pending" class="confirm" ref="confirmation" tabindex="-1">
          <p>{{ pendingText(pending) }}</p>
          <p v-if="pending.kind === 'replace'">{{ item!.name }} → {{ pending.target.instanceId }}</p>
          <p v-if="pending.kind === 'remove'"><code>{{ pending.path }}</code></p>
          <p v-if="pending.kind === 'delete'">{{ pending.name }}</p>
          <p v-if="pending.kind === 'removeMcp'">{{ pending.plan.target_path }}</p>
          <button :disabled="busy" @click="run(() => commit(pending!))">{{ pendingLabel(pending) }}</button>
          <button :disabled="busy" @click="cancelPending">{{ ui.t.cancel }}</button>
        </div>
        <button v-if="!item" class="ghost" :disabled="busy || !!pending" @click="run(checkHealth)">{{ t.health }}</button>
        <p v-if="healthRows?.length === 0">{{ t.healthy }}</p>
        <ul v-else-if="healthRows">
          <li v-for="issue in healthRows" :key="issue.type + issue.id">
            <p>{{ t.issues[issue.type] }} · {{ issue.distribution?.entry_path ?? issue.id }}</p>
            <template v-if="issue.distribution && issue.distribution.status !== 'Configured' && (issue.type === 'BrokenLink' || issue.type === 'InvalidReference')">
              <button v-if="issue.type === 'BrokenLink'" :disabled="busy || !!pending"
                @click="pending = { kind: 'repair', id: issue.id, action: 'Recreate' }">{{ t.recreate }}</button>
              <button :disabled="busy || !!pending"
                @click="pending = { kind: 'repair', id: issue.id, action: 'ForgetMissing' }">{{ t.forget }}</button>
            </template>
            <p v-else>{{ t.noRepair }}</p>
          </li>
        </ul>
        </template>

        <template v-else-if="panel === 'batch'">
          <h1>{{ v.batch }}</h1>
          <div v-if="plan" ref="confirmation" tabindex="-1" class="confirm">
            <h2>{{ v[plan] }} · {{ batchTargets.length }}</h2>
            <p>{{ plan === 'distribute' ? (projectRoot ? ui.t.sharedProject : v.batchLink) : plan === 'import' ? v.batchCopy : plan === 'authored' ? v.batchMark : v.batchToggle }}</p>
            <ul><li v-for="(label,i) in batchTargets" :key="i">{{ label }}</li></ul>
            <template v-if="plan === 'enable' || plan === 'disable'">
              <p v-for="failure in togglePreview.failed" :key="failure.target_id" role="alert">{{ failure.target_id }} · {{ batchDetail(failure.detail) }}</p>
            </template>
            <p>{{ v.batchImpact }}</p>
            <button :disabled="busy" @click="run(() => batchAction(plan!))">{{ v.confirmBatch }}</button>
            <button :disabled="busy" @click="plan = undefined">{{ ui.t.cancel }}</button>
          </div>
          <fieldset :disabled="busy || !!plan || undoId !== undefined" class="detail-fields">
            <label>{{ t.instance }}
              <DeckSelect
                v-model="instance"
                :label="t.instance"
                :options="[
                  { value: '', label: t.pickInstance },
                  ...agents.map(agent => ({ value: agent.id, label: `${agent.name} · ${agent.root}`, title: `${agent.name} · ${agent.root}` })),
                ]"
              />
            </label>
            <button type="button" @click="run(loadProjects)">{{ ui.t.projectList }}</button>
            <label>{{ ui.t.inventoryScope }}
              <DeckSelect
                v-model="scopeValue"
                :label="ui.t.inventoryScope"
                :options="[
                  { value: 'User', label: ui.t.inventoryUserScope },
                  ...projects.map(project => ({ value: `project:${project.id}`, label: `${project.name} · ${project.root}`, title: `${project.name} · ${project.root}` })),
                ]"
              />
            </label>
            <p v-if="projectRoot">{{ ui.t.sharedProject }}<br>{{ projectRoot }}</p>
            <label v-for="managed in snapshot?.items.filter(row => row.kind === 'Skill')" :key="managed.id">
              <input v-model="checkedManaged" type="checkbox" :value="managed.id"> {{ managed.name }}
            </label>
            <button :disabled="!instance || !checkedManaged.length" @click="plan = 'distribute'">{{ v.distribute }}</button>
          </fieldset>
          <fieldset :disabled="busy || !!plan || undoId !== undefined" class="detail-fields">
            <button @click="run(() => loadNative())">{{ v.batchLoad }}</button>
            <button v-if="nativeNext !== null" @click="run(() => loadNative(nativeNext!))">{{ ui.t.inventoryNext }}</button>
            <p v-if="nativeDetails.length">{{ v.batchSkills }}</p>
            <label v-for="detail in nativeDetails" :key="detail.summary.id">
              <input v-model="checkedNative" type="checkbox" :value="detail.summary.id">
              {{ detail.summary.name }} · {{ detail.summary.path }}
            </label>
            <button :disabled="!checkedNative.length" @click="plan = 'authored'">{{ v.authored }}</button>
            <p v-if="batchBindings.length">{{ v.batchBindings }}</p>
            <label v-for="binding in batchBindings" :key="binding.id">
              <input v-model="checkedBindings" type="checkbox" :value="binding.id">
              {{ binding.target }} · {{ agents.find(agent => agent.id === binding.instance_id)?.name ?? binding.instance_id }}
            </label>
            <div class="flex flex-wrap gap-2">
              <button :disabled="!checkedBindings.length" @click="plan = 'import'">{{ v.import }}</button>
              <button :disabled="!checkedBindings.length" @click="run(() => previewToggle('enable'))">{{ v.enable }}</button>
              <button :disabled="!checkedBindings.length" @click="run(() => previewToggle('disable'))">{{ v.disable }}</button>
            </div>
          </fieldset>
          <section v-if="batch?.length" :aria-label="v.batchResults">
            <h2>{{ v.batchResults }}</h2>
            <ul>
              <li v-for="(outcome, index) in batch" :key="index">
                <strong>{{ v.states[outcome.status] }}</strong> · {{ outcome.target_id }} · {{ batchDetail(outcome.detail) }}
                <template v-if="outcome.status === 'Succeeded'">
                  <strong v-if="undone.includes(index)"> · {{ v.undone }}</strong>
                  <div v-else-if="undoId === index" class="confirm">
                    <p>{{ undoImpact(outcome.detail) }}</p>
                    <code v-if="typeof outcome.detail === 'object' && outcome.detail.Distribution">{{ linkedPath(outcome.detail.Distribution) }}</code>
                    <button :disabled="busy" @click="run(() => undoItem(outcome,index))">{{ typeof outcome.detail === 'object' && outcome.detail.Distribution ? t.remove : ui.t.undoItem }}</button>
                    <button :disabled="busy" @click="undoId = undefined">{{ ui.t.cancel }}</button>
                  </div>
                  <button v-else :disabled="busy || !!plan || undoId !== undefined" @click="undoId = index">{{ typeof outcome.detail === 'object' && outcome.detail.Distribution ? v.undoLink : ui.t.undoItem }}</button>
                </template>
              </li>
            </ul>
          </section>
        </template>

        <template v-else-if="panel === 'github'">
          <h1>{{ updateId ? v.update : v.github }}</h1>
          <p>{{ localSnapshot.trim() ? v.githubOfflineHint : v.githubHint }}</p>
          <fieldset :disabled="busy" class="detail-fields">
            <label>{{ v.repo }}<input v-model="repo" :aria-label="v.repo" :readonly="!!updateId"></label>
            <label>{{ v.subpath }}<input v-model="subpath" :aria-label="v.subpath" :readonly="!!updateId"></label>
            <label>{{ v.commit }}<input v-model="commitSha" :aria-label="v.commit" :placeholder="localSnapshot.trim() ? undefined : v.defaultBranch" maxlength="40"></label>
            <label>{{ v.snapshot }}<input v-model="localSnapshot" :aria-label="v.snapshot"></label>
            <button :disabled="!repo.trim()" @click="run(previewGithub)">
              {{ updateId ? v.update : v.importPreview }}
            </button>
          </fieldset>
          <template v-if="githubPlan">
            <template v-if="githubPlan.kind === 'import'">
              <p>{{ githubPlan.preview.local_snapshot ? v.snapshotReady : v.githubOnline }} · {{ githubPlan.preview.kind }}</p>
              <p>{{ githubPlan.preview.source.repo }} · {{ githubPlan.preview.source.subpath || '/' }} · {{ githubPlan.preview.source.commit }}</p>
            </template>
            <template v-else>
              <p>{{ githubPlan.preview.local_snapshot ? v.githubOffline : v.githubOnline }}</p>
              <p>{{ githubPlan.preview.current.commit }} → {{ githubPlan.preview.target.commit }}</p>
              <ul v-if="githubPlan.preview.changes.length" :aria-label="ui.t.compareDiff">
                <li v-for="(change, index) in githubPlan.preview.changes" :key="index">{{ deltaText(change) }}</li>
              </ul>
              <p v-else>{{ v.noChanges }}</p>
              <h2>{{ v.affected }}</h2>
              <ul v-if="githubPlan.preview.distributions.length" :aria-label="v.affected">
                <li v-for="id in githubPlan.preview.distributions" :key="id">
                  {{ snapshot?.distributions.find(entry => entry.id === id)?.entry_path ?? id }}
                </li>
              </ul>
              <p v-else>{{ v.noAffected }}</p>
              <p>{{ v.updateImpact }}</p>
            </template>
            <button :disabled="busy" @click="run(() => applyGithub(githubPlan!))">
              {{ githubPlan.kind === 'import' ? v.importConfirm : v.updateConfirm }}
            </button>
            <button :disabled="busy" @click="githubPlan = undefined">{{ ui.t.cancel }}</button>
          </template>
        </template>

        <template v-else-if="panel === 'template'">
          <h1>{{ v.template }}</h1>
          <p>{{ v.templatePrivacy }}</p>
          <fieldset v-if="templateReady" :disabled="busy" class="detail-fields" @input="editDraft" @change="editDraft">
            <label>{{ ui.t.mcpFields.Transport }}
              <DeckSelect
                v-model="templateDraft.transport"
                :label="ui.t.mcpFields.Transport"
                :options="[
                  { value: 'Stdio', label: ui.t.inventoryTransports.Stdio },
                  { value: 'Http', label: 'HTTP' },
                  { value: 'Sse', label: 'SSE' },
                ]"
                @change="editDraft"
              />
            </label>
            <template v-if="templateDraft.transport === 'Stdio'">
              <label>{{ ui.t.mcpFields.Command }}<input v-model="templateDraft.command" :aria-label="ui.t.mcpFields.Command"></label>
              <label>{{ ui.t.mcpFields.Args }} <small>{{ v.templateLines }}</small><textarea v-model="templateDraft.args" :aria-label="ui.t.mcpFields.Args"/></label>
              <label>{{ ui.t.mcpFields.Cwd }}<input v-model="templateDraft.cwd" :aria-label="ui.t.mcpFields.Cwd"></label>
            </template>
            <label v-else>{{ ui.t.mcpFields.Url }}<input v-model="templateDraft.url" :aria-label="ui.t.mcpFields.Url"></label>
            <label>{{ v.requiredEnv }} <small>{{ v.templateLines }}</small><textarea v-model="templateDraft.env" :aria-label="v.requiredEnv"/></label>
            <label>{{ v.requiredHeaders }} <small>{{ v.templateLines }}</small><textarea v-model="templateDraft.headers" :aria-label="v.requiredHeaders"/></label>
            <button @click="run(saveTemplate)">{{ v.templateSave }}</button>
          </fieldset>
          <fieldset v-if="templateId" :disabled="busy" class="detail-fields">
            <label>{{ t.instance }}
              <DeckSelect
                v-model="templateTarget"
                :label="t.instance"
                :options="[
                  { value: '', label: t.pickInstance },
                  ...agents.map(agent => ({ value: agent.id, label: `${agent.name} · ${agent.root}`, title: `${agent.name} · ${agent.root}` })),
                ]"
              />
            </label>
            <button :disabled="!templateTarget || templateDirty" @click="run(previewTemplate)">{{ v.templatePreview }}</button>
          </fieldset>
          <section v-if="templatePlan" :aria-label="v.templatePreview">
            <p>{{ templatePlan.server_name }} · {{ templatePlan.format }}</p>
            <p>{{ templatePlan.target_path }}</p>
            <template v-if="templatePlan.unsupported_fields.length">
              <p role="alert">{{ v.templateLossy }}</p>
              <ul :aria-label="v.unsupportedFields"><li v-for="field in templatePlan.unsupported_fields" :key="field">{{ field }}</li></ul>
            </template>
            <template v-else>
              <p>{{ v.lossless }}</p>
              <pre v-if="templatePlan.redacted_fragment">{{ templatePlan.redacted_fragment }}</pre>
              <p>{{ v.templateImpact }}</p>
              <button :disabled="busy" @click="run(() => distributeTemplate(templatePlan!))">{{ v.templateDistribute }}</button>
            </template>
            <button :disabled="busy" @click="templatePlan = undefined">{{ ui.t.cancel }}</button>
          </section>
        </template>

        <template v-else>
          <h1>{{ v.capabilities }}</h1>
          <fieldset :disabled="busy" class="detail-fields">
            <label>{{ v.client }}
              <DeckSelect
                v-model="capabilityClient"
                :label="v.client"
                :options="clients.map(client => ({ value: client, label: clientNames[client] }))"
              />
            </label>
            <button @click="run(readCapabilities)">{{ v.readCapabilities }}</button>
          </fieldset>
          <dl v-if="capability">
            <dt>{{ v.catalog }}</dt><dd>{{ capability.catalog_entries }}</dd>
            <dt>{{ v.installed }}</dt><dd>{{ capability.installed_entries }}</dd>
            <dt>{{ ui.t.version }}</dt><dd>{{ v.evidence[capability.version_evidence] }}</dd>
            <template v-for="key in (['install', 'update', 'uninstall'] as const)" :key="key">
              <dt>{{ key === 'update' ? v.nativeUpdate : v[key] }}</dt>
              <dd>{{ capability[key] === 'UnsupportedOperation' ? v.unavailable + ' · ' + capability[key] : v.requiresCli }}</dd>
            </template>
          </dl>
          <fieldset v-if="pluginAgents.length" :disabled="busy || !!nativePlan" class="detail-fields">
            <label>{{ t.instance }}
              <DeckSelect
                v-model="pluginInstance"
                :label="t.instance"
                :options="[
                  { value: '', label: t.pickInstance },
                  ...pluginAgents.map(a => ({ value: a.id, label: `${a.name} · ${a.root}`, title: `${a.name} · ${a.root}` })),
                ]"
                @change="run(loadPluginTargets)"
              />
            </label>
            <label v-if="pluginInstance">{{ v.nativeExecutable }}
              <input v-model="nativeExecutable" :aria-label="v.nativeExecutable">
            </label>
          </fieldset>
          <p v-if="nativeTargets?.length === 0">{{ v.noPluginTargets }}</p>
          <ul v-if="nativeTargets?.length" :aria-label="v.pluginTargets">
            <li v-for="target in nativeTargets" :key="target.id + '/' + target.profile">
              <p>{{ target.id }}<span v-if="target.profile"> · {{ target.profile }}</span><span v-if="target.version"> · {{ target.version }}</span> · {{ v.pluginStates[target.state] }}</p>
              <p v-if="!target.actions.length">{{ v.unavailable }}</p>
              <button v-for="action in target.actions" :key="action" :disabled="busy || !!nativePlan || !nativeExecutable.trim()"
                @click="run(() => previewNative(target, action))">{{ v.pluginActions[action] }} · {{ target.id }}</button>
            </li>
          </ul>
          <div v-if="nativePlan" class="confirm">
            <p>{{ v.pluginActions[nativePlan.request.action] }} · {{ nativePlan.target.id }} · {{ nativePlan.target.profile ?? ui.t.inventoryUserScope }}</p>
            <p>{{ nativePlan.root }}</p>
            <p>{{ nativePlan.request.executable }}</p>
            <p>{{ v.nativePluginImpact }}</p>
            <button :disabled="busy" @click="run(() => applyNative(nativePlan!))">{{ v.confirmNative }}</button>
            <button :disabled="busy" @click="nativePlan = undefined">{{ ui.t.cancel }}</button>
          </div>
          <div v-if="nativeResult" role="status">
            <p>{{ v.nativeOutcomes[nativeResult.outcome] }}</p>
            <p v-if="nativeResult.after">{{ v.pluginStates[nativeResult.after] }}</p>
            <p v-if="nativeResult.exit_code !== null && nativeResult.exit_code !== 0">{{ v.nativeExit(nativeResult.exit_code) }}</p>
            <p>{{ ui.t.historyBackup }} · {{ nativeResult.backup_id }}</p>
            <p v-if="!nativeResult.index_refreshed">{{ t.errors.RefreshFailed }}</p>
          </div>
        </template>
      </article>
    </template>
    </SplitView>
  </div>
</template>

<style scoped>
.library-page { display:grid; grid-template-rows:auto minmax(0,1fr); grid-template-columns:minmax(0,1fr); height:100% }
.library-page > .split { min-height:0 }
.library-page > .library-actions {
  display:flex; flex-wrap:wrap; justify-content:space-between; gap:4px 10px; min-height:44px;
  padding:6px var(--s-3); background:var(--panel);
}
.library-filters { gap:6px 12px }
.library-filters .library-search { grid-column:1 / -1; margin-bottom:2px }
.library-filters details { min-width:0 }
.library-filters details[open] { grid-column:1 / -1 }
@container (min-width: 275px) {
  .library-filters { grid-template-columns: repeat(2,minmax(0,1fr)) }
}
.library-filters details summary { padding-block:4px; line-height:1.4 }
.library-filters details[open] summary { color:var(--accent); font-weight:550 }
.library-filters form label { display:grid; gap:4px; padding:0; border:none; background:none; outline:none }
.library-filters form label input { padding:5px 8px; border:1px solid var(--line-strong); background:var(--surface); border-radius:var(--r-sm) }
.library-filters form label input:focus-visible { outline:2px solid var(--accent) }
.library-meta { padding:10px 0 16px; border-bottom:1px solid var(--line) }
.distribution-heading { display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:4px 12px }
.distribution-heading h2 { margin:0 }
.distribution-heading button, .distributions button { padding:3px 7px; min-height:26px; font-size:var(--small) }
.no-targets { color:var(--quiet); margin:8px 0 0; font-size:var(--meta) }
.distributions { margin:4px 0 0; padding:0; list-style:none }
.distributions li { display:grid; grid-template-columns:minmax(0,1fr); align-items:center; gap:4px; padding:10px 0 }
.distributions li + li { border-top:1px solid var(--line) }
.distributions li:last-child { padding-bottom:0 }
.distributions button { justify-self:start }
.distributions button:hover { color:var(--danger); background:var(--danger-soft) }
.entry-path summary { color:var(--quiet); font:var(--small)/1.5 Consolas, monospace; padding:3px 0; overflow-wrap:anywhere }
.entry-path code { display:block; user-select:all; overflow-wrap:anywhere }
.resource-detail .distribute-form { border-top:0; padding:10px 0 16px; margin:16px 0 0 }
.distribute-form legend { font-size:var(--body); font-weight:600; padding:0 }
.resource-detail .remove-source { margin-top:10px; font-size:var(--small); min-height:26px; border-color:transparent; padding:3px 5px; background:transparent }
.resource-detail .remove-source:hover { background:var(--danger-soft) }
.located { background: var(--active); border-radius: var(--r-sm) }
form, .detail-fields { display: flex; align-items: end; flex-wrap: wrap; gap: var(--s-2); margin-block: var(--s-2) }
form p, .detail-fields p { flex-basis: 100%; margin: 0; font-size: var(--small) }
form label { display: grid; gap: 4px; width: 100%; font-size: var(--small); color: var(--quiet) }
.confirm { border-inline-start: 2px solid var(--accent); background: var(--panel); padding: var(--s-2) var(--s-3); border-radius: 0 var(--r-sm) var(--r-sm) 0; margin-block: var(--s-3); display: flex; flex-wrap: wrap; gap: var(--s-2); align-items: center }
.confirm p { flex-basis: 100%; margin: 0; font-size: var(--meta); color: var(--ink) }
article > ul { list-style: none; padding: 0; margin: var(--s-2) 0 var(--s-4) }
article > ul li { padding: var(--s-2) 0; border-bottom: 1px solid var(--line); display: grid; gap: 4px }
article > ul li:last-child { border-bottom: 0 }
article > ul li p { margin: 0; font-size: var(--small) }
article > ul li p:first-child { font-family: Consolas, monospace; color: var(--ink) }
article > ul li button { justify-self: start }
.folder { padding-block: var(--s-2); border-top: 1px solid var(--line); display: grid; gap: 6px }
.folder p { margin: 0; font: var(--small)/1.4 Consolas, monospace; overflow-wrap: anywhere }
.filters details { overflow-wrap:anywhere }
.filters form { padding: 4px 0 var(--s-2) }
.library-actions > div { display: flex; flex-wrap: wrap; gap: 4px }
.library-actions button { border-color: transparent; background: transparent; padding:4px 8px; font-size:var(--meta) }
.library-actions button:hover { background: var(--hover) }
@container (min-width: 460px) {
  .distributions li { grid-template-columns: minmax(0, 1fr) auto; column-gap: var(--s-4) }
  .distributions button { grid-column: 2; grid-row: 1 / 3; align-self: center }
}
.library-actions button[aria-pressed=true] { background: var(--active); border-color: var(--active-line); color: var(--accent) }
.detail-fields { padding-block: var(--s-4); border-block: 1px solid var(--line); margin-block: var(--s-4) }
.detail-fields input:not([type=checkbox]), .detail-fields textarea {
  display: block; width: 100%; border: 1px solid var(--line-strong); border-radius: var(--r-sm); padding: 5px 8px; background: var(--surface); color: var(--ink);
}
article { overflow-wrap: anywhere }
.detail-fields, .detail-fields label, .detail-fields :deep(.deck-select-trigger), form input { min-width: 0; max-width: 100% }
.detail-fields :deep(.deck-select-trigger) { height: 30px }
.detail-fields label:has(.deck-select-trigger) { display: grid; gap: 4px; font-size: var(--small); color: var(--quiet) }
.detail-fields label:has(.deck-select-trigger):first-of-type { flex: 1; min-width: min(100%, 180px) }
.detail-fields:has(textarea) label { flex-basis: 100% }
</style>
