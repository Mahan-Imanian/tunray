import { useMemo, useState, type ReactNode } from 'react'
import ReactGridLayout, { useContainerWidth, verticalCompactor, type Layout, type LayoutItem } from 'react-grid-layout'
import 'react-grid-layout/css/styles.css'
import 'react-resizable/css/styles.css'
import { AnimatePresence, motion } from 'motion/react'
import { Calendar, EllipsisVertical, Gauge, HardDriveDownload, Plus, Users, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { HealthCard, HeroCard, RoutingCard, ServersCard, StatCard, TrafficCard, type ConnState } from './home'
import { SERVERS } from '@/data'
import { cn } from '@/lib/utils'

export type CardId = 'hero' | 'health' | 'delay' | 'data' | 'plan' | 'conns' | 'servers' | 'traffic' | 'routing'

const META: Record<CardId, { title: string; minW: number; minH: number; removable: boolean }> = {
  hero: { title: 'Connection', minW: 6, minH: 6, removable: false },
  health: { title: 'Health', minW: 3, minH: 7, removable: true },
  delay: { title: 'Delay', minW: 2, minH: 3, removable: true },
  data: { title: 'Data today', minW: 2, minH: 3, removable: true },
  plan: { title: 'Plan', minW: 2, minH: 3, removable: true },
  conns: { title: 'Connections', minW: 2, minH: 3, removable: true },
  servers: { title: 'Servers', minW: 5, minH: 5, removable: true },
  traffic: { title: 'Traffic', minW: 4, minH: 4, removable: true },
  routing: { title: 'Routing', minW: 3, minH: 3, removable: true },
}

const DEFAULT_LAYOUT: LayoutItem[] = [
  { i: 'hero', x: 0, y: 0, w: 8, h: 7 },
  { i: 'health', x: 8, y: 0, w: 4, h: 7 },
  { i: 'delay', x: 0, y: 7, w: 3, h: 3 },
  { i: 'data', x: 3, y: 7, w: 3, h: 3 },
  { i: 'plan', x: 6, y: 7, w: 3, h: 3 },
  { i: 'conns', x: 9, y: 7, w: 3, h: 3 },
  { i: 'servers', x: 0, y: 10, w: 7, h: 7 },
  { i: 'traffic', x: 7, y: 10, w: 5, h: 4 },
  { i: 'routing', x: 7, y: 14, w: 5, h: 3 },
]

const STORE = 'home-layout-v4'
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
  resetSignal: number
  dark: boolean
  accent: readonly number[]
}

