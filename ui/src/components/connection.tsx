// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import NumberFlow from '@number-flow/react'
import { ArrowDown, ArrowUp, ClipboardPaste, FileUp, Link2, Loader2, Play, Power, ShieldCheck, ShieldOff } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { Textarea } from '@/components/ui/textarea'
import { ConnectionGlobe } from './ConnectionGlobe'
import { ResultBadge, Ms } from './servers'
import { YOU, type Server } from '@/data'
import { cn } from '@/lib/utils'

export type ConnState = 'off' | 'connecting' | 'on'

function useSeconds(running: boolean) {
  const [s, setS] = useState(0)
  useEffect(() => {
    if (!running) return
    const id = setInterval(() => setS((v) => v + 1), 1000)
    return () => {
      clearInterval(id)
      setS(0)
    }
  }, [running])
  return s
}

function useSpeed(active: boolean) {
  const [v, setV] = useState({ down: 2.4, up: 160 })
  useEffect(() => {
    if (!active) return
    const id = setInterval(() => setV({ down: Math.round((1.2 + Math.random() * 2.6) * 10) / 10, up: Math.round(90 + Math.random() * 140) }), 1200)
    return () => clearInterval(id)
  }, [active])
  return v
}

export function ConnectionBar({ state, server, onToggle }: { state: ConnState; server: Server | undefined; onToggle: () => void }) {
  const on = state === 'on'
  const busy = state === 'connecting'
  const secs = useSeconds(on)
  const speed = useSpeed(on)
  const [capture, setCapture] = useState('all')
  const [routing, setRouting] = useState('rule')

  return (
    <Card className="h-full flex-row items-center gap-5 px-5 py-0">
      <div className={cn('grid size-10 shrink-0 place-items-center rounded-lg border', on ? 'border-[var(--protected)]/30 bg-[var(--protected)]/10 text-[var(--protected)]' : 'bg-muted text-muted-foreground')}>
        {busy ? <Loader2 className="size-5 animate-spin" /> : on ? <ShieldCheck className="size-5" /> : <ShieldOff className="size-5" />}
      </div>
      <div className="flex min-w-0 flex-col">
        <span className="truncate font-heading text-[15px] font-semibold tracking-tight">
          {on && server ? `Connected to ${server.city}` : busy && server ? `Connecting to ${server.city}…` : 'Not connected'}
        </span>
        <span className="truncate text-xs text-muted-foreground">
          {on && server ? (
            <span className="num font-mono">
              {server.name} · {String(Math.floor(secs / 60)).padStart(2, '0')}:{String(secs % 60).padStart(2, '0')}
            </span>
          ) : server ? (
            `Selected: ${server.name}, ${server.protocol} ${server.security}`
          ) : (
            'Add a server to get started'
          )}
        </span>
      </div>
      {on && (
        <div className="hidden items-center gap-4 text-sm xl:flex">
          <span className="flex items-center gap-1 text-muted-foreground">
            <ArrowDown className="size-3.5" />
            <span className="num font-mono text-foreground"><NumberFlow value={speed.down} suffix=" MB/s" format={{ minimumFractionDigits: 1, maximumFractionDigits: 1 }} /></span>
          </span>
          <span className="flex items-center gap-1 text-muted-foreground">
            <ArrowUp className="size-3.5" />
            <span className="num font-mono text-foreground"><NumberFlow value={speed.up} suffix=" KB/s" /></span>
          </span>
        </div>
      )}
      <div className="ml-auto flex items-center gap-2">
        <Tabs value={routing} onValueChange={(v) => setRouting(String(v))}>
          <TabsList>
            <TabsTrigger value="rule">Smart</TabsTrigger>
            <TabsTrigger value="global">Global</TabsTrigger>
            <TabsTrigger value="direct">Direct</TabsTrigger>
          </TabsList>
        </Tabs>
        <Tabs value={capture} onValueChange={(v) => setCapture(String(v))}>
          <TabsList>
            <TabsTrigger value="all">All apps</TabsTrigger>
            <TabsTrigger value="proxy">Browsers</TabsTrigger>
          </TabsList>
        </Tabs>
        <Button onClick={onToggle} disabled={busy || !server} variant={on ? 'outline' : 'default'} className={cn('relative min-w-32 overflow-hidden', !on && 'bg-[var(--protected)] text-black hover:bg-[var(--protected)]/90')}>
          {busy && <span className="shimmer absolute inset-0" aria-hidden />}
          <Power />
          {on ? 'Disconnect' : busy ? 'Connecting' : 'Connect'}
        </Button>
      </div>
    </Card>
  )
}

