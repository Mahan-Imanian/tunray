// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import logo from '../assets/tunray.png'
import { useEffect, type ReactNode } from 'react'
import { toast } from 'sonner'
import { ERROR_MS, engineText, notify } from './notify'
import { ArrowUp, CheckCircle2, CircleAlert, ExternalLink, Loader2, RefreshCw } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { openLink } from './backend'
import { ago } from './rows'
import { t } from './i18n'
import { highlights, takeOutcome, updateActions, useUpdates } from './updates'
import { vpnServiceReady } from './vpnService'
import type { Request } from './types'
import { hasNews, showNews } from './WhatsNew'

const SWITCH_CLS = 'data-checked:bg-[var(--accent)]'
const mb = (n: number) => (n / 1048576).toFixed(1)

const restart = () =>
  void updateActions.restart().catch((e) => notify('error', t('TunRay didn’t update'), engineText(String(e))))

export function UpdatePill() {
  const u = useUpdates()
  const p = u?.phase
  if (!u || !p || (p.kind !== 'ready' && p.kind !== 'available')) return null
  const portable = p.kind === 'available'
  const label = portable ? t('TunRay {v} is out. Download the new zip.', { v: p.info.version }) : t('Restart to update to {v}. TunRay disconnects while it installs, and apps go online directly until it reconnects.', { v: p.info.version })
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button className="upd-pill" aria-label={label} disabled={u.restarting} onClick={portable ? () => openLink(p.info.url) : restart}>
            {u.restarting ? <Loader2 size={13} className="animate-spin" aria-hidden /> : <ArrowUp size={13} strokeWidth={2.6} aria-hidden />}
            {u.restarting ? t('Updating…') : t('Update')}
          </button>
        }
      />
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  )
}

