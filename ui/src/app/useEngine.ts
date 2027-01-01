// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useCallback, useEffect, useRef, useState } from 'react'
import { backend } from './backend'
import { explainFailure } from './failures'
import { known } from './i18n'
import { dismiss, engineText, notify } from './notify'
import { addResult, applyBatch, emptyBatch, keepSame } from './results'
import { setWarpScan } from './warpScan'
import type { ActivityEntry, EngineEvent, LinkStatus, LogLine, Request, Snapshot, Traffic } from './types'

const MAX_LOGS = 2000
/** Seconds of live speed kept for the Overview's chart. */
const MAX_RATES = 60
/** A longer pause between readings starts the chart again. */
const GAP_MS = 5000

/** The latest live traffic and the speeds of the last minute. Empty while disconnected. */
export type TrafficState = { now: Traffic | null; history: { at: number; down: number; up: number }[] }
/** Results that arrive within this time are drawn together. */
const BATCH_MS = 100
const NO_TRAFFIC: TrafficState = { now: null, history: [] }
const QUIET = new Set(['Disconnected', 'Settings applied'])
const SETTLED_BY_CONNECT = ['connect_failed', 'switch_failed', 'vpn_failed', 'vpn_blocked', 'server_down', 'rules_unmet', 'kill_switch_blocking', 'vpn_retrying', 'engine_retrying', 'gave_up', 'gave_up_blocked']

export const PROTOCOL_VERSION = 1

