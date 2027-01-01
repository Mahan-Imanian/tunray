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
  rules_unmet: () => "{name} doesn't fit your switching rules",
  sub_expiring: () => '{name} expires in {n} days',
  sub_quota: () => '{name} has used {n}% of its traffic',
  kill_switch_blocking: () => 'VPN mode dropped, so traffic is blocked',
  vpn_retrying: () => 'VPN mode is off',
  engine_retrying: () => 'Disconnected: the engine kept stopping',
  gave_up: () => 'TunRay stopped trying to reconnect',
  gave_up_blocked: () => 'TunRay stopped trying to reconnect',
  tests_blocked: () => "Failed tests weren't saved",
  moved_faster: () => 'Moved to {name}',
  trying_next: () => 'Connecting to {name}',
  on_dns: () => 'Connected to {name}',
  other_vpn_off: () => 'TunRay turned off {name}',
  other_vpn_back: () => '{name} turned itself back on',
  gave_way: () => '{name} took over, so TunRay disconnected',
  other_vpn_blocked: () => '{name} is trying to connect',
  entry_gone: () => 'The entry server {name} is gone',
} as const

const WHY = {
  offline: () => t("Nothing on the internet answers. Check Wi-Fi or mobile data. If they're on, the internet may be down where you are."),
  filtered: () => t('Your network only lets some sites through, which usually means whitelisting. Try a server behind a CDN, or another network.'),
  name_blocked: () => t('This network probably blocks this server by its name. Try another server, or another network.'),
  server: () => t('Your internet works, so this server is blocked or offline. Try another server.'),
} as const

// A start that failed on this PC arrives without a diagnosis, since checking the server's network would mislead.
const LOCAL = new Set<Notice['kind']>(['connect_failed', 'switch_failed', 'vpn_failed'])

export type Cause = NonNullable<Notice['cause']>

