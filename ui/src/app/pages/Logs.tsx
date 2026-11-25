import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { toast } from 'sonner'
import { ArrowDown, Copy, FileText, Search, Trash2 } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import type { LogLine } from '../types'
import { fmtTime, type PageCtx } from './common'
import { PageHead } from './ui'

type Level = 'all' | 'error' | 'warning' | 'info'
const ROW = 26
const LEVEL: Record<LogLine['level'], { label: string; fg: string }> = {
  error: { label: 'Error', fg: '#ff8a84' },
  warning: { label: 'Warning', fg: '#ffc266' },
  info: { label: 'Info', fg: '#a1a1a8' },
  debug: { label: 'Debug', fg: '#8e8e95' },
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
  const [seen, setSeen] = useState(ctx.logs.length)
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
    if (follow) setSeen(ctx.logs.length)
  }, [follow, ctx.logs.length])
  const unseen = follow ? 0 : ctx.logs.length - seen

  const onScroll = () => {
    const el = listRef.current
    if (!el) return
    const atEnd = el.scrollHeight - el.scrollTop - el.clientHeight < ROW * 2
    if (atEnd !== follow) setFollow(atEnd)
  }

  const copyAll = () => {
    const text = rows.map((l) => `${new Date(l.at).toISOString()} ${l.level.toUpperCase()} ${l.source} ${hideAddr ? scrub(l.line) : l.line}`).join('\n')
    void navigator.clipboard.writeText(text).then(() => toast.success(`Copied ${rows.length} line${rows.length === 1 ? '' : 's'}`, { description: hideAddr ? 'Addresses were hidden.' : undefined }))
  }

  return (
    <div className="pg flat">
      <PageHead title="Logs" sub="Engine messages and app events, newest at the bottom">
        <label className="search">
          <Search size={15} aria-hidden />
          <input value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQ('')} placeholder="Filter, regex allowed" aria-label="Filter log lines" />
        </label>
        <button className="btn ghost" onClick={copyAll} disabled={rows.length === 0}>
          <Copy size={14} aria-hidden />
          Copy
        </button>
        <button className="btn ghost" onClick={ctx.clearLogs} disabled={ctx.logs.length === 0}>
          <Trash2 size={14} aria-hidden />
          Clear
        </button>
      </PageHead>
      <div className="row2">
        <div className="seg" role="radiogroup" aria-label="Show levels">
          {(['all', 'error', 'warning', 'info'] as Level[]).map((f) => (
            <button key={f} role="radio" aria-checked={level === f} className={level === f ? 'on' : ''} onClick={() => setLevel(f)}>
              {level === f && <span className="thumb static" />}
              <span className="lab">
                {{ all: 'All', error: 'Errors', warning: 'Warnings', info: 'Info' }[f]}
                <span className="n" style={f === 'error' && counts.error ? { color: '#ff8a84' } : undefined}>
                  {counts[f]}
                </span>
              </span>
            </button>
          ))}
        </div>
        <div style={{ flex: 1 }} />
        <label className="inline-switch">
          <Switch checked={hideAddr} onCheckedChange={setHideAddr} aria-label="Hide addresses when copying" className="data-checked:bg-[#0b63ce] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72]" />
          Hide addresses when copying
        </label>
      </div>
      <div className="table logs">
        {rows.length === 0 ? (
          <div className="empty">
            <FileText size={28} aria-hidden />
            <div>{ctx.logs.length ? 'No lines match.' : 'Quiet so far. Messages from the engine appear here as they happen.'}</div>
          </div>
        ) : (
          <div ref={listRef} className="tbody" onScroll={onScroll} role="log" aria-label="Log lines" aria-live="off">
            <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
              {virtual.getVirtualItems().map((v) => {
                const l = rows[v.index]
                return (
                  <div key={v.index} className="lrow" style={{ position: 'absolute', top: 0, left: 0, right: 0, height: ROW, transform: `translateY(${v.start}px)` }}>
                    <span className="lt">{fmtTime(l.at)}</span>
                    <span className="ll" style={{ color: LEVEL[l.level].fg }}>
                      {LEVEL[l.level].label}
                    </span>
                    <span className="ls">{l.source === 'app' ? 'App' : 'Xray'}</span>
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
            <ArrowDown size={13} aria-hidden /> {unseen} new line{unseen === 1 ? '' : 's'}
          </button>
        )}
      </div>
    </div>
  )
}
