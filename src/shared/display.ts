import type { Client, LocalUsageSource } from '../generated/bindings'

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

export const manualNames = new Map(Object.values(manualSources).map(source => [source.id, source.name]))

const clients = new Map<string, Client>([
  ['codex', 'Codex'], ['claude-code', 'ClaudeCode'], ['deepseek-harness', 'DeepSeekHarness'],
])
export function clientOf(id: string) {
  return clients.get(id.split(':', 1)[0])
}
export function instanceLabel(id: string) {
  const imported = manualNames.get(id)
  if (imported) return imported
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
