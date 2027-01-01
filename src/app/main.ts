import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import { router } from './router'
import '../shared/style.css'

import { isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { catalogKey } from '../features/extensions/panelCatalog'
import { newsHost } from '../features/extensions/newsHost'

const app = createApp(App).use(createPinia()).use(router)
router.isReady().then(async () => {
  if (isTauri() && getCurrentWindow().label === 'main' && window.__AGENTDECK_NEWS__) {
    app.provide(catalogKey, await newsHost())
  }
  app.mount('#app')
})

declare global { interface Window { __AGENTDECK_NEWS__?: boolean } }
