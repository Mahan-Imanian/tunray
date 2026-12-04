// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useLayoutEffect, useRef } from 'react'

// One observer for every fitted label keeps this cheap in long lists.
const fits = new WeakMap<Element, () => void>()
const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver((es) => es.forEach((e) => fits.get(e.target)?.())) : null

/** A one-line label that first shrinks its text (down to `min` of its size) and only then ends in an ellipsis. */
export function Fit({ text, min = 0.82, className, title }: { text: string; min?: number; className?: string; title?: string }) {
  const ref = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const fit = () => {
      el.style.fontSize = ''
      if (el.scrollWidth <= el.clientWidth + 0.5) return
      const base = parseFloat(getComputedStyle(el).fontSize)
      const scale = Math.max(min, el.clientWidth / el.scrollWidth)
      el.style.fontSize = `${Math.floor(base * scale * 10) / 10}px`
    }
    fits.set(el, fit)
    fit()
    ro?.observe(el)
    return () => {
      ro?.unobserve(el)
      fits.delete(el)
    }
  }, [text, min])
  return (
    <span ref={ref} dir="auto" className={`fit${className ? ` ${className}` : ''}`} title={title ?? text}>
      {text}
    </span>
  )
}
