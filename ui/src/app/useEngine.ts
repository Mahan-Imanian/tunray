import { useCallback, useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { backend } from './backend'
import type { EngineEvent, LinkStatus, Request, Snapshot } from './types'

export const PROTOCOL_VERSION = 1

export function useEngine() {
  const [snap, setSnap] = useState<Snapshot | null>(null)
  const [link, setLink] = useState<LinkStatus>({ connected: false })
  const [error, setError] = useState<string | null>(null)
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
          const f = e.level === 'error' ? toast.error : e.level === 'warn' ? toast.warning : toast
          f(e.title, { description: e.detail ?? undefined })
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
          setSnap(x)
          setError(null)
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
      if (!opts.quiet) toast.error(String(e))
      throw e
    }
  }, [])

  return { snap, link, error, call, onFinishRef, kind: backend.kind }
}
