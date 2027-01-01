// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { memo, useImperativeHandle, useMemo, useRef, type KeyboardEvent, type MouseEvent, type Ref } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import { Check, Loader2 } from 'lucide-react'
import { ContextMenuTrigger } from '@/components/ui/context-menu'
import { Signal } from './controls'
import { Fit } from './Fit'
import { getLang, mbps, ms, speedReason, t } from './i18n'
import { RES, type Row } from './rows'

const ROW_H = 52

type Mods = { toggle: boolean; range: boolean }

/** What a row can ask for. The object stays the same between renders, so rows that didn't change aren't drawn again. */
type Acts = {
  pick: (id: string, mods: Mods) => void
  /** The box at the start of a row. It leaves the other picked rows as they are. */
  check: (id: string, range: boolean) => void
  connect: (id: string) => void
  stop: () => void
}

type RowProps = {
  s: Row
  index: number
  count: number
  top: number
  active: boolean
  selected: boolean
  picked: boolean
  /** Delete was pressed once on this row. */
  asking: boolean
  testing: boolean
  measuring: boolean
  live: boolean
  target: boolean
  connected: boolean
  showSpeed: boolean
  /** Only here so a change of language draws the row again. */
  lang: string
  acts: Acts
}

function Speed({ s, measuring }: { s: Row; measuring: boolean }) {
  if (measuring) return <span className="spd busy">{t('measuring')}</span>
  if (s.bps != null) return <span className="spd">{mbps(s.bps)}</span>
  if (s.speed)
    return (
      <span className="spd none" title={s.speedReason ? speedReason(s.speedReason) : undefined}>
        {s.speed.result === 'unsupported' ? t('n/a') : t('failed')}
      </span>
    )
  return <span className="spd none">—</span>
}

const ServerRow = memo(function ServerRow({ s, index, count, top, active, selected, picked, asking, testing, measuring, live, target, connected, showSpeed, acts }: RowProps) {
  const label = [
    s.name,
    `${s.protocol} ${s.transport}`,
    s.delay != null ? t('{n} milliseconds', { n: s.delay }) : t('no delay measured'),
    RES[testing ? 'testing' : s.result].t,
    s.bps != null ? t('downloads at {speed}', { speed: mbps(s.bps) }) : '',
    s.via_vpn ? t('only through another VPN') : '',
    s.entry?.gone ? t('no entry') : s.through_entry ? t('via entry') : '',
    live ? t('connected') : '',
  ]
  return (
    <div
      id={`hy-${s.id}`}
      data-id={s.id}
      role="option"
      aria-selected={selected}
      aria-setsize={count}
      aria-posinset={index + 1}
      aria-label={label.filter(Boolean).join(t(', '))}
      className={`row cols${showSpeed ? ' with-speed' : ''}${active ? ' active' : ''}${live ? ' is-live' : ''}${picked ? ' picked' : ''}${target ? ' is-target' : ''}`}
      style={{ position: 'absolute', top: 0, left: 0, right: 0, transform: `translateY(${top}px)` }}
      onClick={(e) => acts.pick(s.id, { toggle: e.ctrlKey || e.metaKey, range: e.shiftKey })}
      onDoubleClick={() => acts.connect(s.id)}
    >
      <span className="bgh" />
      <span className="sig" aria-hidden>
        {/* For the mouse. From the keyboard, Space picks a row. */}
        <span className="pick" onClick={(e) => (e.stopPropagation(), acts.check(s.id, e.shiftKey))} onDoubleClick={(e) => e.stopPropagation()}>
          <i>{picked && <Check size={13} strokeWidth={3} />}</i>
        </span>
        <Signal delay={s.delay} result={testing ? 'testing' : s.result} />
        <span className={`ms ${s.result}`}>{testing ? t('testing') : s.delay != null ? ms(s.delay) : s.result === 'reachable' ? t('reachable') : s.result === 'failed' ? t('failed') : s.result === 'unsupported' ? t('n/a') : t('not tested')}</span>
      </span>
      {showSpeed && (
        <span className="spdc" aria-hidden>
          <Speed s={s} measuring={measuring} />
        </span>
      )}
      <span className="who" aria-hidden>
        <b>
          <Fit className="nm-t" text={s.name} />
        </b>
        {asking ? <small className="ask">{t('Press Delete again')}</small> : <small>{s.group}</small>}
      </span>
      <span className="tags" aria-hidden>
        {s.via_vpn && (s.result === 'ok' || s.result === 'slow') && <i className="via">{t('via VPN')}</i>}
        {s.entry?.gone ? (
          <i title={t('Its entry server was removed, and it never connects directly.')}>{t('no entry')}</i>
        ) : (
          s.through_entry && <i title={t('It connects through its entry server on this network')}>{t('via entry')}</i>
        )}
        <i>{s.protocol}</i>
        {s.security !== 'none' && <i>{s.security}</i>}
        <i>{s.transport}</i>
        {s.hops_ports && <i title={t('Changes port every few seconds, which makes it harder to block')}>{t('port hopping')}</i>}
        {s.split === 'decoy' ? (
          <i title={t('It failed on this network as it was, so the network is shown an allowed site first here')}>{t('decoy')}</i>
        ) : (
          s.split && <i title={t('It failed on this network as it was, so it connects with its TLS hello split here')}>{s.split === 'ff' ? 'F&F' : t('split')}</i>
        )}
      </span>
      {/* For the mouse only: Enter connects from the keyboard, and an option can't hold a button for screen readers. */}
      <span className="act" aria-hidden>
        {live ? (
          <button className="row-btn live" tabIndex={-1} onClick={(e) => (e.stopPropagation(), acts.stop())}>
            <span className="on-text">{t('Connected')}</span>
            <span className="off-text">{t('Disconnect')}</span>
          </button>
        ) : (
          <button className={`row-btn${target ? ' going' : ''}`} tabIndex={-1} onClick={(e) => (e.stopPropagation(), target ? acts.stop() : acts.connect(s.id))}>
            {target && <Loader2 size={13} className="animate-spin" />}
            {target ? (
              <>
                <span className="on-text">{t('Connecting…')}</span>
                <span className="off-text">{t('Cancel')}</span>
              </>
            ) : connected ? (
              t('Switch')
            ) : (
              t('Connect')
            )}
          </button>
        )}
      </span>
    </div>
  )
})

