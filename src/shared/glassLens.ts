const FILTER_ID = 'deck-glass-lens'
const SVG_NS = 'http://www.w3.org/2000/svg'
const DRAG_THRESHOLD = 4
const SETTLE_MS = 220

function glassEnabled() {
  return document.documentElement.dataset.material === 'glass'
    && !matchMedia('(prefers-reduced-transparency: reduce)').matches
    && !matchMedia('(forced-colors: active)').matches
}

/**
 * Generates a smooth convex capsule normal/displacement map where the center is
 * neutral (128, 128) so text stays legible and the curved perimeter refracts.
 */
function buildDisplacementMap(): string | null {
  const width = 128
  const height = 64
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d')
  if (!ctx) return null

  const image = ctx.createImageData(width, height)
  const data = image.data
  const halfH = height / 2
  const halfW = width / 2
  const radius = halfH
  const flatHalf = Math.max(0, halfW - radius)
  const bezel = radius * 0.44

  for (let y = 0; y < height; y++) {
    const dy = y + 0.5 - halfH
    for (let x = 0; x < width; x++) {
      const dx = x + 0.5 - halfW
      const clampedX = Math.max(-flatHalf, Math.min(flatHalf, dx))
      const rx = dx - clampedX
      const ry = dy
      const dist = Math.hypot(rx, ry)

      let nx = 0
      let ny = 0
      if (dist > 0.001) {
        const edgeDist = radius - dist
        if (edgeDist < bezel) {
          const t = Math.max(0, Math.min(1, 1 - edgeDist / bezel))
          // Keep the center crystal-sharp and concentrate refraction along the curved rim
          const strength = t * t * t
          const inv = 1 / dist
          // Magnify slightly inward inside the lens edge
          nx = -rx * inv * strength
          ny = -ry * inv * strength
        }
      }

      const i = (y * width + x) * 4
      data[i] = Math.round(128 + nx * 127)
      data[i + 1] = Math.round(128 + ny * 127)
      data[i + 2] = 128
      data[i + 3] = 255
    }
  }
  ctx.putImageData(image, 0, 0)
  return canvas.toDataURL('image/png')
}

function createFilterSvg(): SVGSVGElement | null {
  const mapUrl = buildDisplacementMap()
  if (!mapUrl) return null

  const svg = document.createElementNS(SVG_NS, 'svg')
  svg.setAttribute('aria-hidden', 'true')
  svg.setAttribute('width', '0')
  svg.setAttribute('height', '0')
  svg.style.cssText = 'position:fixed;width:0;height:0;pointer-events:none;overflow:hidden'

  const defs = document.createElementNS(SVG_NS, 'defs')
  defs.innerHTML = `
    <filter id="${FILTER_ID}" x="-20%" y="-20%" width="140%" height="140%" color-interpolation-filters="sRGB">
      <feImage href="${mapUrl}" result="map" preserveAspectRatio="none"/>
      <feDisplacementMap in="SourceGraphic" in2="map" scale="18" xChannelSelector="R" yChannelSelector="G" result="dispR"/>
      <feDisplacementMap in="SourceGraphic" in2="map" scale="14" xChannelSelector="R" yChannelSelector="G" result="dispG"/>
      <feDisplacementMap in="SourceGraphic" in2="map" scale="10" xChannelSelector="R" yChannelSelector="G" result="dispB"/>
      <feColorMatrix in="dispR" type="matrix" values="1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0" result="r"/>
      <feColorMatrix in="dispG" type="matrix" values="0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0" result="g"/>
      <feColorMatrix in="dispB" type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0" result="b"/>
      <feBlend in="r" in2="g" mode="screen" result="rg"/>
      <feBlend in="rg" in2="b" mode="screen"/>
    </filter>
  `
  svg.appendChild(defs)
  return svg
}

