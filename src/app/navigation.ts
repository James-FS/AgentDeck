import { Activity, LayoutDashboard, Blocks, Plug, Monitor, Folder, ChartColumn,
  MessagesSquare, History, Settings, BookOpen, FileText, Puzzle } from 'lucide-vue-next'

export const groups = [
  { label: null, links: [['overview', LayoutDashboard]] },
  { label: 'resources', links: [['skills', BookOpen], ['plugins', Blocks], ['mcp', Plug], ['instructions', FileText]] },
  { label: 'agents', links: [['clients', Monitor], ['projects', Folder]] },
  { label: 'usage', links: [['analytics', ChartColumn], ['monitor', Activity], ['sessions', MessagesSquare]] },
  { label: 'extensionGroup', links: [['extensionCenter', Puzzle]] },
  { label: null, links: [['history', History], ['settings', Settings]] },
] as const
