// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Text that wraps gets a slightly smaller size (down to 90%) when that saves a line.
const TARGETS = '.hy small, .hy p, .hy .cm-hint, .hy .sub, .hy-dlg p, .hy-dlg small, .hy .checks li, .hy dd'
const STEPS = [0.96, 0.93, 0.9]

function lines(el: HTMLElement, lh: number) {
  return Math.round(el.getBoundingClientRect().height / lh)
}

function fitOne(el: HTMLElement) {
  const key = `${el.clientWidth}|${el.textContent?.length ?? 0}`
  if (el.dataset.fitKey === key) return
  el.dataset.fitKey = key
  el.style.fontSize = ''
  const cs = getComputedStyle(el)
  if (cs.display === 'inline' || cs.whiteSpace === 'nowrap' || el.closest('.fit, [contenteditable], textarea')) return
  const base = parseFloat(cs.fontSize)
  const lh = parseFloat(cs.lineHeight) || base * 1.35
  const before = lines(el, lh)
  if (before < 2) return
  for (const s of STEPS) {
    el.style.fontSize = `${(base * s).toFixed(2)}px`
    if (lines(el, lh) < before) return
  }
  el.style.fontSize = ''
}

let queued = 0
function run() {
  queued = 0
  const vh = window.innerHeight
  document.querySelectorAll<HTMLElement>(TARGETS).forEach((el) => {
    const r = el.getBoundingClientRect()
    if (r.width > 0 && r.bottom > -200 && r.top < vh + 200) fitOne(el)
  })
}

export function schedule() {
  if (!queued) queued = window.setTimeout(() => requestAnimationFrame(run), 120)
}

export function startAutofit() {
  // Ticking clocks never need refitting, and skipping them keeps an idle window idle.
  const ticking = (n: Node) => !!(n.nodeType === 1 ? (n as Element) : n.parentElement)?.closest('time')
  new MutationObserver((records) => {
    if (records.some((r) => !ticking(r.target))) schedule()
  }).observe(document.body, { childList: true, subtree: true, characterData: true })
  window.addEventListener('resize', schedule)
  document.addEventListener('scroll', schedule, { capture: true, passive: true })
  schedule()
}
