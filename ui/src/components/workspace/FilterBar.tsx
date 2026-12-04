// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useState } from 'react'
import { Check, ChevronLeft, CircleCheck, CircleDashed, CircleX, Gauge, Globe2, Layers, ListFilter, Lock, Network, Plus, Shapes, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList } from '@/components/ui/command'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import type { Server } from '@/data'
import { cn } from '@/lib/utils'

export type FieldId = 'result' | 'delay' | 'protocol' | 'transport' | 'security' | 'country' | 'group'
export type Filters = Partial<Record<FieldId, string[]>>
export type View = 'all' | 'working' | 'fastest' | 'failed' | 'untested'

const FIELDS: { id: FieldId; label: string; icon: typeof Gauge }[] = [
  { id: 'result', label: 'Result', icon: CircleCheck },
  { id: 'delay', label: 'Delay', icon: Gauge },
  { id: 'protocol', label: 'Protocol', icon: Shapes },
  { id: 'transport', label: 'Transport', icon: Network },
  { id: 'security', label: 'Security', icon: Lock },
  { id: 'country', label: 'Country', icon: Globe2 },
  { id: 'group', label: 'Group', icon: Layers },
]

const RESULT_LABEL: Record<string, string> = { ok: 'Works', slow: 'Slow', failed: 'Failed', untested: 'Untested' }
const DELAY: [string, string, (s: Server) => boolean][] = [
  ['lt100', 'Under 100 ms', (s) => s.real != null && s.real < 100],
  ['lt150', 'Under 150 ms', (s) => s.real != null && s.real < 150],
  ['lt300', 'Under 300 ms', (s) => s.real != null && s.real < 300],
]

function valueOf(s: Server, f: FieldId): string {
  switch (f) {
    case 'result':
      return s.result
    case 'protocol':
      return s.protocol
    case 'transport':
      return s.transport
    case 'security':
      return s.security
    case 'country':
      return s.country
    case 'group':
      return s.group
    default:
      return ''
  }
}

export function matchServer(s: Server, filters: Filters, view: View) {
  if (view === 'working' && s.result !== 'ok') return false
  if (view === 'fastest' && !(s.real != null && s.real < 150)) return false
  if (view === 'failed' && s.result !== 'failed') return false
  if (view === 'untested' && s.result !== 'untested') return false
  for (const [f, vals] of Object.entries(filters) as [FieldId, string[]][]) {
    if (!vals?.length) continue
    if (f === 'delay') {
      if (!vals.some((v) => DELAY.find((d) => d[0] === v)?.[2](s))) return false
    } else if (!vals.includes(valueOf(s, f))) return false
  }
  return true
}

function label(f: FieldId, v: string) {
  if (f === 'result') return RESULT_LABEL[v] ?? v
  if (f === 'delay') return DELAY.find((d) => d[0] === v)?.[1] ?? v
  return v
}

