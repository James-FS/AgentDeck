import { expect, it } from 'vitest'
import { modelSeries, seriesColor, periodLabel, clipBucket, percent, ratio, timeWindow } from '../../features/usage/insights'

it('retains empty calendar dates, leap day, month rollovers and a bounded window', () => {
  const first = Date.UTC(2024,1,28)
  const last = Date.UTC(2024,2,1)
  expect(timeWindow(first,last,'Trend',0).keys).toEqual(['2024-02-28','2024-02-29','2024-03-01'])
  const window = timeWindow(Date.UTC(2023,11,1),Date.UTC(2024,11,15),'Month',0)
  expect(window.keys).toHaveLength(12)
  expect(window.older).toBe(true)
  expect(timeWindow(Date.UTC(2023,11,1),Date.UTC(2024,11,15),'Month',1).keys).toEqual(['2023-12'])
  expect(clipBucket('2024-02','Month',{start_ms:first,end_ms:last+1})).toEqual({start_ms:first,end_ms:last})
  expect(timeWindow(0,Date.UTC(2026,1,1),'Trend',0).keys).toHaveLength(30)
})

it('distinguishes real zero, missing denominator, very small rates and unknown rates', () => {
  expect(percent(ratio(0,100))).toBe('0.0%')
  expect(percent(ratio(0,0))).toBe('—')
  expect(percent(ratio(1,5000))).toBe('<0.1%')
  expect(percent(ratio(null,1000))).toBe('—')
})

it('uses a stable model order across the visible period and keeps unattributed usage separate', () => {
  const layers = modelSeries([
    {bucket:'d1',model:'a',tokens:12},{bucket:'d1',model:'b',tokens:50},
    {bucket:'d2',model:'a',tokens:60},{bucket:'d2',model:'c',tokens:40},
    {bucket:'d2',model:'d',tokens:5},{bucket:'d2',model:'e',tokens:2},
    {bucket:'d2',model:null,tokens:100},{bucket:'d2',model:'missing',tokens:null},
  ])
  expect(layers.series).toEqual(['a','b','c','*',''])
  expect(layers.amounts.get('d1')!.get('a')).toBe(12)
  expect(layers.amounts.get('d2')!.get('*')).toBe(7)
  expect(layers.amounts.get('d2')!.get('')).toBe(100)
})

it('matches model colors by identity and formats hour boundaries without altering calendar labels', () => {
  expect(seriesColor('b',['b','a','*',''])).toBe(0)
  expect(seriesColor('a',['b','a','*',''])).toBe(1)
  expect(seriesColor('c',['b','a','*',''])).toBeUndefined()
  expect(seriesColor('*',['b','a','*',''])).toBe(3)
  expect(seriesColor('',['b','a','*',''])).toBe(4)
  expect(periodLabel('2026-12-21T04')).toBe('2026-12-21 04:00')
  expect(periodLabel('2026-12')).toBe('2026-12')
})
