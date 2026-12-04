// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import './fonts.css'
import { useState, type ComponentType } from 'react'
import { SAMPLE_SERVERS, type Server } from '@/data'

export type DirectionProps = { servers: Server[] }

type Entry = { id: string; name: string; note: string; load: () => Promise<{ default: ComponentType<DirectionProps> }> }

const ENTRIES: Entry[] = [
  { id: 'hybrid', name: 'Hybrid', note: 'best of Apple + Meta', load: () => import('./Hybrid') },
  { id: 'm3', name: 'Material 3', note: 'Google', load: () => import('./M3') },
  { id: 'apple', name: 'Apple HIG', note: 'macOS style', load: () => import('./Apple') },
  { id: 'meta', name: 'Meta Astryx', note: 'Meta', load: () => import('./Meta') },
]

export default function Directions() {
  const [active, setActive] = useState(() => new URLSearchParams(location.search).get('d') ?? 'm3')
  const [Comp, setComp] = useState<ComponentType<DirectionProps> | null>(null)
  const [loaded, setLoaded] = useState<string | null>(null)

  if (loaded !== active) {
    setLoaded(active)
    setComp(null)
    ENTRIES.find((e) => e.id === active)
      ?.load()
      .then((m) => setComp(() => m.default))
  }

  return (
    <div className="flex h-full flex-col bg-neutral-950">
      <div className="flex h-11 shrink-0 items-center gap-1 px-3 text-[13px]" role="tablist" aria-label="Design direction">
        <span className="mr-3 font-medium text-neutral-400">Compare directions</span>
        {ENTRIES.map((e) => (
          <button
            key={e.id}
            type="button"
            role="tab"
            aria-selected={active === e.id}
            onClick={() => {
              setActive(e.id)
              history.replaceState(null, '', `?directions&d=${e.id}`)
            }}
            className={`h-8 cursor-pointer rounded-md px-3 transition-colors ${active === e.id ? 'bg-white text-black' : 'text-neutral-300 hover:bg-white/10'}`}
          >
            {e.name} <span className="opacity-60">· {e.note}</span>
          </button>
        ))}
      </div>
      <div className="min-h-0 flex-1 overflow-hidden">{Comp ? <Comp servers={SAMPLE_SERVERS} /> : null}</div>
    </div>
  )
}
