import { useId, type KeyboardEvent, type ReactNode } from 'react'
import { motion, useReducedMotion } from 'motion/react'

const SPRING = { type: 'spring' as const, visualDuration: 0.25, bounce: 0.1 }

type Item<T extends string> = { value: T; label: ReactNode; count?: number; tone?: 'error' }

function arrows<T extends string>(e: KeyboardEvent, items: Item<T>[], value: T, onChange: (v: T) => void) {
  if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return
  e.preventDefault()
  const i = items.findIndex((x) => x.value === value)
  const n = items[(i + (e.key === 'ArrowRight' ? 1 : items.length - 1)) % items.length]
  onChange(n.value)
  ;(e.currentTarget.parentElement?.querySelector(`[data-v="${n.value}"]`) as HTMLElement | null)?.focus()
}

/** Filter tabs: text with a count and a sliding underline. Used wherever a list is narrowed. */
export function Tabs<T extends string>({ items, value, onChange, label }: { items: Item<T>[]; value: T; onChange: (v: T) => void; label: string }) {
  const id = useId()
  const reduce = useReducedMotion()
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
          {value === it.value && <motion.span layoutId={`ul${id}`} className="ul" transition={reduce ? { duration: 0 } : SPRING} />}
        </button>
      ))}
    </div>
  )
}

/** A real choice between a few options (mode, action). */
export function Choice<T extends string>({ items, value, onChange, label, disabled, full }: { items: Item<T>[]; value: T; onChange: (v: T) => void; label: string; disabled?: boolean; full?: boolean }) {
  const id = useId()
  const reduce = useReducedMotion()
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
          {value === it.value && <motion.span layoutId={`th${id}`} className="th" transition={reduce ? { duration: 0 } : SPRING} />}
          <span className="lab">{it.label}</span>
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
        <path d="M3.4 6.2 5.2 8l3.4-3.8" fill="none" stroke="#08240f" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    )
  if (state === 'connecting')
    return (
      <svg className="glyph busy" width={s} height={s} viewBox="0 0 12 12" aria-hidden>
        <circle cx="6" cy="6" r="4.8" fill="none" stroke="currentColor" strokeOpacity=".25" strokeWidth="2" />
        <path d="M6 1.2a4.8 4.8 0 0 1 4.8 4.8" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
      </svg>
    )
  // Off is a ready state, not a failure: a solid disc with a power mark, as complete as the check.
  return (
    <svg className="glyph off" width={s} height={s} viewBox="0 0 12 12" aria-hidden>
      <circle cx="6" cy="6" r="6" fill="currentColor" />
      <path d="M4.1 4.3a2.7 2.7 0 1 0 3.8 0" fill="none" stroke="#141416" strokeWidth="1.4" strokeLinecap="round" />
      <path d="M6 2.9v2.6" fill="none" stroke="#141416" strokeWidth="1.4" strokeLinecap="round" />
    </svg>
  )
}
