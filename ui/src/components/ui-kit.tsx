import type { ButtonHTMLAttributes, ReactNode } from 'react'
import { cn } from '@/lib/utils'

type BtnProps = ButtonHTMLAttributes<HTMLButtonElement> & { variant?: 'primary' | 'ghost' | 'outline'; size?: 'sm' | 'md' | 'lg'; icon?: ReactNode }

export function Btn({ variant = 'outline', size = 'md', icon, className, children, ...rest }: BtnProps) {
  return (
    <button
      type="button"
      {...rest}
      className={cn(
        'inline-flex shrink-0 cursor-pointer items-center justify-center gap-1.5 font-medium whitespace-nowrap transition-[background-color,border-color,color,transform] duration-150 ease-[var(--ease-out)] select-none active:scale-[0.98] disabled:pointer-events-none disabled:opacity-50',
        size === 'sm' && 'h-7 rounded-md px-2.5 text-[12.5px]',
        size === 'md' && 'h-8 rounded-lg px-3 text-[13px]',
        size === 'lg' && 'h-11 rounded-xl px-5 text-[14px] font-semibold',
        variant === 'primary' && 'bg-[var(--accent-a)] text-[var(--accent-ink)] hover:brightness-110',
        variant === 'outline' && 'border border-[var(--border-2)] bg-[var(--surface-2)] text-[var(--text-1)] hover:bg-[var(--surface-3)]',
        variant === 'ghost' && 'text-[var(--text-2)] hover:bg-[var(--hover)] hover:text-[var(--text-1)]',
        className,
      )}
    >
      {icon}
      {children}
    </button>
  )
}

export function Segmented<T extends string>({ value, options, onChange, label }: { value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="relative grid rounded-lg border border-[var(--border-1)] bg-[var(--surface-2)] p-0.5" style={{ gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))` }}>
      {options.map((o) => {
        const on = o.value === value
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={on}
            onClick={() => onChange(o.value)}
            className={cn(
              'h-7 cursor-pointer rounded-md text-[12.5px] font-medium transition-colors duration-150',
              on ? 'bg-[var(--surface-3)] text-[var(--text-1)] shadow-[inset_0_0_0_1px_var(--border-2)]' : 'text-[var(--text-3)] hover:text-[var(--text-2)]',
            )}
          >
            {o.label}
          </button>
        )
      })}
    </div>
  )
}

export function Spin({ className }: { className?: string }) {
  return <span className={cn('inline-block size-3.5 animate-spin rounded-full border-[1.5px] border-current border-t-transparent', className)} aria-hidden />
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="grid h-[18px] min-w-[18px] place-items-center rounded-[5px] px-1 font-sans text-[11px] text-[var(--text-3)] shadow-[inset_0_0_0_1px_var(--border-2)]">{children}</kbd>
}