/** What happened and what to do next, for each cause code the engine sends. English is the key, as with t(). */
// `vpn` is the other VPN connected on this PC, when the engine names it.
const CAUSES: Record<Cause, { why: (vpn?: string) => string; next?: (vpn?: string) => string; settings?: string }> = {
  port_taken: { why: () => t('Another app is using one of the local ports TunRay needs.'), next: () => t('Pick other ports in Settings, under Local ports.'), settings: 'ports' },
  firewall_blocked: { why: () => t("A firewall or security app on this PC refused traffic through TunRay's adapter."), next: () => t('Allow TunRay in that app, or use Whole PC or App ports.') },
  other_vpn: {
    why: (vpn) => (vpn ? t("{vpn} is connected, and its firewall, kill switch or routes may be keeping VPN mode from starting.", { vpn }) : t("Another VPN on this PC may be blocking traffic through TunRay's adapter.")),
    next: (vpn) => (vpn ? t('Disconnect {vpn} or turn off its firewall or kill switch, then try again. App ports and Whole PC work alongside it.', { vpn }) : t('Turn off its firewall or kill switch, or disconnect it, then try again.')),
  },
  adapter_down: { why: () => t("Windows didn't bring up TunRay's network adapter."), next: () => t('Try again. If it keeps failing, restart the PC.') },
  adapter_restart: { why: () => t("Windows holds TunRay's network adapter until the PC restarts."), next: () => t('Restart the PC, then connect again.') },
  adapter_traffic: { why: () => t("The server answered, but apps' traffic didn't pass through TunRay's adapter."), next: () => t('A firewall, security app or another VPN may be in the way. Turn it off and try again.') },
  routes_elsewhere: { why: () => t("Windows sends traffic past TunRay's adapter, because another app's routes win over TunRay's."), next: () => t('Turn off other VPNs and try again.') },
  tunnel_dns: { why: () => t("Website names couldn't be looked up through TunRay's adapter."), next: () => t('Try again, or try another server.') },
  server_dns: { why: () => t("The server connects, but name lookups through it failed, so apps couldn't find websites in VPN mode."), next: () => t('Use App ports or Whole PC with this server, or try another server in VPN mode.') },
  lookup_failed: { why: () => t("Windows couldn't look up the server's address."), next: () => t('Check that your internet works, then try again.') },
  service_missing: { why: () => t("VPN mode needs the TunRay service, and it isn't installed or running."), next: () => t('Reinstall TunRay, or use Whole PC or App ports.') },
  service_stopped: { why: () => t('The TunRay service stopped, and VPN mode with it.'), next: () => t('Turn VPN mode on again. If it keeps happening, save a diagnostics report in Settings, under Engine.') },
  core_missing: { why: () => t('A part of TunRay is missing or was changed.'), next: () => t('Reinstall TunRay to put it back.') },
  core_failed: { why: () => t("The engine behind the connection didn't start."), next: () => t('Try again, or restart TunRay if it keeps failing.') },
  core_crashed: { why: () => t('The engine behind the connection stopped several times in a row.'), next: () => t('Connect again. If it keeps happening, save a diagnostics report in Settings, under Engine.') },
  quick_check_failed: { why: () => t('The server stopped answering just after VPN mode went live.'), next: () => t('Try again, or try another server.') },
  server_silent: { why: () => t("The OpenVPN server didn't answer."), next: () => t('It may be offline or blocked on this network. Try another server.') },
  ovpn_auth_refused: { why: () => t('The OpenVPN server refused this sign-in several times.'), next: () => t("The account may have expired or be in use on too many devices. Try again in a minute, or another server. If you typed the sign-in yourself, check it with Change sign-in in the server's menu.") },
  ovpn_refused_why: { why: () => t('The OpenVPN server refused this sign-in. Its own reason is in the details.') },
  ovpn_needs_code: { why: () => t('This OpenVPN server asks for a one-time code, and TunRay has no way to enter one yet.'), next: () => t('Ask your provider for a config without it.') },
  ovpn_turned_away: { why: () => t('The OpenVPN server turned the connection down. It may be full, or it may need a username and password.'), next: () => t('Try again later, or try another server.') },
  ovpn_needs_auth: { why: () => t('This OpenVPN server needs a username and password.'), next: () => t("Add them with Change sign-in in the server's menu.") },
  ovpn_password: { why: () => t("The saved password can't be read on this PC."), next: () => t("Enter it again with Change sign-in in the server's menu.") },
  ovpn_config: { why: () => t("This OpenVPN config uses an option TunRay doesn't allow."), next: () => t('Ask your provider for a standard config.') },
  ovpn_stopped: { why: () => t('OpenVPN stopped. Its own reason is in the details.') },
  ovpn_routes_missing: { why: () => t("OpenVPN connected, but Windows doesn't send traffic into its tunnel."), next: () => t("Another app's routes may win over OpenVPN's. Turn off other VPNs and try again.") },
  ovpn_no_traffic: { why: () => t('OpenVPN signed in, but no traffic passed through its tunnel.'), next: () => t('The server may be overloaded or limit shared accounts. Try another server.') },
  cancelled: { why: () => t('The start was cancelled.') },
  kill_switch_other_vpn: { why: () => t("The kill switch can't be used while another VPN is connected, because it would cut that VPN off."), next: () => t('Disconnect the other VPN, or turn the kill switch off in Settings, under Connection.'), settings: 'connection' },
  kill_switch_failed: { why: () => t("Windows refused the kill switch's filters, so VPN mode didn't start."), next: () => t('Try again. If it keeps failing, turn the kill switch off and save a diagnostics report in Settings, under Engine.'), settings: 'connection' },
  kill_switch_old_service: { why: () => t('The kill switch needs a newer TunRay service.'), next: () => t('Reinstall TunRay to update it, or turn the kill switch off in Settings, under Connection.'), settings: 'connection' },
  proxy_old_service: { why: () => t('SOCKS and HTTP servers in VPN mode need a newer TunRay service.'), next: () => t('Reinstall TunRay to update it, or use App ports or Whole PC with this server.') },
  masque_old_service: { why: () => t('WARP servers and entry servers in VPN mode need a newer TunRay service.'), next: () => t('Reinstall TunRay to update it, or use App ports or Whole PC with this server.') },
  no_ipv6: { why: () => t("The server's address is IPv6, and this internet connection has none."), next: () => t('Pick IPv4 in WARP settings if it is a WARP server, or use another server.') },
  warp_no_server: { why: () => t('WARP is set to come out in a country where you have no server.'), next: () => t('Pick another country in Settings, under Connection, or add a server there.'), settings: 'connection' },
  entry_gone: { why: () => t('Its entry server was removed, and it never connects directly.'), next: () => t("Pick another entry server or none in the server's menu.") },
  fragment_old_service: { why: () => t('Splitting the TLS hello in VPN mode needs a newer TunRay service.'), next: () => t('Reinstall TunRay to update it, or turn the split off in Settings, under Censorship.'), settings: 'censorship' },
  finalmask_old_service: { why: () => t("This server's TLS split, F&F, decoy or cipher suites need a newer TunRay service in VPN mode."), next: () => t('Reinstall TunRay to update it.') },
  insecure_link: { why: () => t('This link turns certificate checks off (insecure=1), which Xray no longer allows.'), next: () => t("If the server uses its own certificate, pick Trust certificate in the server's menu. Otherwise ask your provider for a link with pcs.") },
}

