// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useState } from 'react'
import { motion } from 'motion/react'
import { ArrowDownUp, CircleCheck, CircleDashed, CircleX, ClipboardPaste, Copy, EllipsisVertical, FileUp, Link2, Pencil, Play, Plus, Power, QrCode, Search, Timer, Trash2, TriangleAlert, Zap } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Progress } from '@/components/ui/progress'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { GROUPS, delayTone, type Server, type TestResult } from '@/data'
import type { TestKind } from '@/lib/useServers'
import { cn } from '@/lib/utils'

const toneClass = { ok: 'text-[var(--ok)]', warn: 'text-[var(--warn)]', bad: 'text-[var(--bad)]', none: 'text-muted-foreground' }

export function Ms({ v, busy }: { v: number | null; busy?: boolean }) {
  if (busy) return <span className="inline-block h-3 w-10 animate-pulse rounded bg-muted align-middle" />
  return <span className={cn('num font-mono text-[13px]', toneClass[delayTone(v)])}>{v == null ? '—' : `${v} ms`}</span>
}

const RESULT: Record<TestResult, { label: string; icon: typeof CircleCheck; cls: string }> = {
  ok: { label: 'Works', icon: CircleCheck, cls: 'text-[var(--ok)]' },
  slow: { label: 'Slow', icon: TriangleAlert, cls: 'text-[var(--warn)]' },
  failed: { label: 'Failed', icon: CircleX, cls: 'text-[var(--bad)]' },
  untested: { label: 'Untested', icon: CircleDashed, cls: 'text-muted-foreground' },
}

export function ResultBadge({ sv, busy }: { sv: Server; busy?: boolean }) {
  if (busy)
    return (
      <Badge variant="outline" className="gap-1 text-muted-foreground">
        <Timer className="animate-spin [animation-duration:2s]" />
        Testing
      </Badge>
    )
  const r = RESULT[sv.result]
  const badge = (
    <Badge variant="outline" className={cn('gap-1', r.cls)}>
      <r.icon />
      {r.label}
    </Badge>
  )
  if (!sv.reason) return badge
  return (
    <Tooltip>
      <TooltipTrigger render={<span />}>{badge}</TooltipTrigger>
      <TooltipContent>{sv.reason}</TooltipContent>
    </Tooltip>
  )
}

type Props = {
  servers: Server[]
  selected: string
  connectedId: string | null
  testing: Set<string>
  progress: { done: number; total: number; kind: TestKind } | null
  onSelect: (id: string) => void
  onConnect: (id: string) => void
  onTestAll: (k: TestKind) => void
  onTestOne: (id: string) => void
  onRemove: (id: string) => void
  onImport: () => void
}

