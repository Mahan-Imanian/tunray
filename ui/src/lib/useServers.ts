import { useCallback, useRef, useState } from 'react'
import { SAMPLE_SERVERS, simulateTest, type Server } from '@/data'

export type TestKind = 'ping' | 'real'

export function useServers() {
  const [servers, setServers] = useState<Server[]>(SAMPLE_SERVERS)
  const [testing, setTesting] = useState<Set<string>>(new Set())
  const [progress, setProgress] = useState<{ done: number; total: number; kind: TestKind } | null>(null)
  const run = useRef(0)

  const test = useCallback(async (ids: string[], kind: TestKind) => {
    const token = ++run.current
    setProgress({ done: 0, total: ids.length, kind })
    setTesting(new Set(ids))
    let done = 0
    await Promise.all(
      ids.map(
        (id, i) =>
          new Promise<void>((resolve) => {
            setTimeout(() => {
              if (run.current !== token) return resolve()
              setServers((list) =>
                list.map((sv) => {
                  if (sv.id !== id) return sv
                  const t = simulateTest(sv)
                  return kind === 'ping' ? { ...sv, ping: t.ping } : t
                }),
              )
              setTesting((set) => {
                const next = new Set(set)
                next.delete(id)
                return next
              })
              done += 1
              setProgress((p) => (p ? { ...p, done } : p))
              resolve()
            }, 250 + i * 140 + Math.random() * 300)
          }),
      ),
    )
    if (run.current === token) setTimeout(() => setProgress(null), 600)
  }, [])

  const testAll = useCallback((kind: TestKind) => test(servers.map((s) => s.id), kind), [servers, test])
  const testOne = useCallback((id: string) => test([id], 'real'), [test])

  const importServers = useCallback(
    (group: string) => {
      const incoming = SAMPLE_SERVERS.filter((s) => s.group === group || group === 'all').map((s) => ({ ...s, ping: null, real: null, result: 'untested' as const, reason: undefined }))
      setServers((list) => [...list.filter((s) => !incoming.some((n) => n.id === s.id)), ...incoming])
      setTimeout(() => test(incoming.map((s) => s.id), 'real'), 300)
    },
    [test],
  )

  const remove = useCallback((id: string) => setServers((list) => list.filter((s) => s.id !== id)), [])
  const clear = useCallback(() => setServers([]), [])

  return { servers, testing, progress, testAll, testOne, importServers, remove, clear }
}
