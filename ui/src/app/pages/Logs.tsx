// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { toast } from 'sonner'
import { ArrowDown, Copy, Search, Trash2, X } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import type { LogLine } from '../types'
import { Tabs } from '../controls'
import { fmtTime, type PageCtx } from './common'
import { PageHead } from './ui'
import { t } from '../i18n'

type Level = 'all' | 'error' | 'warning' | 'info'
const ROW = 26
const LEVEL: Record<LogLine['level'], { label: string; fg: string }> = {
  error: { get label() { return t('Error') }, fg: 'var(--md-error)' },
  warning: { get label() { return t('Warning') }, fg: 'var(--md-warning)' },
  info: { get label() { return t('Info') }, fg: 'var(--t2)' },
  debug: { get label() { return t('Debug') }, fg: 'var(--t3b)' },
}

/** Hides IP addresses and long tokens so a copied log can be shared without exposing a server. */
function scrub(s: string) {
  return s
    .replace(/\b\d{1,3}(\.\d{1,3}){3}\b/g, '<ip>')
    .replace(/\[?[0-9a-f]{1,4}(:[0-9a-f]{0,4}){3,7}\]?/gi, '<ip>')
    .replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi, '<id>')
}

export default function Logs({ ctx }: { ctx: PageCtx }) {
  const [level, setLevel] = useState<Level>('all')
  const [q, setQ] = useState('')
  const [follow, setFollow] = useState(true)
  const [hideAddr, setHideAddr] = useState(true)
  // The last line you had seen, not a count: the log is capped, so its length stops growing.
  const [seen, setSeen] = useState<(typeof ctx.logs)[number] | null>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const rows = useMemo(() => {
    let re: RegExp | null = null
    try {
      re = q ? new RegExp(q, 'i') : null
    } catch {
      re = null
    }
    const needle = q.toLowerCase()
    return ctx.logs.filter((l) => (level === 'all' || l.level === level) && (!q || (re ? re.test(l.line) : l.line.toLowerCase().includes(needle))))
  }, [ctx.logs, level, q])
  const counts = { all: ctx.logs.length, error: 0, warning: 0, info: 0 }
  for (const l of ctx.logs) if (l.level in counts) counts[l.level as 'error' | 'warning' | 'info']++
  // oxlint-disable-next-line react/incompatible-library
  const virtual = useVirtualizer({ count: rows.length, getScrollElement: () => listRef.current, estimateSize: () => ROW, overscan: 20 })

  useLayoutEffect(() => {
    if (follow && rows.length) virtual.scrollToIndex(rows.length - 1, { align: 'end' })
  }, [rows.length, follow, virtual])
  useEffect(() => {
    if (follow) setSeen(ctx.logs.at(-1) ?? null)
  }, [follow, ctx.logs])
  const unseen = follow ? 0 : ctx.logs.length - 1 - (seen ? ctx.logs.lastIndexOf(seen) : -1)

  const onScroll = () => {
    const el = listRef.current
    if (!el) return
    const atEnd = el.scrollHeight - el.scrollTop - el.clientHeight < ROW * 2
    if (atEnd !== follow) setFollow(atEnd)
  }

  const copyAll = () => {
    const text = rows.map((l) => `${new Date(l.at).toISOString()} ${l.level.toUpperCase()} ${l.source} ${hideAddr ? scrub(l.line) : l.line}`).join('\n')
    void navigator.clipboard.writeText(text).then(() => toast.success(rows.length === 1 ? t('Copied 1 line') : t('Copied {n} lines', { n: rows.length }), { description: hideAddr ? t('Addresses were hidden.') : undefined }))
  }

  return (
    <div className="pg flat">
      <PageHead title={t('Logs')} sub={t('Engine messages and app events, newest at the bottom')}>
        <label className="search">
          <Search size={15} aria-hidden />
          <input value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQ('')} placeholder={t('Filter, regex allowed')} aria-label={t('Filter log lines')} />
            {q ? (
              <button type="button" className="field-clear" aria-label={t('Clear search')} onClick={() => setQ('')}>
                <X size={12} />
              </button>
            ) : null}
        </label>
        <button className="btn ghost" onClick={copyAll} disabled={rows.length === 0}>
          <Copy size={14} aria-hidden />
          {t('Copy')}
        </button>
        <button className="btn ghost" onClick={ctx.clearLogs} disabled={ctx.logs.length === 0}>
          <Trash2 size={14} aria-hidden />
          {t('Clear')}
        </button>
      </PageHead>
      <div className="row2">
        <Tabs
          label={t('Show levels')}
          value={level}
          onChange={setLevel}
          items={(['all', 'error', 'warning', 'info'] as Level[]).map((f) => ({ value: f, label: { all: t('All'), error: t('Errors'), warning: t('Warnings'), info: t('Info') }[f], count: counts[f], tone: f === 'error' ? ('error' as const) : undefined }))}
        />
        <div style={{ flex: 1 }} />
        <label className="inline-switch">
          <Switch checked={hideAddr} onCheckedChange={setHideAddr} aria-label={t('Hide addresses when copying')} className="data-checked:bg-[var(--accent)]" />
          {t('Hide addresses when copying')}
        </label>
      </div>
      <div className="table logs">
        {rows.length === 0 ? (
          <div className="empty left">
            <div>{ctx.logs.length ? t('No lines match.') : t('Quiet so far. Messages from the engine appear here as they happen.')}</div>
          </div>
        ) : (
          <div ref={listRef} className="tbody" onScroll={onScroll} role="log" aria-label={t('Log lines')} aria-live="off">
            <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
              {virtual.getVirtualItems().map((v) => {
                const l = rows[v.index]
                return (
                  <div key={v.index} className="lrow" style={{ position: 'absolute', top: 0, left: 0, right: 0, height: ROW, transform: `translateY(${v.start}px)` }}>
                    <span className="lt">{fmtTime(l.at)}</span>
                    <span className="ll" style={{ color: LEVEL[l.level].fg }}>
                      {LEVEL[l.level].label}
                    </span>
                    <span className="ls">{l.source === 'app' ? t('App') : 'Xray'}</span>
                    <span className="lx" title={l.line}>
                      {l.line.replace(/^\d{4}\/\d\d\/\d\d \d\d:\d\d:\d\d(\.\d+)? /, '')}
                    </span>
                  </div>
                )
              })}
            </div>
          </div>
        )}
        {unseen > 0 && (
          <button
            className="newlines"
            onClick={() => {
              setFollow(true)
              virtual.scrollToIndex(rows.length - 1, { align: 'end' })
            }}
          >
            <ArrowDown size={13} aria-hidden /> {unseen === 1 ? t('1 new line') : t('{n} new lines', { n: unseen })}
          </button>
        )}
      </div>
    </div>
  )
}
