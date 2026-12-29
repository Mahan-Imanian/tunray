// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore, type ReactNode } from 'react'

// The server the open right-click menu is for. Outside React's tree, so opening it draws only the menu.
let row: string | null = null
const listeners = new Set<() => void>()

export function setMenuRow(id: string | null) {
  if (row === id) return
  row = id
  listeners.forEach((f) => f())
}

export function MenuRow({ children }: { children: (id: string | null) => ReactNode }) {
  return children(
    useSyncExternalStore(
      (f) => {
        listeners.add(f)
        return () => void listeners.delete(f)
      },
      () => row,
    ),
  )
}
