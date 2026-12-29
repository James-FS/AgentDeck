import { computed, ref, watch, watchEffect } from 'vue'
import { defineStore } from 'pinia'
import { messages } from './translations'

export const themes = ['system', 'light', 'dark'] as const
export const languages = ['system', 'zh', 'en'] as const

export function savedText(key: string, initial = '') {
  const value = ref(localStorage.getItem(key) ?? initial)
  watch(value, next => localStorage.setItem(key, next), { flush: 'sync' })
  return value
}

function preference<T extends string>(key: string, options: readonly T[]) {
  const stored = localStorage.getItem(key)
  const value = ref(options.find(option => option === stored) ?? options[0])
  watch(value, next => localStorage.setItem(key, String(next)), { flush: 'sync' })
  window.addEventListener('storage', event => {
    if (event.key === key) value.value = options.find(option => option === event.newValue) ?? options[0]
  })
  return value
}

export const usePreferences = defineStore('preferences', () => {
  const theme = preference('ui.theme', themes)
  const panelAuto = preference('ui.panel.auto', ['off','on'] as const)
  const panelOpacity = preference('ui.panel.opacity', ['96','100','92','88','84','80','76','72','68','64','60'] as const)
  const material = preference('ui.material', ['plain', 'glass'] as const)
  const language = preference('ui.language', languages)
  const browserLanguage = ref(navigator.language)
  window.addEventListener('languagechange', () => { browserLanguage.value = navigator.language })
  const locale = computed(() => language.value === 'system'
    ? (browserLanguage.value.startsWith('zh') ? 'zh' : 'en')
    : language.value)
  const t = computed(() => messages[locale.value])
  watchEffect(() => {
    document.documentElement.lang = locale.value === 'zh' ? 'zh-CN' : 'en'
    document.documentElement.dataset.theme = theme.value
    document.documentElement.dataset.material = material.value
  })
  return { theme, language, material, panelAuto, panelOpacity, locale, t }
})
