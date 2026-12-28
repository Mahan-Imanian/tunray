// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { Backend, EngineEvent, LinkStatus, Request } from './types'
import { createDemoBackend } from './demo'
import { VIEW_KEY } from './view'

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window && !new URLSearchParams(location.search).has('demo')

function createTauriBackend(): Backend {
  const core = import('@tauri-apps/api/core')
  const event = import('@tauri-apps/api/event')
  const sub = <T,>(name: string, cb: (p: T) => void) => {
    let off: (() => void) | null = null
    let dead = false
    event.then(({ listen }) =>
      listen<T>(name, (e) => cb(e.payload)).then((u) => {
        if (dead) u()
        else off = u
      }),
    )
    return () => {
      dead = true
      off?.()
    }
  }
  return {
    kind: 'tauri',
    rpc: async <T,>(req: Request) => (await core).invoke<T>('rpc', { req }),
    onEvent: (cb) => sub<EngineEvent>('vpnd-event', cb),
    onStatus: (cb) => {
      const off = sub<LinkStatus>('vpnd-status', cb)
      // The shell may reach the engine before this page subscribes, so ask until it is up.
      let stop = false
      const poll = async () => {
        const { invoke } = await core
        while (!stop) {
          const s = await invoke<LinkStatus>('link_status').catch(() => ({ connected: false }))
          if (s.connected) return cb(s)
          await new Promise((r) => setTimeout(r, 50))
        }
      }
      void poll()
      return () => {
        stop = true
        off()
      }
    },
  }
}

export const backend: Backend = isTauri ? createTauriBackend() : createDemoBackend()

export function revealReport(path: string) {
  if (!isTauri) return
  void import('@tauri-apps/api/core').then(({ invoke }) => invoke('reveal_report', { path })).catch(() => {})
}

/** The first stage shows the window. */
export async function getAutostart(): Promise<boolean | null> {
  if (!isTauri) return null
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<boolean>('get_autostart').catch(() => null)
}

export async function setAutostart(enabled: boolean) {
  const { invoke } = await import('@tauri-apps/api/core')
  await invoke('set_autostart', { enabled })
}

export function openLink(url: string) {
  if (!isTauri) return void window.open(url, '_blank', 'noopener')
  void import('@tauri-apps/api/core').then(({ invoke }) => invoke('open_link', { url })).catch(() => {})
}

export function mark(stage: 'paint' | 'servers') {
  if (!isTauri) return
  void import('@tauri-apps/api/core').then(({ invoke }) => invoke('app_ready', { stage, origin: performance.timeOrigin })).catch(() => {})
}

/**
 * Matches the title bar and the window's first paint to the page's theme, so nothing flashes.
 * `follow` leaves the window theme to Windows, so prefers-color-scheme keeps tracking it.
 */
export function setWindowTheme(theme: 'light' | 'dark', follow: boolean) {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return
  void import('@tauri-apps/api/core').then(({ invoke }) => invoke('set_window_theme', { theme, follow })).catch(() => {})
}

/** The tray menu, tooltip and notifications in the app's language. The shell keeps them for later starts. */
export function setTrayLabels(labels: Record<string, string>) {
  if (!isTauri) return
  void import('@tauri-apps/api/core').then(({ invoke }) => invoke('set_tray_labels', { labels })).catch(() => {})
}

/**
 * Starts or stops the live traffic events. In the app the shell decides, since the tray tooltip may want them too,
 * and the engine reads its counters only while someone does.
 */
export function watchTraffic(on: boolean) {
  if (!isTauri) return void backend.rpc({ type: 'watch_traffic', on }).catch(() => {})
  void import('@tauri-apps/api/core').then(({ invoke }) => invoke('watch_traffic', { on })).catch(() => {})
}

let lastView = ''

/**
 * Keeps the view in a file of the app's own as soon as it changes. The browser writes its storage to disk late, and a
 * Windows shutdown or an update would lose the last pick.
 */
export function keepView(view: string) {
  if (!isTauri || view === lastView) return
  lastView = view
  void import('@tauri-apps/api/core').then(({ invoke }) => invoke('save_view', { view })).catch(() => {})
}

/** Puts the kept view where the page reads it, before the first render. */
export async function restoreView() {
  if (!isTauri) return
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    const view = await invoke<string | null>('load_view')
    if (view) localStorage.setItem(VIEW_KEY, view)
  } catch {
    // the page's own storage still has a view
  }
}

/** Whether the tray tooltip shows the live speed. Null in the browser preview, which has no tray. */
export async function getTraySpeed(): Promise<boolean | null> {
  if (!isTauri) return null
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<boolean>('get_tray_speed').catch(() => null)
}

export async function setTraySpeed(enabled: boolean) {
  const { invoke } = await import('@tauri-apps/api/core')
  await invoke('set_tray_speed', { enabled })
}

export type TrayRequest = { type: 'vpn' } | { type: 'connect'; id: string; auto: boolean }

/** Asks the shell for what the tray left for the window: VPN mode, or a connect that needs its service set up first. */
export async function takeTrayRequest(): Promise<TrayRequest | null> {
  if (!isTauri) return null
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<TrayRequest | null>('take_tray_request').catch(() => null)
}

/** Calls back when the tray leaves something for the window. */
export function onTrayRequest(cb: () => void): () => void {
  if (!isTauri) return () => {}
  let off: (() => void) | null = null
  let dead = false
  void import('@tauri-apps/api/event').then(({ listen }) =>
    listen('tray-request', () => cb()).then((u) => {
      if (dead) u()
      else off = u
    }),
  )
  return () => {
    dead = true
    off?.()
  }
}

export type HotkeyAction = 'toggle' | 'show'
/** The saved global shortcuts, like "Ctrl+Alt+V", and those Windows refused at start because another app has them. */
export type Hotkeys = { toggle: string | null; show: string | null; refused: HotkeyAction[]; wayland?: boolean }

// The browser preview keeps them in memory. Only the shell can register real ones.
let demoHotkeys: Hotkeys = { toggle: null, show: null, refused: [] }

// The shell runs commands side by side, so pausing and saving go one at a time in the order asked.
// Otherwise a resume from one field could land after the pause of the next and run a shortcut mid-recording.
let hotkeyQueue: Promise<unknown> = Promise.resolve()
function queued<T>(job: () => Promise<T>): Promise<T> {
  const run = hotkeyQueue.then(job, job)
  hotkeyQueue = run.catch(() => {})
  return run
}

export async function getHotkeys(): Promise<Hotkeys> {
  if (!isTauri) return demoHotkeys
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<Hotkeys>('get_hotkeys')
}

/** Rejects with a code: invalid, needs_modifier, same_as_other or in_use. */
export async function setHotkey(action: HotkeyAction, keys: string | null): Promise<Hotkeys> {
  if (!isTauri) {
    const other = action === 'toggle' ? demoHotkeys.show : demoHotkeys.toggle
    if (keys && keys === other) throw 'same_as_other'
    demoHotkeys = { ...demoHotkeys, [action]: keys, refused: demoHotkeys.refused.filter((a) => a !== action) }
    return demoHotkeys
  }
  return queued(async () => {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke<Hotkeys>('set_hotkey', { action, keys })
  })
}

/** Lets go of the shortcuts while new keys are recorded, so pressing one records it instead of running it. */
export async function pauseHotkeys(paused: boolean): Promise<Hotkeys | null> {
  if (!isTauri) return null
  return queued(async () => {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke<Hotkeys>('pause_hotkeys', { paused })
  }).catch(() => null)
}
