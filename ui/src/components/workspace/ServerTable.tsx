// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { memo, useMemo, useRef, useState } from 'react'
import { getCoreRowModel, getSortedRowModel, useReactTable, type ColumnDef, type SortingState, type VisibilityState } from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { ArrowDown, ArrowUp, Check, ChevronsUpDown, CircleCheck, CircleDashed, CircleX, Columns3, Copy, FileDown, FolderInput, Gauge, Pin, Play, Power, QrCode, Timer, Trash2, TriangleAlert, Zap } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuShortcut, ContextMenuSub, ContextMenuSubContent, ContextMenuSubTrigger, ContextMenuTrigger } from '@/components/ui/context-menu'
import { DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuGroup, DropdownMenuLabel, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { GROUPS, delayTone, type Server, type TestResult } from '@/data'
import type { TestKind } from '@/lib/useServers'
import { cn } from '@/lib/utils'

const tone = { ok: 'text-[var(--ok)]', warn: 'text-[var(--warn)]', bad: 'text-[var(--bad)]', none: 'text-muted-foreground/60' }

function Ms({ v, busy }: { v: number | null; busy?: boolean }) {
  if (busy) return <span className="inline-block h-2.5 w-9 animate-pulse rounded-sm bg-muted" />
  return <span className={cn('num font-mono text-[12.5px]', tone[delayTone(v)])}>{v == null ? '—' : v}</span>
}

const RESULT: Record<TestResult, { label: string; icon: typeof CircleCheck; cls: string }> = {
  ok: { label: 'Works', icon: CircleCheck, cls: 'text-[var(--ok)]' },
  slow: { label: 'Slow', icon: TriangleAlert, cls: 'text-[var(--warn)]' },
  failed: { label: 'Failed', icon: CircleX, cls: 'text-[var(--bad)]' },
  untested: { label: 'Untested', icon: CircleDashed, cls: 'text-muted-foreground' },
}

export function Result({ sv, busy }: { sv: Server; busy?: boolean }) {
  if (busy)
    return (
      <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
        <Timer className="size-3.5 animate-spin [animation-duration:2s]" />
        Testing
      </span>
    )
  const r = RESULT[sv.result]
  const el = (
    <span className={cn('flex items-center gap-1.5 text-xs font-medium', r.cls)}>
      <r.icon className="size-3.5" />
      {r.label}
    </span>
  )
  if (!sv.reason) return el
  return (
    <Tooltip>
      <TooltipTrigger render={<span />}>{el}</TooltipTrigger>
      <TooltipContent side="left">{sv.reason}</TooltipContent>
    </Tooltip>
  )
}

export type TableActions = {
  onConnect: (id: string) => void
  onTest: (ids: string[], kind: TestKind) => void
  onRemove: (ids: string[]) => void
  onMove: (ids: string[], group: string) => void
  onPin: (id: string) => void
  onCopy: (ids: string[]) => void
  onQr: (id: string) => void
}

type Props = TableActions & {
  rows: Server[]
  selection: Set<string>
  setSelection: (s: Set<string>) => void
  focused: string | null
  setFocused: (id: string) => void
  connectedId: string | null
  testing: Set<string>
  testKind: TestKind | null
  visibility: VisibilityState
  setVisibility: (v: VisibilityState) => void
}

export const COLS_KEY = 'server-columns-v1'
const ROW_H = 40

export function loadCols(): VisibilityState {
  try {
    return JSON.parse(localStorage.getItem(COLS_KEY) ?? '{"group":false,"port":false,"today":false}')
  } catch {
    return {}
  }
}

export const ServerTable = memo(function ServerTable(p: Props) {
  const { rows, selection, setSelection, focused, setFocused, connectedId, testing, testKind, visibility, setVisibility } = p
  const [sorting, setSorting] = useState<SortingState>([])
  const anchor = useRef<number | null>(null)
  const scroller = useRef<HTMLDivElement>(null)

  const columns = useMemo<ColumnDef<Server>[]>(
    () => [
      { id: 'select', size: 36, enableSorting: false, enableHiding: false, header: () => null, cell: () => null },
      { id: 'name', accessorFn: (s) => s.name, header: 'Server', size: 230, enableHiding: false },
      { id: 'protocol', accessorFn: (s) => s.protocol, header: 'Protocol', size: 150 },
      { id: 'group', accessorFn: (s) => s.group, header: 'Group', size: 140 },
      { id: 'port', accessorFn: (s) => s.port, header: 'Port', size: 64 },
      { id: 'ping', accessorFn: (s) => s.ping ?? 1e9, header: 'Ping', size: 64 },
      { id: 'real', accessorFn: (s) => s.real ?? 1e9, header: 'Delay', size: 70 },
      { id: 'speed', accessorFn: (s) => s.speed ?? -1, header: 'Speed', size: 80, sortDescFirst: true },
      { id: 'today', accessorFn: (s) => s.today, header: 'Today', size: 70 },
      { id: 'result', accessorFn: (s) => ({ ok: 0, slow: 1, untested: 2, failed: 3 })[s.result], header: 'Result', size: 96 },
    ],
    [],
  )

  const table = useReactTable({
    data: rows,
    columns,
    state: { sorting, columnVisibility: visibility },
    onSortingChange: setSorting,
    onColumnVisibilityChange: (u) => setVisibility(typeof u === 'function' ? u(visibility) : u),
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getRowId: (r) => r.id,
  })

  const model = table.getRowModel().rows
  const visibleCols = table.getVisibleLeafColumns()
  const template = visibleCols.map((c) => (c.id === 'name' ? `minmax(${c.getSize()}px, 1fr)` : `${c.getSize()}px`)).join(' ')

  const virtual = useVirtualizer({ count: model.length, getScrollElement: () => scroller.current, estimateSize: () => ROW_H, overscan: 12 })

  const allChecked = model.length > 0 && model.every((r) => selection.has(r.id))
  const someChecked = !allChecked && model.some((r) => selection.has(r.id))

  const clickRow = (e: React.MouseEvent, index: number, id: string) => {
    setFocused(id)
    if (e.shiftKey && anchor.current != null) {
      const [a, b] = [anchor.current, index].sort((x, y) => x - y)
      setSelection(new Set(model.slice(a, b + 1).map((r) => r.id)))
      return
    }
    anchor.current = index
    if (e.ctrlKey || e.metaKey) {
      const next = new Set(selection)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      setSelection(next)
    }
  }

  const onKey = (e: React.KeyboardEvent) => {
    const i = model.findIndex((r) => r.id === focused)
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault()
      const n = Math.min(model.length - 1, Math.max(0, i + (e.key === 'ArrowDown' ? 1 : -1)))
      if (model[n]) {
        setFocused(model[n].id)
        virtual.scrollToIndex(n)
        if (e.shiftKey) setSelection(new Set([...selection, model[n].id]))
      }
    }
    if (e.key === 'Enter' && focused) p.onConnect(focused)
    if (e.key === ' ' && focused) {
      e.preventDefault()
      const next = new Set(selection)
      if (next.has(focused)) next.delete(focused)
      else next.add(focused)
      setSelection(next)
    }
  }

  const [menuId, setMenuId] = useState<string | null>(null)
  const menuSv = rows.find((r) => r.id === menuId)
  const colIds = visibleCols.map((c) => c.id).join(',')
  const live = useRef({ selection, setSelection, onConnect: p.onConnect, clickRow })
  live.current = { selection, setSelection, onConnect: p.onConnect, clickRow }
  const h = useMemo<RowHandlers>(
    () => ({
      click: (e, i, id) => live.current.clickRow(e, i, id),
      dbl: (id) => live.current.onConnect(id),
      check: (id, v) => {
        const next = new Set(live.current.selection)
        if (v) next.add(id)
        else next.delete(id)
        live.current.setSelection(next)
      },
    }),
    [],
  )
  const targets = (id: string) => (selection.has(id) && selection.size > 1 ? [...selection] : [id])

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="grid h-9 shrink-0 items-center border-b px-2 text-xs font-medium text-muted-foreground" style={{ gridTemplateColumns: template }}>
        {visibleCols.map((col) => {
          if (col.id === 'select')
            return (
              <span key="select" className="grid place-items-center">
                <Checkbox checked={allChecked} indeterminate={someChecked} onCheckedChange={(v) => setSelection(v ? new Set(model.map((r) => r.id)) : new Set())} aria-label="Select all" />
              </span>
            )
          const s = col.getIsSorted()
          const right = ['ping', 'real', 'speed', 'today', 'port'].includes(col.id)
          return (
            <button
              key={col.id}
              type="button"
              onClick={col.getToggleSortingHandler()}
              className={cn('flex h-full cursor-pointer items-center gap-1 px-2 hover:text-foreground', right && 'justify-end', s && 'text-foreground')}
            >
              {String(col.columnDef.header)}
              {s === 'asc' ? <ArrowUp className="size-3" /> : s === 'desc' ? <ArrowDown className="size-3" /> : <ChevronsUpDown className="size-3 opacity-0 group-hover:opacity-40" />}
            </button>
          )
        })}
      </div>
      <ContextMenu>
        <ContextMenuTrigger
          render={
            <div
              ref={scroller}
              tabIndex={0}
              onKeyDown={onKey}
              onContextMenu={(e) => {
                const id = (e.target as HTMLElement).closest<HTMLElement>('[data-row]')?.dataset.row
                if (id) {
                  setMenuId(id)
                  setFocused(id)
                }
              }}
              className="relative min-h-0 flex-1 overflow-auto outline-none focus-visible:ring-1 focus-visible:ring-ring/40"
              aria-label="Server list"
              role="grid"
              aria-rowcount={model.length}
            />
          }
        >
          <div style={{ height: virtual.getTotalSize() }} className="relative">
            {virtual.getVirtualItems().map((vi) => {
              const sv = model[vi.index].original
              return (
                <Row
                  key={sv.id}
                  sv={sv}
                  index={vi.index}
                  start={vi.start}
                  template={template}
                  cols={colIds}
                  checked={selection.has(sv.id)}
                  focus={focused === sv.id}
                  live={connectedId === sv.id}
                  busyKind={testing.has(sv.id) ? testKind : null}
                  h={h}
                />
              )
            })}
          </div>
          {model.length === 0 && <p className="absolute inset-x-0 top-16 text-center text-sm text-muted-foreground">No servers match the current filters.</p>}
        </ContextMenuTrigger>
        {menuSv && (
          <ContextMenuContent className="w-60">
            <ContextMenuItem onClick={() => p.onConnect(menuSv.id)}><Power />Connect<ContextMenuShortcut>Enter</ContextMenuShortcut></ContextMenuItem>
            <ContextMenuSeparator />
            <ContextMenuItem onClick={() => p.onTest(targets(menuSv.id), 'real')}><Play />Test delay<ContextMenuShortcut>Ctrl T</ContextMenuShortcut></ContextMenuItem>
            <ContextMenuItem onClick={() => p.onTest(targets(menuSv.id), 'ping')}><Zap />TCP ping<ContextMenuShortcut>Ctrl P</ContextMenuShortcut></ContextMenuItem>
            <ContextMenuItem onClick={() => p.onTest(targets(menuSv.id), 'speed')}><Gauge />Speed test</ContextMenuItem>
            <ContextMenuSeparator />
            <ContextMenuItem onClick={() => p.onCopy(targets(menuSv.id))}><Copy />Copy share link</ContextMenuItem>
            <ContextMenuItem onClick={() => p.onQr(menuSv.id)}><QrCode />Show QR code</ContextMenuItem>
            <ContextMenuItem onClick={() => p.onCopy(targets(menuSv.id))}><FileDown />Export config</ContextMenuItem>
            <ContextMenuSub>
              <ContextMenuSubTrigger><FolderInput />Move to</ContextMenuSubTrigger>
              <ContextMenuSubContent>
                {GROUPS.map((g) => (
                  <ContextMenuItem key={g} onClick={() => p.onMove(targets(menuSv.id), g)}>{g}</ContextMenuItem>
                ))}
              </ContextMenuSubContent>
            </ContextMenuSub>
            <ContextMenuItem onClick={() => p.onPin(menuSv.id)}><Pin />Pin to top</ContextMenuItem>
            <ContextMenuSeparator />
            <ContextMenuItem variant="destructive" onClick={() => p.onRemove(targets(menuSv.id))}>
              <Trash2 />
              Remove{selection.has(menuSv.id) && selection.size > 1 ? ` ${selection.size}` : ''}
              <ContextMenuShortcut>Del</ContextMenuShortcut>
            </ContextMenuItem>
          </ContextMenuContent>
        )}
      </ContextMenu>
    </div>
  )
})


