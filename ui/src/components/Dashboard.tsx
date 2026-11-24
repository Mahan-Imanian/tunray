import { useMemo, useState } from 'react'
import ReactGridLayout, { useContainerWidth, verticalCompactor, type Layout, type LayoutItem } from 'react-grid-layout'
import 'react-grid-layout/css/styles.css'
import 'react-resizable/css/styles.css'
import { AnimatePresence, motion } from 'motion/react'
import { Add16Regular, ArrowResetRegular, Checkmark16Regular, Edit16Regular } from '@fluentui/react-icons'
import { CardShell } from './CardShell'
import { CoreCard, HealthCard, HeroCard, IpCard, ModeCard, ServerCard, SiteTestsCard, SubscriptionCard, TrafficCard, type ConnState } from './cards'
import { Btn } from './ui-kit'
import { SERVERS } from '@/data'
import { cn } from '@/lib/utils'

export type CardId = 'hero' | 'health' | 'server' | 'traffic' | 'mode' | 'subscription' | 'sites' | 'ip' | 'core'

const META: Record<CardId, { title?: string; minW: number; minH: number; removable: boolean; bleed?: boolean }> = {
  hero: { minW: 6, minH: 6, removable: false, bleed: true },
  health: { title: 'Health', minW: 3, minH: 6, removable: true },
  server: { title: 'Servers', minW: 4, minH: 5, removable: true },
  traffic: { title: 'Traffic', minW: 4, minH: 3, removable: true },
  mode: { title: 'Routing', minW: 3, minH: 3, removable: true },
  subscription: { title: 'Subscription', minW: 3, minH: 3, removable: true },
  sites: { title: 'Site tests', minW: 3, minH: 3, removable: true },
  ip: { title: 'IP address', minW: 3, minH: 3, removable: true },
  core: { title: 'Engine', minW: 3, minH: 3, removable: true },
}

const DEFAULT_LAYOUT: LayoutItem[] = [
  { i: 'hero', x: 0, y: 0, w: 8, h: 7 },
  { i: 'health', x: 8, y: 0, w: 4, h: 7 },
  { i: 'server', x: 0, y: 7, w: 5, h: 7 },
  { i: 'traffic', x: 5, y: 7, w: 7, h: 4 },
  { i: 'mode', x: 5, y: 11, w: 4, h: 3 },
  { i: 'subscription', x: 9, y: 11, w: 3, h: 3 },
]

const STORE = 'home-layout-v3'
const COLS = 12

function load(): LayoutItem[] {
  try {
    const raw = localStorage.getItem(STORE)
    if (raw) return JSON.parse(raw)
  } catch {
    return DEFAULT_LAYOUT
  }
  return DEFAULT_LAYOUT
}

function save(l: readonly LayoutItem[]) {
  try {
    localStorage.setItem(STORE, JSON.stringify(l.map(({ i, x, y, w, h }) => ({ i, x, y, w, h }))))
  } catch {
    return
  }
}

type Props = {
  conn: ConnState
  server: string
  onToggle: () => void
  onSelect: (id: string) => void
  editing: boolean
  setEditing: (v: boolean) => void
}

