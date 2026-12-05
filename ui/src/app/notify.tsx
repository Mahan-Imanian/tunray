// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { isKnown, known } from './i18n'
import { ToastDetail } from './ToastDetail'

/** Errors stay long enough to read. Sonner pauses the timer while the pointer is over a toast. */
export const ERROR_MS = 12000

let openLogs: (() => void) | null = null
export function setLogsOpener(f: (() => void) | null) {
  openLogs = f
}

/** Engine text: a known fixed sentence becomes translated lead text, anything else stays as technical detail. */
export function engineText(text?: string | null): { lead?: string; detail?: string } {
  const s = text?.trim()
  if (!s) return {}
  return isKnown(s) ? { lead: known(s) } : { detail: s }
}

type Opts = {
  id?: string | number
  lead?: string
  detail?: string
  /** Offer "Open logs", for failures the engine also wrote to Logs. */
  logs?: boolean
  /** Keep an error until it is closed. */
  persist?: boolean
}

let seq = 0

export function notify(level: 'error' | 'warning' | 'info', title: string, o: Opts = {}) {
  const id = o.id ?? `notify-${++seq}`
  const f = level === 'error' ? toast.error : level === 'warning' ? toast.warning : toast
  const duration = level === 'error' ? (o.persist ? Infinity : ERROR_MS) : undefined
  const onLogs = o.logs && openLogs ? () => (toast.dismiss(id), openLogs?.()) : undefined
  // Shown again with the same id on toggle, so Sonner measures the new height.
  const show = (open: boolean) =>
    f(title, {
      id,
      duration,
      description: o.detail || onLogs ? <ToastDetail lead={o.lead} detail={o.detail} open={open} onToggle={() => show(!open)} onLogs={onLogs} /> : o.lead,
    })
  return show(false)
}
