import { useMemo, useState, type ReactNode } from 'react'
import ReactGridLayout, { useContainerWidth, verticalCompactor, type Layout, type LayoutItem } from 'react-grid-layout'
import 'react-grid-layout/css/styles.css'
import 'react-resizable/css/styles.css'
import { Button, MessageBar, MessageBarBody } from '@fluentui/react-components'
import {
  Add20Regular,
  ArrowReset20Regular,
  ArrowRouting20Regular,
  Checkmark20Regular,
  DataUsage20Regular,
  Desktop20Regular,
  Edit20Regular,
  Globe20Regular,
  Gauge20Regular,
  Server20Regular,
  Router20Regular,
} from '@fluentui/react-icons'
import { CardShell } from './CardShell'
import { ConnectionCard, CoreCard, IpCard, ModeCard, NetworkCard, ServerCard, SiteTestsCard, SubscriptionCard, TrafficCard, type ConnState } from './cards'
import { SERVERS } from '@/data'
import { cn } from '@/lib/utils'

type CardId = 'connection' | 'mode' | 'server' | 'traffic' | 'network' | 'subscription' | 'sites' | 'ip' | 'core'

const META: Record<CardId, { title?: string; icon?: ReactNode; minW: number; minH: number; removable: boolean }> = {
  connection: { minW: 6, minH: 3, removable: false },
  mode: { title: 'Proxy mode', icon: <ArrowRouting20Regular />, minW: 3, minH: 3, removable: true },
  server: { title: 'Servers', icon: <Server20Regular />, minW: 4, minH: 5, removable: true },
  traffic: { title: 'Traffic', icon: <Gauge20Regular />, minW: 3, minH: 3, removable: true },
  network: { title: 'How traffic is captured', icon: <Router20Regular />, minW: 3, minH: 3, removable: true },
  subscription: { title: 'Subscription', icon: <DataUsage20Regular />, minW: 3, minH: 3, removable: true },
  sites: { title: 'Site tests', icon: <Globe20Regular />, minW: 3, minH: 3, removable: true },
  ip: { title: 'IP address', icon: <Globe20Regular />, minW: 3, minH: 3, removable: true },
  core: { title: 'Engine', icon: <Desktop20Regular />, minW: 3, minH: 3, removable: true },
}

const DEFAULT_LAYOUT: LayoutItem[] = [
  { i: 'connection', x: 0, y: 0, w: 8, h: 3 },
  { i: 'mode', x: 8, y: 0, w: 4, h: 3 },
  { i: 'server', x: 0, y: 3, w: 6, h: 8 },
  { i: 'traffic', x: 6, y: 3, w: 6, h: 4 },
  { i: 'network', x: 6, y: 7, w: 6, h: 4 },
  { i: 'subscription', x: 0, y: 11, w: 6, h: 4 },
  { i: 'sites', x: 6, y: 11, w: 6, h: 4 },
]

const STORE = 'home-layout-v2'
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

export function Dashboard() {
  const { width, containerRef, mounted } = useContainerWidth()
  const [layout, setLayout] = useState<LayoutItem[]>(load)
  const [editing, setEditing] = useState(false)
  const [conn, setConn] = useState<ConnState>('on')
  const [server, setServer] = useState('de-fra-01')

  const visible = new Set(layout.map((l) => l.i as CardId))
  const hidden = (Object.keys(META) as CardId[]).filter((id) => !visible.has(id))

  const commit = (next: LayoutItem[]) => {
    setLayout(next)
    save(next)
  }

  const withLimits: Layout = useMemo(
    () => layout.map((l) => ({ ...l, minW: META[l.i as CardId].minW, minH: META[l.i as CardId].minH })),
    [layout],
  )

  const toggleConn = () => {
    if (conn === 'on') return setConn('off')
    setConn('connecting')
    setTimeout(() => setConn('on'), 1200)
  }

  const remove = (id: CardId) => commit(layout.filter((l) => l.i !== id))
  const add = (id: CardId) => {
    const bottom = layout.reduce((m, l) => Math.max(m, l.y + l.h), 0)
    commit([...layout, { i: id, x: 0, y: bottom, w: 6, h: 3 }])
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
  const resize = (id: CardId, dir: 'wider' | 'narrower') =>
    commit(
      layout.map((l) => {
        if (l.i !== id) return l
        const w = dir === 'wider' ? Math.min(COLS - l.x, l.w + 1) : Math.max(META[id].minW, l.w - 1)
        return { ...l, w }
      }),
    )

  const selected = SERVERS.find((s) => s.id === server)!

  const body = (id: CardId) => {
    switch (id) {
      case 'connection':
        return <ConnectionCard state={conn} server={selected} onToggle={toggleConn} />
      case 'mode':
        return <ModeCard />
      case 'server':
        return <ServerCard selected={server} onSelect={setServer} />
      case 'traffic':
        return <TrafficCard active={conn === 'on'} />
      case 'network':
        return <NetworkCard />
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
      <header className="flex h-14 shrink-0 items-center gap-3 px-6">
        <h1 className="text-[20px] font-semibold tracking-[-0.01em]" style={{ fontFamily: 'var(--font-display)' }}>
          Home
        </h1>
        <div className="ml-auto flex items-center gap-2">
          {editing ? (
            <>
              <Button appearance="subtle" icon={<ArrowReset20Regular />} onClick={() => commit(DEFAULT_LAYOUT)}>
                Reset layout
              </Button>
              <Button appearance="primary" icon={<Checkmark20Regular />} onClick={() => setEditing(false)}>
                Done
              </Button>
            </>
          ) : (
            <Button appearance="subtle" icon={<Edit20Regular />} onClick={() => setEditing(true)}>
              Edit layout
            </Button>
          )}
        </div>
      </header>

      {editing && (
        <div className="mx-6 mb-2 flex flex-col gap-2">
          <MessageBar intent="info">
            <MessageBarBody>Drag cards to move them, drag a corner to resize. Changes save as you go.</MessageBarBody>
          </MessageBar>
          {hidden.length > 0 && (
            <div className="flex flex-wrap items-center gap-2 text-[13px] text-muted-foreground">
              <span>Add a card:</span>
              {hidden.map((id) => (
                <Button key={id} size="small" icon={<Add20Regular />} onClick={() => add(id)}>
                  {META[id].title}
                </Button>
              ))}
            </div>
          )}
        </div>
      )}

      <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto px-3 pb-6" style={{ scrollbarGutter: 'stable' }}>
        <div ref={containerRef} className={cn(editing && 'editing')}>
          {mounted && (
            <ReactGridLayout
              layout={withLimits}
              width={width}
              gridConfig={{ cols: COLS, rowHeight: 44, margin: [12, 12], containerPadding: [12, 4] }}
              dragConfig={{ enabled: editing, cancel: 'button, [role=radio], [role=switch], input' }}
              resizeConfig={{ enabled: editing, handles: ['se'] }}
              compactor={verticalCompactor}
              onLayoutChange={(l: Layout) => editing && commit(l.map(({ i, x, y, w, h }) => ({ i, x, y, w, h })))}
            >
              {layout.map((l) => {
                const id = l.i as CardId
                const m = META[id]
                return (
                  <div key={id}>
                    <CardShell
                      title={m.title}
                      icon={m.icon}
                      editing={editing}
                      removable={m.removable}
                      onRemove={() => remove(id)}
                      onMove={(d) => move(id, d)}
                      onResize={(d) => resize(id, d)}
                    >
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