export function Dashboard({ conn, server, onToggle, onSelect, editing, resetSignal, dark, accent }: Props) {
  const { width, containerRef, mounted } = useContainerWidth()
  const [layout, setLayout] = useState<LayoutItem[]>(load)
  const [lastReset, setLastReset] = useState(resetSignal)
  if (resetSignal !== lastReset) {
    setLastReset(resetSignal)
    setLayout(DEFAULT_LAYOUT)
    save(DEFAULT_LAYOUT)
  }

  const visible = new Set(layout.map((l) => l.i as CardId))
  const hidden = (Object.keys(META) as CardId[]).filter((id) => !visible.has(id))
  const commit = (next: LayoutItem[]) => {
    setLayout(next)
    save(next)
  }
  const withLimits: Layout = useMemo(() => layout.map((l) => ({ ...l, minW: META[l.i as CardId].minW, minH: META[l.i as CardId].minH })), [layout])

  const shift = (id: CardId, f: (l: LayoutItem) => LayoutItem) => commit(layout.map((l) => (l.i === id ? f(l) : l)))
  const add = (id: CardId) => commit([...layout, { i: id, x: 0, y: layout.reduce((m, l) => Math.max(m, l.y + l.h), 0), w: Math.max(4, META[id].minW), h: META[id].minH }])

  const s = SERVERS.find((x) => x.id === server)!
  const on = conn === 'on'

  const body = (id: CardId): ReactNode => {
    switch (id) {
      case 'hero':
        return <HeroCard state={conn} server={s} onToggle={onToggle} dark={dark} accent={accent} />
      case 'health':
        return <HealthCard state={conn} />
      case 'delay':
        return <StatCard label="Delay" value={on ? s.delay : null} suffix=" ms" badge={on ? 'Fast' : 'Idle'} badgeIcon={<Gauge />} foot={on ? 'Lower than 9 of 14 servers' : 'Not connected'} sub="Measured every 30 seconds" />
      case 'data':
        return <StatCard label="Data today" value={1.4} decimals={1} suffix=" GB" badge="+12%" badgeIcon={<HardDriveDownload />} foot="Up from yesterday" sub="1.3 GB down, 0.1 GB up" />
      case 'plan':
        return <StatCard label="Plan left" value={38} suffix=" GB" badge="12 days" badgeIcon={<Calendar />} foot="Main subscription" sub="Renews 7 December" />
      case 'conns':
        return <StatCard label="Connections" value={on ? 38 : 0} badge="12 apps" badgeIcon={<Users />} foot="Telegram uses the most" sub="Updated live" />
      case 'servers':
        return <ServersCard selected={server} onSelect={onSelect} />
      case 'traffic':
        return <TrafficCard active={on} />
      case 'routing':
        return <RoutingCard />
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <AnimatePresence initial={false}>
        {editing && (
          <motion.div initial={{ height: 0, opacity: 0 }} animate={{ height: 'auto', opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.2 }} className="overflow-hidden px-4 lg:px-6">
            <div className="flex flex-wrap items-center gap-2 rounded-xl border border-dashed px-3 py-2 text-sm text-muted-foreground">
              <span>Drag cards to move them and pull a corner to resize.</span>
              {hidden.map((id) => (
                <Button key={id} size="sm" variant="outline" onClick={() => add(id)}>
                  <Plus />
                  {META[id].title}
                </Button>
              ))}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
      <div ref={containerRef} className={cn('px-2 lg:px-4', editing && 'editing')}>
        {mounted && (
          <ReactGridLayout
            layout={withLimits}
            width={width}
            gridConfig={{ cols: COLS, rowHeight: 40, margin: [14, 14], containerPadding: [8, 0] }}
            dragConfig={{ enabled: editing, cancel: 'button, [role=tab], tr, canvas, [data-no-drag]' }}
            resizeConfig={{ enabled: editing, handles: ['se'] }}
            compactor={verticalCompactor}
            onLayoutChange={(l: Layout) => editing && commit(l.map(({ i, x, y, w, h }) => ({ i, x, y, w, h })))}
          >
            {layout.map((l) => {
              const id = l.i as CardId
              const m = META[id]
              return (
                <div key={id} className="group/tile relative">
                  {body(id)}
                  {editing && (
                    <div data-no-drag className="absolute top-2 right-2 z-10 flex gap-0.5 rounded-lg border bg-popover p-0.5 shadow-sm">
                      <DropdownMenu>
                        <DropdownMenuTrigger render={<Button variant="ghost" size="icon-xs" aria-label={`Arrange ${m.title}`} />}>
                          <EllipsisVertical />
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align="end">
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, y: Math.max(0, x.y - 1) }))}>Move up</DropdownMenuItem>
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, y: x.y + 1 }))}>Move down</DropdownMenuItem>
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, x: Math.max(0, x.x - 1) }))}>Move left</DropdownMenuItem>
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, x: Math.min(COLS - x.w, x.x + 1) }))}>Move right</DropdownMenuItem>
                          <DropdownMenuSeparator />
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, w: Math.min(COLS - x.x, x.w + 1) }))}>Wider</DropdownMenuItem>
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, w: Math.max(m.minW, x.w - 1) }))}>Narrower</DropdownMenuItem>
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, h: x.h + 1 }))}>Taller</DropdownMenuItem>
                          <DropdownMenuItem onClick={() => shift(id, (x) => ({ ...x, h: Math.max(m.minH, x.h - 1) }))}>Shorter</DropdownMenuItem>
                        </DropdownMenuContent>
                      </DropdownMenu>
                      {m.removable && (
                        <Button variant="ghost" size="icon-xs" aria-label={`Hide ${m.title}`} onClick={() => commit(layout.filter((x) => x.i !== id))}>
                          <X />
                        </Button>
                      )}
                    </div>
                  )}
                </div>
              )
            })}
          </ReactGridLayout>
        )}
      </div>
    </div>
  )
}
