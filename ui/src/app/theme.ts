// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'
import { setWindowTheme } from './backend'

export type ThemePref = 'system' | 'light' | 'dark'
export type Theme = 'light' | 'dark'

const KEY = 'tunray.theme'
const PREFS: ThemePref[] = ['system', 'light', 'dark']
const query = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: light)') : null

function initial(): ThemePref {
  try {
    const saved = localStorage.getItem(KEY) as ThemePref | null
    if (saved && PREFS.includes(saved)) return saved
  } catch {
    // storage can be unavailable, follow Windows
  }
  return 'system'
}

let pref: ThemePref = initial()
let resolved: Theme = 'dark'
let sent = ''
const listeners = new Set<() => void>()

function resolve(p: ThemePref): Theme {
  if (p !== 'system') return p
  return query?.matches ? 'light' : 'dark'
}

function apply() {
  const next = resolve(pref)
  resolved = next
  document.documentElement.dataset.theme = next
  // Leaving Light or Dark for System must reach the window even when the colour stays the same.
  const follow = pref === 'system'
  if (sent !== `${next}:${follow}`) {
    sent = `${next}:${follow}`
    setWindowTheme(next, follow)
  }
}
apply()

query?.addEventListener('change', () => {
  if (pref !== 'system') return
  apply()
  listeners.forEach((f) => f())
})

export function setThemePref(next: ThemePref) {
  pref = next
  try {
    localStorage.setItem(KEY, next)
  } catch {
    // not saved, the choice still applies until the app closes
  }
  apply()
  listeners.forEach((f) => f())
}

export function getThemePref() {
  return pref
}

function subscribe(f: () => void) {
  listeners.add(f)
  return () => {
    listeners.delete(f)
  }
}

/** The saved choice: System, Light or Dark. */
export function useThemePref() {
  return useSyncExternalStore(subscribe, () => pref)
}

/** The theme on screen. shadcn parts key off a .dark class, so pass this to them. */
export function useTheme() {
  return useSyncExternalStore(subscribe, () => resolved)
}

/** " dark" while the dark theme is on, to add to a class name. */
export function useDark() {
  return useTheme() === 'dark' ? ' dark' : ''
}
