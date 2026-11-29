import { t } from './i18n'
import type { EngineEvent } from './types'

type Notice = Extract<EngineEvent, { type: 'notice' }>

const TITLES = {
  connect_failed: () => "Couldn't connect to {name}",
  switch_failed: () => "{name} didn't answer",
  vpn_failed: () => "Couldn't start VPN mode through {name}",
  server_down: () => "Your server isn't answering",
} as const

const WHY = {
  offline: () => t('Your internet is down. Check Wi-Fi or mobile data, then try again.'),
  filtered: () => t('Your network only lets some sites through, which usually means whitelisting. Try a server behind a CDN, or another network.'),
  server: () => t('Your internet works, so this server is blocked or offline. Try another server.'),
} as const

/** A connection failure in the user's language: what failed, and whether the internet, the network or the server is to blame. */
export function explainFailure(e: Notice) {
  const title = e.kind ? t(TITLES[e.kind](), { name: e.server ?? '' }) : e.title
  const parts: string[] = []
  if (e.kept) parts.push(t('Still connected through {name}', { name: e.kept }) + '.')
  if (e.diagnosis) parts.push(WHY[e.diagnosis]())
  return { title, description: parts.join(' ') || e.detail || undefined }
}
