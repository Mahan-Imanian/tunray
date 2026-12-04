// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useClock } from './useClock'
import { fmtClock } from './pages/common'
import { t } from './i18n'

/** Ticks on its own so the rest of the page doesn't re-render every second. Never announced. */
export function SessionClock({ since, className }: { since: number; className: string }) {
  const now = useClock(true)
  return (
    <time className={className} role="timer" aria-live="off" aria-label={t('Connected for')}>
      {fmtClock(now - since)}
    </time>
  )
}
