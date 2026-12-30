// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useCallback, useEffect, useSyncExternalStore } from 'react'
import { getAutostart, getHotkeys, getTraySpeed, type Hotkeys } from '../backend'
import type { Request, Settings } from '../types'
import type { PageCtx } from './common'

type Call = <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>

// One copy for every page, kept between visits, so a page opens on the last known settings instead of waiting.
let cached: Settings | null = null
let pending = 0
const listeners = new Set<() => void>()
const emit = () => listeners.forEach((l) => l())
const subscribe = (l: () => void) => {
  listeners.add(l)
  return () => void listeners.delete(l)
}
const set = (s: Settings) => {
  cached = s
  emit()
}

/** Fetches the settings in the background, so the first visit to a settings page doesn't wait either. */
export function primeSettings(call: Call) {
  void call<Settings>({ type: 'get_settings' }, { quiet: true })
    .then((s) => pending === 0 && set(s))
    .catch(() => {})
  void loadPrefs()
  void loadHotkeys()
}

// Saves run one after another, so an older one can't land after a newer one.
let queue: Promise<unknown> = Promise.resolve()

export function useSettings(ctx: PageCtx) {
  const settings = useSyncExternalStore(subscribe, () => cached)
  const { engineDown, call } = ctx
  useEffect(() => {
    if (engineDown) return
    // Shown at once from the copy, and refreshed in case something else changed them.
    call<Settings>({ type: 'get_settings' }, { quiet: true })
      .then((s) => pending === 0 && set(s))
      .catch(() => {})
  }, [engineDown, call])
  const save = useCallback(
    (next: Settings, done?: string) => {
      // The control shows the new value at once; the engine's answer replaces it, or puts the old one back.
      const before = cached
      set(next)
      pending++
      const run = queue.then(async () => {
        try {
          const { presets: _presets, ...body } = next
          const stored = await call<Settings>({ type: 'set_settings', settings: body as Settings })
          if (pending === 1) set(stored)
          void done
          return true
        } catch {
          if (pending === 1 && before) set(before)
          return false
        } finally {
          pending--
        }
      })
      queue = run
      return run
    },
    [call],
  )
  /** Fetches the settings again, after something other than this page changed them (a restored backup). */
  const reload = useCallback(
    () =>
      call<Settings>({ type: 'get_settings' }, { quiet: true })
        .then(set)
        .catch(() => {}),
    [call],
  )
  return { settings, save, saving: false, reload }
}

// The shell's own settings: start with Windows and the tray tooltip.
type Prefs = { autostart: boolean | null; traySpeed: boolean | null; loaded: boolean }
let prefs: Prefs = { autostart: null, traySpeed: null, loaded: false }
const prefListeners = new Set<() => void>()
const setPrefs = (p: Partial<Prefs>) => {
  prefs = { ...prefs, ...p }
  prefListeners.forEach((l) => l())
}

function loadPrefs() {
  return Promise.all([getAutostart(), getTraySpeed()]).then(([autostart, traySpeed]) => setPrefs({ autostart, traySpeed, loaded: true }))
}

export function useShellPrefs() {
  const p = useSyncExternalStore(
    (l) => {
      prefListeners.add(l)
      return () => void prefListeners.delete(l)
    },
    () => prefs,
  )
  useEffect(() => {
    void loadPrefs()
  }, [])
  return { ...p, setAutostartShown: (v: boolean) => setPrefs({ autostart: v }), setTraySpeedShown: (v: boolean) => setPrefs({ traySpeed: v }) }
}

// Kept between visits too, so the page has its full height from the start.
let hotkeys: Hotkeys | null = null
const hotkeyListeners = new Set<() => void>()
export const setHotkeys = (h: Hotkeys) => {
  hotkeys = h
  hotkeyListeners.forEach((l) => l())
}

function loadHotkeys() {
  return getHotkeys()
    .then(setHotkeys)
    .catch(() => {})
}

export function useHotkeys() {
  useEffect(() => {
    void loadHotkeys()
  }, [])
  return useSyncExternalStore(
    (l) => {
      hotkeyListeners.add(l)
      return () => void hotkeyListeners.delete(l)
    },
    () => hotkeys,
  )
}
