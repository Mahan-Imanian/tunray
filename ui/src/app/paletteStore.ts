// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'

// Outside React's tree, so opening the command window doesn't draw the whole app again first.
let open = false
const listeners = new Set<() => void>()

export const isPaletteOpen = () => open
export function setPaletteOpen(v: boolean) {
  if (open === v) return
  open = v
  listeners.forEach((f) => f())
}
export const usePaletteOpen = () =>
  useSyncExternalStore((f) => {
    listeners.add(f)
    return () => void listeners.delete(f)
  }, isPaletteOpen)
