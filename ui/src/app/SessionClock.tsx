import { useClock } from './useClock'
import { fmtClock } from './pages/common'
import { t } from './i18n'

/** Time connected. Ticks on its own so the rest of the page doesn't re-render every second; never announced. */
export function SessionClock({ since, className }: { since: number; className: string }) {
  const now = useClock(true)
  return (
    <time className={className} role="timer" aria-live="off" aria-label={t('Connected for')}>
      {fmtClock(now - since)}
    </time>
  )
}