export function ServersPanel({ servers, selected, connectedId, testing, progress, onSelect, onConnect, onTestAll, onTestOne, onRemove, onImport }: Props) {
  const [group, setGroup] = useState('all')
  const [query, setQuery] = useState('')
  const [sortByDelay, setSortByDelay] = useState(false)

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase()
    let list = servers.filter((s) => (group === 'all' || s.group === group) && (!q || `${s.name} ${s.city} ${s.country} ${s.protocol} ${s.transport} ${s.security}`.toLowerCase().includes(q)))
    if (sortByDelay) list = [...list].sort((a, b) => (a.real ?? 1e9) - (b.real ?? 1e9))
    return list
  }, [servers, group, query, sortByDelay])

  const counts = { ok: servers.filter((s) => s.result === 'ok').length, slow: servers.filter((s) => s.result === 'slow').length, failed: servers.filter((s) => s.result === 'failed').length, untested: servers.filter((s) => s.result === 'untested').length }

  if (servers.length === 0) return <EmptyServers onImport={onImport} />

  return (
    <Card className="h-full gap-0 pb-0">
      <CardHeader className="gap-1 pb-3">
        <CardTitle>Servers</CardTitle>
        <CardDescription className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <span>{servers.length} servers</span>
          <span className="flex items-center gap-1 text-[var(--ok)]"><CircleCheck className="size-3.5" />{counts.ok} work</span>
          {counts.slow > 0 && <span className="flex items-center gap-1 text-[var(--warn)]"><TriangleAlert className="size-3.5" />{counts.slow} slow</span>}
          {counts.failed > 0 && <span className="flex items-center gap-1 text-[var(--bad)]"><CircleX className="size-3.5" />{counts.failed} failed</span>}
          {counts.untested > 0 && <span className="flex items-center gap-1"><CircleDashed className="size-3.5" />{counts.untested} not tested</span>}
        </CardDescription>
        <CardAction className="flex items-center gap-2">
          <Tooltip>
            <TooltipTrigger render={<Button variant="outline" size="sm" onClick={() => onTestAll('ping')} disabled={!!progress} />}>
              <Zap />
              Ping all
            </TooltipTrigger>
            <TooltipContent>Quick TCP ping. Shows if the server answers, not if the config works.</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger render={<Button size="sm" onClick={() => onTestAll('real')} disabled={!!progress} />}>
              <Play />
              Test all
            </TooltipTrigger>
            <TooltipContent>Full test through Xray: handshake plus a real request. Shows which configs actually work.</TooltipContent>
          </Tooltip>
          <DropdownMenu>
            <DropdownMenuTrigger render={<Button variant="outline" size="sm" />}>
              <Plus />
              Add
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-56">
              <DropdownMenuItem onClick={onImport}><ClipboardPaste />Paste links</DropdownMenuItem>
              <DropdownMenuItem onClick={onImport}><Link2 />Add subscription</DropdownMenuItem>
              <DropdownMenuItem onClick={onImport}><FileUp />Import file</DropdownMenuItem>
              <DropdownMenuItem onClick={onImport}><QrCode />Scan QR code on screen</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </CardAction>
      </CardHeader>

      <div className="flex flex-wrap items-center gap-2 border-b px-6 pb-3">
        <Tabs value={group} onValueChange={(v) => setGroup(String(v))}>
          <TabsList>
            <TabsTrigger value="all">All <span className="num text-muted-foreground">{servers.length}</span></TabsTrigger>
            {GROUPS.map((g) => (
              <TabsTrigger key={g} value={g}>
                {g} <span className="num text-muted-foreground">{servers.filter((s) => s.group === g).length}</span>
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <div className="relative ml-auto w-48">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
          <Input value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Filter servers" className="h-8 pl-8 text-sm" />
        </div>
      </div>

      {progress && (
        <div className="flex items-center gap-3 border-b bg-muted/40 px-6 py-2 text-xs text-muted-foreground">
          <span className="num shrink-0">
            {progress.kind === 'real' ? 'Testing configs' : 'Pinging'} {progress.done} of {progress.total}
          </span>
          <Progress value={(progress.done / progress.total) * 100} className="h-1" />
        </div>
      )}

      <CardContent className="min-h-0 flex-1 overflow-auto px-0">
        <Table className="[&_td]:px-1.5 [&_th]:px-1.5">
          <TableHeader className="sticky top-0 z-10 bg-card">
            <TableRow className="hover:bg-transparent">
              <TableHead className="w-6 pl-4" />
              <TableHead>Server</TableHead>
              <TableHead>Protocol</TableHead>
              <TableHead className="text-right">Ping</TableHead>
              <TableHead className="text-right">
                <button type="button" onClick={() => setSortByDelay((v) => !v)} className="inline-flex cursor-pointer items-center gap-1 hover:text-foreground">
                  Real delay <ArrowDownUp className={cn('size-3', sortByDelay && 'text-foreground')} />
                </button>
              </TableHead>
              <TableHead>Result</TableHead>
              <TableHead className="w-8 pr-4" />
            </TableRow>
          </TableHeader>
          <TableBody>
            {rows.map((sv) => {
              const sel = sv.id === selected
              const busy = testing.has(sv.id)
              const live = sv.id === connectedId
              return (
                <motion.tr
                  layout="position"
                  transition={{ duration: 0.25, ease: [0.25, 0.46, 0.45, 0.94] }}
                  key={sv.id}
                  data-state={sel ? 'selected' : undefined}
                  onClick={() => onSelect(sv.id)}
                  onDoubleClick={() => onConnect(sv.id)}
                  className="cursor-pointer border-b transition-colors hover:bg-muted/50 data-[state=selected]:bg-muted"
                >
                  <TableCell className="pl-4">
                    <span className={cn('block size-2 rounded-full', live ? 'bg-[var(--protected)] ring-4 ring-[var(--protected)]/15' : sel ? 'bg-foreground/40' : 'bg-transparent')} />
                  </TableCell>
                  <TableCell>
                    <div className="flex items-center gap-2.5">
                      <span className="num grid h-5 w-7 shrink-0 place-items-center rounded border bg-muted text-[10px] font-semibold text-muted-foreground">{sv.code}</span>
                      <div className="flex min-w-0 flex-col">
                        <span className="font-medium">{sv.name}</span>
                        <span className="truncate text-xs text-muted-foreground">
                          {sv.city} · {sv.group}
                        </span>
                      </div>
                    </div>
                  </TableCell>
                  <TableCell>
                    <Badge variant="secondary" className="font-normal">
                      {sv.protocol}
                      <span className="text-muted-foreground">{sv.security === 'REALITY' ? 'REALITY' : sv.transport}</span>
                    </Badge>
                  </TableCell>
                  <TableCell className="text-right"><Ms v={sv.ping} busy={busy && progress?.kind === 'ping'} /></TableCell>
                  <TableCell className="text-right"><Ms v={sv.real} busy={busy && progress?.kind !== 'ping'} /></TableCell>
                  <TableCell><ResultBadge sv={sv} busy={busy && progress?.kind !== 'ping'} /></TableCell>
                  <TableCell className="pr-4" onClick={(e) => e.stopPropagation()}>
                    <DropdownMenu>
                      <DropdownMenuTrigger render={<Button variant="ghost" size="icon-xs" aria-label={`Actions for ${sv.name}`} />}>
                        <EllipsisVertical />
                      </DropdownMenuTrigger>
                      <DropdownMenuContent align="end" className="w-48">
                        <DropdownMenuItem onClick={() => onConnect(sv.id)}><Power />Connect</DropdownMenuItem>
                        <DropdownMenuItem onClick={() => onTestOne(sv.id)}><Play />Test this server</DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem><Copy />Copy share link</DropdownMenuItem>
                        <DropdownMenuItem><QrCode />Show QR code</DropdownMenuItem>
                        <DropdownMenuItem><Pencil />Edit</DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem variant="destructive" onClick={() => onRemove(sv.id)}><Trash2 />Remove</DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                  </TableCell>
                </motion.tr>
              )
            })}
          </TableBody>
        </Table>
        {rows.length === 0 && <p className="px-6 py-10 text-center text-sm text-muted-foreground">No servers match “{query}”.</p>}
      </CardContent>
    </Card>
  )
}

function EmptyServers({ onImport }: { onImport: () => void }) {
  return (
    <Card className="h-full items-center justify-center text-center">
      <div className="flex max-w-md flex-col items-center gap-4 px-6">
        <div className="grid size-12 place-items-center rounded-xl border bg-muted">
          <ClipboardPaste className="size-5 text-muted-foreground" />
        </div>
        <div className="flex flex-col gap-1.5">
          <h2 className="font-heading text-xl font-semibold tracking-tight">Add your servers</h2>
          <p className="text-sm text-muted-foreground">Paste vless://, vmess://, trojan://, ss://, hysteria2:// or WireGuard links, or a subscription URL from your provider. Every server is tested right after import, so you can see which ones work.</p>
        </div>
        <div className="flex flex-wrap justify-center gap-2">
          <Button onClick={onImport}><ClipboardPaste />Paste links</Button>
          <Button variant="outline" onClick={onImport}><Link2 />Add subscription</Button>
          <Button variant="outline" onClick={onImport}><FileUp />Import file</Button>
        </div>
        <p className="text-xs text-muted-foreground">You can also press Ctrl + V anywhere in the app.</p>
      </div>
    </Card>
  )
}
