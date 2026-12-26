// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useLayoutEffect, useRef } from 'react'

/** Text never goes below this, in pixels. */
const SMALLEST = 12

const mins = new WeakMap<Element, number>()

/** Clears every size, then measures all, then sets the new ones, so a screen of labels costs one layout. */
function fitAll(els: HTMLElement[]) {
  for (const el of els) el.style.fontSize = ''
  const sizes = els.map((el) => {
    if (el.scrollWidth <= el.clientWidth + 0.5) return null
    const full = parseFloat(getComputedStyle(el).fontSize)
    const scale = Math.max(mins.get(el) ?? 1, el.clientWidth / el.scrollWidth)
    return `${Math.max(Math.min(SMALLEST, full), Math.floor(full * scale * 10) / 10)}px`
  })
  els.forEach((el, i) => {
    const size = sizes[i]
    if (size) el.style.fontSize = size
  })
}

// One observer for every fitted label. It reports a new label once at first, after layout and before the screen draws.
const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver((es) => fitAll(es.map((e) => e.target as HTMLElement))) : null

/** A one-line label that first shrinks its text (down to `min` of its size) and only then ends in an ellipsis. */
export function Fit({ text, min = 0.82, className, title }: { text: string; min?: number; className?: string; title?: string }) {
  const ref = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    mins.set(el, min)
    ro?.observe(el)
    return () => ro?.unobserve(el)
  }, [text, min])
  return (
    <span ref={ref} dir="auto" className={`fit${className ? ` ${className}` : ''}`} title={title ?? text}>
      {text}
    </span>
  )
}
