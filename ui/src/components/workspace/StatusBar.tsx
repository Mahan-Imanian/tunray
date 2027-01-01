// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState, type ReactNode } from 'react'
import { ArrowDown, ArrowUp, Check, ChevronUp, Copy, Cpu, Globe, Route, ShieldCheck, SignalHigh } from 'lucide-react'
import { toast } from 'sonner'
import { DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import type { ConnState } from '@/components/connection'
import type { Server } from '@/data'
import { cn } from '@/lib/utils'

function Item({ children, tip, onClick, active, className }: { children: ReactNode; tip: string; onClick?: () => void; active?: boolean; className?: string }) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            onClick={onClick}
            className={cn(
              'flex h-full cursor-pointer items-center gap-1.5 px-2 whitespace-nowrap transition-colors hover:bg-foreground/[0.06] hover:text-foreground',
              active && 'text-[var(--protected)]',
              className,
            )}
          />
        }
      >
        {children}
      </TooltipTrigger>
      <TooltipContent side="top">{tip}</TooltipContent>
    </Tooltip>
  )
}

const ROUTING = [
  ['smart', 'Smart', 'Local sites go direct, everything else through the server'],
  ['global', 'Global', 'Every connection goes through the server'],
  ['direct', 'Direct', 'Nothing goes through the server'],
] as const

export function StatusBar({ conn, live, onRetest }: { conn: ConnState; live: Server | undefined; onRetest: () => void }) {
  const on = conn === 'on'
  const [tun, setTun] = useState(true)
  const [sys, setSys] = useState(false)
  const [routing, setRouting] = useState<string>('smart')
  const [speed, setSpeed] = useState({ down: 2.4, up: 168 })

  useEffect(() => {
    if (!on) return
    const id = setInterval(() => !document.hidden && setSpeed({ down: Math.round((1 + Math.random() * 3) * 10) / 10, up: Math.round(80 + Math.random() * 160) }), 1500)
    return () => clearInterval(id)
  }, [on])

  const r = ROUTING.find((x) => x[0] === routing)!

  return (
    <footer className="flex h-7 shrink-0 items-stretch border-t bg-sidebar text-[11.5px] text-muted-foreground">
      <span className={cn('flex items-center gap-1.5 px-3 font-medium', on ? 'bg-[var(--protected)] text-black' : conn === 'connecting' ? 'bg-[var(--warn)] text-black' : 'bg-muted text-foreground')}>
        <ShieldCheck className="size-3.5" />
        {on ? 'Protected' : conn === 'connecting' ? 'Connecting' : 'Unprotected'}
      </span>
      <Item tip={`Xray-core 26.12.31 ${on ? 'is running' : 'is stopped'}. Click for core settings.`}>
        <Cpu className="size-3.5" />
        Xray 26.12.31
      </Item>
      <Item
        tip="Local SOCKS and HTTP inbound. Click to copy."
        onClick={() => {
          navigator.clipboard?.writeText('127.0.0.1:10808').catch(() => undefined)
          toast.success('Copied 127.0.0.1:10808')
        }}
      >
        <Copy className="size-3" />
        <span className="num font-mono">127.0.0.1:10808</span>
      </Item>
      <Item tip={tun ? 'VPN mode is on: every app goes through the server. Click to turn off.' : 'VPN mode is off. Click to capture every app.'} active={tun} onClick={() => setTun((v) => !v)}>
        <span className={cn('size-1.5 rounded-full', tun ? 'bg-[var(--protected)]' : 'bg-muted-foreground/50')} />
        TUN {tun ? 'on' : 'off'}
      </Item>
      <Item tip={sys ? 'Windows system proxy is set. Click to clear it.' : 'Windows system proxy is not set. Click to set it.'} active={sys} onClick={() => setSys((v) => !v)}>
        <span className={cn('size-1.5 rounded-full', sys ? 'bg-[var(--protected)]' : 'bg-muted-foreground/50')} />
        System proxy {sys ? 'on' : 'off'}
      </Item>
      <DropdownMenu>
        <DropdownMenuTrigger render={<button type="button" className="flex h-full cursor-pointer items-center gap-1.5 px-2 hover:bg-foreground/[0.06] hover:text-foreground data-popup-open:bg-foreground/[0.06]" />}>
          <Route className="size-3.5" />
          {r[1]} routing
          <ChevronUp className="size-3" />
        </DropdownMenuTrigger>
        <DropdownMenuContent side="top" align="start" className="w-72">
          <DropdownMenuGroup>
            <DropdownMenuLabel>Routing</DropdownMenuLabel>
            {ROUTING.map(([id, name, desc]) => (
              <DropdownMenuItem key={id} onClick={() => setRouting(id)} className="items-start">
                <span className="mt-0.5 grid size-4 place-items-center">{routing === id && <Check className="size-3.5" />}</span>
                <span className="flex flex-col">
                  <span className="font-medium">{name}</span>
                  <span className="text-xs text-muted-foreground">{desc}</span>
                </span>
              </DropdownMenuItem>
            ))}
          </DropdownMenuGroup>
        </DropdownMenuContent>
      </DropdownMenu>

      <div className="ml-auto flex items-stretch">
        {on && (
          <Item tip="Current download and upload through the proxy">
            <ArrowDown className="size-3" />
            <span className="num w-14 font-mono">{speed.down} MB/s</span>
            <ArrowUp className="size-3" />
            <span className="num w-14 font-mono">{speed.up} KB/s</span>
          </Item>
        )}
        <Item tip={on && live ? 'Click to test the live server again' : 'Not connected'} onClick={onRetest}>
          {on && live ? (
            <>
              <SignalHigh className="size-3.5 text-[var(--protected)]" />
              <span className="text-foreground">{live.name}</span>
              <span className="num font-mono">{live.real ?? '—'} ms</span>
            </>
          ) : (
            <>
              <Globe className="size-3.5" />
              Direct
            </>
          )}
        </Item>
      </div>
    </footer>
  )
}
