// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { countryOf, countryTerms, startsWord } from './country'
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

/** A delay as it counts for picking a server, as in the engine: one that keeps failing has to be up to three times as fast. */
const cost = (r: Row) => (r.delay ?? 1e9) * (3 - 2 * (r.steady ?? 0.8))

/** The best working server by its delay and how reliably it works on this network, other than `not` and the ones the
 *  switching rules leave out. */
export function fastestOf(rows: Row[], not?: string): Row | undefined {
  let best: Row | undefined
  for (const r of rows) if (!r.by_hand && (r.result === 'ok' || r.result === 'slow') && r.name !== not && (!best || cost(r) < cost(best))) best = r
  return best
}

/** Whether a server is what someone typed in a search box: text from its name and details, or its country. */
export function matchesSearch(s: Row, needle: string): boolean {
  if (`${s.name} ${s.group} ${s.protocol} ${s.transport} ${s.security}`.toLowerCase().includes(needle)) return true
  const code = countryOf(s.name)
  if (!code) return false
  const key = getLang() + code
  let words = wordsOf.get(key)
  if (!words) wordsOf.set(key, (words = `${countryTerms(code)} ${countryName(code) ?? ''}`.toLowerCase()))
  return startsWord(words, needle)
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
  return new Date(at).toLocaleDateString(getLang() + '-u-nu-latn')
}
