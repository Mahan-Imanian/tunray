// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { t } from './i18n'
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

export function explainFailure(e: Notice) {
  if (e.kind === 'sub_expiring' && e.amount === 0) return { title: t('{name} has expired', { name: e.server ?? '' }), description: t('Renew it with your provider to keep using its servers.') }
  if (e.kind === 'vpn_blocked') {
    if (!e.server) return { title: t('A firewall blocks VPN mode'), description: t("A firewall or security app on this PC refused traffic through TunRay's adapter. Whole PC and App ports still work.") }
    return { title: t(TITLES.vpn_blocked(), { name: e.server }), description: t("{name}'s firewall only lets traffic out through its own adapter. To use VPN mode, turn off its firewall or kill switch, or disconnect it. Whole PC and App ports work alongside it.", { name: e.server }) }
  }
  const title = e.kind ? t(TITLES[e.kind](), { name: e.server ?? '', n: e.amount ?? 0 }) : e.title
  if (e.kind === 'sub_expiring' || e.kind === 'sub_quota') return { title, description: t('Renew it with your provider to keep using its servers.') }
  const parts: string[] = []
  if (e.kept) parts.push(t('Still connected through {name}', { name: e.kept }) + '.')
  if (e.diagnosis) parts.push(WHY[e.diagnosis]())
  return { title, description: parts.join(' ') || (e.detail ? t(e.detail) : undefined) }
}
