// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { backend } from './backend'
import { explainFailure } from './failures'
import type { ActivityEntry, EngineEvent, LinkStatus, LogLine, Request, Snapshot } from './types'

const MAX_LOGS = 2000

export const PROTOCOL_VERSION = 1

export function useEngine() {
  const [snap, setSnap] = useState<Snapshot | null>(null)
  const [link, setLink] = useState<LinkStatus>({ connected: false })
  const [error, setError] = useState<string | null>(null)
  const [activity, setActivity] = useState<Map<string, ActivityEntry>>(() => new Map())
  const [logs, setLogs] = useState<LogLine[]>([])
  const onFinishRef = useRef<((e: Extract<EngineEvent, { type: 'test_finished' }>) => void) | null>(null)

  useEffect(() => {
    const offEv = backend.onEvent((e) => {
      switch (e.type) {
        case 'state':
          setSnap(e.snapshot)
          break
        case 'test_result':
          setSnap((s) => {
            if (!s) return s
            const servers = s.servers.map((x) => (x.id === e.id ? { ...x, [e.kind]: e.result, tested_at: Date.now() } : x))
            return { ...s, servers, testing: s.testing && { ...s.testing, done: e.done, total: e.total } }
          })
          break
        case 'test_finished':
          onFinishRef.current?.(e)
          break
        case 'notice': {
          // Connecting, disconnecting and applied settings already show in the window itself.
          if (e.level === 'success' || e.title === 'Disconnected' || e.title === 'Settings applied') break
          const f = e.level === 'error' ? toast.error : e.level === 'warning' || e.level === 'warn' ? toast.warning : e.level === 'success' ? toast.success : toast
          if (e.kind) {
            const failure = explainFailure(e)
            // One toast per kind of failure, so a repeat replaces it instead of stacking up.
            f(failure.title, { id: `notice-${e.kind}`, description: failure.description })
            break
          }
          f(e.title, { id: `notice-${e.title}`, description: e.detail ?? undefined })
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
      }
    })
    const offSt = backend.onStatus((s) => {
      setLink(s)
      if (!s.connected) return
      backend
        .rpc<Snapshot>({ type: 'hello', version: PROTOCOL_VERSION })
        .then((x) => {
          setSnap(x)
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
      backend.rpc<Snapshot>({ type: 'get_state' }).then(setSnap).catch(() => {})
    }
    document.addEventListener('visibilitychange', onVisible)
    return () => {
      offEv()
      offSt()
      document.removeEventListener('visibilitychange', onVisible)
    }
  }, [])

  const call = useCallback(async <T = unknown,>(req: Request, opts: { quiet?: boolean } = {}) => {
    try {
      return await backend.rpc<T>(req)
    } catch (e) {
      if (!opts.quiet) toast.error(String(e), { id: `error-${String(e)}` })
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

  return { snap, link, error, call, onFinishRef, kind: backend.kind, activity, logs, clearActivity, clearLogs }
}
