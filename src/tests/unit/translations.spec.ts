import { describe, expect, it } from 'vitest'
import { libraryError, messages, templateError } from '../../app/translations'

const { zh, en } = messages

function keysOf(object: object, prefix = ''): string[] {
  return Object.entries(object).flatMap(([key, value]) =>
    typeof value === 'object' && value !== null
      ? keysOf(value, prefix + key + '.')
      : [prefix + key])
}

describe('translations', () => {
  it('zh 与 en 的 key 集合完全一致（差集为 0）', () => {
    const zhKeys = keysOf(zh).sort()
    const enKeys = keysOf(en).sort()
    expect(enKeys.filter(key => !zhKeys.includes(key))).toEqual([])
    expect(zhKeys.filter(key => !enKeys.includes(key))).toEqual([])
    expect(zhKeys.length).toBeGreaterThan(30)
  })

  it('两种语言都没有空字符串', () => {
    const empty = (source: object) =>
      Object.entries(source).filter(([, value]) =>
        (typeof value === 'string' && value.trim() === '') ||
        (typeof value === 'function' && String(value(1)).trim() === ''))
    expect(empty(zh)).toEqual([])
    expect(empty(en)).toEqual([])
  })

  it('英文文案里不出现中文（语言名「简体中文」为自称，按设计保留）', () => {
    const cjk = /[\u4e00-\u9fff]/
    const offenders = Object.entries(en)
      .filter(([key, value]) => key !== 'zh' && cjk.test(String(value)))
      .map(([key]) => key)
    expect(offenders).toEqual([])
  })

  it('中文文案里不出现英文残留以外的空值/未翻译占位（值不等于 key 名）', () => {
    const leaking = Object.entries(zh)
      .filter(([key, value]) => typeof value === 'string' && value === key)
      .map(([key]) => key)
    expect(leaking).toEqual([])
  })

  it('两种语言的参数化文案都带参数', () => {
    expect(zh.eventCount(3)).toContain('3')
    expect(en.eventCount(3)).toContain('3')
  })

  it('不使用三个 ASCII 点 (...) 充当省略号，统一使用单字符 …', () => {
    const collectAsciiEllipsis = (source: object, prefix = ''): string[] =>
      Object.entries(source).flatMap(([key, value]) => {
        const path = prefix ? `${prefix}.${key}` : key
        if (typeof value === 'object' && value !== null) return collectAsciiEllipsis(value, path)
        if (typeof value === 'string' && value.includes('...')) return [path]
        return []
      })
    expect(collectAsciiEllipsis(zh)).toEqual([])
    expect(collectAsciiEllipsis(en)).toEqual([])
  })
})
it('localizes offline transport and all template error variants', () => {
  for (const locale of [zh, en]) {
    expect(libraryError(locale, 'UnsupportedNetworkTransport')).toBe(locale.libraryUi.errors.UnsupportedNetworkTransport)
    expect(templateError(locale, { Library: 'UnsupportedNetworkTransport' })).toBe(locale.libraryUi.errors.UnsupportedNetworkTransport)
    expect(templateError(locale, { Write: 'InvalidConfig' })).toBe(locale.InvalidConfig)
    expect(templateError(locale, 'StalePreview')).toBe(locale.libraryNext.templateStale)
    expect(templateError(locale, { LossyConversionBlocked: ['transport.sse'] })).toContain('transport.sse')
  }
})
