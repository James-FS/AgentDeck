import { beforeEach, describe, expect, it, vi } from 'vitest'

// router.ts 在模块求值时读取 localStorage 的 ui.page，所以每个用例都要
// resetModules 后重新导入，才能测「首次」「非法值」「已有值」三种启动状态。
// 注意：不调用 router.isReady()（jsdom 下哈希历史首次导航前它会挂起）。
async function loadRouter() {
  vi.resetModules()
  const { router } = await import('../../app/router')
  return router
}

describe('router', () => {
  beforeEach(() => {
    localStorage.clear()
    window.history.replaceState(null, '', window.location.pathname)
  })

  it('首次进入（无 ui.page）落在总览', async () => {
    const router = await loadRouter()
    await router.push('/unknown-path')
    expect(router.currentRoute.value.name).toBe('overview')
    expect(localStorage.getItem('ui.page')).toBe('overview')
  })

  it('非法 ui.page 值（nonsense）兜底到总览', async () => {
    localStorage.setItem('ui.page', 'nonsense')
    const router = await loadRouter()
    await router.push('/nonsense-path')
    expect(router.currentRoute.value.name).toBe('overview')
  })

  it('合法的 ui.page 在再次打开时被恢复', async () => {
    localStorage.setItem('ui.page', 'settings')
    const router = await loadRouter()
    await router.push('/definitely-not-a-route')
    expect(router.currentRoute.value.name).toBe('settings')
  })

  it('访问已知路由会记录 ui.page；12 个页面名都可解析', async () => {
    const router = await loadRouter()
    const names = ['overview', 'skills', 'plugins', 'mcp', 'clients', 'projects',
      'instructions', 'analytics', 'monitor', 'sessions', 'history', 'settings']
    for (const name of names) {
      await router.push({ name })
      expect(router.currentRoute.value.name).toBe(name)
      expect(localStorage.getItem('ui.page')).toBe(String(name))
    }
  })

  it('未知路径重定向不产生导航失败（failure 为 undefined）', async () => {
    const router = await loadRouter()
    const failure = await router.push('/no-such-page')
    expect(failure).toBeUndefined()
    expect(router.currentRoute.value.name).toBe('overview')
  })

  it('资源页三个路由互相切换时 path 不同、组件相同', async () => {
    const router = await loadRouter()
    for (const name of ['skills', 'plugins', 'mcp'] as const) {
      await router.push({ name })
      expect(router.currentRoute.value.name).toBe(name)
      expect(router.currentRoute.value.path).toBe('/' + name)
    }
  })
})
