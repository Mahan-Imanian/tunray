// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import '@astryxdesign/core/reset.css'
import '@astryxdesign/core/astryx.css'
import { useMemo, useState } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Activity, House, Link2, Play, Plus, Power, Route, Search, Server as ServerIcon, ShieldCheck } from 'lucide-react'
import { AppShell } from '@astryxdesign/core/AppShell'
import { Badge } from '@astryxdesign/core/Badge'
import { Button } from '@astryxdesign/core/Button'
import { Heading } from '@astryxdesign/core/Heading'
import { IconButton } from '@astryxdesign/core/IconButton'
import { MetadataList, MetadataListItem } from '@astryxdesign/core/MetadataList'
import { ProgressBar } from '@astryxdesign/core/ProgressBar'
import { SegmentedControl, SegmentedControlItem } from '@astryxdesign/core/SegmentedControl'
import { SideNav, SideNavHeading, SideNavItem, SideNavSection } from '@astryxdesign/core/SideNav'
import { StatusDot } from '@astryxdesign/core/StatusDot'
import { Switch } from '@astryxdesign/core/Switch'
import { Table } from '@astryxdesign/core/Table'
import { TextInput } from '@astryxdesign/core/TextInput'
import { Toolbar } from '@astryxdesign/core/Toolbar'
import { Theme, defineTheme } from '@astryxdesign/core/theme'
import type { DirectionProps } from './Directions'
import { filterServers, useConnection, useTesting, type Filter } from './shared'
import type { Server } from '@/data'

const theme = defineTheme({ name: 'meta-default' } as Parameters<typeof defineTheme>[0])

const resultBadge = (s: Server) =>
  s.result === 'ok' ? <Badge variant="success" label="Works" /> : s.result === 'slow' ? <Badge variant="warning" label="Slow" /> : s.result === 'failed' ? <Badge variant="error" label="Failed" /> : <Badge variant="neutral" label="Not tested" />

const dot = (s: Server) => (s.result === 'ok' ? 'success' : s.result === 'slow' ? 'warning' : s.result === 'failed' ? 'error' : 'neutral') as 'success' | 'warning' | 'error' | 'neutral'

