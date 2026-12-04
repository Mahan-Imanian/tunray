// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useCallback, useRef, useState } from 'react'
import { SAMPLE_SERVERS, simulateTest, type Server } from '@/data'

export type TestKind = 'ping' | 'real' | 'speed'
export type Progress = { done: number; total: number; kind: TestKind; startedAt: number }

const CITIES: [string, string, string, [number, number]][] = [
  ['DE', 'Germany', 'Frankfurt', [50.11, 8.68]],
  ['NL', 'Netherlands', 'Amsterdam', [52.37, 4.9]],
  ['FI', 'Finland', 'Helsinki', [60.17, 24.94]],
  ['FR', 'France', 'Paris', [48.86, 2.35]],
  ['SE', 'Sweden', 'Stockholm', [59.33, 18.07]],
  ['PL', 'Poland', 'Warsaw', [52.23, 21.01]],
  ['TR', 'Türkiye', 'Istanbul', [41.01, 28.98]],
  ['AE', 'UAE', 'Dubai', [25.2, 55.27]],
  ['JP', 'Japan', 'Tokyo', [35.68, 139.69]],
  ['US', 'United States', 'New York', [40.71, -74.0]],
]

export function useServers() {
  const [servers, setServers] = useState<Server[]>(SAMPLE_SERVERS)
  const [testing, setTesting] = useState<Set<string>>(new Set())
  const [progress, setProgress] = useState<Progress | null>(null)
  const [selection, setSelection] = useState<Set<string>>(new Set())
  const token = useRef(0)
  const timers = useRef<number[]>([])
  const listRef = useRef(servers)
  listRef.current = servers

  const stop = useCallback(() => {
    token.current += 1
    timers.current.forEach(clearTimeout)
    timers.current = []
    setTesting(new Set())
    setProgress(null)
  }, [])

  const test = useCallback(
    (ids: string[], kind: TestKind) =>
      new Promise<void>((resolve) => {
        if (!ids.length) return resolve()
        stop()
        const my = token.current
        setProgress({ done: 0, total: ids.length, kind, startedAt: Date.now() })
        setTesting(new Set(ids))
        let done = 0
        const step = kind === 'speed' ? 420 : ids.length > 200 ? 4 : 120
        ids.forEach((id, i) => {
          const t = window.setTimeout(() => {
            if (token.current !== my) return
            setServers((list) =>
              list.map((sv) => {
                if (sv.id !== id) return sv
                const r = simulateTest(sv)
                if (kind === 'ping') return { ...sv, ping: r.ping }
                if (kind === 'speed') return { ...sv, speed: r.result === 'failed' ? null : Math.round((8 + Math.random() * 60) * 10) / 10 }
                return r
              }),
            )
            setTesting((set) => {
              const next = new Set(set)
              next.delete(id)
              return next
            })
            done += 1
            setProgress((p) => (p ? { ...p, done } : p))
            if (done === ids.length) {
              window.setTimeout(() => token.current === my && setProgress(null), 500)
              resolve()
            }
          }, 200 + i * step + Math.random() * 200)
          timers.current.push(t)
        })
      }),
    [stop],
  )

  const testAndPickFastest = useCallback(async () => {
    await test(
      listRef.current.map((s) => s.id),
      'real',
    )
    await new Promise((r) => setTimeout(r, 50))
    const best = [...listRef.current].filter((s) => s.result === 'ok' && s.real != null).sort((a, b) => a.real! - b.real!)[0]
    return best?.id ?? null
  }, [test])

  const removeMany = useCallback((ids: Iterable<string>) => {
    const drop = new Set(ids)
    setServers((list) => list.filter((s) => !drop.has(s.id)))
    setSelection(new Set())
  }, [])

  const moveMany = useCallback((ids: Iterable<string>, group: string) => {
    const set = new Set(ids)
    setServers((list) => list.map((s) => (set.has(s.id) ? { ...s, group } : s)))
  }, [])

  const pin = useCallback((id: string) => setServers((list) => [...list.filter((s) => s.id === id), ...list.filter((s) => s.id !== id)]), [])

  const removeFailed = useCallback(() => {
    const n = listRef.current.filter((s) => s.result === 'failed').length
    setServers((list) => list.filter((s) => s.result !== 'failed'))
    return n
  }, [])

  const removeDuplicates = useCallback(() => {
    const seen = new Set<string>()
    let n = 0
    setServers((list) =>
      list.filter((s) => {
        const key = `${s.protocol}|${s.city}|${s.port}|${s.transport}|${s.sni}`
        if (seen.has(key)) {
          n += 1
          return false
        }
        seen.add(key)
        return true
      }),
    )
    return n
  }, [])

  const importServers = useCallback(
    (group: string) => {
      const incoming = SAMPLE_SERVERS.filter((s) => s.group === group || group === 'all').map((s) => ({ ...s, ping: null, real: null, speed: null, result: 'untested' as const, reason: undefined }))
      setServers((list) => [...list.filter((s) => !incoming.some((n) => n.id === s.id)), ...incoming])
      window.setTimeout(() => test(incoming.map((s) => s.id), 'real'), 300)
    },
    [test],
  )

  const generateMany = useCallback((n: number) => {
    const protos: [string, string, string][] = [
      ['VLESS', 'TCP', 'REALITY'],
      ['VLESS', 'XHTTP', 'REALITY'],
      ['VLESS', 'gRPC', 'TLS'],
      ['Trojan', 'TCP', 'TLS'],
      ['Hysteria2', 'QUIC', 'TLS'],
      ['Shadowsocks', 'TCP', '2022-blake3'],
    ]
    const extra: Server[] = Array.from({ length: n }, (_, i) => {
      const c = CITIES[i % CITIES.length]
      const p = protos[i % protos.length]
      return {
        id: `bulk-${i}`,
        name: `${c[0].toLowerCase()}-${c[2].slice(0, 3).toLowerCase()}-${String(i + 10).padStart(4, '0')}`,
        group: 'Backup provider',
        country: c[1],
        code: c[0],
        city: c[2],
        protocol: p[0],
        transport: p[1],
        security: p[2],
        sni: 'www.example.com',
        fingerprint: 'chrome',
        port: 443,
        ping: 40 + ((i * 37) % 260),
        real: null,
        speed: null,
        today: 0,
        result: 'untested',
        loc: c[3],
      }
    })
    setServers((list) => [...list.filter((s) => !s.id.startsWith('bulk-')), ...extra])
  }, [])

  const clear = useCallback(() => {
    stop()
    setServers([])
    setSelection(new Set())
  }, [stop])

  return { servers, testing, progress, selection, setSelection, test, stop, testAndPickFastest, removeMany, moveMany, pin, removeFailed, removeDuplicates, importServers, generateMany, clear }
}

export type ServerStore = ReturnType<typeof useServers>