function singleRowButtons(track: HTMLElement): HTMLButtonElement[] | null {
  const buttons = [...track.querySelectorAll<HTMLButtonElement>(':scope > button')]
  if (buttons.length < 2) return null
  const rects = buttons.map(b => b.getBoundingClientRect())
  const baseY = rects[0].top + rects[0].height / 2
  if (rects.some(r => r.width === 0 || Math.abs(r.top + r.height / 2 - baseY) > 8)) return null
  return buttons
}

function nearestEnabled(buttons: HTMLButtonElement[], rects: DOMRect[], centerX: number): number {
  let best = -1
  let bestDist = Infinity
  for (let i = 0; i < buttons.length; i++) {
    if (buttons[i].disabled) continue
    const dist = Math.abs(rects[i].left + rects[i].width / 2 - centerX)
    if (dist < bestDist) {
      bestDist = dist
      best = i
    }
  }
  return best
}

interface ActiveDrag {
  track: HTMLElement
  lens: HTMLSpanElement
  buttons: HTMLButtonElement[]
  rects: DOMRect[]
  trackRect: DOMRect
  pointerId: number
  startX: number
  lastX: number
  dragged: boolean
  hovered: number
  currentWidth: number
  currentX: number
}

export function installGlassLens(): () => void {
  let filterSvg: SVGSVGElement | null = null
  let active: ActiveDrag | null = null
  let finishSettling: (() => void) | undefined

  function ensureFilter() {
    if (filterSvg) return
    filterSvg = createFilterSvg()
    if (filterSvg) document.body.appendChild(filterSvg)
  }

  function clearHover(state: ActiveDrag) {
    if (state.hovered >= 0 && state.buttons[state.hovered]) {
      delete state.buttons[state.hovered].dataset.lensHover
      state.hovered = -1
    }
  }

  function applyLens(state: ActiveDrag, centerX: number, width: number, stretch = 1) {
    const overhang = 2
    const lensW = width + 2 * overhang
    const left = Math.max(-overhang, Math.min(state.trackRect.width - lensW + overhang, centerX - lensW / 2))
    state.currentX = left
    state.currentWidth = width
    state.lens.style.setProperty('--lens-x', `${left.toFixed(1)}px`)
    state.lens.style.setProperty('--lens-w', `${lensW.toFixed(1)}px`)
    state.lens.style.setProperty('--lens-sx', stretch.toFixed(3))
  }

  function cleanup(immediate = true) {
    finishSettling?.()
    if (!active) return
    const state = active
    active = null
    clearHover(state)
    const remove = () => {
      state.lens.remove()
      delete state.track.dataset.lens
    }
    if (immediate) remove()
    else {
      state.track.dataset.lens = 'settling'
      function finish() {
        clearTimeout(timer)
        finishSettling = undefined
        remove()
      }
      const timer = window.setTimeout(finish, SETTLE_MS)
      finishSettling = finish
    }
  }

  function onPointerDown(event: PointerEvent) {
    if (event.button !== 0 || !glassEnabled()) return
    const target = event.target as Element | null
    const button = target?.closest('.segmented > button') as HTMLButtonElement | null
    if (!button || button.disabled) return
    const track = button.parentElement as HTMLElement
    const buttons = singleRowButtons(track)
    if (!buttons) return

    cleanup(true)
    ensureFilter()

    const trackRect = track.getBoundingClientRect()
    const rects = buttons.map(b => b.getBoundingClientRect())
    const startIdx = buttons.indexOf(button)
    if (startIdx < 0) return

    const lens = document.createElement('span')
    lens.className = 'glass-lens'
    lens.setAttribute('aria-hidden', 'true')
    track.appendChild(lens)
    track.dataset.lens = 'active'

    const state: ActiveDrag = {
      track,
      lens,
      buttons,
      rects,
      trackRect,
      pointerId: event.pointerId,
      startX: event.clientX,
      lastX: event.clientX,
      dragged: false,
      hovered: startIdx,
      currentWidth: rects[startIdx].width,
      currentX: 0,
    }
    button.dataset.lensHover = 'true'
    const btnCenter = rects[startIdx].left - trackRect.left + rects[startIdx].width / 2
    applyLens(state, btnCenter, rects[startIdx].width, 1)
    active = state
  }

  function onPointerMove(event: PointerEvent) {
    const state = active
    if (!state || event.pointerId !== state.pointerId) return
    if (!state.track.isConnected || !state.lens.isConnected) {
      cleanup(true)
      return
    }
    const dx = event.clientX - state.startX
    if (!state.dragged && Math.abs(dx) >= DRAG_THRESHOLD) {
      state.dragged = true
      state.track.dataset.lens = 'dragging'
      try {
        state.track.setPointerCapture(event.pointerId)
      } catch {
        // Synthetic or detached pointers may reject capture safely.
      }
    }
    if (!state.dragged) return

    const speed = Math.abs(event.clientX - state.lastX)
    state.lastX = event.clientX
    const stretch = Math.min(1.05, 1 + speed * 0.004)
    const relX = event.clientX - state.trackRect.left
    const idx = nearestEnabled(state.buttons, state.rects, event.clientX)
    if (idx >= 0) {
      if (state.hovered !== idx) {
        clearHover(state)
        state.hovered = idx
        state.buttons[idx].dataset.lensHover = 'true'
      }
      const targetW = state.rects[idx].width
      const blendedW = state.currentWidth + (targetW - state.currentWidth) * 0.25
      applyLens(state, relX, blendedW, stretch)
    } else {
      applyLens(state, relX, state.currentWidth, stretch)
    }
  }

  function onPointerUp(event: PointerEvent) {
    const state = active
    if (!state || event.pointerId !== state.pointerId) return
    const wasDragged = state.dragged
    const idx = wasDragged
      ? nearestEnabled(state.buttons, state.rects, event.clientX)
      : state.hovered

    if (idx >= 0 && state.rects[idx]) {
      const targetRect = state.rects[idx]
      const center = targetRect.left - state.trackRect.left + targetRect.width / 2
      applyLens(state, center, targetRect.width, 1)
    }
    clearHover(state)

    if (wasDragged) {
      const suppress = (clickEvent: MouseEvent) => {
        if (state.track.contains(clickEvent.target as Node)) {
          clickEvent.preventDefault()
          clickEvent.stopPropagation()
        }
      }
      window.addEventListener('click', suppress, true)
      window.setTimeout(() => window.removeEventListener('click', suppress, true), 0)

      if (idx >= 0 && state.buttons[idx].getAttribute('aria-pressed') !== 'true') {
        // Trigger after releasing the capture suppressor
        const targetBtn = state.buttons[idx]
        window.setTimeout(() => {
          if (targetBtn.isConnected && !targetBtn.disabled) targetBtn.click()
        }, 0)
      }
    }

    cleanup(false)
  }

  function onPointerCancel(event: PointerEvent) {
    if (active && event.pointerId === active.pointerId) cleanup(true)
  }

  function onLostPointerCapture(event: PointerEvent) {
    if (active && event.pointerId === active.pointerId) cleanup(true)
  }

  function onWindowBlur() {
    cleanup(true)
  }

  document.addEventListener('pointerdown', onPointerDown, true)
  document.addEventListener('pointermove', onPointerMove, true)
  document.addEventListener('pointerup', onPointerUp, true)
  document.addEventListener('pointercancel', onPointerCancel, true)
  document.addEventListener('lostpointercapture', onLostPointerCapture, true)
  window.addEventListener('blur', onWindowBlur)

  return () => {
    document.removeEventListener('pointerdown', onPointerDown, true)
    document.removeEventListener('pointermove', onPointerMove, true)
    document.removeEventListener('pointerup', onPointerUp, true)
    document.removeEventListener('pointercancel', onPointerCancel, true)
    document.removeEventListener('lostpointercapture', onLostPointerCapture, true)
    window.removeEventListener('blur', onWindowBlur)
    cleanup(true)
    filterSvg?.remove()
    filterSvg = null
  }
}
