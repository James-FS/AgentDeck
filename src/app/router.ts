import { createRouter, createWebHashHistory, type RouteLocationNormalized } from 'vue-router'
import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import Skills from '../features/resources/Skills.vue'
import Overview from '../features/overview/Overview.vue'
import Resources from '../features/resources/Resources.vue'
import Agents from '../features/agents/Agents.vue'
import Usage from '../features/usage/Usage.vue'
import History from '../features/history/History.vue'
import Settings from '../features/settings/Settings.vue'

const pages = {
  overview: Overview, skills: isTauri() ? Skills : () => import('../features/resources/BrowserSkills.vue'), plugins: Resources, mcp: Resources,
  clients: Agents, projects: Agents, analytics: Usage, monitor: () => import('../features/usage/Monitor.vue'), sessions: Usage,
  history: History, settings: Settings,
  extensionPanel: () => import('../features/extensions/ExtensionPanel.vue'),
  extensionCenter: () => import('../features/extensions/ExtensionCenter.vue'),
  instructions: () => import('../features/resources/InstructionsPage.vue'),
}

const last = localStorage.getItem('ui.page')
const lastPanel = localStorage.getItem('ui.extensionPanelId')
export const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    ...Object.entries(pages).map(([name, component]) => ({
      path: '/' + name, name, component,
      props: (route: RouteLocationNormalized) => {
        const query = route.query
        const value = (key: string) => typeof query[key] === 'string' ? query[key] : undefined
        if (name === 'skills') return { page: name, target: value('target'), binding: value('binding'),
          library: value('library'), distribution: value('distribution'), project: value('project') }
        if (name === 'plugins' || name === 'mcp') return { page: name, binding: value('binding') }
        if (name === 'history') return { page: name, targetId: value('target') }
        return { page: name }
      },
    })),
    { path: '/:pathMatch(.*)*', redirect: last==='extensionPanel' ? (lastPanel?{name:'extensionPanel',query:{panel:lastPanel}}:{name:'extensionCenter'}) : { name: last && Object.hasOwn(pages, last) ? last : 'overview' } },
  ],
})
router.afterEach((to, _, failure) => {
  if (!failure && (!isTauri() || getCurrentWindow().label === 'main')) {
    localStorage.setItem('ui.page', String(to.name))
    if(to.name==='extensionPanel' && typeof to.query.panel==='string')localStorage.setItem('ui.extensionPanelId',to.query.panel)
  }
})