/** Causes that come from the server or the way to it, not from this PC. */
const SERVER_CAUSES = new Set<Cause>(['server_silent', 'quick_check_failed', 'no_ipv6', 'server_dns', 'adapter_traffic'])

/** The button that opens the Settings section a cause points to. */
const OPEN_SECTION: Record<string, () => string> = {
  ports: () => t('Open Local ports'),
  connection: () => t('Open Connection settings'),
  censorship: () => t('Open Censorship settings'),
}

/** Opens a section of Settings, set by the app window. */
let openSettings: ((section: string) => void) | null = null
export function setSettingsOpener(f: ((section: string) => void) | null) {
  openSettings = f
}

/** Looks for a WARP connection that works, for a server by this name. Gives nothing when it isn't a WARP server. */
let findWarp: ((name: string) => (() => void) | undefined) | null = null
export function setWarpFinder(f: typeof findWarp) {
  findWarp = f
}

/** Connects to the fastest working server other than this one. Gives nothing when there is none. */
let nextBest: ((name: string) => (() => void) | undefined) | null = null
export function setNextBest(f: typeof nextBest) {
  nextBest = f
}

/** Says when the plan behind a server by this name has ended or run out, from what its provider last reported. */
let planOver: ((name: string) => string | undefined) | null = null
export function setPlanOver(f: typeof planOver) {
  planOver = f
}

/** Disconnects TunRay, set by the app window. */
let disconnect: (() => void) | null = null
export function setDisconnect(f: typeof disconnect) {
  disconnect = f
}

export type Failure = { title: string; lead?: string; detail?: string; action?: { label: string; run: () => void } }

/** A cause's explanation and next step, and a button to the setting that fixes it. */
function explainCause(cause: Cause | undefined, diagnosed: boolean, vpn?: string): Pick<Failure, 'action'> & { lines: string[] } {
  const c = cause ? CAUSES[cause] : undefined
  if (!c) return { lines: [] }
  // A diagnosis of the network says more about what to do than a generic next step.
  const lines = [c.why(vpn), ...(c.next && !diagnosed ? [c.next(vpn)] : [])]
  const section = c.settings
  const action = section && openSettings ? { label: OPEN_SECTION[section](), run: () => openSettings?.(section) } : undefined
  return { lines, action }
}

