// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import type { ReactNode } from 'react'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { useDark } from './theme'

export type PickerItem = { value: string; label: string; hint?: string; meta?: ReactNode }

/** A list to pick one thing from, for more choices than `Choice` has room for. The system's own list ignores the theme. */
export function Picker({ items, value, onChange, disabled, ltr, className = '', ...aria }: { items: PickerItem[]; value: string; onChange: (v: string) => void; disabled?: boolean; ltr?: boolean; className?: string; id?: string; 'aria-label'?: string; 'aria-labelledby'?: string; 'aria-describedby'?: string }) {
  const dark = useDark()
  const cur = items.find((i) => i.value === value)
  return (
    <Select modal={false} value={value} onValueChange={(v) => v != null && onChange(v as string)} disabled={disabled}>
      <SelectTrigger {...aria} className={`picker ${className}`} dir={ltr ? 'ltr' : undefined}>
        <SelectValue>{() => <span className="picker-cur">{cur?.label}</span>}</SelectValue>
      </SelectTrigger>
      <SelectContent className={`hy-menu picker-list${dark}`} align="start" alignItemWithTrigger={false}>
        {items.map((i) => (
          <SelectItem key={i.value} value={i.value} label={i.label}>
            <span className="picker-txt" dir={ltr ? 'ltr' : undefined}>
              <span>{i.label}</span>
              {i.hint && <small>{i.hint}</small>}
            </span>
            {i.meta != null && <span className="picker-meta">{i.meta}</span>}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}
