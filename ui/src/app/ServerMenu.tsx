// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { CircleGauge, Cloud, Copy, Filter, FolderInput, FolderPlus, Gauge, KeyRound, Link2, Pencil, Play, Plus, Power, QrCode, Radar, RefreshCw, Repeat, ShieldCheck, SquarePen, Trash2, Waypoints } from 'lucide-react'
import { toast } from 'sonner'
import { ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuSub, ContextMenuSubContent, ContextMenuSubTrigger } from '@/components/ui/context-menu'
import { Signal } from './controls'
import { Fit } from './Fit'
import { ms, t } from './i18n'
import { SYSTEM, keys } from './system'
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
  /** Servers the test, speed and remove rows act on. */
  picked: number
  onRename: (s: Row) => void
  onSignIn?: (s: Row) => void
  /** Reads the certificate of a server whose link has insecure=1, for the user to trust. */
  onTrust?: (s: Row) => void
  onCleanIp?: (s: Row) => void
  /** Share links and QR codes, for this server or for the whole selection when it's part of one. */
  onCopyLink: (id: string) => void
  onShowQr: (id: string) => void
  shareCount: number
  onEditLink: (s: Row) => void
  onWarp?: (s: Row) => void
  /** Looks for a way this WARP server works on the current network. */
  onWarpFind?: (s: Row) => void
  /** Another IP address from the live WARP server. */
  onNewIp?: () => void
  /** Picks the server that carries its connection. Missing when it or one of the selection can't have one. */
  onEntry?: (id: string) => void
  onShowGroup: (group: string) => void
  /** Groups the server, or the whole selection, can move to. */
  groups: string[]
  /** Without a group, a new one is named first. */
  onMove: (id: string, group?: string) => void
  onRemove: (id: string) => void
  onTestAll: () => void
  onAdd: () => void
  failedCount: number
  onRemoveFailed: () => void
}

/** Removes on the second press. It starts over each time the menu opens. */
function RemoveItem({ label, asks, onRemove }: { label: string; asks: boolean; onRemove: () => void }) {
  const [armed, setArmed] = useState(false)
  const go = armed || !asks
  return (
    <ContextMenuItem className="mi-danger" closeOnClick={go} onClick={() => (go ? onRemove() : setArmed(true))}>
      <Trash2 /> {armed ? t('Click again to remove') : label}
      {!armed && <Key k="Del" />}
    </ContextMenuItem>
  )
}

const MAC_KEYS: Record<string, string> = { Del: '⌫', Enter: '↩' }
const Key = ({ k }: { k: string }) => <span className="mi-key">{(SYSTEM === 'macos' && MAC_KEYS[k]) || k}</span>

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
          <Key k={keys('Ctrl V')} />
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
        <Gauge /> {p.busy ? t('Testing…') : p.picked > 1 ? t('Test delay of {n} servers', { n: p.picked }) : t('Test delay')}
        {!p.busy && <Key k={keys('Ctrl T')} />}
      </ContextMenuItem>
      <ContextMenuItem disabled={p.speedBusy || s.result === 'unsupported' || (!!s.vpn_only && !p.live)} onClick={() => p.onSpeed(s.id)}>
        <CircleGauge /> {p.picked > 1 ? t('Test download speed of {n} servers', { n: p.picked }) : t('Test download speed')}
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
      {(s.can_pin || (s.pinned && !p.live)) && p.onTrust && (
        <ContextMenuItem onClick={() => p.onTrust?.(s)}>
          <ShieldCheck /> {s.pinned ? t('Trust a new certificate…') : t('Trust certificate…')}
        </ContextMenuItem>
      )}
      {s.cdn && !p.live && p.onCleanIp && (
        <ContextMenuItem onClick={() => p.onCleanIp?.(s)}>
          <Radar /> {t('Find a clean Cloudflare address…')}
        </ContextMenuItem>
      )}
      {p.live && p.onNewIp && (
        <ContextMenuItem onClick={p.onNewIp}>
          <RefreshCw /> {t('New IP')}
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
      {p.onEntry && (
        <ContextMenuItem onClick={() => p.onEntry?.(s.id)}>
          <Waypoints /> {p.picked > 1 ? t('Entry server for {n} servers…', { n: p.picked }) : t('Entry server…')}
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
      <ContextMenuSub>
        <ContextMenuSubTrigger>
          <FolderInput /> {p.picked > 1 ? t('Move {n} servers to', { n: p.picked }) : t('Move to group')}
        </ContextMenuSubTrigger>
        <ContextMenuSubContent className={`hy-menu move-menu${dark}`}>
          {p.groups.filter((g) => p.picked > 1 || g !== s.group).map((g) => (
            <ContextMenuItem key={g} onClick={() => p.onMove(s.id, g)}>
              <Link2 /> <Fit text={g} />
            </ContextMenuItem>
          ))}
          <ContextMenuItem onClick={() => p.onMove(s.id)}>
            <FolderPlus /> {t('New group…')}
          </ContextMenuItem>
        </ContextMenuSubContent>
      </ContextMenuSub>
      <ContextMenuItem onClick={() => p.onShowGroup(s.group)}>
        <Filter /> {t('Show only {group}', { group: s.group })}
      </ContextMenuItem>
      <ContextMenuSeparator />
      {/* Removing the live server asks on its own. */}
      <RemoveItem label={p.picked > 1 ? t('Remove {n} servers', { n: p.picked }) : t('Remove server')} asks={p.picked > 1 || !p.live} onRemove={() => p.onRemove(s.id)} />
    </ContextMenuContent>
  )
}
