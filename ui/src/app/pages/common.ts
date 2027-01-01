// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { getLang, t } from '../i18n'
import type { Row } from '../rows'
import type { ActivityEntry, LogLine, Request, RuleAction, Snapshot, Mode, StartStage } from '../types'
import type { TrafficState } from '../useEngine'

export type Page = 'overview' | 'servers' | 'rules' | 'activity' | 'logs' | 'settings'

/** `ip` is the address the last change gave, until the connection changes again. */
export type NewIpState = { running: boolean; ip: string | null; run: () => void }

export type PageCtx = {
  /** The server the main Connect button would use. */
  chosen: Row | undefined
  snap: Snapshot | null
  servers: Row[]
  activity: Map<string, ActivityEntry>
  logs: LogLine[]
  call: <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
  go: (p: Page) => void
  /** `auto` when the server is TunRay's own choice. */
  connect: (id: string, opts?: { auto?: boolean }) => void
  disconnect: () => void
  testAll: () => void
  /** Download speed through the live connection: the size it downloads, whether it runs now, and a way to start it. */
  speed: { running: boolean; run: () => void }
  /** Another IP address from the live WARP server. Missing while another server is live. */
  newIp?: NewIpState
  clearActivity: () => void
  clearLogs: () => void
  addServers: () => void
  engineDown: boolean
  /** The engine stopped answering after it was there, so what the last state says may be over. */
  linkLost: boolean
  serviceLost: boolean
  /** Live speeds and totals, while the Overview watches them. */
  traffic: TrafficState
}

// Getters, so labels follow the language picked after this module loads.
export const ACTION_LABEL: Record<RuleAction, string> = {
  get proxy() {
    return t('Through proxy')
  },
  get direct() {
    return t('Direct')
  },
  get block() {
    return t('Blocked')
  },
}

export const ROUTE: Record<string, { label: string; bg: string; fg: string }> = {
  proxy: { get label() { return t('Proxy') }, bg: 'var(--ink-14)', fg: 'var(--ink-t)' },
  direct: { get label() { return t('Direct') }, bg: 'var(--gr-14)', fg: 'var(--go-t)' },
  block: { get label() { return t('Blocked') }, bg: 'var(--err-14)', fg: 'var(--md-error)' },
  'dns-out': { label: 'DNS', bg: 'var(--fg-08)', fg: 'var(--t2)' },
}

/** "domain:example.com" -> "example.com and its subdomains". */
export function describeMatcher(m: string): { main: string; sub: string } {
  const [kind, value] = m.split(/:(.*)/s)
  if (kind === 'process') return { main: value.split(/[\\/]/).pop() || value, sub: value.includes('\\') || value.includes('/') ? value : t('everything this app sends') }
  if (kind === 'domain') return { main: value, sub: t('and its subdomains') }
  if (kind === 'full') return { main: value, sub: t('this exact name only') }
  if (kind === 'keyword') return { main: value, sub: t('any site containing this') }
  return { main: m, sub: m.endsWith('/32') || m.endsWith('/128') ? t('this address') : t('this address range') }
}

export const MODE_LABEL = {
  get ports() {
    return t('App ports')
  },
  get system() {
    return t('Whole PC')
  },
  get vpn() {
    return t('VPN mode')
  },
}

export function modeOf(conn: { system_proxy: boolean; vpn_mode?: boolean } | null | undefined): Mode {
  return conn?.vpn_mode ? 'vpn' : conn?.system_proxy ? 'system' : 'ports'
}

export function fmtClock(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000))
  const p = (n: number) => String(n).padStart(2, '0')
  return `${p(Math.floor(s / 3600))}:${p(Math.floor((s % 3600) / 60))}:${p(s % 60)}`
}

export function fmtTime(t: number) {
  return new Date(t).toLocaleTimeString(getLang() + '-u-nu-latn', { hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' })
}

export function fmtDuration(ms: number) {
  const s = Math.max(0, Math.floor(ms / 1000))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  if (h) return t('{h} h {m} min', { h, m })
  if (m) return t('{m} min', { m })
  return t('{s} s', { s })
}

/** The step a connect has reached, for the line under the server it connects to. Nothing for a single address. */
export function stageLine(stage: StartStage | null | undefined): string | null {
  if (!stage) return null
  if (stage.step === 'signing_in') return t('Signing in…')
  if (stage.step === 'past_filter') return t('Trying ways past a filter…')
  if (stage.step === 'refused') return t('The server refused. Trying again, {n} of {of}', { n: stage.n, of: stage.of })
  return stage.of > 1 ? t('Trying address {n} of {of}', { n: stage.n, of: stage.of }) : null
}