export function FilterBar({ servers, filters, setFilters, view, setView, shown }: { servers: Server[]; filters: Filters; setFilters: (f: Filters) => void; view: View; setView: (v: View) => void; shown: number }) {
  const [open, setOpen] = useState(false)
  const [field, setField] = useState<FieldId | null>(null)

  const views = useMemo(
    () =>
      [
        ['all', 'All', servers.length, null],
        ['working', 'Working', servers.filter((s) => s.result === 'ok').length, CircleCheck],
        ['fastest', 'Fastest', servers.filter((s) => s.real != null && s.real < 150).length, Gauge],
        ['failed', 'Failed', servers.filter((s) => s.result === 'failed').length, CircleX],
        ['untested', 'Untested', servers.filter((s) => s.result === 'untested').length, CircleDashed],
      ] as [View, string, number, typeof Gauge | null][],
    [servers],
  )

  const options = useMemo(() => {
    if (!field) return []
    if (field === 'delay') return DELAY.map(([v, l, fn]) => ({ v, l, n: servers.filter(fn).length }))
    const m = new Map<string, number>()
    servers.forEach((s) => m.set(valueOf(s, field), (m.get(valueOf(s, field)) ?? 0) + 1))
    return [...m.entries()].sort((a, b) => b[1] - a[1]).map(([v, n]) => ({ v, l: label(field, v), n }))
  }, [field, servers])

  const toggle = (f: FieldId, v: string) => {
    const cur = new Set(filters[f] ?? [])
    if (cur.has(v)) cur.delete(v)
    else cur.add(v)
    setFilters({ ...filters, [f]: [...cur] })
  }
  const active = (Object.entries(filters) as [FieldId, string[]][]).filter(([, v]) => v?.length)

  return (
    <div className="flex h-10 shrink-0 items-center gap-3 border-b px-3">
      <nav className="flex h-full items-stretch gap-0.5" aria-label="Views">
        {views.map(([id, text, n, Icon]) => (
          <button
            key={id}
            type="button"
            onClick={() => setView(id)}
            aria-current={view === id ? 'true' : undefined}
            className={cn(
              'relative flex cursor-pointer items-center gap-1.5 px-2.5 text-[13px] font-medium transition-colors',
              view === id ? 'text-foreground after:absolute after:inset-x-2 after:bottom-0 after:h-0.5 after:rounded-full after:bg-foreground' : 'text-muted-foreground hover:text-foreground',
            )}
          >
            {Icon && <Icon className={cn('size-3.5', id === 'working' && 'text-[var(--ok)]', id === 'failed' && 'text-[var(--bad)]')} />}
            {text}
            <span className={cn('num rounded px-1 font-mono text-[11px]', view === id ? 'bg-muted text-foreground' : 'text-muted-foreground')}>{n}</span>
          </button>
        ))}
      </nav>

      <div className="h-4 w-px bg-border" />

      <div className="flex min-w-0 flex-1 items-center gap-1.5 overflow-x-auto">
        {active.map(([f, vals]) => {
          const meta = FIELDS.find((x) => x.id === f)!
          return (
            <span key={f} className="flex h-6 shrink-0 items-center overflow-hidden rounded-md border bg-muted/40 text-xs">
              <span className="flex items-center gap-1 px-2 text-muted-foreground">
                <meta.icon className="size-3" />
                {meta.label}
              </span>
              <span className="border-l px-1.5 text-muted-foreground">{vals.length > 1 ? 'is any of' : 'is'}</span>
              <span className="border-l px-2 font-medium">{vals.length > 2 ? `${vals.length} values` : vals.map((v) => label(f, v)).join(', ')}</span>
              <button type="button" aria-label={`Remove ${meta.label} filter`} onClick={() => setFilters({ ...filters, [f]: [] })} className="grid h-full w-6 cursor-pointer place-items-center border-l text-muted-foreground hover:bg-muted hover:text-foreground">
                <X className="size-3" />
              </button>
            </span>
          )
        })}
        <Popover
          open={open}
          onOpenChange={(o) => {
            setOpen(o)
            if (!o) setField(null)
          }}
        >
          <PopoverTrigger render={<Button variant="ghost" size="xs" className="shrink-0 text-muted-foreground" />}>
            {active.length ? <Plus /> : <ListFilter />}
            {active.length ? '' : 'Filter'}
          </PopoverTrigger>
          <PopoverContent align="start" className="w-64 p-0">
            <Command>
              <CommandInput placeholder={field ? `Filter by ${FIELDS.find((x) => x.id === field)?.label.toLowerCase()}…` : 'Filter by…'} />
              <CommandList>
                <CommandEmpty>Nothing found.</CommandEmpty>
                {!field ? (
                  <CommandGroup>
                    {FIELDS.map((f) => (
                      <CommandItem key={f.id} onSelect={() => setField(f.id)}>
                        <f.icon />
                        {f.label}
                        {filters[f.id]?.length ? <span className="num ml-auto text-xs text-muted-foreground">{filters[f.id]!.length}</span> : null}
                      </CommandItem>
                    ))}
                  </CommandGroup>
                ) : (
                  <CommandGroup>
                    <CommandItem onSelect={() => setField(null)} className="text-muted-foreground">
                      <ChevronLeft />
                      All fields
                    </CommandItem>
                    {options.map((o) => {
                      const on = filters[field]?.includes(o.v)
                      return (
                        <CommandItem key={o.v} value={o.l} onSelect={() => toggle(field, o.v)}>
                          <span className={cn('grid size-4 place-items-center rounded-[4px] border', on ? 'border-primary bg-primary text-primary-foreground' : 'border-input')}>{on && <Check className="size-3" strokeWidth={3} />}</span>
                          {o.l}
                          <span className="num ml-auto font-mono text-xs text-muted-foreground">{o.n}</span>
                        </CommandItem>
                      )
                    })}
                  </CommandGroup>
                )}
              </CommandList>
            </Command>
          </PopoverContent>
        </Popover>
        {active.length > 0 && (
          <Button variant="ghost" size="xs" className="shrink-0 text-muted-foreground" onClick={() => setFilters({})}>
            Clear
          </Button>
        )}
      </div>

      <span className="num shrink-0 font-mono text-[11px] text-muted-foreground">
        {shown === servers.length ? `${servers.length}` : `${shown} / ${servers.length}`}
      </span>
    </div>
  )
}