export function ColumnsMenu({ visibility, setVisibility }: { visibility: VisibilityState; setVisibility: (v: VisibilityState) => void }) {
  const cols: [string, string][] = [
    ['protocol', 'Protocol'],
    ['group', 'Group'],
    ['port', 'Port'],
    ['ping', 'Ping'],
    ['real', 'Delay'],
    ['speed', 'Speed'],
    ['today', 'Today'],
    ['result', 'Result'],
  ]
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<Button variant="ghost" size="icon-sm" aria-label="Choose columns" />}>
        <Columns3 />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-44">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Columns</DropdownMenuLabel>
          {cols.map(([id, label]) => (
            <DropdownMenuCheckboxItem key={id} checked={visibility[id] !== false} onCheckedChange={(v) => setVisibility({ ...visibility, [id]: !!v })}>
              {label}
            </DropdownMenuCheckboxItem>
          ))}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}


type RowHandlers = { click: (e: React.MouseEvent, i: number, id: string) => void; dbl: (id: string) => void; check: (id: string, v: boolean) => void }

type RowProps = { sv: Server; index: number; start: number; template: string; cols: string; checked: boolean; focus: boolean; live: boolean; busyKind: TestKind | null; h: RowHandlers }

const Row = memo(function Row({ sv, index, start, template, cols, checked, focus, live, busyKind, h }: RowProps) {
  return (
    <div
      role="row"
      data-row={sv.id}
      aria-selected={checked}
      onClick={(e) => h.click(e, index, sv.id)}
      onDoubleClick={() => h.dbl(sv.id)}
      className={cn(
        'absolute inset-x-0 grid cursor-default items-center border-b border-border/50 px-2 text-sm',
        checked ? 'bg-[var(--protected)]/[0.07]' : focus ? 'bg-muted/70' : 'hover:bg-muted/40',
        focus && 'shadow-[inset_2px_0_0_var(--protected)]',
      )}
      style={{ height: ROW_H, transform: `translateY(${start}px)`, gridTemplateColumns: template }}
    >
      {cols.split(',').map((id) => {
        switch (id) {
          case 'select':
            return (
              <span key="c" className="grid place-items-center">
                <button
                  type="button"
                  role="checkbox"
                  aria-checked={checked}
                  aria-label={`Select ${sv.name}`}
                  onClick={(e) => {
                    e.stopPropagation()
                    h.check(sv.id, !checked)
                  }}
                  className={cn('grid size-4 cursor-pointer place-items-center rounded-[4px] border transition-colors', checked ? 'border-primary bg-primary text-primary-foreground' : 'border-input hover:border-foreground/40')}
                >
                  {checked && <Check className="size-3" strokeWidth={3} />}
                </button>
              </span>
            )
          case 'name':
            return (
              <span key="n" className="flex min-w-0 items-center gap-2.5 px-2">
                <span className={cn('num grid h-[18px] w-6 shrink-0 place-items-center rounded-[4px] text-[10px] font-semibold', live ? 'bg-[var(--protected)] text-black' : 'bg-muted text-muted-foreground')}>{sv.code}</span>
                <span className="min-w-0 truncate font-medium">{sv.name}</span>
                <span className="truncate text-xs text-muted-foreground">{sv.city}</span>
                {live && <span className="ml-auto shrink-0 rounded bg-[var(--protected)]/15 px-1.5 text-[10px] leading-4 font-medium text-[var(--protected)]">Live</span>}
              </span>
            )
          case 'protocol':
            return (
              <span key="p" className="truncate px-2 text-xs">
                <span className="font-medium">{sv.protocol}</span> <span className="text-muted-foreground">{sv.transport} · {sv.security}</span>
              </span>
            )
          case 'group':
            return <span key="g" className="truncate px-2 text-xs text-muted-foreground">{sv.group}</span>
          case 'port':
            return <span key="po" className="num px-2 text-right font-mono text-xs text-muted-foreground">{sv.port}</span>
          case 'ping':
            return <span key="pi" className="px-2 text-right"><Ms v={sv.ping} busy={busyKind === 'ping'} /></span>
          case 'real':
            return <span key="r" className="px-2 text-right"><Ms v={sv.real} busy={busyKind === 'real'} /></span>
          case 'speed':
            return (
              <span key="s" className="num px-2 text-right font-mono text-[12.5px]">
                {busyKind === 'speed' ? <span className="inline-block h-2.5 w-10 animate-pulse rounded-sm bg-muted" /> : sv.speed == null ? <span className="text-muted-foreground/60">—</span> : sv.speed}
              </span>
            )
          case 'today':
            return <span key="t" className="num px-2 text-right font-mono text-xs text-muted-foreground">{sv.today ? `${sv.today} GB` : '—'}</span>
          case 'result':
            return <span key="re" className="px-2"><Result sv={sv} busy={busyKind === 'real'} /></span>
          default:
            return <span key={id} />
        }
      })}
    </div>
  )
})
