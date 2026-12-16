// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { CircleGauge, Cloud, Copy, Filter, Gauge, KeyRound, Link2, Pencil, Play, Plus, Power, QrCode, Radar, Repeat, ShieldCheck, SquarePen, Trash2 } from 'lucide-react'
import { toast } from 'sonner'
import { ContextMenuContent, ContextMenuItem, ContextMenuSeparator } from '@/components/ui/context-menu'
import { Signal } from './controls'
import { Fit } from './Fit'
import { ms, t } from './i18n'
import type { Row } from './rows'
import { canShare } from './share'
import { useDark } from './theme'

type Props = {
  server: Row | undefined
  live: boolean
  connected: boolean
  busy: boolean
  onConnect: (id: string) => void
  onDisconnect: () => void
  onTest: (id: string) => void
  /** Download speed for this server, or for the whole selection when it's part of one. */
  onSpeed: (id: string) => void
  speedBusy: boolean
  speedCount: number
  onRename: (s: Row) => void
  onSignIn?: (s: Row) => void
  /** Reads the certificate of a server whose link has insecure=1, for the user to trust. */
  onTrust?: (s: Row) => void
  /** Share links and QR codes, for this server or for the whole selection when it's part of one. */
  onCopyLink: (id: string) => void
  onShowQr: (id: string) => void
  shareCount: number
  onEditLink: (s: Row) => void
  onWarp?: (s: Row) => void
  /** Looks for a way this WARP server works on the current network. */
  onWarpFind?: (s: Row) => void
  onShowGroup: (group: string) => void
  onRemove: (id: string) => void
  onTestAll: () => void
  onAdd: () => void
  failedCount: number
  onRemoveFailed: () => void
}

const Key = ({ k }: { k: string }) => <span className="mi-key">{k}</span>

export function ServerMenu(p: Props) {
  const dark = useDark()
  const s = p.server
  if (!s) {
    return (
      <ContextMenuContent className={`hy-menu${dark}`}>
        <ContextMenuItem onClick={p.onTestAll}>
          <Play /> {t('Test all servers')}
        </ContextMenuItem>
        <ContextMenuItem onClick={p.onAdd}>
          <Plus /> {t('Add servers')}
          <Key k="Ctrl V" />
        </ContextMenuItem>
        {p.failedCount > 0 && (
          <ContextMenuItem onClick={p.onRemoveFailed}>
            <Trash2 /> {t('Remove {n} failed', { n: p.failedCount })}
          </ContextMenuItem>
        )}
      </ContextMenuContent>
    )
  }
  const status = s.result === 'ok' || s.result === 'slow' || s.result === 'reachable' ? <span className={s.result === 'reachable' ? 'ok' : s.result}>{ms(s.delay ?? '–')}</span> : s.result === 'failed' ? <span className="bad">{t('failed')}</span> : t('not tested')
  return (
    <ContextMenuContent className={`hy-menu${dark}`}>
      <div className="mi-head">
        <span className="sigtile" aria-hidden>
          <Signal delay={s.delay} result={p.busy ? 'testing' : s.result} />
        </span>
        <span style={{ minWidth: 0 }}>
          <b>
            <Fit text={s.name} />
          </b>
          <small>
            {s.protocol} · {s.transport} · {status}
          </small>
        </span>
      </div>
      <ContextMenuSeparator />
      {p.live ? (
        <ContextMenuItem className="mi-primary" onClick={p.onDisconnect}>
          <Power /> {t('Disconnect')}
        </ContextMenuItem>
      ) : (
        <ContextMenuItem className="mi-primary" disabled={s.result === 'unsupported'} onClick={() => p.onConnect(s.id)}>
          {p.connected ? <Repeat /> : <Power />} {p.connected ? t('Switch to this server') : t('Connect')}
          <Key k="Enter" />
        </ContextMenuItem>
      )}
      <ContextMenuItem disabled={p.busy || s.result === 'unsupported'} onClick={() => p.onTest(s.id)}>
        <Gauge /> {p.busy ? t('Testing…') : t('Test delay')}
        {!p.busy && <Key k="Ctrl T" />}
      </ContextMenuItem>
      <ContextMenuItem disabled={p.speedBusy || s.result === 'unsupported' || (!!s.vpn_only && !p.live)} onClick={() => p.onSpeed(s.id)}>
        <CircleGauge /> {p.speedCount > 1 ? t('Test download speed of {n} servers', { n: p.speedCount }) : t('Test download speed')}
      </ContextMenuItem>
      <ContextMenuSeparator />
      <ContextMenuItem onClick={() => p.onRename(s)}>
        <Pencil /> {t('Rename')}
        <Key k="F2" />
      </ContextMenuItem>
      {s.needs_auth && p.onSignIn && (
        <ContextMenuItem onClick={() => p.onSignIn?.(s)}>
          <KeyRound /> {t('Change sign-in')}
        </ContextMenuItem>
      )}
      {s.can_pin && p.onTrust && (
        <ContextMenuItem onClick={() => p.onTrust?.(s)}>
          <ShieldCheck /> {t('Trust certificate…')}
        </ContextMenuItem>
      )}
      {s.warp && p.onWarp && (
        <ContextMenuItem onClick={() => p.onWarp?.(s)}>
          <Cloud /> {t('WARP settings…')}
        </ContextMenuItem>
      )}
      {s.warp && p.onWarpFind && (
        <ContextMenuItem onClick={() => p.onWarpFind?.(s)}>
          <Radar /> {t('Find what works here…')}
        </ContextMenuItem>
      )}
      {canShare(s) && (
        <>
          <ContextMenuItem onClick={() => p.onCopyLink(s.id)}>
            <Link2 /> {p.shareCount > 1 ? t('Copy {n} links', { n: p.shareCount }) : t('Copy link')}
          </ContextMenuItem>
          <ContextMenuItem onClick={() => p.onShowQr(s.id)}>
            <QrCode /> {p.shareCount > 1 ? t('Show {n} QR codes', { n: p.shareCount }) : t('Show QR code')}
          </ContextMenuItem>
          <ContextMenuItem onClick={() => p.onEditLink(s)}>
            <SquarePen /> {t('Edit link…')}
          </ContextMenuItem>
        </>
      )}
      <ContextMenuItem onClick={() => void navigator.clipboard.writeText(s.name).then(() => toast(t('Copied'), { duration: 1500 }))}>
        <Copy /> {t('Copy name')}
      </ContextMenuItem>
      <ContextMenuItem onClick={() => p.onShowGroup(s.group)}>
        <Filter /> {t('Show only {group}', { group: s.group })}
      </ContextMenuItem>
      <ContextMenuSeparator />
      <ContextMenuItem className="mi-danger" onClick={() => p.onRemove(s.id)}>
        <Trash2 /> {t('Remove server')}
        <Key k="Del" />
      </ContextMenuItem>
    </ContextMenuContent>
  )
}