/** The app, its version and where its updates stand. The three share one card, so the version shows once. */
export function UpdateCard({ news }: { news?: ReactNode }) {
  const u = useUpdates()
  if (!u) return null
  const p = u.phase
  const busy = p.kind === 'checking' || p.kind === 'downloading'
  const pct = p.kind === 'downloading' && p.total ? Math.min(100, Math.round((p.done / p.total) * 100)) : null

  const status: { icon: ReactNode; title: string; sub: string; tone?: string } = (() => {
    switch (p.kind) {
      case 'checking':
        return { icon: <Loader2 size={16} className="animate-spin" />, title: t('Checking for updates…'), sub: '' }
      case 'downloading':
        return {
          icon: <Loader2 size={16} className="animate-spin" />,
          title: t('Downloading TunRay {v}', { v: p.info.version }),
          sub: p.total ? t('{done} of {total} MB', { done: mb(p.done), total: mb(p.total) }) : t('Starting the download…'),
        }
      case 'ready':
        return { icon: <ArrowUp size={16} strokeWidth={2.4} />, title: t('TunRay {v} is ready', { v: p.info.version }), sub: t('Restart to update. TunRay disconnects while it installs, and apps go online directly until it reconnects.'), tone: 'accent' }
      case 'available':
        return { icon: <ArrowUp size={16} strokeWidth={2.4} />, title: t('TunRay {v} is out', { v: p.info.version }), sub: t('This copy runs without installing, so download the new zip and replace this folder.'), tone: 'accent' }
      case 'failed':
        return { icon: <CircleAlert size={16} />, title: t('Couldn’t update'), sub: p.message, tone: 'warn' }
      case 'up_to_date':
        return { icon: <CheckCircle2 size={16} />, title: t('TunRay is up to date'), sub: t('Checked {when}', { when: ago(p.at * 1000) }), tone: 'ok' }
      default:
        return { icon: <CheckCircle2 size={16} />, title: t('Version {v}', { v: u.current }), sub: u.auto ? t('Checks for updates when TunRay opens and every 6 hours.') : t('Automatic updates are off.') }
    }
  })()
  const info = p.kind === 'ready' || p.kind === 'available' || p.kind === 'downloading' ? p.info : null
  const points = p.kind === 'ready' || p.kind === 'available' ? highlights(p.info.notes) : []

  return (
    <div className="upd-card">
      <div className={`upd-status${status.tone ? ` ${status.tone}` : ''}`} aria-live="polite">
        <span className="upd-app" aria-hidden>
          <img src={logo} alt="" width={64} height={64} draggable={false} />
        </span>
        <span className="upd-status-txt">
          <b>
            TunRay <bdi>{u.current}</bdi>
          </b>
          {(p.kind !== 'idle' || !status.sub) && (
            <span className="upd-state">
              {status.icon}
              {status.title}
            </span>
          )}
          {status.sub && <small>{status.sub}</small>}
        </span>
        <span className="upd-actions">
          {news}
          {p.kind === 'ready' && (
            <button className="btn primary" onClick={restart} disabled={u.restarting}>
              {u.restarting ? <Loader2 size={14} className="animate-spin" aria-hidden /> : <RefreshCw size={14} aria-hidden />}
              {u.restarting ? t('Restarting…') : t('Restart to update')}
            </button>
          )}
          {p.kind === 'available' && (
            <button className="btn primary" onClick={() => openLink(p.info.url)}>
              {t('Download')}
            </button>
          )}
          {p.kind !== 'ready' && p.kind !== 'available' && (
            <button className="btn ghost" onClick={() => void updateActions.check()} disabled={busy}>
              {p.kind === 'failed' ? t('Try again') : t('Check now')}
            </button>
          )}
        </span>
      </div>
      {p.kind === 'downloading' && (
        <div className="upd-bar" role="progressbar" aria-label={t('Download progress')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct ?? undefined}>
          <span className={pct == null ? 'indet' : undefined} style={{ width: pct == null ? '28%' : `${pct}%` }} />
        </div>
      )}
      {points.length > 0 && (
        <ul className="upd-points">
          {points.map((x) => (
            <li key={x}>{x}</li>
          ))}
        </ul>
      )}
      {info && (
        <button className="upd-link" onClick={() => openLink(info.url)}>
          {t('What’s new in {v}', { v: info.version })}
          <ExternalLink size={12} aria-hidden />
        </button>
      )}
      <label className="srow upd-auto">
        <span className="srow-t">
          <b>{t('Update automatically')}</b>
          <small>{u.portable ? t('Checks GitHub when TunRay opens and every 6 hours, and tells you when a new zip is out.') : t('Downloads new versions in the background and installs them when you restart TunRay.')}</small>
        </span>
        <Switch
          checked={u.auto}
          onCheckedChange={(v) => void updateActions.setAuto(v).catch(() => toast.error(t("Couldn't save that setting"), { duration: ERROR_MS }))}
          aria-label={t('Update automatically')}
          className={SWITCH_CLS}
        />
      </label>
    </div>
  )
}

export function UpdateOutcome({ call, engineReady, vpn }: { call: (req: Request) => Promise<unknown>; engineReady: boolean; vpn: boolean }) {
  const u = useUpdates()
  const ready = u != null && engineReady
  useEffect(() => {
    if (!ready) return
    const o = takeOutcome()
    if (!o) return
    if (o.ok) {
      if (hasNews(o.version)) showNews(o.version)
      else
        toast.success(t('Updated to TunRay {v}', { v: o.version }), {
          duration: 6000,
          action: { label: t('What’s new'), onClick: () => openLink(`https://github.com/Mahan-Imanian/tunray/releases/tag/v${o.version}`) },
        })
      const id = o.reconnect
      if (id) void (async () => (!vpn || (await vpnServiceReady())) && call({ type: 'connect', id }))().catch(() => {})
    } else {
      toast.error(t('The update to {v} didn’t finish', { v: o.version }), { description: t('TunRay is still on {v}. Try again from Settings › About.', { v: u?.current ?? '' }), duration: ERROR_MS })
    }
  }, [ready, call, u, vpn])
  return null
}
