import { useMemo, useRef, useState } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { toast } from 'sonner'
import { Ban, ChevronDown, Copy, Globe, Search, Shield, Trash2 } from 'lucide-react'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { ago } from '../rows'
import type { ActivityEntry, RuleAction } from '../types'
import { ACTION_LABEL, describeMatcher, type PageCtx } from './common'
import { PageHead, RoutePill } from './ui'
import { useSettings } from './useSettings'

type RouteFilter = 'all' | 'proxy' | 'direct' | 'block'
const ROW = 48

export default function Activity({ ctx }: { ctx: PageCtx }) {
  const { settings, save, saving } = useSettings(ctx)
  const [q, setQ] = useState('')
  const [route, setRoute] = useState<RouteFilter>('all')
  const listRef = useRef<HTMLDivElement>(null)
  const all = useMemo(() => [...ctx.activity.values()].filter((a) => a.outbound !== 'dns-out').sort((a, b) => b.last - a.last), [ctx.activity])
  const rows = useMemo(() => {
    const needle = q.trim().toLowerCase()
    return all.filter((a) => (route === 'all' || a.outbound === route) && (!needle || a.host.includes(needle)))
  }, [all, q, route])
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
    const verb = action === 'direct' ? 'goes direct' : action === 'block' ? 'is blocked' : 'goes through the proxy'
    await save({ ...settings, routing: { ...settings.routing, rules: [{ id: '', match, action, enabled: true }, ...others] } }, `${a.host} now ${verb}`)
  }

  return (
    <div className="pg flat">
      <PageHead title="Activity" sub={`${all.length} site${all.length === 1 ? '' : 's'} this session · stays on this computer`}>
        <label className="search">
          <Search size={15} aria-hidden />
          <input value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQ('')} placeholder="Filter sites" aria-label="Filter sites" />
        </label>
        <button className="btn ghost" onClick={ctx.clearActivity} disabled={all.length === 0}>
          <Trash2 size={14} aria-hidden />
          Clear
        </button>
      </PageHead>
      <div className="row2">
        <div className="seg" role="radiogroup" aria-label="Show sites">
          {(['all', 'proxy', 'direct', 'block'] as RouteFilter[]).map((f) => (
            <button key={f} role="radio" aria-checked={route === f} className={route === f ? 'on' : ''} onClick={() => setRoute(f)}>
              {route === f && <span className="thumb static" />}
              <span className="lab">
                {{ all: 'All', proxy: 'Proxy', direct: 'Direct', block: 'Blocked' }[f]}
                <span className="n">{counts[f]}</span>
              </span>
            </button>
          ))}
        </div>
      </div>
      <div className="table">
        <div className="thead acols">
          <span>Site</span>
          <span>Route</span>
          <span>Rule that matched</span>
          <span style={{ textAlign: 'right' }}>Requests</span>
          <span style={{ textAlign: 'right' }}>Last seen</span>
          <span />
        </div>
        {rows.length === 0 ? (
          <div className="empty">
            <Globe size={28} aria-hidden />
            <div>{all.length ? 'No sites match this filter.' : ctx.snap?.conn.phase === 'on' ? 'Nothing yet. Open a site in an app that uses the proxy.' : 'Connect, then the sites your apps reach appear here.'}</div>
          </div>
        ) : (
          <div ref={listRef} className="tbody" role="list" aria-label="Sites">
            <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
              {virtual.getVirtualItems().map((v) => {
                const a = rows[v.index]
                const rule = a.rule ? describeMatcher(a.rule) : null
                const ruleAction = a.rule ? settings?.routing.rules.find((r) => r.match === a.rule)?.action : undefined
                return (
                  <div key={a.host} role="listitem" className="trow acols" style={{ position: 'absolute', top: 0, left: 0, right: 0, height: ROW, transform: `translateY(${v.start}px)` }}>
                    <span className="th" title={a.host}>
                      {a.host}
                      <small>:{a.port}</small>
                    </span>
                    <span>
                      <RoutePill route={a.outbound} />
                    </span>
                    <span className={rule ? 'tr' : 'tr muted'} title={ruleAction && ruleAction !== a.outbound ? 'This rule was added after the last request; new requests follow it.' : undefined}>
                      {rule ? (
                        <>
                          {ruleAction && <span className="rule-act">{ACTION_LABEL[ruleAction]}</span>}
                          {rule.main} {rule.sub}
                        </>
                      ) : (
                        'No rule, default route'
                      )}
                    </span>
                    <span className="tn">{a.count}</span>
                    <span className="tn muted">{ago(a.last)}</span>
                    <span style={{ textAlign: 'right' }}>
                      <DropdownMenu>
                        <DropdownMenuTrigger render={<button className="btn ghost small" disabled={!settings || saving} aria-label={`Make a rule for ${a.host}`} />}>
                          Rule <ChevronDown size={13} aria-hidden />
                        </DropdownMenuTrigger>
                        <DropdownMenuContent className="hy-menu dark" align="end">
                          <DropdownMenuItem onClick={() => void ruleFor(a, 'direct')}>
                            <Globe size={14} /> Always direct
                          </DropdownMenuItem>
                          <DropdownMenuItem onClick={() => void ruleFor(a, 'proxy')}>
                            <Shield size={14} /> Always through proxy
                          </DropdownMenuItem>
                          <DropdownMenuItem onClick={() => void ruleFor(a, 'block')}>
                            <Ban size={14} /> Block
                          </DropdownMenuItem>
                          <DropdownMenuSeparator />
                          <DropdownMenuItem onClick={() => void navigator.clipboard.writeText(a.host).then(() => toast.success('Copied'))}>
                            <Copy size={14} /> Copy site name
                          </DropdownMenuItem>
                        </DropdownMenuContent>
                      </DropdownMenu>
                    </span>
                  </div>
                )
              })}
            </div>
          </div>
        )}
      </div>
    </div>
  )
}
