// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { Copy, MoreHorizontal, Pencil, Plus, RefreshCw, Rss, SlidersHorizontal, Trash2, ExternalLink, LifeBuoy } from 'lucide-react'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Switch } from '@/components/ui/switch'
import type { Request, ServerView, SubInfo, SubView } from '../types'
import { openLink } from '../backend'
import { updateSubs } from '../subsActions'
import { Fit } from '../Fit'
import { SubOptionsDialog } from '../SubOptionsDialog'

type Call = <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
import { t } from '../i18n'
import { ago } from '../rows'
import { useDark } from '../theme'

const GB = 1024 ** 3
function size(bytes: number) {
  return bytes >= GB ? `${(bytes / GB).toFixed(bytes >= 100 * GB ? 0 : 1)} GB` : `${Math.max(0, Math.round(bytes / 1024 ** 2))} MB`
}

function Usage({ info }: { info: SubInfo }) {
  const [now] = useState(Date.now)
  const used = (info.upload ?? 0) + (info.download ?? 0)
  const parts: string[] = []
  let warn = false
  if (info.total) {
    parts.push(t('{used} of {total} used', { used: size(used), total: size(info.total) }))
    warn ||= used / info.total >= 0.9
  } else if (used > 0) parts.push(t('{used} used', { used: size(used) }))
  if (info.expire) {
    const days = Math.ceil((info.expire * 1000 - now) / 86_400_000)
    parts.push(days <= 0 ? t('expired') : days === 1 ? t('expires tomorrow') : t('expires in {n} days', { n: days }))
    warn ||= days <= 3
  }
  if (!parts.length) return null
  const pct = info.total ? Math.min(100, (used / info.total) * 100) : null
  return (
    <span className={`sub-usage${warn ? ' near-limit' : ''}`}>
      {pct != null && (
        <span className="sub-meter" role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pct)} aria-label={t('Traffic used')}>
          <i style={{ width: `${pct}%` }} />
        </span>
      )}
      {parts.join(' · ')}
    </span>
  )
}

function host(url: string) {
  try {
    return new URL(url).host
  } catch {
    return url
  }
}

/** Deletes the address and its servers for good, so it takes a second press. It starts over each time the menu opens. */
function RemoveAll({ onRemove }: { onRemove: () => void }) {
  const [armed, setArmed] = useState(false)
  return (
    <DropdownMenuItem variant="destructive" className="mi-danger" closeOnClick={armed} onClick={() => (armed ? onRemove() : setArmed(true))}>
      <Trash2 size={14} /> {armed ? t('Click again to remove') : t('Remove with its servers')}
    </DropdownMenuItem>
  )
}

