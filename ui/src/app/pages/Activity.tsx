// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useRef, useState } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { toast } from 'sonner'
import { Ban, ChevronDown, Copy, Globe, Search, Shield, Trash2, X } from 'lucide-react'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { ago } from '../rows'
import { Tabs } from '../controls'
import type { ActivityEntry, RuleAction } from '../types'
import { ACTION_LABEL, describeMatcher, type PageCtx } from './common'
import { PageHead, RoutePill } from './ui'
import { useSettings } from './useSettings'
import { t } from '../i18n'
import { useDark } from '../theme'

type RouteFilter = 'all' | 'proxy' | 'direct' | 'block'
const ROW = 48

export default function Activity({ ctx }: { ctx: PageCtx }) {
  const dark = useDark()
  const { settings, save, saving } = useSettings(ctx)
  const [q, setQ] = useState('')
  const [route, setRoute] = useState<RouteFilter>('all')
  const listRef = useRef<HTMLDivElement>(null)
  const all = useMemo(() => [...ctx.activity.values()].filter((a) => a.outbound !== 'dns-out').sort((a, b) => b.last - a.last), [ctx.activity])
  // While the pointer is on the list or a menu is open, rows keep their places, so a click lands where it was aimed.
  // New sites wait behind a button until then.
  const [pointing, setPointing] = useState(false)
  const [menuOpen, setMenuOpen] = useState(false)
  const held = pointing || menuOpen
  const [frozen, setFrozen] = useState<string[] | null>(null)
  if (held && !frozen && all.length) setFrozen(all.map((a) => a.host))
  if (!held && frozen) setFrozen(null)
  const shown = useMemo(() => {
    if (!frozen) return all
    const by = new Map(all.map((a) => [a.host, a]))
    return frozen.flatMap((h) => by.get(h) ?? [])
  }, [all, frozen])
  const waiting = all.length - shown.length
  const rows = useMemo(() => {
    const needle = q.trim().toLowerCase()
    return shown.filter((a) => (route === 'all' || a.outbound === route) && (!needle || a.host.includes(needle)))
  }, [shown, q, route])
  const counts: Record<RouteFilter, number> = {
    all: all.length,
    proxy: all.filter((a) => a.outbound === 'proxy').length,
    direct: all.filter((a) => a.outbound === 'direct').length,
    block: all.filter((a) => a.outbound === 'block').length,
  }
  // oxlint-disable-next-line react/incompatible-library
  const virtual = useVirtualizer({ count: rows.length, getScrollElement: () => listRef.current, estimateSize: () => ROW, overscan: 10 })

  const ruleFor = async (a: ActivityEntry, action: RuleAction) => {
    if (!settings) return
    const match = /^[\d.]+$/.test(a.host) ? `${a.host}/32` : `domain:${a.host}`
    const others = settings.routing.rules.filter((r) => r.match !== match)
    const done = action === 'direct' ? t('{host} now goes direct', { host: a.host }) : action === 'block' ? t('{host} is now blocked', { host: a.host }) : t('{host} now goes through the proxy', { host: a.host })
    await save({ ...settings, routing: { ...settings.routing, rules: [{ id: '', match, action, enabled: true }, ...others] } }, done)
  }

  return (
    <div className="pg flat">
      <PageHead title={t('Activity')} sub={all.length === 1 ? t('1 site this session · stays on this computer') : t('{n} sites this session · stays on this computer', { n: all.length })}>
        <label className="search">
          <Search size={15} aria-hidden />
          <input value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQ('')} placeholder={t('Filter sites')} aria-label={t('Filter sites')} />
            {q ? (
              <button type="button" className="field-clear" aria-label={t('Clear search')} onClick={() => setQ('')}>
                <X size={12} />
              </button>
            ) : null}
        </label>
        <button className="btn ghost" onClick={ctx.clearActivity} disabled={all.length === 0}>
          <Trash2 size={14} aria-hidden />
          {t('Clear')}
        </button>
      </PageHead>
      <div className="row2">
        <Tabs
          label={t('Show sites')}
          value={route}
          onChange={setRoute}
          items={(['all', 'proxy', 'direct', 'block'] as RouteFilter[]).map((f) => ({ value: f, label: { all: t('All'), proxy: t('Proxy'), direct: t('Direct'), block: t('Blocked') }[f], count: counts[f] }))}
        />
      </div>
      <div className="table">
        <div className="thead acols">
          <span>{t('Site')}</span>
          <span>{t('Route')}</span>
          <span>{t('Rule that matched')}</span>
          <span style={{ textAlign: 'end' }}>{t('Requests')}</span>
          <span style={{ textAlign: 'end' }}>{t('Last seen')}</span>
          <span />
        </div>
        {rows.length === 0 ? (
          <div className="empty left">
            <div>{all.length ? t('No sites match this filter.') : ctx.snap?.conn.phase === 'on' ? t('Nothing yet. Open a site in an app that uses the proxy.') : t('Connect, then the sites your apps reach appear here.')}</div>
          </div>
        ) : (
          <div ref={listRef} className="tbody" role="list" aria-label={t('Sites')} onPointerEnter={() => setPointing(true)} onPointerMove={() => setPointing(true)} onPointerLeave={() => setPointing(false)}>
            <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
              {virtual.getVirtualItems().map((v) => {
                const a = rows[v.index]
                const rule = a.rule ? describeMatcher(a.rule) : null
                const ruleAction = a.rule ? settings?.routing.rules.find((r) => r.match === a.rule)?.action : undefined
                return (
                  <div key={a.host} role="listitem" aria-setsize={rows.length} aria-posinset={v.index + 1} className="trow acols" style={{ position: 'absolute', top: 0, left: 0, right: 0, height: ROW, transform: `translateY(${v.start}px)` }}>
                    <span className="th" title={a.host}>
                      {a.host}
                      <small>:{a.port}</small>
                    </span>
                    <span>
                      <RoutePill route={a.outbound} />
                    </span>
                    <span className={rule ? 'tr' : 'tr muted'} title={ruleAction && ruleAction !== a.outbound ? t('This rule was added after the last request. New requests will follow it.') : undefined}>
                      {rule ? (
                        <>
                          {ruleAction && <span className="rule-act">{ACTION_LABEL[ruleAction]}</span>}
                          {rule.main} {rule.sub}
                        </>
                      ) : (
                        t('No rule, default route')
                      )}
                    </span>
                    <span className="tn">{a.count}</span>
                    <span className="tn muted">{ago(a.last)}</span>
                    <span style={{ textAlign: 'end' }}>
                      <DropdownMenu onOpenChange={setMenuOpen}>
                        <DropdownMenuTrigger render={<button className="btn ghost small" disabled={!settings || saving} aria-label={t('Make a rule for {host}', { host: a.host })} />}>
                          {t('Rule')} <ChevronDown size={13} aria-hidden />
                        </DropdownMenuTrigger>
                        <DropdownMenuContent className={`hy-menu${dark}`} align="end">
                          <DropdownMenuItem onClick={() => void ruleFor(a, 'direct')}>
                            <Globe size={14} /> {t('Always direct')}
                          </DropdownMenuItem>
                          <DropdownMenuItem onClick={() => void ruleFor(a, 'proxy')}>
                            <Shield size={14} /> {t('Always through proxy')}
                          </DropdownMenuItem>
                          <DropdownMenuItem onClick={() => void ruleFor(a, 'block')}>
                            <Ban size={14} /> {t('Block')}
                          </DropdownMenuItem>
                          <DropdownMenuSeparator />
                          <DropdownMenuItem onClick={() => void navigator.clipboard.writeText(a.host).then(() => toast(t('Copied'), { duration: 1500 }))}>
                            <Copy size={14} /> {t('Copy site name')}
                          </DropdownMenuItem>
                        </DropdownMenuContent>
                      </DropdownMenu>
                    </span>
                  </div>
                )
              })}
            </div>
            {waiting > 0 && (
              <button type="button" className="new-pill" onClick={() => { setPointing(false); setMenuOpen(false); setFrozen(null); listRef.current?.scrollTo({ top: 0 }) }}>
                {waiting === 1 ? t('1 new site') : t('{n} new sites', { n: waiting })}
              </button>
            )}
          </div>
        )}
      </div>
    </div>
  )
}
