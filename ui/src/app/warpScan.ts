// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'
import type { WarpScan } from './types'

// Progress comes several times a second. It's kept out of the app's own state, so only what shows it renders again.
let scan: WarpScan | null = null
const listeners = new Set<() => void>()

export function setWarpScan(next: WarpScan | null) {
  scan = next
  listeners.forEach((f) => f())
}

export function useWarpScan() {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f)
      return () => listeners.delete(f)
    },
    () => scan,
  )
}

// The last setup whose end was on screen. One that ended unseen is shown before a new one starts.
let seen = 0
export const endSeen = (s: WarpScan) => seen === s.started_at
export function markEndSeen(s: WarpScan) {
  seen = s.started_at
}

/** Whether a setup was asked for by this server, also once the repair gave it a new id. No server means a plain setup. */
export const scanIsFor = (s: WarpScan, id: string | undefined) => (s.repair ?? undefined) === id || (!!id && s.found.some((f) => f.repaired && f.id === id))

export const scanRunning = (s: WarpScan | null) => !!s && s.stage !== 'done' && s.stage !== 'failed' && s.stage !== 'cancelled'
