// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { CornerDownLeft } from 'lucide-react'
import { t } from './i18n'
import { SYSTEM } from './system'

/** One shortcut: the caps it lights, how they read in the list, and what it does. */
type Shortcut = { id: string; caps: string[]; label: string; what: string; ctrl: boolean }

const shortcuts = (): Shortcut[] => [
  { id: 'find', caps: ['K'], label: 'K', what: t('Search or run any command'), ctrl: true },
  { id: 'pages', caps: ['1', '2', '3', '4', '5', '6'], label: '1…6', what: t('Switch pages'), ctrl: true },
  { id: 'list', caps: ['F'], label: 'F', what: t('Search the list'), ctrl: true },
  { id: 'paste', caps: ['V'], label: 'V', what: t('Add servers from the clipboard'), ctrl: true },
  { id: 'subs', caps: ['U'], label: 'U', what: t('Update subscriptions'), ctrl: true },
  { id: 'test', caps: ['T'], label: 'T', what: t('Test the selected servers'), ctrl: true },
  { id: 'all', caps: ['A'], label: 'A', what: t('Select every server shown'), ctrl: true },
  { id: 'add', caps: ['Enter'], label: 'Enter', what: t('Add what you pasted'), ctrl: true },
  { id: 'move', caps: ['↑', '↓'], label: '↑ ↓', what: t('Move through servers'), ctrl: false },
  { id: 'connect', caps: ['Enter'], label: 'Enter', what: t('Connect to the selected server'), ctrl: false },
  { id: 'close', caps: ['Esc'], label: 'Esc', what: t('Clear a search or close a dialog'), ctrl: false },
]

/** How many shortcuts work in the window. */
export const SHORTCUTS = 11

const one = (s: string): [string, number][] => [...s].map((c) => [c, 1])
/** The keys of a compact keyboard and their widths. Every row is 15 wide. */
const ROWS: [string, number][][] = [
  [['Esc', 1], ...one('1234567890-='), ['back', 2]],
  [['tab', 1.5], ...one('QWERTYUIOP[]'), ['\\', 1.5]],
  [['caps', 1.75], ...one("ASDFGHJKL;'"), ['Enter', 2.25]],
  [['shift', 2.25], ...one('ZXCVBNM,./'), ['shift2', 1.75], ['↑', 1]],
  [['Ctrl', 1.25], ['win', 1.25], ['alt', 1.25], ['space', 6.25], ['alt2', 1], ['fn', 1], ['left', 1], ['↓', 1], ['right', 1]],
]

/** The window's shortcuts on a drawn keyboard. Pointing at a key or a line shows which belong together. */
export function KeyMap() {
  const [near, setNear] = useState<string[] | null>(null)
  const all = shortcuts()
  const ctrlName = SYSTEM === 'macos' ? '⌘' : 'Ctrl'
  const lit = near && all.filter((s) => near.includes(s.id))
  const line = (s: Shortcut) => (
    <div key={s.id} className={near && !near.includes(s.id) ? 'dim' : undefined} onPointerEnter={() => setNear([s.id])}>
      <dt>
        {s.ctrl && <span className="sr-only">{ctrlName} </span>}
        <kbd className={s.ctrl ? 'with' : undefined}>{s.label}</kbd>
      </dt>
      <dd>{s.what}</dd>
    </div>
  )
  return (
    <div className="kmap" onPointerLeave={() => setNear(null)}>
      <div className="kmap-board" aria-hidden>
        {ROWS.map((row, i) => (
          <div key={i}>
            {row.map(([cap, w]) => {
              const uses = all.filter((s) => s.caps.includes(cap))
              const hold = cap === 'Ctrl'
              const on = hold ? !lit || lit.some((s) => s.ctrl) : !lit || lit.some((s) => s.caps.includes(cap))
              const kind = hold ? 'hold' : uses.some((s) => s.ctrl) ? 'with' : uses.length ? 'own' : 'blank'
              return (
                <i key={cap} className={`${kind}${kind !== 'blank' && !on ? ' dim' : ''}`} style={{ flexGrow: w, flexBasis: `${w * 10}px` }} onPointerEnter={() => setNear(uses.length ? uses.map((s) => s.id) : hold ? all.filter((s) => s.ctrl).map((s) => s.id) : null)}>
                  {hold ? ctrlName : cap === 'Enter' ? <CornerDownLeft size={16} /> : uses.length ? cap : null}
                </i>
              )
            })}
          </div>
        ))}
      </div>
      <h4>
        {t('Hold {key} and press', { key: ctrlName })}
      </h4>
      <dl>{all.filter((s) => s.ctrl).map(line)}</dl>
      <h4>{t('Press on their own')}</h4>
      <dl>{all.filter((s) => !s.ctrl).map(line)}</dl>
    </div>
  )
}