export function useEngine() {
  const [snap, setSnap] = useState<Snapshot | null>(null)
  const [link, setLink] = useState<LinkStatus>({ connected: false })
  const [error, setError] = useState<string | null>(null)
  const [activity, setActivity] = useState<Map<string, ActivityEntry>>(() => new Map())
  const [logs, setLogs] = useState<LogLine[]>([])
  const [traffic, setTraffic] = useState<TrafficState>(NO_TRAFFIC)
  const onFinishRef = useRef<((e: Extract<EngineEvent, { type: 'test_finished' }>) => void) | null>(null)
  const onMovedRef = useRef<((from: string, to: string) => void) | null>(null)

  useEffect(() => {
    let batch = emptyBatch()
    let timer: ReturnType<typeof setTimeout> | undefined
    const flush = () => {
      clearTimeout(timer)
      timer = undefined
      if (!batch.changes.size && !batch.progress) return
      const b = batch
      batch = emptyBatch()
      setSnap((s) => s && applyBatch(s, b))
    }
    const later = () => {
      timer ??= setTimeout(flush, BATCH_MS)
    }
    const replace = (next: Snapshot) => {
      flush()
      setSnap((s) => (s ? { ...next, servers: keepSame(s.servers, next.servers) } : next))
    }
    const offEv = backend.onEvent((e) => {
      switch (e.type) {
        case 'state':
          replace(e.snapshot)
          setWarpScan(e.snapshot.warp_scan ?? null)
          // A new connection counts from zero.
          if (e.snapshot.conn?.phase !== 'on') setTraffic(NO_TRAFFIC)
          // A failure toast stays until closed, so it goes once a connection is up again.
          if (e.snapshot.conn?.phase === 'on') for (const kind of SETTLED_BY_CONNECT) dismiss(`notice-${kind}`)
          // The window shows the block itself, so its toast goes once the block ends.
          if (!e.snapshot.conn?.blocked || e.snapshot.conn.gave_up) dismiss('notice-kill_switch_blocking')
          if (!e.snapshot.conn?.blocked) dismiss('notice-gave_up_blocked')
          if (!e.snapshot.conn?.retrying) for (const kind of ['vpn_retrying', 'engine_retrying']) dismiss(`notice-${kind}`)
          break
        case 'test_result':
          addResult(batch, e.id, { [e.kind]: e.result, tested_at: Date.now() }, { done: e.done, total: e.total })
          later()
          break
        case 'warp_scan':
          setWarpScan(e.scan)
          break
        case 'server_moved':
          onMovedRef.current?.(e.from, e.to)
          break
        case 'speed_result':
          // A connection's own test isn't part of a run, and comes with no progress.
          addResult(batch, e.id, { speed: e.result, speed_at: Date.now() }, e.total ? { done: e.done, total: e.total } : null)
          later()
          break
        case 'test_finished':
          flush()
          onFinishRef.current?.(e)
          break
        case 'notice': {
          if (e.level === 'success') break
          // Disconnecting and applied settings already show in the window itself. Failures always carry a kind.
          if (!e.kind && QUIET.has(e.title)) break
          const level = e.level === 'error' ? 'error' : e.level === 'warning' || e.level === 'warn' ? 'warning' : 'info'
          if (e.kind || e.cause) {
            const f = explainFailure(e)
            // The user is in the other VPN's window when these come.
            const away = e.kind === 'gave_way' || e.kind === 'other_vpn_blocked'
            // One toast per kind of failure, so a repeat replaces it instead of stacking up.
            notify(level, f.title, { id: `notice-${e.kind ?? e.title}`, lead: f.lead, detail: f.detail, action: f.action, logs: level === 'error', persist: level === 'error' || away })
            break
          }
          // Only errors get the technical box. Other notices read as plain text.
          const more = level === 'error' ? engineText(e.detail) : { lead: e.detail ? known(e.detail) : undefined }
          notify(level, known(e.title), { id: `notice-${e.title}`, ...more, logs: level === 'error' })
          break
        }
        case 'log':
          setLogs((l) => (l.length >= MAX_LOGS ? [...l.slice(l.length - MAX_LOGS + 1), e.entry] : [...l, e.entry]))
          break
        case 'activity':
          setActivity((m) => {
            const n = new Map(m)
            for (const a of e.entries) n.set(a.host, a)
            return n
          })
          break
        case 'health':
          setSnap((s) => (s ? { ...s, health: [...(s.health ?? []).slice(-59), e.point] } : s))
          break
        case 'traffic': {
          const now: Traffic = { up_per_sec: e.up_per_sec, down_per_sec: e.down_per_sec, up_total: e.up_total, down_total: e.down_total }
          const at = Date.now()
          // After a pause in watching, the old points would join the new ones as if no time had passed.
          setTraffic((tr) => {
            const last = tr.history[tr.history.length - 1]
            const kept = last && at - last.at <= GAP_MS ? tr.history.slice(-(MAX_RATES - 1)) : []
            return { now, history: [...kept, { at, down: now.down_per_sec, up: now.up_per_sec }] }
          })
          break
        }
      }
    })
    const offSt = backend.onStatus((s) => {
      setLink(s)
      if (!s.connected) return
      backend
        .rpc<Snapshot>({ type: 'hello', version: PROTOCOL_VERSION })
        .then((x) => {
          replace(x)
          setWarpScan(x.warp_scan ?? null)
          setError(null)
          return Promise.all([backend.rpc<ActivityEntry[]>({ type: 'get_activity' }), backend.rpc<LogLine[]>({ type: 'get_logs' })])
        })
        .then(([a, l]) => {
          setActivity(new Map(a.map((x) => [x.host, x])))
          setLogs(l)
        })
        .catch((e) => setError(String(e)))
    })
    // The page is suspended while the window sits in the tray, so catch up when it comes back.
    const onVisible = () => {
      if (document.visibilityState !== 'visible') return
      backend.rpc<Snapshot>({ type: 'get_state' }).then(replace).catch(() => {})
    }
    document.addEventListener('visibilitychange', onVisible)
    return () => {
      clearTimeout(timer)
      offEv()
      offSt()
      document.removeEventListener('visibilitychange', onVisible)
    }
  }, [])

  const call = useCallback(async <T = unknown,>(req: Request, opts: { quiet?: boolean } = {}) => {
    try {
      return await backend.rpc<T>(req)
    } catch (e) {
      if (!opts.quiet) notify('error', known(String(e)), { id: `error-${String(e)}` })
      throw e
    }
  }, [])

  const clearActivity = useCallback(() => {
    setActivity(new Map())
    void backend.rpc({ type: 'clear_activity' }).catch(() => {})
  }, [])
  const clearLogs = useCallback(() => {
    setLogs([])
    void backend.rpc({ type: 'clear_logs' }).catch(() => {})
  }, [])

  return { snap, link, error, call, onFinishRef, onMovedRef, kind: backend.kind, activity, logs, clearActivity, clearLogs, traffic }
}