export type ServerListHandle = {
  focus: () => void
  /** Scrolls just far enough to show this row. */
  reveal: (index: number) => void
  /** How many whole rows fit in view. */
  pageSize: () => number
}

type Props = Acts & {
  ref: Ref<ServerListHandle>
  rows: Row[]
  sel: string | null
  multi: Set<string>
  /** The bar for a selection covers the end of the list. */
  asking: string | null
  bulk: boolean
  /** The server in use, while protected. */
  liveId: string | null
  /** The server being connected to. */
  target: string | null
  connected: boolean
  showSpeed: boolean
  isTesting: (s: Row) => boolean
  isMeasuring: (s: Row) => boolean
  onKeyDown: (e: KeyboardEvent) => void
  /** A context menu opened on this server, or on empty space. */
  onMenu: (id: string | null) => void
}

/** The server list. Only the rows in view exist, and scrolling draws nothing outside it. */
export function ServerList({ ref, rows, sel, multi, asking, bulk, liveId, target, connected, showSpeed, isTesting, isMeasuring, onKeyDown, onMenu, pick, check, connect, stop }: Props) {
  const box = useRef<HTMLDivElement>(null)
  // TanStack Virtual is fine without the React Compiler, which this app does not use.
  // oxlint-disable-next-line react/incompatible-library
  const virtual = useVirtualizer({ count: rows.length, getScrollElement: () => box.current, estimateSize: () => ROW_H, overscan: 8 })
  useImperativeHandle(ref, () => ({
    focus: () => box.current?.focus(),
    reveal: (index) => virtual.scrollToIndex(index, { align: 'auto' }),
    pageSize: () => Math.max(1, Math.floor((box.current?.clientHeight ?? ROW_H) / ROW_H) - 1),
  }), [virtual])

  const latest = useRef({ pick, check, connect, stop })
  latest.current = { pick, check, connect, stop }
  const acts = useMemo<Acts>(
    () => ({
      pick: (id, mods) => latest.current.pick(id, mods),
      check: (id, range) => latest.current.check(id, range),
      connect: (id) => latest.current.connect(id),
      stop: () => latest.current.stop(),
    }),
    [],
  )

  const lang = getLang()
  const items = virtual.getVirtualItems().filter((v) => v.index < rows.length)
  // Only rows in view exist, so this points at the selected one only while it is among them.
  const shown = sel != null && items.some((v) => rows[v.index].id === sel)

  const onContextMenu = (e: MouseEvent<HTMLDivElement>) => {
    const row = (e.target as HTMLElement).closest<HTMLElement>('[data-id]')
    // Shift+F10 and the menu key come from the list itself, and mean the selected server.
    const byKey = !row && e.target === e.currentTarget && e.button !== 2
    const cur = byKey && sel ? document.getElementById(`hy-${sel}`) : null
    const at = cur?.getBoundingClientRect()
    const list = e.currentTarget.getBoundingClientRect()
    if (cur && at && at.bottom > list.top && at.top < list.bottom) {
      e.preventDefault()
      ;(e as typeof e & { preventBaseUIHandler?: () => void }).preventBaseUIHandler?.()
      const x = document.documentElement.dir === 'rtl' ? at.right - 120 : at.left + 120
      cur.dispatchEvent(new window.MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: x, clientY: at.top + at.height / 2 }))
      return
    }
    onMenu(row?.dataset.id ?? (byKey ? sel : null))
  }

  return (
    <ContextMenuTrigger
      render={
        <div
          ref={box}
          className={`list${bulk ? ' has-bulk picking' : ''}`}
          role="listbox"
          aria-label={t('Server list')}
          aria-multiselectable
          tabIndex={0}
          aria-activedescendant={shown ? `hy-${sel}` : undefined}
          onKeyDown={onKeyDown}
          onContextMenu={onContextMenu}
        />
      }
    >
      <div role="presentation" style={{ height: virtual.getTotalSize(), position: 'relative' }}>
        {items.map((v) => {
          const s = rows[v.index]
          return (
            <ServerRow
              key={s.id}
              s={s}
              index={v.index}
              count={rows.length}
              top={v.start}
              active={s.id === sel}
              selected={multi.size ? multi.has(s.id) : s.id === sel}
              picked={multi.has(s.id)}
              asking={s.id === asking}
              testing={isTesting(s)}
              measuring={isMeasuring(s)}
              live={s.id === liveId}
              target={s.id === target}
              connected={connected}
              showSpeed={showSpeed}
              lang={lang}
              acts={acts}
            />
          )
        })}
      </div>
    </ContextMenuTrigger>
  )
}