export function explainFailure(e: Notice): Failure {
  if (e.kind === 'sub_expiring' && e.amount === 0) return { title: t('{name} has expired', { name: e.server ?? '' }), lead: t('Renew it with your provider to keep using its servers.') }
  if (e.kind === 'vpn_blocked') {
    if (!e.server) return { title: t('A firewall blocks VPN mode'), lead: t("A firewall or security app on this PC refused traffic through TunRay's adapter. Whole PC and App ports still work.") }
    return { title: t(TITLES.vpn_blocked(), { name: e.server }), lead: t("{name}'s firewall only lets traffic out through its own adapter. To use VPN mode, turn off its firewall or kill switch, or disconnect it. Whole PC and App ports work alongside it.", { name: e.server }) }
  }
  if (e.kind === 'gave_way' || e.kind === 'other_vpn_blocked') {
    const title = t(TITLES[e.kind](), { name: e.other_vpn ?? t('Another VPN') })
    if (e.kind === 'gave_way') return { title, lead: t('Only one VPN can carry all traffic. To use TunRay again, turn the other one off and connect.') }
    return { title, lead: t('The kill switch blocks it while TunRay is connected. To use it, disconnect TunRay.'), action: disconnect ? { label: t('Disconnect'), run: () => disconnect?.() } : undefined }
  }
  const title = e.kind ? t(TITLES[e.kind](), { name: e.server ?? e.other_vpn ?? '', n: e.amount ?? 0 }) : known(e.title)
  if (e.kind === 'sub_expiring' || e.kind === 'sub_quota') return { title, lead: t('Renew it with your provider to keep using its servers.') }
  if (e.kind === 'moved_faster') return { title, lead: t('A background retest found it answers in {ms} ms, much faster than {name}.', { ms: e.amount ?? 0, name: e.kept ?? '' }) }
  if (e.kind === 'trying_next') return { title, lead: t("{name} didn't answer, so TunRay tested your other servers.", { name: e.kept ?? '' }) }
  if (e.kind === 'on_dns') return { title, lead: t('Only DNS gets through, so this connection is slow. TunRay goes back as soon as another server answers.') }
  if (e.kind === 'rules_unmet') return { title, lead: t('No other server that fits them answered, so TunRay stays on it.'), action: openSettings ? { label: t('Switching rules'), run: () => openSettings?.('switching') } : undefined }
  if (e.kind === 'server_down' && e.amount && e.diagnosis === 'server')
    return {
      title,
      lead: [e.amount === 1 ? t('1 server that worked is left out by your switching rules.') : t('{n} servers that worked are left out by your switching rules.', { n: e.amount }), t('TunRay keeps checking, and switches as soon as one that fits answers.')].join('\n'),
      action: openSettings ? { label: t('Switching rules'), run: () => openSettings?.('switching') } : undefined,
    }
  if (e.kind === 'tests_blocked' && e.diagnosis === 'offline') return { title, lead: t('The internet connection dropped during the test, so a failed result may not mean the server is down. Results left out: {n}.', { n: e.amount ?? 0 }) }
  if (e.kind === 'tests_blocked' && e.diagnosis === 'decoy') return { title, lead: t("These servers need a decoy, and the kill switch stops decoys in VPN mode, so this test can't tell whether they work. Results left out: {n}.", { n: e.amount ?? 0 }) }
  if (e.kind === 'tests_blocked') return { title, lead: t('The kill switch blocked traffic during the test, so a failed result may not mean the server is down. Results left out: {n}.', { n: e.amount ?? 0 }) }
  if (e.kind === 'vpn_retrying') return { title, lead: t("It couldn't start again, so apps go online without the VPN. TunRay keeps trying to turn it back on.") }
  if (e.kind === 'other_vpn_off') return { title, lead: t("Only one VPN can carry all traffic. TunRay doesn't turn it back on when you disconnect.") }
  if (e.kind === 'other_vpn_back') return { title, lead: t("Turn it off in its own app, or it can get in the way of TunRay's VPN mode.") }
  if (e.kind === 'entry_gone')
    return {
      title: e.server ? title : t('An entry server is gone'),
      lead: e.cause ? t("Servers that always use it don't connect until you pick another entry server or none.") : t('The servers that used it connect directly from now on.'),
    }
  if (e.kind === 'gave_up') return { title, lead: t('Traffic goes out directly, without the VPN. Connect to try again.') }
  if (e.kind === 'gave_up_blocked') return { title, lead: t('The internet stays blocked until you connect, disconnect or turn off the kill switch.') }
  if (e.kind === 'engine_retrying') return { title, lead: t('TunRay keeps trying to connect again. Until then, apps go online without it.'), detail: e.detail?.trim() || undefined }
  if (e.kind === 'kill_switch_blocking') {
    // Why VPN mode dropped, then what happens now. The usual next step would be to connect again, which TunRay already does.
    const why = e.cause && Object.hasOwn(CAUSES, e.cause) ? [CAUSES[e.cause].why(e.other_vpn)] : []
    return { title, lead: [...why, t('TunRay keeps trying to reconnect. Disconnect to let traffic out directly.')].join('\n'), detail: e.detail?.trim() || undefined }
  }
  const lines: string[] = []
  if (e.kept) lines.push(t('Still connected through {name}', { name: e.kept }) + '.')
  const over = e.server && e.diagnosis === 'server' ? planOver?.(e.server) : undefined
  if (over) lines.push(over)
  // Codes from an older or newer engine that this app doesn't know fall back to the text matching below.
  const cause = e.cause && Object.hasOwn(CAUSES, e.cause) ? e.cause : undefined
  const { lines: why, action: fix } = explainCause(cause, !!e.diagnosis, e.other_vpn)
  // What gets through to WARP changes with the network, so a dead WARP server is looked for again.
  const find = !fix && e.server && (!cause || SERVER_CAUSES.has(cause)) ? findWarp?.(e.server) : undefined
  const other = !fix && !find && e.kind === 'connect_failed' && e.server && e.diagnosis !== 'offline' ? nextBest?.(e.server) : undefined
  const action = fix ?? (find ? { label: t('Find what works'), run: find } : other && { label: t('Connect to the fastest'), run: other })
  lines.push(...why)
  if (find && (!e.diagnosis || e.diagnosis === 'server')) lines.push(t('What gets through to WARP changes with the network. TunRay can look for a way that works now.'))
  else if (e.diagnosis && e.diagnosis !== 'decoy' && !over) {
    lines.push((WHY[e.diagnosis] ?? WHY.server)())
    if (e.tried_ways && e.diagnosis !== 'offline') lines.push(t('TunRay also tried the ways past a filter, and none got through.'))
  }
  else if (!cause && LOCAL.has(e.kind)) lines.push(t('The problem is on this PC, not the server.'), t('Try again, or restart TunRay if it keeps failing.'))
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
  return { title, lead: lines.join('\n') || undefined, detail, action }
}
