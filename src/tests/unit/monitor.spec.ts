import { expect, it } from 'vitest'
import { rolling } from '../../features/usage/useMonitor'
import type { LiveSession_Serialize as Session } from '../../generated/bindings'

const now = 5_000_000
const session:Session = { instance:'codex', session:'sample', model:'demo', project:null, activity:null,
  points:[
    {at:now-60000, tokens:12, output:6}, {at:now-59000, tokens:0, output:0},
    {at:now-55900, tokens:null, output:null}, {at:now-7, tokens:800, output:60},
    {at:now, tokens:200, output:60}, {at:now+1, tokens:100, output:20},
  ],
}

it('keeps one minute throughput independent of the chart interval, metric and local clock edges', () => {
  const minute = rolling([session], now, 60, 'tokens')
  expect(minute.bars).toHaveLength(60)
  expect(minute.bars[0]).toBe(0)
  expect(minute.bars[1]).toBeNull()
  expect(minute.bars[59]).toBe(1000)
  expect(minute.count).toBe(4)
  expect(minute.rate).toBe(2)
  for (const span of [300,900,3600]) {
    const window = rolling([session], now, span, 'output')
    expect(window.rate).toBe(2)
    expect(window.total).toBe(1012)
    expect(window.output).toBe(126)
    expect(window.bars[59]).toBe(120)
  }
  expect(rolling([session], now+60001, 60, 'output').rate).toBeNull()
})

it('distinguishes a real zero, a task before its first usage, expiry, and ordinary records', () => {
  const start:Session = {...session, points:[], activity:{phase:'Started',at:now}}
  expect(rolling([start], now, 60, 'tokens').rows[0].state).toBe('active')
  expect(rolling([start], now+60000, 300, 'tokens').rows[0].state).toBe('pending')
  expect(rolling([start], now+60000, 60, 'tokens').rows).toHaveLength(0)
  const empty = rolling([{...session,points:[session.points[1]]}], now, 60, 'tokens')
  expect(empty.rate).toBe(0)
  expect(empty.rows[0].state).toBe('logged')
})
