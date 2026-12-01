import type { Backend, EngineEvent, LinkStatus, Request } from './types'
import { createDemoBackend } from './demo'

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window && !new URLSearchParams(location.search).has('demo')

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

/** Tells the shell a start-up stage was reached; the first one shows the window. */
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

export type UpdateInfo = { version: string; notes: string; date: string | null; url: string }
export type UpdateState = { current: string; check: boolean; portable: boolean; found: UpdateInfo | null; show: boolean; busy: boolean; outcome: { version: string; ok: boolean } | null }

async function shell<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<T>(cmd, args)
}

export const updates = {
  available: isTauri,
  state: () => shell<UpdateState>('update_state'),
  setCheck: (enabled: boolean) => shell<void>('update_set_check', { enabled }),
  check: () => shell<UpdateInfo | null>('update_check'),
  skip: (version: string) => shell<void>('update_skip', { version }),
  later: (version: string) => shell<void>('update_later', { version }),
  install: () => shell<void>('update_install'),
  on: <T,>(name: 'update-available' | 'update-progress' | 'update-installing' | 'update-failed', cb: (p: T) => void) => {
    let off: (() => void) | null = null
    let dead = false
    void import('@tauri-apps/api/event').then(({ listen }) =>
      listen<T>(name, (e) => cb(e.payload)).then((u) => {
        if (dead) u()
        else off = u
      }),
    )
    return () => {
      dead = true
      off?.()
    }
  },
}

/** Asks the update dialog to open, from anywhere in the app. */
export function openUpdate(info: UpdateInfo) {
  window.dispatchEvent(new CustomEvent<UpdateInfo>('tunray:update', { detail: info }))
}
