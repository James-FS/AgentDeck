import type { ActivitySummary, Pose } from '../types'

export const times = {
  idle: [1500, 200, 160, 110, 500, 700, 420, 450],
  work: [110, 80, 100, 90, 110, 80, 100, 90],
  celebrate: [90, 140, 100, 200, 190, 110, 130, 240],
  sleep: [1000, 400, 450, 450, 470, 450, 450, 900],
  wave: [70, 90, 130, 150, 150, 150, 130, 130],
} satisfies Record<Pose, number[]>
export const keyframes = { idle: 0, work: 0, celebrate: 3, sleep: 0, wave: 3 }
export const sleepAfterMs = 5 * 60_000

export function resting(s: ActivitySummary | undefined, dozing: boolean): Pose {
  if (!s || s.collection === 'unavailable') return 'idle'
  if (s.collection === 'paused') return 'sleep'
  if (s.task === 'active') return 'work'
  return dozing ? 'sleep' : 'idle'
}

// A change to the token total (import, rebuild, another client) isn't a completion.
export function finished(prev: ActivitySummary | undefined, next: ActivitySummary) {
  const at = next.lastCompletedAtMs
  return prev?.collection === 'ready' && next.collection === 'ready'
    && next.task !== 'active' && at !== null && at > prev.asOfMs && at <= next.asOfMs
}

export function bubble(s: ActivitySummary | undefined, en: boolean) {
  const unavailable = en ? 'Unavailable' : '状态不可用'
  const title = en ? 'Today' : '今日'
  if (!s) return [title + '  —', unavailable]
  const count = s.today.state === 'known' ? s.today.tokens.toLocaleString(en ? 'en-US' : 'zh-CN') + ' Token'
    : s.today.state === 'empty' ? (en ? 'No records' : '无记录') : '—'
  const status = s.collection === 'unavailable' ? unavailable : s.collection === 'paused'
    ? (en ? 'Collection paused' : '采集已暂停') : s.task === 'active'
      ? (en ? 'Running' : '执行中') : s.task === 'unconfirmed'
        ? (en ? 'No end event' : '未见结束') : (en ? 'Standing by' : '待机中')
  return [title + '  ' + count, status]
}