export function ServerDetail({ server, state, connectedId, testing, onTest, onConnect, dark, accent, others }: { server: Server | undefined; state: ConnState; connectedId: string | null; testing: boolean; onTest: () => void; onConnect: () => void; dark: boolean; accent: readonly number[]; others: [number, number][] }) {
  if (!server)
    return (
      <Card className="h-full items-center justify-center text-sm text-muted-foreground">
        <p>Select a server to see its details.</p>
      </Card>
    )
  const live = connectedId === server.id && state === 'on'
  const rows: [string, string][] = [
    ['Protocol', server.protocol],
    ['Transport', server.transport],
    ['Security', server.security],
    ...(server.flow ? ([['Flow', server.flow]] as [string, string][]) : []),
    ['SNI', server.sni],
    ['Fingerprint', server.fingerprint],
    ['Port', String(server.port)],
  ]
  return (
    <Card className="relative h-full gap-0 overflow-hidden pb-0">
      <div className="pointer-events-none absolute -top-16 -right-16 size-72 opacity-90">
        <ConnectionGlobe target={server.loc} you={YOU} others={others} active={live} dark={dark} accent={accent} />
      </div>
      <div className="pointer-events-none absolute inset-x-0 top-0 h-56 bg-gradient-to-r from-card via-card/80 to-transparent" />
      <CardHeader className="relative">
        <CardDescription>{server.group}</CardDescription>
        <CardTitle className="font-heading text-xl tracking-tight">{server.name}</CardTitle>
        <span className="text-sm text-muted-foreground">
          {server.city}, {server.country}
        </span>
        <CardAction>{live ? <Badge className="bg-[var(--protected)] text-black">In use</Badge> : null}</CardAction>
      </CardHeader>
      <CardContent className="relative flex min-h-0 flex-1 flex-col gap-4 pt-4">
        <div className="grid grid-cols-3 gap-2">
          <div className="rounded-lg border bg-background/60 p-2.5 backdrop-blur">
            <div className="text-xs text-muted-foreground">Ping</div>
            <Ms v={server.ping} busy={testing} />
          </div>
          <div className="rounded-lg border bg-background/60 p-2.5 backdrop-blur">
            <div className="text-xs text-muted-foreground">Real delay</div>
            <Ms v={server.real} busy={testing} />
          </div>
          <div className="rounded-lg border bg-background/60 p-2.5 backdrop-blur">
            <div className="mb-0.5 text-xs text-muted-foreground">Result</div>
            <ResultBadge sv={server} busy={testing} />
          </div>
        </div>
        {server.reason && !testing && <p className="rounded-lg border border-[var(--bad)]/25 bg-[var(--bad)]/5 px-3 py-2 text-xs text-muted-foreground">{server.reason}</p>}
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 text-sm">
          {rows.map(([k, v]) => (
            <div key={k} className="contents">
              <dt className="text-muted-foreground">{k}</dt>
              <dd className="truncate text-right font-mono text-[13px]">{v}</dd>
            </div>
          ))}
        </dl>
        <div className="mt-auto flex gap-2 border-t py-4">
          <Button variant="outline" className="flex-1" onClick={onTest} disabled={testing}>
            <Play />
            Test
          </Button>
          <Button className={cn('flex-1', !live && 'bg-[var(--protected)] text-black hover:bg-[var(--protected)]/90')} variant={live ? 'outline' : 'default'} onClick={onConnect}>
            <Power />
            {live ? 'Disconnect' : 'Connect'}
          </Button>
        </div>
      </CardContent>
    </Card>
  )
}

const LINK_RE = /(vless|vmess|trojan|ss|hysteria2|hy2|tuic|wireguard):\/\/\S+/gi

export function ImportDialog({ open, onOpenChange, onImport }: { open: boolean; onOpenChange: (v: boolean) => void; onImport: (group: string) => void }) {
  const [tab, setTab] = useState('links')
  const [text, setText] = useState('')
  const [url, setUrl] = useState('')
  const found = (text.match(LINK_RE) ?? []).length
  const sample = 'vless://…@203.0.113.10:443?security=reality&flow=xtls-rprx-vision#de-fra-01'

  const submit = () => {
    onImport(tab === 'subscription' ? 'Main subscription' : tab === 'file' ? 'Backup provider' : 'Added by hand')
    onOpenChange(false)
    setText('')
    setUrl('')
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>Add servers</DialogTitle>
          <DialogDescription>Everything you add is tested right away through Xray, so you can see which servers work before connecting.</DialogDescription>
        </DialogHeader>
        <Tabs value={tab} onValueChange={(v) => setTab(String(v))}>
          <TabsList className="w-full">
            <TabsTrigger value="links"><ClipboardPaste />Links</TabsTrigger>
            <TabsTrigger value="subscription"><Link2 />Subscription</TabsTrigger>
            <TabsTrigger value="file"><FileUp />File</TabsTrigger>
          </TabsList>
          <TabsContent value="links" className="flex flex-col gap-2 pt-2">
            <Textarea value={text} onChange={(e) => setText(e.target.value)} placeholder={sample} className="min-h-28 font-mono text-xs" />
            <p className="text-xs text-muted-foreground">{found > 0 ? `${found} server link${found > 1 ? 's' : ''} found` : 'One link per line. Clash and sing-box configs work too.'}</p>
          </TabsContent>
          <TabsContent value="subscription" className="flex flex-col gap-2 pt-2">
            <Input value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://provider.example/sub/…" />
            <p className="text-xs text-muted-foreground">Updates every 12 hours, through the proxy when you're connected.</p>
          </TabsContent>
          <TabsContent value="file" className="pt-2">
            <div className="grid h-32 place-items-center rounded-lg border border-dashed text-sm text-muted-foreground">Drop a .txt, .json or .yaml file here</div>
          </TabsContent>
        </Tabs>
        <DialogFooter>
          <Button variant="outline" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button onClick={submit} disabled={tab === 'links' ? found === 0 && text.trim() === '' : tab === 'subscription' ? !url.trim() : false}>
            Add and test
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
