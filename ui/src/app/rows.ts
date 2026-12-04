// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { getLang, t } from './i18n'
import type { ServerView } from './types'

export type Result = 'ok' | 'slow' | 'reachable' | 'failed' | 'untested' | 'unsupported'
export type Row = ServerView & { code: string; delay: number | null; pingMs: number | null; reachMs: number | null; result: Result; reason: string | null }

export const SLOW_MS = 1500
export const CODE: Record<string, string> = { VLESS: 'VL', VMess: 'VM', Trojan: 'TR', Shadowsocks: 'SS', Hysteria2: 'HY', WireGuard: 'WG', OpenVPN: 'OV' }

export const RES: Record<Result | 'testing', { t: string; bg: string; fg: string; selFg: string }> = {
  ok: { get t() { return t('Working@status') }, bg: 'rgba(50,215,75,.14)', fg: '#5fe07a', selFg: '#1e7a3c' },
  slow: { get t() { return t('Slow') }, bg: 'rgba(255,179,64,.14)', fg: '#ffc266', selFg: '#a35c00' },
  failed: { get t() { return t('Failed') }, bg: 'rgba(255,105,97,.14)', fg: '#ff8a84', selFg: '#c0392b' },
  reachable: { get t() { return t('Online') }, bg: 'rgba(79,216,204,.12)', fg: '#8fe3da', selFg: '#0a7b77' },
  untested: { get t() { return t('Not tested') }, bg: 'rgba(255,255,255,.08)', fg: '#a1a1a8', selFg: '#3a3a3e' },
  unsupported: { get t() { return t('Not supported') }, bg: 'rgba(255,255,255,.08)', fg: '#a1a1a8', selFg: '#3a3a3e' },
  testing: { get t() { return t('Testing…') }, bg: 'rgba(79,216,204,.14)', fg: '#8fe3da', selFg: '#0a7b77' },
}

export function toRow(s: ServerView): Row {
  const r = s.real
  // An OpenVPN server's test is a ping to the server, shown like any delay.
  const delay = r?.result === 'ok' || r?.result === 'reachable' ? r.ms : null
  const result: Result = !r ? 'untested' : r.result === 'ok' ? (r.ms >= SLOW_MS ? 'slow' : 'ok') : r.result === 'reachable' ? 'reachable' : r.result === 'unsupported' ? 'unsupported' : 'failed'
  return {
    ...s,
    code: CODE[s.protocol] ?? s.protocol.slice(0, 2).toUpperCase(),
    delay,
    pingMs: s.ping?.result === 'ok' ? s.ping.ms : null,
    reachMs: r?.result === 'reachable' ? r.ms : null,
    result,
    reason: r && (r.result === 'failed' || r.result === 'unsupported') ? r.reason : null,
  }
}

export function ago(at: number | null) {
  if (!at) return '—'
  const s = Math.round((Date.now() - at) / 1000)
  if (s < 60) return t('just now')
  if (s < 3600) return t('{n} min ago', { n: Math.round(s / 60) })
  if (s < 86400) return t('{n} h ago', { n: Math.round(s / 3600) })
  return new Date(at).toLocaleDateString(getLang())
}
