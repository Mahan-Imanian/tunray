// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useSyncExternalStore } from 'react'

export type UpdateInfo = { version: string; notes: string; date: string | null; url: string }
export type UpdatePhase =
  | { kind: 'idle' }
  | { kind: 'checking' }
  | { kind: 'up_to_date'; at: number }
  | { kind: 'downloading'; info: UpdateInfo; done: number; total: number | null }
  | { kind: 'ready'; info: UpdateInfo }
  | { kind: 'available'; info: UpdateInfo }
  | { kind: 'failed'; message: string }
export type UpdateOutcome = { version: string; ok: boolean; reconnect: string | null }
export type Updates = { current: string; auto: boolean; portable: boolean; phase: UpdatePhase; restarting: boolean }

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window && !new URLSearchParams(location.search).has('demo')

let state: Updates | null = null
let outcome: UpdateOutcome | null = null
const listeners = new Set<() => void>()
const emit = () => listeners.forEach((l) => l())
const patch = (p: Partial<Updates>) => {
  if (state) state = { ...state, ...p }
  emit()
}

async function shell<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<T>(cmd, args)
}

let started = false
function start() {
  if (started || !isTauri) return
  started = true
  void shell<Updates & { outcome: UpdateOutcome | null }>('update_state').then((s) => {
    outcome = s.outcome
    state = { current: s.current, auto: s.auto, portable: s.portable, phase: s.phase, restarting: false }
    emit()
  })
  void import('@tauri-apps/api/event').then(({ listen }) => {
    void listen<UpdatePhase>('update-state', (e) => patch({ phase: e.payload, restarting: false }))
    void listen('update-restarting', () => patch({ restarting: true }))
  })
}

function subscribe(l: () => void) {
  start()
  listeners.add(l)
  return () => listeners.delete(l)
}

/** Shared by the sidebar, Settings and the after-restart message. Null outside the desktop app. */
export function useUpdates() {
  return useSyncExternalStore(subscribe, () => state)
}

/** What happened to the update started before this launch, handed out once. */
export function takeOutcome() {
  const o = outcome
  outcome = null
  return o
}

export const updateActions = {
  check: () => shell<void>('update_check'),
  restart: () => {
    patch({ restarting: true })
    return shell<void>('update_restart').catch((e) => {
      patch({ restarting: false })
      throw e
    })
  },
  setAuto: async (enabled: boolean) => {
    await shell<void>('update_set_auto', { enabled })
    patch({ auto: enabled })
  },
}

/** The bold lead of each bullet under "Highlights" in the release notes, at most four. */
export function highlights(notes: string): string[] {
  const lines = notes.split(/\r?\n/)
  const start = lines.findIndex((l) => /highlights/i.test(l))
  const out: string[] = []
  for (const l of lines.slice(start + 1)) {
    if (/^\s*[-*]\s+/.test(l)) {
      const body = l.replace(/^\s*[-*]\s+/, '')
      const lead = body.match(/^\*\*(.+?)\*\*/)?.[1] ?? body.split(/(?<=\.)\s/)[0]
      out.push(lead.replace(/\*\*/g, '').replace(/[.,]$/, ''))
    } else if (out.length && l.trim() !== '') {
      break
    }
    if (out.length === 4) break
  }
  return out
}
