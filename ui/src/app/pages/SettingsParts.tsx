// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { ReactNode } from 'react'
import { Info } from 'lucide-react'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Switch } from '@/components/ui/switch'
import { t } from '../i18n'
import { useDark } from '../theme'

/** The whole story behind a setting, for the few who want it. */
function Help({ title, text }: { title: string; text: string }) {
  const dark = useDark()
  return (
    <Popover>
      <PopoverTrigger render={<button type="button" className="help-btn" aria-label={t('More about {name}', { name: title })} />}>
        <Info size={15} aria-hidden />
      </PopoverTrigger>
      <PopoverContent align="start" sideOffset={6} className={`hy-dlg help-pop${dark}`}>
        <p>{text}</p>
      </PopoverContent>
    </Popover>
  )
}

export function Group({ title, action, children }: { title?: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="set-group">
      {(title || action) && (
        <header>
          {title && <h3>{title}</h3>}
          {action}
        </header>
      )}
      {children}
    </section>
  )
}

export function Rows({ children }: { children: ReactNode }) {
  return <div className="srows">{children}</div>
}

type RowText = { id?: string; title: string; desc?: ReactNode; help?: string; nested?: boolean; off?: boolean }

function RowName({ title, desc, help }: RowText) {
  return (
    <span className="srow-t">
      <span className="srow-n">
        <b>{title}</b>
        {help && <Help title={title} text={help} />}
      </span>
      {desc && <small>{desc}</small>}
    </span>
  )
}

/** `stack` puts the control under the text, for one that needs the width. */
export function Row({ stack, children, ...p }: RowText & { stack?: boolean; children?: ReactNode }) {
  return (
    <div className={`srow${p.nested ? ' nested' : ''}${stack ? ' col' : ''}`} id={p.id && `set-${p.id}`} aria-disabled={p.off || undefined}>
      <RowName {...p} />
      {children}
    </div>
  )
}

/** The whole row flips the switch. A label would press the help button, since that comes first in it. */
export function Toggle({ checked, onChange, disabled, ...p }: RowText & { checked: boolean; onChange: (v: boolean) => void; disabled?: boolean }) {
  return (
    <div
      className={`srow${p.nested ? ' nested' : ''}${disabled ? '' : ' flip'}`}
      id={p.id && `set-${p.id}`}
      aria-disabled={p.off || undefined}
      onClick={(e) => {
        if (!disabled && e.currentTarget.contains(e.target as Node) && !(e.target as Element).closest('button, [role=switch], input')) onChange(!checked)
      }}
    >
      <RowName {...p} />
      <Switch checked={checked} disabled={disabled} onCheckedChange={onChange} aria-label={p.title} />
    </div>
  )
}
