// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useLayoutEffect, useRef, useState } from 'react'
import { t } from './i18n'

type Props = {
  /** Translated text for the user. */
  lead?: string
  /** Engine text shown as it came, never translated. */
  detail?: string
  open: boolean
  onToggle: () => void
  onLogs?: () => void
  /** A button that leads to the fix. */
  action?: { label: string; run: () => void }
}

export function ToastDetail({ lead, detail, open, onToggle, onLogs, action }: Props) {
  const [copied, setCopied] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const [clamped, setClamped] = useState(false)
  // The box is clamped to 3 lines, so "Show all" appears only when the text really overflows them.
  useLayoutEffect(() => {
    const el = box.current
    if (el && !open) setClamped(el.scrollHeight > el.clientHeight + 1)
  }, [detail, open])
  const long = open || clamped
  const copy = () =>
    void navigator.clipboard
      .writeText(detail ?? '')
      .then(() => {
        setCopied(true)
        setTimeout(() => setCopied(false), 1500)
      })
      .catch(() => {})
  return (
    <div className="tt-more">
      {lead && <div className="tt-lead">{lead}</div>}
      {detail && (
        <div ref={box} className="tt-tech" role="group" aria-label={t('Technical details')} dir="ltr" data-open={open || undefined}>
          {detail}
        </div>
      )}
      {(detail || onLogs || action) && (
        <div className="tt-links">
          {action && (
            <button type="button" className="tt-first" onClick={action.run}>
              {action.label}
            </button>
          )}
          {long && (
            <button type="button" aria-expanded={open} onClick={onToggle}>
              {open ? t('Show less') : t('Show all')}
            </button>
          )}
          {detail && (
            <button type="button" onClick={copy}>
              {copied ? t('Copied') : t('Copy details')}
            </button>
          )}
          {onLogs && (
            <button type="button" onClick={onLogs}>
              {t('Open logs')}
            </button>
          )}
        </div>
      )}
    </div>
  )
}