export function Subscriptions({ subs, servers, call, disabled, onAdd }: { subs: SubView[]; servers: ServerView[]; call: Call; disabled: boolean; onAdd: () => void }) {
  const dark = useDark()
  const [renaming, setRenaming] = useState<string | null>(null)
  const [name, setName] = useState('')
  const [options, setOptions] = useState<string | null>(null)
  const busyAll = subs.some((s) => s.updating)
  const box = useRef<HTMLDivElement>(null)
  const count = useRef(subs.length)
  // A removed row takes the focused button with it, so the next row's menu gets the focus, or Add servers after the last.
  useEffect(() => {
    const fewer = subs.length < count.current
    count.current = subs.length
    if (!fewer) return
    const at = setTimeout(() => {
      const now = document.activeElement
      if (!now || now === document.body) (box.current?.querySelector<HTMLElement>('[aria-haspopup=menu]') ?? box.current?.querySelector<HTMLElement>('.btn'))?.focus({ preventScroll: true })
    }, 200)
    return () => clearTimeout(at)
  }, [subs.length])

  const rename = async (s: SubView) => {
    const next = name.trim()
    setRenaming(null)
    if (!next || next === s.name) return
    await call({ type: 'edit_sub', id: s.id, name: next }).catch(() => {})
  }

  if (subs.length === 0) {
    return (
      <div className="subs-empty" ref={box}>
        <Rss size={16} aria-hidden />
        <span>{t('No subscriptions yet. Add one by pasting its address, and its servers stay up to date from then on.')}</span>
        <button className="btn ghost" onClick={onAdd} disabled={disabled}>
          <Plus size={14} aria-hidden />
          {t('Add servers')}
        </button>
      </div>
    )
  }

  return (
    <div className="subs" ref={box}>
      <div className="subs-bar">
        <span className="muted">{t('{n} subscriptions', { n: subs.length })}</span>
        <button className="btn ghost" disabled={disabled || busyAll} onClick={() => void updateSubs(call, null)}>
          <RefreshCw size={14} className={busyAll ? 'animate-spin' : undefined} aria-hidden />
          {busyAll ? t('Updating…') : t('Update all')}
        </button>
      </div>
      <ul className="subs-list">
        {subs.map((s) => (
          <li key={s.id}>
            <span className="sub-ic" aria-hidden>
              <Rss size={15} />
            </span>
            <span className="sub-who">
              {renaming === s.id ? (
                <input
                  className="sub-rename"
                  value={name}
                  autoFocus
                  aria-label={t('Subscription name')}
                  onChange={(e) => setName(e.target.value)}
                  onBlur={() => void rename(s)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter') void rename(s)
                    if (e.key === 'Escape') setRenaming(null)
                  }}
                />
              ) : (
                <b><Fit text={s.name} /></b>
              )}
              <small className={s.error ? 'warn' : undefined} title={s.error ?? s.url}>
                {s.error ? s.error : `${host(s.url)} · ${t('{n} servers', { n: s.count })}${s.filter ? ` · ${t('filtered')}` : ''}${s.entry ? ` · ${t('through {name}', { name: servers.find((v) => v.id === s.entry)?.name ?? '?' })}` : ''} · ${s.updated_at ? t('updated {when}', { when: ago(s.updated_at) }) : t('never updated')}`}
              </small>
              {s.info && <Usage info={s.info} />}
            </span>
            {s.info?.support_url && (
              <button className="icon-btn" onClick={() => openLink(s.info!.support_url!)} aria-label={t('Support for {name}', { name: s.name })} title={t('Provider support')}>
                <LifeBuoy size={15} />
              </button>
            )}
            {s.info?.web_page_url && (
              <button className="icon-btn" onClick={() => openLink(s.info!.web_page_url!)} aria-label={t('Website of {name}', { name: s.name })} title={t('Provider website')}>
                <ExternalLink size={15} />
              </button>
            )}
            <label className="sub-auto" title={t('Include in automatic updates')}>
              <span>{t('Auto')}</span>
              <Switch checked={s.auto} disabled={disabled} onCheckedChange={(v) => void call({ type: 'edit_sub', id: s.id, auto: v }).catch(() => {})} aria-label={t('Update {name} automatically', { name: s.name })} />
            </label>
            <button className="icon-btn" disabled={disabled || s.updating} onClick={() => void updateSubs(call, [s.id])} aria-label={t('Update {name}', { name: s.name })} title={t('Update now')}>
              <RefreshCw size={15} className={s.updating ? 'animate-spin' : undefined} />
            </button>
            <DropdownMenu>
              <DropdownMenuTrigger render={<button className="icon-btn" disabled={disabled} aria-label={t('More for {name}', { name: s.name })} />}>
                <MoreHorizontal size={15} />
              </DropdownMenuTrigger>
              <DropdownMenuContent className={`hy-menu${dark}`} align="end">
                <DropdownMenuItem
                  onClick={() => {
                    setName(s.name)
                    setRenaming(s.id)
                  }}
                >
                  <Pencil size={14} /> {t('Rename')}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => setOptions(s.id)}>
                  <SlidersHorizontal size={14} /> {t('Options…')}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => void navigator.clipboard.writeText(s.url).then(() => toast(t('Address copied'), { duration: 1500 }))}>
                  <Copy size={14} /> {t('Copy address')}
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => void call({ type: 'remove_sub', id: s.id, servers: false }).then(() => toast.success(t('Subscription removed'), { description: t('Its servers stay as a plain group.') })).catch(() => {})}>
                  <Trash2 size={14} /> {t('Remove, keep its servers')}
                </DropdownMenuItem>
                <RemoveAll onRemove={() => void call({ type: 'remove_sub', id: s.id, servers: true }).then(() => toast.success(t('Subscription and its servers removed'))).catch(() => {})} />
              </DropdownMenuContent>
            </DropdownMenu>
          </li>
        ))}
      </ul>
      <SubOptionsDialog sub={subs.find((s) => s.id === options) ?? null} subs={subs} servers={servers} call={call} onClose={() => setOptions(null)} />
    </div>
  )
}
