// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { t } from './i18n'
import { planEnds } from './subsActions'
import type { SubInfo } from './types'

const GB = 1024 ** 3
/** An amount of data, kept left-to-right inside Persian text. */
function size(bytes: number) {
  const s = bytes >= GB ? `${(bytes / GB).toFixed(bytes >= 100 * GB ? 0 : 1)} GB` : `${Math.max(0, Math.round(bytes / 1024 ** 2))} MB`
  return `\u2066${s}\u2069`
}

/** What a plan has used and when it ends, as the provider last said. */
export function Usage({ info }: { info: SubInfo }) {
  const [now] = useState(Date.now)
  const used = (info.upload ?? 0) + (info.download ?? 0)
  const parts: string[] = []
  const warn = planEnds(info, now)
  if (info.total) {
    parts.push(t('{used} of {total} used', { used: size(used), total: size(info.total) }))
  } else if (used > 0) parts.push(t('{used} used', { used: size(used) }))
  if (info.expire) {
    const days = Math.ceil((info.expire * 1000 - now) / 86_400_000)
    parts.push(days <= 0 ? t('expired') : days === 1 ? t('expires tomorrow') : t('expires in {n} days', { n: days }))
  }
  if (!parts.length) return null
  const pct = info.total ? Math.min(100, (used / info.total) * 100) : null
  return (
    <span className={`sub-usage${warn ? ' near-limit' : ''}`}>
      {pct != null && (
        <span className="sub-meter" role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pct)} aria-label={t('Traffic used')}>
          <i style={{ width: `${pct}%` }} />
        </span>
      )}
      {parts.join(' · ')}
    </span>
  )
}
