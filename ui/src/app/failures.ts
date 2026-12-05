// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { isKnown, known, t } from './i18n'
import type { EngineEvent } from './types'

type Notice = Extract<EngineEvent, { type: 'notice' }>

const TITLES = {
  connect_failed: () => "Couldn't connect to {name}",
  switch_failed: () => "{name} didn't answer",
  vpn_failed: () => "Couldn't start VPN mode through {name}",
  vpn_blocked: () => '{name} blocks VPN mode',
  server_down: () => "Your server isn't answering",
  sub_expiring: () => '{name} expires in {n} days',
  sub_quota: () => '{name} has used {n}% of its traffic',
} as const

const WHY = {
  offline: () => t('Your internet is down. Check Wi-Fi or mobile data, then try again.'),
  filtered: () => t('Your network only lets some sites through, which usually means whitelisting. Try a server behind a CDN, or another network.'),
  server: () => t('Your internet works, so this server is blocked or offline. Try another server.'),
} as const

// A start that failed on this PC arrives without a diagnosis, since checking the server's network would mislead.
const LOCAL = new Set<Notice['kind']>(['connect_failed', 'switch_failed', 'vpn_failed'])

export type Failure = { title: string; lead?: string; detail?: string }

export function explainFailure(e: Notice): Failure {
  if (e.kind === 'sub_expiring' && e.amount === 0) return { title: t('{name} has expired', { name: e.server ?? '' }), lead: t('Renew it with your provider to keep using its servers.') }
  if (e.kind === 'vpn_blocked') {
    if (!e.server) return { title: t('A firewall blocks VPN mode'), lead: t("A firewall or security app on this PC refused traffic through TunRay's adapter. Whole PC and App ports still work.") }
    return { title: t(TITLES.vpn_blocked(), { name: e.server }), lead: t("{name}'s firewall only lets traffic out through its own adapter. To use VPN mode, turn off its firewall or kill switch, or disconnect it. Whole PC and App ports work alongside it.", { name: e.server }) }
  }
  const title = e.kind ? t(TITLES[e.kind](), { name: e.server ?? '', n: e.amount ?? 0 }) : e.title
  if (e.kind === 'sub_expiring' || e.kind === 'sub_quota') return { title, lead: t('Renew it with your provider to keep using its servers.') }
  const lines: string[] = []
  if (e.kept) lines.push(t('Still connected through {name}', { name: e.kept }) + '.')
  if (e.diagnosis) lines.push(WHY[e.diagnosis]())
  else if (LOCAL.has(e.kind)) lines.push(t('The problem is on this PC, not the server.'), t('Try again, or restart TunRay if it keeps failing.'))
  let detail = e.detail?.trim() || undefined
  // The engine repeats the kept server at the start of the detail. The line above already says it.
  const repeat = e.kept ? [`Still connected through ${e.kept}. `, `Back on ${e.kept}. `].find((p) => detail?.startsWith(p)) : undefined
  if (repeat) detail = detail?.slice(repeat.length).trim() || undefined
  // A known fixed sentence is shown translated, and only when nothing better was said.
  if (detail && isKnown(detail)) {
    if (!lines.length) lines.push(known(detail))
    detail = undefined
  }
  // server_down's detail is a fixed engine sentence the diagnosis already covers.
  if (e.kind === 'server_down' && lines.length) detail = undefined
  return { title, lead: lines.join('\n') || undefined, detail }
}
