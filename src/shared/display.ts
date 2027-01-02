import type { Client, LocalUsageSource, Project } from '../generated/bindings'

export function shortPath(path: string, tail = 3, limit = 52) {
  const clean = path.replace(/^\\\\\?\\UNC\\/i, '\\\\').replace(/^\\\\\?\\/, '')
  if (clean.length <= limit) return clean
  const pieces = clean.split(/[\\/]/)
  return pieces.length > tail + 1 ? pieces[0] + '/…/' + pieces.slice(-tail).join('/') : clean
}

// Keep useful target labels distinct without changing the recorded path or identity.
export function distinctPathLabels(paths: readonly string[], limit=52, tail=3) {
  const unique = [...new Set(paths)]
  const labels = new Map(unique.map(path => [path, shortPath(path, tail, limit)]))
  const groups = new Map<string, string[]>()
  for (const [path,label] of labels) {
    const key = label.toLowerCase()
    const peers = groups.get(key)
    if (peers) peers.push(path)
    else groups.set(key,[path])
  }
  for (const peers of groups.values()) {
    if (peers.length === 1) continue
    for (const path of peers) {
      let depth = tail
      let label = labels.get(path)!
      while (peers.some(other => other !== path && shortPath(other, depth, limit).toLowerCase() === label.toLowerCase())) {
        const next = shortPath(path, ++depth, limit)
        if (next === label || next === path) { label = next; break }
        label = next
      }
      labels.set(path,label)
    }
  }
  return labels
}

// For a standard Skill target, the repeated skills/name[/SKILL.md] tail is
// already identified by the resource heading. Show its location, marked as
// abbreviated; the disclosure and write confirmation still use the full path.
export function skillTargetLabels(paths: readonly string[], name:string, file=false) {
  const suffix = '/skills/' + name + (file ? '/SKILL.md' : '')
  const entries = paths.map(path => {
    const standard = path.replaceAll('\\','/').toLowerCase().endsWith(suffix.toLowerCase())
    return { path, location:standard ? path.slice(0,-suffix.length) : path, standard }
  })
  const locations = distinctPathLabels(entries.filter(entry=>entry.standard).map(entry=>entry.location),32,2)
  const otherPaths = distinctPathLabels(entries.filter(entry=>!entry.standard).map(entry=>entry.path))
  return new Map(entries.map(entry=>{
    const label=(entry.standard ? locations : otherPaths).get(entry.location)!
    return [entry.path,entry.standard ? label + (label.includes('\\') ? '\\…' : '/…') : label]
  }))
}

export const manualSources = {
  KimiCode: { id:'kimi-code', name:'Kimi Code' },
  GeminiCli: { id:'gemini-cli', name:'Gemini CLI' },
  OpenCode: { id:'opencode', name:'OpenCode' },
} satisfies Record<LocalUsageSource, { id:string; name:string }>

export const antigravity = { value: 'antigravity', label: 'Antigravity' }
export const zcode = { value: 'zcode', label: 'ZCode' }
export const workbuddy = { value:'workbuddy', label:'WorkBuddy' }
export const workbuddyClients = [
  { value:'workbuddy:cn', label:'WorkBuddy · CN' },
  { value:'workbuddy:ai', label:'WorkBuddy AI' },
]
export const zcodePlans = [
  { value:'zcode:bigmodel', label:'ZCode · BigModel', host:'open.bigmodel.cn' },
  { value:'zcode:zai', label:'ZCode · Z.ai', host:'api.z.ai' },
]
export const planSources = [antigravity, ...zcodePlans]
export const antigravityClients = [
  { value:'antigravity:desktop', label:'Antigravity Desktop' },
  { value:'antigravity:cli', label:'Antigravity CLI' },
]
export const usageSourceNames = new Map(Object.values(manualSources).map(source => [source.id, source.name]))
for (const item of [zcode, ...planSources, ...antigravityClients, workbuddy, ...workbuddyClients]) usageSourceNames.set(item.value, item.label)

const clients = new Map<string, Client>([
  ['codex', 'Codex'], ['claude-code', 'ClaudeCode'], ['deepseek-harness', 'DeepSeekHarness'],
])
export function clientOf(id: string) {
  return clients.get(id.split(':', 1)[0])
}
export function instanceLabel(id: string) {
  const source = usageSourceNames.get(id)
  if (source) return source
  const client = clientOf(id)
  if (!client) return shortPath(id)
  const name = { Codex: 'Codex', ClaudeCode: 'Claude Code', DeepSeekHarness: 'DeepSeek Harness' }[client]
  const folder = id.split(/[\\/]/).at(-1)
  return folder === { Codex: '.codex', ClaudeCode: '.claude', DeepSeekHarness: '.dsh' }[client]
    ? name : name + ' · ' + folder
}

// Keys come from the recorded usage query, not current inventory or model names.
export const clientFamilies = [
  { value:'codex', label:'Codex' }, { value:'claude-code', label:'Claude Code' },
  { value:'deepseek-harness', label:'DeepSeek Harness' },
  antigravity, workbuddy, zcode,
  ...Object.values(manualSources).map(source => ({value:source.id, label:source.name})),
] as const
const familyNames = new Map<string,string>(clientFamilies.map(item=>[item.value,item.label]))
export function usageClientLabel(key:string, unknown:string) {
  return familyNames.get(key) ?? unknown + ' · ' + instanceLabel(key.startsWith('instance:') ? key.slice(9) : key)
}
export function clientInstanceKey(bucket:string) {
  const [family, instance]:[string,string]=JSON.parse(bucket)
  return {family,instance}
}
export function localTime(ms: number, locale: string) {
  return new Date(ms).toLocaleString(locale, { dateStyle: 'medium', timeStyle: 'short' })
}

// Labels never replace the stable project root/ID used by navigation and queries.
export function projectLabel(entry:Project,projects:readonly Project[]){
  const peers=projects.filter(other=>other.root!==entry.root&&other.name===entry.name)
  if(!peers.length)return entry.name
  const parts=(item:Project)=>{
    const segments=item.root.split(/[\\/]+/).filter(Boolean)
    if(segments.at(-1)?.toLowerCase()===item.name.toLowerCase())segments.pop()
    return segments
  }
  const own=parts(entry),others=peers.map(parts)
  for(let depth=1;depth<=own.length;depth++){
    const tail=own.slice(-depth).join('/')
    if(others.every(other=>other.slice(-depth).join('/').toLowerCase()!==tail.toLowerCase()))return entry.name+' · '+tail
  }
  return entry.name+' · '+entry.root
}

// The indexed group supplies a real session identifier, not a conversation title.
export function recordedSessionId(bucket:string|null):string|null {
  if(bucket===null)return null
  const [,id]:[string,string]=JSON.parse(bucket)
  return id
}
export function shortSessionId(id:string):string {
  return id.length>20?id.slice(0,8)+'…'+id.slice(-6):id
}