export function Dashboard({ conn, server, onToggle, onSelect, editing, setEditing }: Props) {
  const { width, containerRef, mounted } = useContainerWidth()
  const [layout, setLayout] = useState<LayoutItem[]>(load)

  const visible = new Set(layout.map((l) => l.i as CardId))
  const hidden = (Object.keys(META) as CardId[]).filter((id) => !visible.has(id))

  const commit = (next: LayoutItem[]) => {
    setLayout(next)
    save(next)
  }

  const withLimits: Layout = useMemo(() => layout.map((l) => ({ ...l, minW: META[l.i as CardId].minW, minH: META[l.i as CardId].minH })), [layout])

  const remove = (id: CardId) => commit(layout.filter((l) => l.i !== id))
  const add = (id: CardId) => {
    const bottom = layout.reduce((m, l) => Math.max(m, l.y + l.h), 0)
    commit([...layout, { i: id, x: 0, y: bottom, w: 4, h: META[id].minH }])
  }
  const move = (id: CardId, dir: 'left' | 'right' | 'up' | 'down') =>
    commit(
      layout.map((l) => {
        if (l.i !== id) return l
        if (dir === 'left') return { ...l, x: Math.max(0, l.x - 1) }
        if (dir === 'right') return { ...l, x: Math.min(COLS - l.w, l.x + 1) }
        if (dir === 'up') return { ...l, y: Math.max(0, l.y - 1) }
        return { ...l, y: l.y + 1 }
      }),
    )
  const resize = (id: CardId, dir: 'wider' | 'narrower' | 'taller' | 'shorter') =>
    commit(
      layout.map((l) => {
        if (l.i !== id) return l
        if (dir === 'wider') return { ...l, w: Math.min(COLS - l.x, l.w + 1) }
        if (dir === 'narrower') return { ...l, w: Math.max(META[id].minW, l.w - 1) }
        if (dir === 'taller') return { ...l, h: l.h + 1 }
        return { ...l, h: Math.max(META[id].minH, l.h - 1) }
      }),
    )

  const selected = SERVERS.find((s) => s.id === server)!

  const body = (id: CardId) => {
    switch (id) {
      case 'hero':
        return <HeroCard state={conn} server={selected} onToggle={onToggle} />
      case 'health':
        return <HealthCard state={conn} />
      case 'server':
        return <ServerCard selected={server} onSelect={onSelect} />
      case 'traffic':
        return <TrafficCard active={conn === 'on'} />
      case 'mode':
        return <ModeCard />
      case 'subscription':
        return <SubscriptionCard />
      case 'sites':
        return <SiteTestsCard />
      case 'ip':
        return <IpCard />
      case 'core':
        return <CoreCard />
    }
  }

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-12 shrink-0 items-center gap-2 px-6">
        <h1 className="text-[15px] font-semibold tracking-[-0.011em] text-[var(--text-1)]">Home</h1>
        <div className="ml-auto flex items-center gap-1.5">
          {editing ? (
            <>
              <Btn size="sm" variant="ghost" icon={<ArrowResetRegular />} onClick={() => commit(DEFAULT_LAYOUT)}>
                Reset
              </Btn>
              <Btn size="sm" variant="primary" icon={<Checkmark16Regular />} onClick={() => setEditing(false)}>
                Done
              </Btn>
            </>
          ) : (
            <Btn size="sm" variant="ghost" icon={<Edit16Regular />} onClick={() => setEditing(true)}>
              Customise
            </Btn>
          )}
        </div>
      </div>

      <AnimatePresence initial={false}>
        {editing && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            transition={{ duration: 0.18, ease: [0.25, 0.46, 0.45, 0.94] }}
            className="overflow-hidden"
          >
            <div className="mx-6 mb-2 flex flex-wrap items-center gap-2 rounded-xl border border-dashed border-[var(--border-2)] px-3 py-2 text-[12.5px] text-[var(--text-3)]">
              <span>Drag to move, pull a corner to resize.</span>
              {hidden.length > 0 && <span className="text-[var(--text-4)]">·</span>}
              {hidden.map((id) => (
                <Btn key={id} size="sm" variant="outline" icon={<Add16Regular />} onClick={() => add(id)}>
                  {META[id].title}
                </Btn>
              ))}
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto px-3 pb-6" style={{ scrollbarGutter: 'stable' }}>
        <div ref={containerRef} className={cn(editing && 'editing')}>
          {mounted && (
            <ReactGridLayout
              layout={withLimits}
              width={width}
              gridConfig={{ cols: COLS, rowHeight: 40, margin: [12, 12], containerPadding: [12, 2] }}
              dragConfig={{ enabled: editing, cancel: 'button, [role=radio], input, canvas' }}
              resizeConfig={{ enabled: editing, handles: ['se'] }}
              compactor={verticalCompactor}
              onLayoutChange={(l: Layout) => editing && commit(l.map(({ i, x, y, w, h }) => ({ i, x, y, w, h })))}
            >
              {layout.map((l) => {
                const id = l.i as CardId
                const m = META[id]
                return (
                  <div key={id}>
                    <CardShell title={m.title} editing={editing} removable={m.removable} bleed={m.bleed} onRemove={() => remove(id)} onMove={(d) => move(id, d)} onResize={(d) => resize(id, d)}>
                      {body(id)}
                    </CardShell>
                  </div>
                )
              })}
            </ReactGridLayout>
          )}
        </div>
      </div>
    </div>
  )
}
