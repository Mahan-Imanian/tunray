// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, type RefObject } from 'react'

/** Marks a scroll area with data-before and data-after while something is cut off at that end, so the cut can fade.
 *  In a row that scrolls sideways, the mouse wheel moves it too. */
export function useEdges(ref: RefObject<HTMLElement | null>, content: unknown) {
  useEffect(() => {
    const el = ref.current
    if (!el) return
    const ends = () => {
      const row = el.scrollWidth > el.clientWidth + 2
      const at = Math.abs(row ? el.scrollLeft : el.scrollTop)
      el.toggleAttribute('data-before', at > 2)
      el.toggleAttribute('data-after', row ? at + el.clientWidth < el.scrollWidth - 2 : at + el.clientHeight < el.scrollHeight - 2)
    }
    const wheel = (e: WheelEvent) => {
      if (el.scrollWidth <= el.clientWidth + 2 || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return
      e.preventDefault()
      el.scrollLeft += document.documentElement.dir === 'rtl' ? -e.deltaY : e.deltaY
    }
    ends()
    const size = new ResizeObserver(ends)
    size.observe(el)
    el.addEventListener('scroll', ends, { passive: true })
    el.addEventListener('wheel', wheel, { passive: false })
    return () => {
      size.disconnect()
      el.removeEventListener('scroll', ends)
      el.removeEventListener('wheel', wheel)
    }
  }, [ref, content])
}
