import type { ActivitySummary, View, Pose } from '../types'
import { bubble, finished, keyframes, resting, sleepAfterMs, times } from '../src/state.ts'

export function mount(view: View) {
  const buddy = document.querySelector<HTMLButtonElement>('#buddy')!
  const sprite = document.querySelector<HTMLElement>('#sprite')!
  const hint = document.querySelector<HTMLElement>('#hint')!
  const title = hint.querySelector('strong')!
  const subtitle = hint.querySelector('span')!
  const reduced = matchMedia('(prefers-reduced-motion: reduce)')
  const en = view.locale === 'en'
  document.documentElement.lang = en ? 'en' : 'zh-CN'
  buddy.setAttribute('aria-label', en ? 'Wave to Chestnut' : '和栗子打招呼')
  let summary: ActivitySummary | undefined
  let pose: Pose
  let dozing = false
  let frameTimer: number, idleTimer: number, hoverTimer: number
  let revision = 0

  function animate(next: Pose, reset = false) {
    if (next === pose && !reset) return
    window.clearTimeout(frameTimer)
    pose = next
    buddy.dataset.pose = pose
    const row = Object.keys(times).indexOf(pose)
    const once = next === 'celebrate' || next === 'wave'
    function draw(frame: number) {
      sprite.style.backgroundPosition = (frame * 100 / 7) + '% ' + (row * 25) + '%'
      if (reduced.matches) {
        if (once) frameTimer = window.setTimeout(settle, times[next].reduce((a, b) => a + b))
        return
      }
      frameTimer = window.setTimeout(() => {
        if (frame === 7 && once) settle()
        else draw((frame + 1) % 8)
      }, times[next][frame])
    }
    draw(reduced.matches ? keyframes[pose] : 0)
  }
  function settle() { animate(resting(summary, dozing)) }
  function touch() {
    dozing = false
    window.clearTimeout(idleTimer)
    idleTimer = window.setTimeout(() => { dozing = true; settle() }, sleepAfterMs)
  }
  function update(next: ActivitySummary | undefined) {
    const celebrate = next && finished(summary, next)
    if (next?.task !== summary?.task || next?.collection !== summary?.collection || celebrate) touch()
    summary = next
    const [total, status] = bubble(next, en)
    title.textContent = total
    subtitle.textContent = status
    hint.toggleAttribute('data-active', next?.collection === 'ready' && next.task === 'active')
    if (!next || next.collection !== 'ready') settle()
    else if (celebrate) animate('celebrate', true)
    else if (pose !== 'wave' && (pose !== 'celebrate' || next.task === 'active')) settle()
  }
  async function refresh() {
    const current = ++revision
    try {
      const next = await view.request('summary')
      if (current === revision) update(next)
    } catch (error) {
      if (current !== revision) return
      console.error('Activity summary unavailable', error)
      update(undefined)
    }
  }
  function enter() {
    touch()
    if (pose === 'sleep') settle()
    window.clearTimeout(hoverTimer)
    hoverTimer = window.setTimeout(() => { hint.hidden = false }, 250)
  }
  function leave() { window.clearTimeout(hoverTimer); hint.hidden = true }
  buddy.addEventListener('pointerenter', enter)
  buddy.addEventListener('pointerleave', leave)
  buddy.addEventListener('focus', () => { if (buddy.matches(':focus-visible')) enter() })
  buddy.addEventListener('blur', leave)
  buddy.addEventListener('click', () => { touch(); animate('wave', true) })
  view.on('placement', below => hint.classList.toggle('below', below))
  view.on('activity.summaryChanged', refresh)
  reduced.addEventListener('change', () => animate(pose, true))
  touch()
  settle()
  void refresh()
}
