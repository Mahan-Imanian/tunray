// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useId, type KeyboardEvent, type ReactNode } from 'react'
import { motion } from 'motion/react'
import type { LucideIcon } from 'lucide-react'
import { useReduceMotion } from './motion'

const SPRING = { type: 'spring' as const, visualDuration: 0.25, bounce: 0.1 }

type Item<T extends string> = { value: T; label: ReactNode; count?: number; tone?: 'error' }

export function arrows<T extends string>(e: KeyboardEvent, items: Item<T>[], value: T, onChange: (v: T) => void) {
  if (!['ArrowRight', 'ArrowLeft', 'ArrowUp', 'ArrowDown'].includes(e.key)) return
  e.preventDefault()
  const i = items.findIndex((x) => x.value === value)
  // In right-to-left layouts the next item sits to the left.
  const forward = e.key === 'ArrowDown' || (e.key !== 'ArrowUp' && (e.key === 'ArrowRight') !== (document.documentElement.dir === 'rtl'))
  const n = items[(i + (forward ? 1 : items.length - 1)) % items.length]
  onChange(n.value)
  ;(e.currentTarget.parentElement?.querySelector(`[data-v="${n.value}"]`) as HTMLElement | null)?.focus()
}

export function Tabs<T extends string>({ items, value, onChange, label }: { items: Item<T>[]; value: T; onChange: (v: T) => void; label: string }) {
  const id = useId()
  return (
    <div className="tabs" role="radiogroup" aria-label={label}>
      {items.map((it) => (
        <button
          key={it.value}
          data-v={it.value}
          role="radio"
          aria-checked={value === it.value}
          tabIndex={value === it.value ? 0 : -1}
          onClick={() => onChange(it.value)}
          onKeyDown={(e) => arrows(e, items, value, onChange)}
        >
          {it.label}
          {it.count != null && <span className={`n${it.tone === 'error' && it.count > 0 ? ' err' : ''}`}>{it.count}</span>}
          {value === it.value && <motion.span layoutId={`ul${id}`} layoutDependency={value} className="ul" transition={SPRING} />}
        </button>
      ))}
    </div>
  )
}

/** One capsule of options, whose raised part slides to the picked one. */
export function Choice<T extends string>({ items, value, onChange, label, disabled, full }: { items: Item<T>[]; value: T; onChange: (v: T) => void; label: string; disabled?: boolean; full?: boolean }) {
  const id = useId()
  const reduceMotion = useReduceMotion()
  return (
    <div className={`choice${full ? ' full' : ''}`} role="radiogroup" aria-label={label} aria-disabled={disabled || undefined}>
      {items.map((it) => (
        <button
          key={it.value}
          type="button"
          data-v={it.value}
          role="radio"
          aria-checked={value === it.value}
          tabIndex={value === it.value ? 0 : -1}
          disabled={disabled}
          onClick={() => value !== it.value && onChange(it.value)}
          onKeyDown={(e) => arrows(e, items, value, onChange)}
        >
          {value === it.value && <motion.span layoutId={`ch${id}`} layoutDependency={value} className="thumb" transition={reduceMotion ? { duration: 0 } : SPRING} />}
          <span className="lab">{it.label}</span>
        </button>
      ))}
    </div>
  )
}

/** The large capsule, with an icon in each option. The arrow keys pick at once, or with `ask` only move to an option, for a choice that does something big. */
export function Segments<T extends string>({ items, value, onChange, label, id, ask, off }: { items: { value: T; label: string; Icon: LucideIcon }[]; value: T; onChange: (v: T) => void; label: string; id?: string; ask?: boolean; off?: (v: T) => boolean }) {
  const key = useId()
  const reduceMotion = useReduceMotion()
  const step = (e: KeyboardEvent) => {
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
    if (!by) return
    e.preventDefault()
    const all = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('[role=radio]:enabled')]
    const side = e.key === 'ArrowRight' || e.key === 'ArrowLeft'
    const next = all[(all.indexOf(document.activeElement as HTMLButtonElement) + (side && document.documentElement.dir === 'rtl' ? -by : by) + all.length) % all.length]
    next?.focus()
    if (!ask) next?.click()
  }
  return (
    <div className="segs" id={id} role="radiogroup" aria-label={label} onKeyDown={step}>
      {items.map(({ value: v, label: name, Icon }) => (
        <button key={v} type="button" role="radio" aria-checked={value === v} tabIndex={value === v ? 0 : -1} disabled={off?.(v)} onClick={() => value !== v && onChange(v)}>
          {value === v && <motion.span layoutId={`sg${key}`} layoutDependency={value} className="thumb" transition={reduceMotion ? { duration: 0 } : SPRING} />}
          <Icon size={18} aria-hidden />
          <span className="lab">{name}</span>
        </button>
      ))}
    </div>
  )
}

/** State glyph that differs by shape, not just colour: ring (off), turning arc (connecting), check (on). */
export function StateGlyph({ state, size = 12 }: { state: 'off' | 'connecting' | 'on'; size?: number }) {
  const s = size
  if (state === 'on')
    return (
      <svg className="glyph on" width={s} height={s} viewBox="0 0 12 12" aria-hidden>
        <circle cx="6" cy="6" r="6" fill="currentColor" />
        <path d="M3.4 6.2 5.2 8l3.4-3.8" fill="none" style={{ stroke: 'var(--glyph-on-cut)' }} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    )
  if (state === 'connecting')
    return (
      <svg className="glyph busy" width={s} height={s} viewBox="0 0 12 12" aria-hidden>
        <circle cx="6" cy="6" r="4.8" fill="none" stroke="currentColor" strokeOpacity=".25" strokeWidth="2" />
        <path d="M6 1.2a4.8 4.8 0 0 1 4.8 4.8" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
      </svg>
    )
  return (
    <svg className="glyph off" width={s} height={s} viewBox="0 0 12 12" aria-hidden>
      <circle cx="6" cy="6" r="6" fill="currentColor" />
      <path d="M4.1 4.3a2.7 2.7 0 1 0 3.8 0" fill="none" style={{ stroke: 'var(--glyph-cut)' }} strokeWidth="1.4" strokeLinecap="round" />
      <path d="M6 2.9v2.6" fill="none" style={{ stroke: 'var(--glyph-cut)' }} strokeWidth="1.4" strokeLinecap="round" />
    </svg>
  )
}

/** Four bars like a Wi-Fi signal, so speed reads at a glance and not by colour alone. */
export function Signal({ delay, result }: { delay: number | null; result: string }) {
  const level = result === 'failed' || result === 'unsupported' ? 0 : delay == null ? -1 : delay < 300 ? 4 : delay < 700 ? 3 : delay < 1500 ? 2 : 1
  const tone = result === 'failed' ? 'bad' : result === 'testing' ? 'busy' : level >= 3 ? 'good' : level === 2 ? 'fair' : level === 1 ? 'slow' : 'none'
  return (
    <svg className={`signal ${tone}`} width="18" height="14" viewBox="0 0 18 14" aria-hidden>
      {[0, 1, 2, 3].map((i) => (
        <rect key={i} x={i * 5} y={10 - i * 3} width="3" height={4 + i * 3} rx="1" className={i < level ? 'on' : ''} />
      ))}
      {result === 'failed' && <path d="M12 1.5l5 5M17 1.5l-5 5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />}
    </svg>
  )
}
