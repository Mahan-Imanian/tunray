// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef, useState } from 'react'
import { toast } from 'sonner'
import { Copy, MoreHorizontal, Pencil, Plus, RefreshCw, Rss, SlidersHorizontal, Trash2, ExternalLink, LifeBuoy } from 'lucide-react'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Switch } from '@/components/ui/switch'
import type { Request, ServerView, SubView } from '../types'
import { openLink } from '../backend'
import { updateSubs } from '../subsActions'
import { Fit } from '../Fit'
import { Usage } from '../Usage'
import { SubOptionsDialog } from '../SubOptionsDialog'

type Call = <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
import { known, t } from '../i18n'
import { ago } from '../rows'
import { Group } from './SettingsParts'
import { useDark } from '../theme'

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

/** Keeps an address or a name from reordering the Persian text around it. */
const apart = (s: string) => `\u2068${s}\u2069`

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
    <div ref={box}>
      <Group
        title={t('{n} subscriptions', { n: subs.length })}
        action={
        <button className="btn ghost" disabled={disabled || busyAll} onClick={() => void updateSubs(call, null)}>
          <RefreshCw size={14} className={busyAll ? 'animate-spin' : undefined} aria-hidden />
          {busyAll ? t('Updating…') : t('Update all')}
        </button>
        }
      >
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
              <small className={s.error ? 'warn' : undefined} title={s.error ? known(s.error) : s.url}>
                {s.error ? known(s.error) : `${apart(host(s.url))} · ${t('{n} servers', { n: s.count })}${s.filter ? ` · ${t('filtered')}` : ''}${s.entry ? ` · ${t('through {name}', { name: apart(servers.find((v) => v.id === s.entry)?.name ?? '?') })}` : ''} · ${s.updated_at ? t('updated {when}', { when: ago(s.updated_at) }) : t('never updated')}`}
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
      </Group>
      <SubOptionsDialog sub={subs.find((s) => s.id === options) ?? null} subs={subs} servers={servers} call={call} onClose={() => setOptions(null)} />
    </div>
  )
}
