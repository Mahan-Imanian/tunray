// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { countryName, getLang, t } from './i18n'
import type { ServerView } from './types'

export type Result = 'ok' | 'slow' | 'reachable' | 'failed' | 'untested' | 'unsupported'
/** `bps`: the last download speed in bytes a second, null when it wasn't measured or failed. */
export type Row = ServerView & { code: string; delay: number | null; pingMs: number | null; reachMs: number | null; result: Result; reason: string | null; bps: number | null; speedReason: string | null }

export const SLOW_MS = 1500
export const CODE: Record<string, string> = { VLESS: 'VL', VMess: 'VM', Trojan: 'TR', Shadowsocks: 'SS', Hysteria2: 'HY', WireGuard: 'WG', OpenVPN: 'OV', SOCKS: 'SK', HTTP: 'HT', 'WARP MASQUE': 'WP' }

export const RES: Record<Result | 'testing', { t: string; bg: string; fg: string }> = {
  ok: { get t() { return t('Working@status') }, bg: 'var(--gr-14)', fg: 'var(--go-t)' },
  slow: { get t() { return t('Slow') }, bg: 'var(--amb-14)', fg: 'var(--md-warning)' },
  failed: { get t() { return t('Failed') }, bg: 'var(--err-14)', fg: 'var(--md-error)' },
  reachable: { get t() { return t('Online') }, bg: 'var(--ink-12)', fg: 'var(--ink-t)' },
  untested: { get t() { return t('Not tested') }, bg: 'var(--fg-08)', fg: 'var(--t2)' },
  unsupported: { get t() { return t('Not supported') }, bg: 'var(--fg-08)', fg: 'var(--t2)' },
  testing: { get t() { return t('Testing…') }, bg: 'var(--ink-14)', fg: 'var(--ink-t)' },
}

const rowOf = new WeakMap<ServerView, Row>()

/** The same row for the same server object, so a server that didn't change isn't drawn again. */
export function toRow(s: ServerView): Row {
  const had = rowOf.get(s)
  if (had) return had
  const row = makeRow(s)
  rowOf.set(s, row)
  return row
}

/** The working server with the lowest delay, other than `not`. */
export function fastestOf(rows: Row[], not?: string): Row | undefined {
  let best: Row | undefined
  for (const r of rows) if ((r.result === 'ok' || r.result === 'slow') && r.name !== not && (!best || (r.delay ?? 1e9) < (best.delay ?? 1e9))) best = r
  return best
}

// Capital pairs in server names that mean something else than a country.
const NOT_COUNTRY = new Set(['WS', 'TV', 'IP', 'ID', 'VIP', 'TCP', 'UDP', 'TLS', 'GB'])

/** The country a server's name gives, from a flag emoji or a separate code such as DE. */
export function countryOf(name: string): string | null {
  const flag = /[\u{1F1E6}-\u{1F1FF}]{2}/u.exec(name)
  if (flag) return String.fromCharCode(...[...flag[0]].map((c) => c.codePointAt(0)! - 0x1f1e6 + 65))
  for (const [code] of name.matchAll(/(?<![A-Za-z0-9])[A-Z]{2}(?![A-Za-z])/g)) {
    if (NOT_COUNTRY.has(code)) continue
    if (EN.of(code) !== code) return code === 'UK' ? 'GB' : code
  }
  return null
}
const EN = new Intl.DisplayNames(['en'], { type: 'region' })

/** The country of a server in English and the app's language, for the search box. */
export function countryWords(name: string): string {
  const code = countryOf(name)
  if (!code) return ''
  const key = getLang() + code
  let words = wordsOf.get(key)
  if (!words) wordsOf.set(key, (words = `${EN.of(code) ?? ''} ${countryName(code) ?? ''}`))
  return words
}
const wordsOf = new Map<string, string>()

function makeRow(s: ServerView): Row {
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
    bps: s.speed?.result === 'ok' ? s.speed.bytes_per_sec : null,
    speedReason: s.speed && s.speed.result !== 'ok' ? s.speed.reason : null,
  }
}

export function ago(at: number | null) {
  if (!at) return '—'
  const s = Math.round((Date.now() - at) / 1000)
  if (s < 60) return t('just now')
  if (s < 3600) return t('{n} min ago', { n: Math.round(s / 60) })
  if (s < 86400) return t('{n} h ago', { n: Math.round(s / 3600) })
  return new Date(at).toLocaleDateString(getLang(), { numberingSystem: 'latn' })
}