export default function Meta({ servers }: DirectionProps) {
  const reduce = useReducedMotion()
  const [filter, setFilter] = useState<Filter>('all')
  const [q, setQ] = useState('')
  const [sel, setSel] = useState('de-fra-01')
  const { state, liveId, connect } = useConnection('de-fra-01')
  const test = useTesting()
  const rows = useMemo(() => filterServers(servers, filter, q), [servers, filter, q])
  const cur = servers.find((s) => s.id === sel)
  const live = servers.find((s) => s.id === liveId)
  const on = state === 'on'

  const columns = [
    {
      key: 'name',
      header: 'Server',
      renderCell: (s: Server) => (
        <button
          type="button"
          onClick={() => setSel(s.id)}
          onDoubleClick={() => connect(s.id)}
          aria-pressed={sel === s.id}
          style={{ all: 'unset', cursor: 'pointer', display: 'flex', alignItems: 'center', gap: 12, width: '100%' }}
        >
          <StatusDot variant={dot(s)} label={s.result} />
          <span style={{ display: 'flex', flexDirection: 'column' }}>
            <span style={{ fontWeight: 600 }}>
              {s.name}
              {on && liveId === s.id ? '  ·  Connected' : ''}
            </span>
            <span style={{ opacity: 0.65, fontSize: 12 }}>
              {s.city}, {s.country}
            </span>
          </span>
        </button>
      ),
    },
    { key: 'protocol', header: 'Protocol', renderCell: (s: Server) => <Badge variant="neutral" label={`${s.protocol} · ${s.security === 'REALITY' ? 'REALITY' : s.transport}`} /> },
    { key: 'real', header: 'Delay', align: 'end' as const, renderCell: (s: Server) => <span style={{ fontVariantNumeric: 'tabular-nums' }}>{s.real != null ? `${s.real} ms` : '—'}</span> },
    { key: 'result', header: 'Result', renderCell: resultBadge },
  ]

  return (
    <Theme theme={theme} mode="dark">
      <div style={{ height: '100%' }}>
        <AppShell
          variant="wash"
          sideNav={
            <SideNav
              header={<SideNavHeading heading="TunRay" icon={<ShieldCheck size={18} />} />}
              footer={
                <div style={{ padding: 12, display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <Switch label={on && live ? `Connected · ${live.city}` : state === 'connecting' ? 'Connecting…' : 'Not connected'} description={on && live ? `${live.name}, ${live.real ?? '–'} ms` : 'Turn on to protect this PC'} value={on} onChange={() => cur && connect(on ? liveId : cur.id)} />
                </div>
              }
            >
              <SideNavSection title="App">
                <SideNavItem label="Servers" icon={<ServerIcon size={18} />} isSelected endContent={<Badge label={String(servers.length)} />} />
                <SideNavItem label="Overview" icon={<House size={18} />} />
                <SideNavItem label="Rules" icon={<Route size={18} />} />
                <SideNavItem label="Activity" icon={<Activity size={18} />} />
              </SideNavSection>
              <SideNavSection title="Subscriptions">
                {['Main subscription', 'Backup provider', 'Added by hand'].map((g) => (
                  <SideNavItem key={g} label={g} icon={<Link2 size={18} />} endContent={<Badge label={String(servers.filter((s) => s.group === g).length)} />} />
                ))}
              </SideNavSection>
            </SideNav>
          }
        >
          <div style={{ display: 'flex', flexDirection: 'column', height: '100%' }}>
            <div style={{ padding: '20px 24px 8px' }}>
              <Toolbar
                label="Servers toolbar"
                size="lg"
                gap={2}
                startContent={
                  <div>
                    <Heading level={1}>Servers</Heading>
                  </div>
                }
                centerContent={
                  <SegmentedControl label="Show" value={filter} onChange={(v) => setFilter(v as Filter)} size="lg">
                    <SegmentedControlItem value="all" label="All" />
                    <SegmentedControlItem value="working" label="Working" />
                    <SegmentedControlItem value="fastest" label="Fastest" />
                    <SegmentedControlItem value="failed" label="Failed" />
                  </SegmentedControl>
                }
                endContent={
                  <>
                    <TextInput type="search" label="Search servers" placeholder="Search" value={q} onChange={(v) => setQ(v)} startIcon={<Search size={16} />} size="lg" />
                    <IconButton label="Test all servers" icon={<Play size={18} />} onClick={test.start} size="lg" isLoading={test.testing} />
                    <IconButton label="Add servers" icon={<Plus size={18} />} size="lg" />
                  </>
                }
              />
            </div>
            <AnimatePresence>
              {test.testing && (
                <motion.div style={{ padding: '0 24px 8px' }} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
                  <ProgressBar label="Testing servers" value={test.progress} />
                </motion.div>
              )}
            </AnimatePresence>
            <div style={{ flex: 1, minHeight: 0, display: 'flex', gap: 16, padding: '8px 24px 24px' }}>
              <div style={{ flex: 1, minWidth: 0, overflow: 'auto', borderRadius: 12 }}>
                <Table data={rows} columns={columns} idKey="id" hasHover density="spacious" textOverflow="truncate" />
              </div>
              <aside style={{ width: 340, flex: 'none', overflow: 'auto', display: 'flex', flexDirection: 'column', gap: 16 }} aria-label="Server details">
                <AnimatePresence mode="wait" initial={false}>
                  {cur && (
                    <motion.div
                      key={cur.id}
                      initial={{ opacity: 0, y: reduce ? 0 : 8 }}
                      animate={{ opacity: 1, y: 0 }}
                      exit={{ opacity: 0, transition: { duration: 0.175, ease: [0.3, 0, 0.6, 0.6] } }}
                      transition={{ duration: reduce ? 0 : 0.41, ease: [0.24, 1, 0.4, 1] }}
                      style={{ display: 'flex', flexDirection: 'column', gap: 16, padding: 20, borderRadius: 12, background: 'var(--color-background-surface, #1F1F22)' }}
                    >
                      <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                        <StatusDot variant={dot(cur)} label={cur.result} />
                        <Heading level={2}>{cur.name}</Heading>
                        <span style={{ marginLeft: 'auto' }}>{resultBadge(cur)}</span>
                      </div>
                      <Button
                        label={on && liveId === cur.id ? 'Disconnect' : 'Connect'}
                        variant={on && liveId === cur.id ? 'secondary' : 'primary'}
                        size="lg"
                        icon={<Power size={18} />}
                        isLoading={state === 'connecting' && liveId === cur.id}
                        onClick={() => connect(cur.id)}
                      />
                      <MetadataList>
                        <MetadataListItem label="Location">{`${cur.city}, ${cur.country}`}</MetadataListItem>
                        <MetadataListItem label="Delay">{cur.real != null ? `${cur.real} ms` : '—'}</MetadataListItem>
                        <MetadataListItem label="Ping">{cur.ping != null ? `${cur.ping} ms` : '—'}</MetadataListItem>
                        <MetadataListItem label="Protocol">{cur.protocol}</MetadataListItem>
                        <MetadataListItem label="Transport">{cur.transport}</MetadataListItem>
                        <MetadataListItem label="Security">{cur.security}</MetadataListItem>
                        <MetadataListItem label="SNI">{cur.sni}</MetadataListItem>
                        <MetadataListItem label="Group">{cur.group}</MetadataListItem>
                      </MetadataList>
                      {cur.reason && <Badge variant="error" label={cur.reason} />}
                    </motion.div>
                  )}
                </AnimatePresence>
              </aside>
            </div>
          </div>
        </AppShell>
      </div>
    </Theme>
  )
}
