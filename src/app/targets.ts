import type { Router } from 'vue-router'
import { commands, type TargetKind } from '../generated/bindings'

export interface DesktopTarget {
  target_kind: TargetKind
  target_route: string
  target_id: string | null
}

export async function locateTarget(router: Router, target: DesktopTarget) {
  const { target_kind: kind, target_route: route, target_id: id } = target
  if (!router.hasRoute(route)) return false
  if (kind === 'System') {
    await router.push({ name: route })
    return true
  }
  if (id === null) return false

  let name = route
  let query: Record<string, string> = { target: id }
  switch (kind) {
    case 'LibraryItem':
    case 'Distribution': {
      const result = await commands.listLibrary()
      if (result.status === 'error') throw result.error
      const itemId = kind === 'LibraryItem' ? id
        : result.data.distributions.find(link => link.id === id)?.library_item_id
      if (!itemId || !result.data.items.some(item => item.id === itemId)) return false
      // The library lives under Skills for each resource kind.
      name = 'skills'
      query = { library: itemId, ...(kind === 'Distribution' ? { distribution: id } : {}) }
      break
    }
    case 'EntryBinding': {
      const result = await commands.getInventoryEntry(id)
      if (result.status === 'error') {
        if (result.error.kind === 'NotFound') return false
        throw result.error
      }
      const scope = result.data.entry.scope
      query = { binding: id, ...(typeof scope === 'object' ? { project: scope.Project.id } : {}) }
      break
    }
    case 'SkillResource': {
      const result = await commands.getResource(id)
      if (result.status === 'error') {
        if (result.error.kind === 'NotFound') return false
        throw result.error
      }
      break
    }
    case 'Client': {
      const result = await commands.listAgents()
      if (result.status === 'error') throw result.error
      if (!result.data.some(item => item.id === id)) return false
      break
    }
    case 'Project': {
      const result = await commands.listProjects()
      if (result.status === 'error') throw result.error
      if (!result.data.some(item => item.id === id)) return false
      break
    }
  }
  await router.push({ name, query })
  return true
}
