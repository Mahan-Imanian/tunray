// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import type { Server } from '@/data'

export type Filter = 'all' | 'working' | 'fastest' | 'failed'

export function filterServers(list: Server[], f: Filter, q: string) {
  const s = q.trim().toLowerCase()
  return list.filter((x) => {
    if (f === 'working' && x.result !== 'ok') return false
    if (f === 'fastest' && !(x.real != null && x.real < 150)) return false
    if (f === 'failed' && x.result !== 'failed') return false
    if (s && !`${x.name} ${x.city} ${x.country} ${x.protocol} ${x.transport}`.toLowerCase().includes(s)) return false
    return true
  })
}

export function useConnection(initial: string) {
  const [state, setState] = useState<'off' | 'connecting' | 'on'>('on')
  const [liveId, setLiveId] = useState(initial)
  const connect = (id: string) => {
    if (state === 'on' && liveId === id) return setState('off')
    setLiveId(id)
    setState('connecting')
    setTimeout(() => setState('on'), 1200)
  }
  return { state, liveId, connect }
}

export function useTesting() {
  const [testing, setTesting] = useState(false)
  const [progress, setProgress] = useState(0)
  useEffect(() => {
    if (!testing) return
    setProgress(0)
    const id = setInterval(() => setProgress((p) => (p >= 100 ? 100 : p + 5)), 90)
    const done = setTimeout(() => setTesting(false), 1900)
    return () => {
      clearInterval(id)
      clearTimeout(done)
    }
  }, [testing])
  return { testing, progress, start: () => setTesting(true) }
}

export function listKeys(e: React.KeyboardEvent, ids: string[], current: string, set: (id: string) => void, enter: (id: string) => void) {
  const i = ids.indexOf(current)
  if (e.key === 'ArrowDown') {
    e.preventDefault()
    set(ids[Math.min(ids.length - 1, i + 1)] ?? current)
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    set(ids[Math.max(0, i - 1)] ?? current)
  } else if (e.key === 'Enter') {
    enter(current)
  }
}
