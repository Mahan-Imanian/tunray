// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { t } from './i18n'

type Props = {
  /** Translated text for the user. */
  lead?: string
  /** Engine text shown as it came, never translated. */
  detail?: string
  open: boolean
  onToggle: () => void
  onLogs?: () => void
}

export function ToastDetail({ lead, detail, open, onToggle, onLogs }: Props) {
  const [copied, setCopied] = useState(false)
  const long = !!detail && (detail.split('\n').length > 3 || detail.length > 160)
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
        <div className="tt-tech" role="group" aria-label={t('Technical details')} dir="ltr" data-open={open || undefined}>
          {detail}
        </div>
      )}
      {(detail || onLogs) && (
        <div className="tt-links">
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
