import type { Client, LocalUsageSource, Project } from '../generated/bindings'

export function shortPath(path: string) {
  const clean = path.replace(/^\\\\\?\\UNC\\/i, '\\\\').replace(/^\\\\\?\\/, '')
  if (clean.length <= 52) return clean
  const pieces = clean.split(/[\\/]/)
  return pieces.length > 4 ? pieces[0] + '/…/' + pieces.slice(-3).join('/') : clean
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
