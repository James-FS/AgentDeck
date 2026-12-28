import { beforeEach, describe, expect, it } from 'vitest'
import { nextTick } from 'vue'
import { createPinia, setActivePinia } from 'pinia'
import { languages, themes, usePreferences } from '../../app/preferences'

function freshStore() {
  setActivePinia(createPinia())
  return usePreferences()
}

describe('preferences', () => {
  beforeEach(() => {
    localStorage.clear()
    document.documentElement.removeAttribute('data-theme')
    document.documentElement.removeAttribute('lang')
  })

  it('默认值：主题 system、语言 system', () => {
    const ui = freshStore()
    expect(ui.theme).toBe('system')
    expect(ui.language).toBe('system')
    expect(themes).toEqual(['system', 'light', 'dark'])
    expect(languages).toEqual(['system', 'zh', 'en'])
  })

  it('非法持久化值回落到第一档', () => {
    localStorage.setItem('ui.theme', 'neon')
    localStorage.setItem('ui.language', 'de')
    const ui = freshStore()
    expect(ui.theme).toBe('system')
    expect(ui.language).toBe('system')
  })

  it('三档主题写入 localStorage 并反映到 data-theme', async () => {
    const ui = freshStore()
    // 依次切到与默认值不同的每一档（默认 system，故先切 light/dark 再回到 system）。
    for (const value of ['light', 'dark', 'system'] as const) {
      ui.theme = value
      await nextTick()
      expect(localStorage.getItem('ui.theme')).toBe(value)
      expect(document.documentElement.dataset.theme).toBe(value)
    }
  })

  it('language=system 跟随 navigator.language（zh* → zh，其他 → en）', async () => {
    const ui = freshStore()
    ui.language = 'system'
    await Promise.resolve()
    const expected = navigator.language.startsWith('zh') ? 'zh' : 'en'
    expect(ui.locale).toBe(expected)

    window.dispatchEvent(new Event('languagechange'))
    await Promise.resolve()
    expect(ui.locale).toBe(navigator.language.startsWith('zh') ? 'zh' : 'en')
  })

  it('手动切语言：立即生效并写入 documentElement.lang', async () => {
    const ui = freshStore()
    ui.language = 'en'
    await Promise.resolve()
    expect(ui.locale).toBe('en')
    expect(document.documentElement.lang).toBe('en')
    expect(ui.t.overview).toBe('Overview')

    ui.language = 'zh'
    await Promise.resolve()
    expect(ui.locale).toBe('zh')
    expect(document.documentElement.lang).toBe('zh-CN')
    expect(ui.t.overview).toBe('总览')
  })

  it('手动语言持久化，重建 store 后保持', async () => {
    const ui = freshStore()
    ui.language = 'en'
    ui.theme = 'dark'
    await Promise.resolve()
    const again = freshStore()
    expect(again.language).toBe('en')
    expect(again.theme).toBe('dark')
    expect(again.locale).toBe('en')
  })

  it('中文界面下 theme=light 时 data-theme 仍为 light（不被 system 覆盖）', async () => {
    const ui = freshStore()
    ui.theme = 'light'
    await Promise.resolve()
    expect(document.documentElement.dataset.theme).toBe('light')
  })
})
