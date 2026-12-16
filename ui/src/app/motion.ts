// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'

// Animations are on for everyone until they turn them off here. The Windows setting is never followed: vite.config.ts
// takes every query for it out of the build.
const KEY = 'tunray.reduce-motion'
const listeners = new Set<() => void>()

function initial() {
  try {
    return localStorage.getItem(KEY) === '1'
  } catch {
    return false
  }
}

let reduced = initial()

function apply() {
  document.documentElement.toggleAttribute('data-reduce-motion', reduced)
}
apply()

export function setReduceMotion(on: boolean) {
  reduced = on
  try {
    localStorage.setItem(KEY, on ? '1' : '0')
  } catch {
    // not saved, the choice still applies until the app closes
  }
  apply()
  listeners.forEach((f) => f())
}

export function useReduceMotion() {
  return useSyncExternalStore(
    (f) => {
      listeners.add(f)
      return () => {
        listeners.delete(f)
      }
    },
    () => reduced,
  )
}
