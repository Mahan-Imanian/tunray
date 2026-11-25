import { useState } from 'react'
import { toast } from 'sonner'
import { Copy, MoreHorizontal, Pencil, Plus, RefreshCw, Rss, Trash2 } from 'lucide-react'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Switch } from '@/components/ui/switch'
import type { Request, SubView } from '../types'
import { updateSubs } from '../subsActions'
import { Fit } from '../Fit'

type Call = <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
import { t } from '../i18n'
import { ago } from '../rows'

function host(url: string) {
  try {
    return new URL(url).host
  } catch {
    return url
  }
}

export function Subscriptions({ subs, call, disabled, onAdd }: { subs: SubView[]; call: Call; disabled: boolean; onAdd: () => void }) {
  const [renaming, setRenaming] = useState<string | null>(null)
  const [name, setName] = useState('')
  const busyAll = subs.some((s) => s.updating)

  const rename = async (s: SubView) => {
    const next = name.trim()
    setRenaming(null)
    if (!next || next === s.name) return
    await call({ type: 'edit_sub', id: s.id, name: next }).catch(() => {})
  }

  if (subs.length === 0) {
    return (
      <div className="subs-empty">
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
    <div className="subs">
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
                {s.error ? s.error : `${host(s.url)} · ${t('{n} servers', { n: s.count })} · ${s.updated_at ? t('updated {when}', { when: ago(s.updated_at) }) : t('never updated')}`}
              </small>
            </span>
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
              <DropdownMenuContent className="hy-menu dark" align="end">
                <DropdownMenuItem
                  onClick={() => {
                    setName(s.name)
                    setRenaming(s.id)
                  }}
                >
                  <Pencil size={14} /> {t('Rename')}
                </DropdownMenuItem>
                <DropdownMenuItem onClick={() => void navigator.clipboard.writeText(s.url).then(() => toast.success(t('Address copied')))}>
                  <Copy size={14} /> {t('Copy address')}
                </DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={() => void call({ type: 'remove_sub', id: s.id, servers: false }).then(() => toast.success(t('Subscription removed'), { description: t('Its servers stay as a plain group.') })).catch(() => {})}>
                  <Trash2 size={14} /> {t('Remove, keep its servers')}
                </DropdownMenuItem>
                <DropdownMenuItem variant="destructive" onClick={() => void call({ type: 'remove_sub', id: s.id, servers: true }).then(() => toast.success(t('Subscription and its servers removed'))).catch(() => {})}>
                  <Trash2 size={14} /> {t('Remove with its servers')}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </li>
        ))}
      </ul>
    </div>
  )
}
