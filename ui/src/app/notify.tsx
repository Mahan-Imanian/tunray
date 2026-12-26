// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { toast } from 'sonner'
import { isKnown, known } from './i18n'
import { ToastDetail } from './ToastDetail'

/** Errors stay long enough to read. Sonner pauses the timer while the pointer is over a toast. */
export const ERROR_MS = 12000
/** For a toast that warns, or offers something to do. */
export const DECIDE_MS = 10000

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
  /** A button that leads to the fix, such as the setting to change. */
  action?: { label: string; run: () => void }
}

let seq = 0

/** Toasts that arrive together are spaced out this far, so each one can be seen landing. */
const STAGGER_MS = 150
let nextAt = 0
const queued = new Map<string | number, ReturnType<typeof setTimeout>>()

/** Shows a new toast now, or a moment after the previous one if several arrive at once. */
function arrive(id: string | number, show: () => void) {
  const pending = queued.get(id)
  if (pending !== undefined) clearTimeout(pending)
  // A toast already on screen is updated in place, without waiting.
  if (pending === undefined && toast.getToasts().some((x) => x.id === id)) return show()
  const now = Date.now()
  const at = Math.max(now, nextAt)
  nextAt = at + STAGGER_MS
  if (at === now) return show()
  queued.set(
    id,
    setTimeout(() => {
      queued.delete(id)
      show()
    }, at - now),
  )
}

/** Closes a toast, including one still waiting for its turn. */
export function dismiss(id: string | number) {
  const pending = queued.get(id)
  if (pending !== undefined) {
    clearTimeout(pending)
    queued.delete(id)
  }
  toast.dismiss(id)
}

export function notify(level: 'error' | 'warning' | 'info', title: string, o: Opts = {}) {
  const id = o.id ?? `notify-${++seq}`
  const f = level === 'error' ? toast.error : level === 'warning' ? toast.warning : toast
  const duration = level === 'error' ? (o.persist ? Infinity : ERROR_MS) : level === 'warning' || o.action ? DECIDE_MS : undefined
  const onLogs = o.logs && openLogs ? () => (dismiss(id), openLogs?.()) : undefined
  const action = o.action && { label: o.action.label, run: () => (dismiss(id), o.action?.run()) }
  // Shown again with the same id on toggle, so Sonner measures the new height.
  const show = (open: boolean) =>
    f(title, {
      id,
      duration,
      description: o.detail || onLogs || action ? <ToastDetail lead={o.lead} detail={o.detail} open={open} onToggle={() => show(!open)} onLogs={onLogs} action={action} /> : o.lead,
    })
  arrive(id, () => show(false))
  return id
}
