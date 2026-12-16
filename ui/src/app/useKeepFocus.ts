// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, type RefObject } from 'react'

/** Keeps the keyboard inside a panel: when a change takes the focused control away, its main button gets the focus. */
export function useKeepFocus(panel: RefObject<HTMLElement | null>, change: unknown) {
  useEffect(() => {
    const el = panel.current
    // The dialog takes a lost focus back a moment later, so this looks after it.
    const at = setTimeout(() => {
      const now = document.activeElement
      if (el && (!now || now === document.body || now.contains(el))) el.querySelector<HTMLElement>('[data-main]')?.focus()
    }, 30)
    return () => clearTimeout(at)
  }, [panel, change])
  // A toast whose button opened the dialog gives the focus back to the page as it closes.
  useEffect(() => {
    const back = (e: FocusEvent) => {
      const dialog = panel.current?.closest('[role=dialog]')
      const to = e.target as Element
      if (!dialog || dialog.contains(to) || to.closest('[data-sonner-toaster], [role=dialog], [role=listbox], [data-slot=select-content], [data-base-ui-focus-guard]')) return
      panel.current?.querySelector<HTMLElement>('[data-main]')?.focus()
    }
    document.addEventListener('focusin', back)
    return () => document.removeEventListener('focusin', back)
  }, [panel])
}
